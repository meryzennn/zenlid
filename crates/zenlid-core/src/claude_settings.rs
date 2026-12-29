//! Pure, ownership-checked edits of Claude Code's user settings.

use std::{borrow::Cow, collections::HashSet, fmt, io};

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{MapAccess, Visitor},
};
use serde_json::value::{RawValue, to_raw_value};

const EVENTS: [&str; 10] = [
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "Notification",
    "Stop",
    "StopFailure",
    "SubagentStop",
    "SessionEnd",
];
const INTERRUPT: [u32; 3] = [2, 1, 335];
const EXEC_FORM: [u32; 3] = [2, 1, 139];

/// Parse only the native CLI version, never additional output or diagnostics.
pub fn parse_version(output: &str) -> Option<[u32; 3]> {
    let line = output.trim();
    let mut parts = line
        .strip_suffix(" (Claude Code)")
        .unwrap_or(line)
        .split('.');
    let mut result = [0; 3];
    for number in &mut result {
        let part = parts.next()?;
        if !part.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(result)
}

#[derive(Clone, Copy)]
pub enum Change {
    Connect { version: [u32; 3], statusline: bool },
    Disconnect,
}

// Re-serializing arbitrary user settings as Value can silently round their numbers.
// Only decode objects we edit, keeping all other JSON (including foreign hooks) raw.
#[derive(Default)]
pub(crate) struct Object<'a>(Vec<(String, Cow<'a, RawValue>)>);

impl<'de> Deserialize<'de> for Object<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Fields;
        impl<'de> Visitor<'de> for Fields {
            type Value = Object<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object with unique keys")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut fields: M) -> Result<Self::Value, M::Error> {
                let mut object = Object::default();
                while let Some((key, value)) = fields.next_entry::<String, &'de RawValue>()? {
                    object.0.push((key, Cow::Borrowed(value)));
                }
                let mut keys = HashSet::new();
                if object.0.iter().any(|(key, _)| !keys.insert(key)) {
                    return Err(serde::de::Error::custom("duplicate settings key"));
                }
                Ok(object)
            }
        }
        deserializer.deserialize_map(Fields)
    }
}

impl Serialize for Object<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(key, value)| (key, value)))
    }
}

impl Object<'_> {
    fn get(&self, name: &str) -> Option<&RawValue> {
        self.0
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, v)| v.as_ref())
    }

    /// Replaces, adds or removes one entry.
    pub(crate) fn put(&mut self, name: &str, value: Option<Box<RawValue>>) {
        let index = self.0.iter().position(|(key, _)| key == name);
        match (index, value) {
            (Some(i), Some(value)) => self.0[i].1 = Cow::Owned(value),
            (None, Some(value)) => self.0.push((name.into(), Cow::Owned(value))),
            (Some(i), None) => {
                self.0.remove(i);
            }
            (None, None) => {}
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn value(&self, name: &str) -> io::Result<Option<serde_json::Value>> {
        self.get(name).map(decode).transpose()
    }

    pub(crate) fn hooks(&self) -> io::Result<Object<'_>> {
        self.get("hooks")
            .map_or_else(|| Ok(Object::default()), decode)
    }

    fn groups(&self, event: &str) -> io::Result<Vec<&RawValue>> {
        self.get(event).map_or_else(|| Ok(Vec::new()), decode)
    }

    fn enabled(&self) -> bool {
        self.get("disableAllHooks")
            .is_none_or(|flag| flag.get() == "false")
    }
}

pub(crate) fn document(input: &[u8]) -> io::Result<Object<'_>> {
    serde_json::from_slice(input.strip_prefix(b"\xef\xbb\xbf").unwrap_or(input)).map_err(invalid)
}

/// Keeps the byte order mark of the original file.
pub(crate) fn encode_document(input: &[u8], settings: &Object<'_>) -> io::Result<Vec<u8>> {
    let mut output = Vec::new();
    if input.starts_with(b"\xef\xbb\xbf") {
        output.extend_from_slice(b"\xef\xbb\xbf");
    }
    serde_json::to_writer_pretty(&mut output, settings)?;
    output.push(b'\n');
    Ok(output)
}

/// Leaves exactly one copy of our group behind an event, or none. Returns whether it changed.
pub(crate) fn place<T: Serialize + for<'de> Deserialize<'de> + PartialEq>(
    hooks: &mut Object<'_>,
    event: &str,
    group: &T,
    want: bool,
) -> io::Result<bool> {
    let added = to_raw_value(group)?;
    let mut groups = hooks.groups(event)?;
    let before = groups.len();
    let mut kept = false;
    groups.retain(|raw| {
        if decode::<T>(raw).ok().as_ref() != Some(group) {
            return true;
        }
        let keep = want && !kept;
        kept = true;
        keep
    });
    if want && !kept {
        groups.push(&added);
    } else if groups.len() == before {
        return Ok(false);
    }
    let value = (!groups.is_empty())
        .then(|| to_raw_value(&groups))
        .transpose()?;
    hooks.put(event, value);
    Ok(true)
}

fn invalid(_: serde_json::Error) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Invalid agent settings. Check the JSON and hooks structure.",
    )
}

fn decode<'a, T: Deserialize<'a>>(raw: &'a RawValue) -> io::Result<T> {
    serde_json::from_str(raw.get()).map_err(invalid)
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Group {
    hooks: [Handler; 1],
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Handler {
    #[serde(rename = "type")]
    kind: String,
    command: String,
    args: [String; 1],
    timeout: u8,
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct StatusLine {
    #[serde(rename = "type")]
    kind: String,
    command: String,
}

/// The exact handler shapes owned by one installation of zenlid-hook.exe.
pub struct Installation {
    group: Group,
    statusline: Option<StatusLine>,
}

impl Installation {
    /// `path` must be the absolute Windows path of the installed helper.
    pub fn new(path: &str) -> io::Result<Self> {
        let path = path.replace('\\', "/");
        if !path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            || path.get(1..3) != Some(":/")
            || path.contains("${")
            || path.contains("$CLAUDE_")
            || path.contains(['"', '\0', '\r', '\n'])
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Unsupported Zenlid installation path.",
            ));
        }
        // Unlike hooks, statusLine always runs in Git Bash or PowerShell. Leaving
        // the drive prefix bare makes the quoted path a command in both shells.
        let statusline = (!path.contains(['‘', '’', '‚', '‛'])).then(|| StatusLine {
            kind: "command".into(),
            command: format!(
                "{}'{}' statusline",
                &path[..3],
                path[3..].replace('\'', "'\"'\"'")
            ),
        });
        Ok(Self {
            group: Group {
                hooks: [Handler {
                    kind: "command".into(),
                    command: path,
                    args: ["event".into()],
                    timeout: 5,
                }],
            },
            statusline,
        })
    }

    fn owns_group(&self, raw: &RawValue) -> bool {
        decode::<Group>(raw).is_ok_and(|group| group == self.group)
    }

    fn owns_statusline(&self, settings: &Object<'_>) -> bool {
        self.statusline.as_ref().is_some_and(|expected| {
            settings.get("statusLine").is_some_and(|raw| {
                decode::<StatusLine>(raw)
                    .as_ref()
                    .is_ok_and(|line| line == expected)
            })
        })
    }

    /// Partial, disabled or unrelated hook sets do not authorize background work.
    pub fn is_connected(&self, input: &[u8]) -> bool {
        let Ok(settings) = document(input) else {
            return false;
        };
        settings.enabled()
            && settings.hooks().is_ok_and(|hooks| {
                EVENTS.iter().all(|event| {
                    hooks
                        .groups(event)
                        .is_ok_and(|groups| groups.iter().any(|g| self.owns_group(g)))
                })
            })
    }

    pub fn statusline_installed(&self, input: &[u8]) -> bool {
        document(input).is_ok_and(|s| self.owns_statusline(&s))
    }

    /// Return no replacement for an idempotent operation. Errors leave input untouched.
    pub fn edit(&self, input: &[u8], change: Change) -> io::Result<Option<Vec<u8>>> {
        let mut settings = document(input)?;
        let (install, interrupt, statusline) = match change {
            Change::Connect {
                version,
                statusline,
            } => {
                if version < EXEC_FORM {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        "Claude Code 2.1.139 or later is required for native hooks.",
                    ));
                }
                if !settings.enabled() {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "Hooks are disabled in Claude settings.json.",
                    ));
                }
                (true, version >= INTERRUPT, statusline)
            }
            Change::Disconnect => (false, false, false),
        };
        let mut hooks = settings.hooks()?;
        let mut changed = false;
        for event in EVENTS.into_iter().chain(["Interrupt"]) {
            let want = install && (event != "Interrupt" || interrupt);
            changed |= place(&mut hooks, event, &self.group, want)?;
        }
        if changed {
            let value = (!hooks.0.is_empty())
                .then(|| to_raw_value(&hooks))
                .transpose()?;
            settings.put("hooks", value);
        }
        if statusline != self.owns_statusline(&settings) {
            if statusline {
                if settings.get("statusLine").is_some() {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "Claude already has a status line. Turn off the fallback to keep it.",
                    ));
                }
                let line = self.statusline.as_ref().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::Unsupported,
                        "The Zenlid path cannot be safely quoted for the status line.",
                    )
                })?;
                settings.put("statusLine", Some(to_raw_value(line)?));
            } else {
                settings.put("statusLine", None);
            }
            changed = true;
        }
        if !changed {
            return Ok(None);
        }
        encode_document(input, &settings).map(Some)
    }

    /// Prove an untouched installation before restoring original whitespace and
    /// pre-existing empty event arrays. A user's newer edit always takes priority.
    pub fn restores_exactly(&self, current: &[u8], before: &[u8]) -> bool {
        let Ok(None) = self.edit(before, Change::Disconnect) else {
            return false;
        };
        let statusline = self.statusline_installed(current);
        [INTERRUPT, EXEC_FORM].into_iter().any(|version| {
            let change = Change::Connect {
                version,
                statusline,
            };
            matches!(self.edit(before, change), Ok(Some(bytes)) if bytes == current)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn helper() -> Installation {
        Installation::new(r"C:\Zenlid 測試\zenlid-hook.exe").unwrap()
    }

    fn connect(version: [u32; 3], statusline: bool) -> Change {
        Change::Connect {
            version,
            statusline,
        }
    }

    #[test]
    fn native_version_gates_interrupt_without_downgrading_foreign_hooks() {
        assert_eq!(parse_version("2.1.335 (Claude Code)\r\n"), Some(INTERRUPT));
        for invalid in ["2.1", "2.1.335.6", "2.1.335\nextra", "2.1.+335"] {
            assert_eq!(parse_version(invalid), None);
        }
        let helper = helper();
        let input = br#"{"hooks":{"Interrupt":[{"other":true}]}}"#;
        assert!(helper.edit(input, connect([2, 1, 138], false)).is_err());
        let old = helper
            .edit(input, connect(EXEC_FORM, false))
            .unwrap()
            .unwrap();
        assert!(helper.is_connected(&old));
        let new = helper
            .edit(&old, connect(INTERRUPT, false))
            .unwrap()
            .unwrap();
        let doc: Value = serde_json::from_slice(&new).unwrap();
        assert_eq!(doc["hooks"]["Interrupt"][0], json!({"other":true}));
        assert_eq!(
            doc["hooks"]["Interrupt"][1]["hooks"][0]["args"],
            json!(["event"])
        );
        assert_eq!(
            helper
                .edit(&new, connect(EXEC_FORM, false))
                .unwrap()
                .unwrap(),
            old
        );
    }

    #[test]
    fn connect_twice_is_idempotent_and_disconnect_preserves_foreign_settings() {
        let helper = helper();
        let input = br#"{"name":"demo","hooks":{"Stop":[{"foreign":true}]},"statusLine":{"type":"command","command":"user status"}}"#;
        let installed = helper
            .edit(input, connect(INTERRUPT, false))
            .unwrap()
            .unwrap();
        assert!(helper.is_connected(&installed));
        assert!(
            helper
                .edit(&installed, connect(INTERRUPT, false))
                .unwrap()
                .is_none()
        );

        let disconnected = helper
            .edit(&installed, Change::Disconnect)
            .unwrap()
            .unwrap();
        let settings: Value = serde_json::from_slice(&disconnected).unwrap();
        assert_eq!(settings["name"], "demo");
        assert_eq!(settings["hooks"]["Stop"], json!([{"foreign": true}]));
        assert_eq!(
            settings["statusLine"],
            json!({"type": "command", "command": "user status"})
        );
        assert!(!helper.is_connected(&disconnected));

        let text = std::str::from_utf8(&disconnected).expect("serialized JSON is UTF-8");
        let order = ["\"name\"", "\"hooks\"", "\"statusLine\""]
            .map(|key| text.find(key).expect("setting key is preserved"));
        assert!(order[0] < order[1] && order[1] < order[2]);
    }

    #[test]
    fn modified_handlers_and_foreign_status_lines_survive_disconnect() {
        let helper = helper();
        let installed = helper
            .edit(b"{}", connect(INTERRUPT, true))
            .unwrap()
            .unwrap();
        assert!(helper.statusline_installed(&installed));
        let mut edited: Value = serde_json::from_slice(&installed).unwrap();
        let foreign = json!({"type":"command","command":"my old status"});
        edited["statusLine"] = foreign.clone();
        edited["hooks"]["Stop"][0]["hooks"][0]["args"] = json!(["event", "custom"]);
        let current = serde_json::to_vec(&edited).unwrap();
        assert!(!helper.is_connected(&current));
        assert!(!helper.statusline_installed(&current));
        assert!(helper.edit(&current, connect(INTERRUPT, true)).is_err());
        let result = helper.edit(&current, Change::Disconnect).unwrap().unwrap();
        let clean: Value = serde_json::from_slice(&result).unwrap();
        assert_eq!(
            clean,
            json!({"hooks":{"Stop":edited["hooks"]["Stop"]},"statusLine":foreign})
        );
    }

    #[test]
    fn rejects_ambiguous_or_disabled_settings_without_rewriting() {
        for input in [
            r#"{"hooks":{},"ho\u006fks":{}}"#,
            r#"{"hooks":{"Stop":{}}}"#,
            r#"{"disableAllHooks":true}"#,
        ] {
            assert!(
                helper()
                    .edit(input.as_bytes(), connect(INTERRUPT, false))
                    .is_err()
            );
        }
    }
}
