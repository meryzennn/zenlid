//! Agents besides Claude Code: how they report, and what Zenlid adds to their settings.

use crate::claude_settings::{document, encode_document, place};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json, value::to_raw_value};
use std::io;

/// The app that runs a session. A model from another vendor inside it changes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Host {
    #[default]
    Claude,
    Codex,
    Antigravity,
    Omp,
    OpenCode,
    Cursor,
    Pi,
}

impl Host {
    /// Agents sharing Claude Code's session model, in Settings order.
    pub const ALL: [Self; 7] = [
        Self::Claude,
        Self::Codex,
        Self::Antigravity,
        Self::Omp,
        Self::OpenCode,
        Self::Cursor,
        Self::Pi,
    ];
    pub const OTHERS: [Self; 6] = [
        Self::Codex,
        Self::Antigravity,
        Self::Omp,
        Self::OpenCode,
        Self::Cursor,
        Self::Pi,
    ];

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Antigravity => "antigravity",
            Self::Omp => "omp",
            Self::OpenCode => "opencode",
            Self::Cursor => "cursor",
            Self::Pi => "pi",
        }
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::OTHERS.into_iter().find(|host| host.id() == id)
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
            Self::Omp => "Oh My Pi",
            Self::OpenCode => "OpenCode",
            Self::Cursor => "Cursor",
            Self::Pi => "Pi",
        }
    }

    /// Whether this agent loads a script of ours instead of running hooks from its settings.
    #[must_use]
    pub fn scripted(self) -> bool {
        matches!(self, Self::Omp | Self::OpenCode | Self::Pi)
    }

    /// Whether this agent has a command that tells the limits of its account.
    #[must_use]
    pub fn reports_limits(self) -> bool {
        !matches!(self, Self::OpenCode | Self::Cursor | Self::Pi)
    }

    /// For places without room for the full name.
    #[must_use]
    pub fn short(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            _ => self.name(),
        }
    }
}

/// Which agents report to Zenlid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Links {
    pub claude: bool,
    pub codex: bool,
    pub antigravity: bool,
    pub omp: bool,
    pub opencode: bool,
    pub cursor: bool,
    pub pi: bool,
}

impl Links {
    #[must_use]
    pub fn has(self, host: Host) -> bool {
        match host {
            Host::Claude => self.claude,
            Host::Codex => self.codex,
            Host::Antigravity => self.antigravity,
            Host::Omp => self.omp,
            Host::OpenCode => self.opencode,
            Host::Cursor => self.cursor,
            Host::Pi => self.pi,
        }
    }

    pub fn set(&mut self, host: Host, on: bool) {
        *match host {
            Host::Claude => &mut self.claude,
            Host::Codex => &mut self.codex,
            Host::Antigravity => &mut self.antigravity,
            Host::Omp => &mut self.omp,
            Host::OpenCode => &mut self.opencode,
            Host::Cursor => &mut self.cursor,
            Host::Pi => &mut self.pi,
        } = on;
    }

    #[must_use]
    pub fn any(self) -> bool {
        self != Self::default()
    }
}

/// What Zenlid needs from an Antigravity event, in the words that Claude Code uses.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Antigravity {
    hook_event_name: String,
    conversation_id: String,
    root_conversation_id: Option<String>,
    model_name: Option<String>,
    cwd: Option<String>,
    #[serde(default)]
    workspace_paths: Vec<String>,
    tool_call: Option<Tool>,
    termination_reason: Option<String>,
    #[serde(default)]
    fully_idle: bool,
}

#[derive(Deserialize)]
struct Tool {
    name: String,
}

impl Antigravity {
    /// Returns a payload in the format of a Claude Code hook.
    pub(crate) fn translate(self) -> Option<Value> {
        let root = self.root_conversation_id.filter(|id| !id.is_empty());
        let child = root.as_ref().is_some_and(|id| *id != self.conversation_id);
        let asks = self.tool_call.is_some_and(|t| t.name == "ask_question");
        let event = match self.hook_event_name.as_str() {
            "PreInvocation" if child => "PostToolUse",
            // One turn calls the model many times, and only the first starts it.
            "PreInvocation" => "Invocation",
            "PreToolUse" if asks => "PreToolUse",
            "PostToolUse" => "PostToolUse",
            "Stop" if child => "SubagentStop",
            "Stop" => match self.termination_reason.as_deref() {
                Some("ERROR") => "StopFailure",
                Some("USER_CANCELED") => "Interrupt",
                // Commands still run in the background, and another stop follows them.
                _ if !self.fully_idle => "PostToolUse",
                _ => "Stop",
            },
            _ => return None,
        };
        let cwd = self.cwd.filter(|path| !path.is_empty());
        let mut hook = json!({
            "hook_event_name": event,
            "session_id": root.as_ref().unwrap_or(&self.conversation_id),
            "cwd": cwd.or(self.workspace_paths.into_iter().next()),
        });
        if child {
            hook["agent_id"] = self.conversation_id.into();
        } else if let Some(model) = self.model_name {
            hook["model"] = model.into();
        }
        if asks {
            hook["tool_name"] = "AskUserQuestion".into();
        }
        Some(hook)
    }
}

/// What Zenlid needs from a Cursor event. The prompt that comes along is never read.
#[derive(Deserialize)]
pub(crate) struct Cursor {
    hook_event_name: String,
    conversation_id: String,
    /// The older name of a model stays when there is no new one.
    model_id: Option<String>,
    model: Option<String>,
    #[serde(default)]
    workspace_roots: Vec<String>,
    status: Option<String>,
}

impl Cursor {
    /// Returns a payload in the format of a Claude Code hook.
    pub(crate) fn translate(self) -> Option<Value> {
        let event = match (self.hook_event_name.as_str(), self.status.as_deref()) {
            ("beforeSubmitPrompt", _) => "UserPromptSubmit",
            ("stop", Some("aborted")) => "Interrupt",
            ("stop", Some("error")) => "StopFailure",
            ("stop", _) => "Stop",
            ("sessionEnd", _) => "SessionEnd",
            _ => return None,
        };
        Some(json!({
            "hook_event_name": event,
            "session_id": self.conversation_id,
            "cwd": self.workspace_roots.into_iter().next(),
            "model": self.model_id.or(self.model),
        }))
    }
}

/// The settings file of one agent, edited without touching anything else in it.
pub struct Hooks {
    host: Host,
    /// Absolute path of `zenlid-hook.exe` with forward slashes.
    helper: String,
}

impl Hooks {
    pub fn new(host: Host, helper: &str) -> io::Result<Self> {
        let helper = helper.replace('\\', "/");
        // These characters could end the quoted path in a shell or a script.
        if helper.contains([
            '"', '%', '!', '`', '$', '&', '^', '|', '<', '>', '\n', '\r', '\0',
        ]) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Move Zenlid to a folder without special characters first.",
            ));
        }
        Ok(Self { host, helper })
    }

    /// Both cmd.exe and PowerShell run an unquoted path, but only cmd.exe runs a quoted one.
    fn command(&self) -> String {
        let helper = self.helper.replace('/', "\\");
        if helper.contains([' ', '(', ')']) {
            // Cursor always uses PowerShell, where a quoted path needs the call operator.
            let call = if self.host == Host::Cursor { "& " } else { "" };
            format!("{call}\"{helper}\" {}", self.host.id())
        } else {
            format!("{helper} {}", self.host.id())
        }
    }

    /// The groups that Codex runs for each event.
    fn codex(&self) -> [(&'static str, Value); 8] {
        let group = |timeout: u8| {
            let handler = json!({
                "type": "command", "command": self.command(), "timeout": timeout
            });
            json!({ "hooks": [handler] })
        };
        let mut question = group(5);
        question["matcher"] = "^request_user_input$".into();
        [
            ("UserPromptSubmit", group(5)),
            ("PreToolUse", question),
            ("PermissionRequest", group(5)),
            ("PostToolUse", group(5)),
            ("SubagentStop", group(5)),
            ("Stop", group(5)),
            ("Interrupt", group(3)),
            ("SessionEnd", group(3)),
        ]
    }

    /// The hooks that Cursor runs for each event. Its tools are left out, because those of
    /// a subagent would look like another session.
    fn cursor(&self) -> [(&'static str, Value); 3] {
        let hook = json!({ "command": self.command(), "timeout": 5 });
        ["beforeSubmitPrompt", "stop", "sessionEnd"].map(|event| (event, hook.clone()))
    }

    /// The one entry that Antigravity keeps under Zenlid's name.
    fn antigravity(&self) -> Value {
        let handler = json!({ "type": "command", "command": self.command(), "timeout": 5 });
        json!({
            "PreInvocation": [handler],
            "PreToolUse": [{ "matcher": "ask_question", "hooks": [handler] }],
            "PostToolUse": [{ "matcher": "*", "hooks": [handler] }],
            "Stop": [handler],
        })
    }

    /// The whole script for an agent that loads one.
    #[must_use]
    pub fn extension(&self) -> String {
        let script = match self.host {
            Host::OpenCode => include_str!("opencode.js"),
            Host::Pi => include_str!("pi.js"),
            _ => include_str!("omp.js"),
        };
        script.replace("ZENLID_HOOK", &self.helper)
    }

    #[must_use]
    pub fn is_connected(&self, input: &[u8]) -> bool {
        self.edit(input, true).is_ok_and(|change| change.is_none())
    }

    /// Returns no replacement if nothing has to change. Errors leave the input untouched.
    pub fn edit(&self, input: &[u8], connect: bool) -> io::Result<Option<Vec<u8>>> {
        let mut settings = document(input)?;
        let mut changed = false;
        if matches!(self.host, Host::Codex | Host::Cursor) {
            let mut hooks = settings.hooks()?;
            let own = if self.host == Host::Codex {
                self.codex().to_vec()
            } else {
                self.cursor().to_vec()
            };
            for (event, group) in &own {
                changed |= place(&mut hooks, event, group, connect)?;
            }
            if changed {
                let value = (!hooks.is_empty()).then(|| to_raw_value(&hooks));
                settings.put("hooks", value.transpose()?);
                // Cursor ignores a file without its version.
                if self.host == Host::Cursor && settings.value("version")?.is_none() {
                    settings.put("version", Some(to_raw_value(&1)?));
                }
            }
        } else {
            let entry = self.antigravity();
            let current = settings.value("zenlid")?;
            changed = connect && current.as_ref() != Some(&entry) || !connect && current.is_some();
            if changed {
                let value = connect.then(|| to_raw_value(&entry));
                settings.put("zenlid", value.transpose()?);
            }
        }
        changed
            .then(|| encode_document(input, &settings))
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn antigravity_events_follow_the_whole_turn() {
        let read = |extra: Value| {
            let mut event = json!({
                "conversationId": "root", "rootConversationId": "root", "cwd": "",
                "workspacePaths": ["C:/work/demo"], "lastUserInput": "secret"
            });
            for (key, value) in extra.as_object().unwrap() {
                event[key] = value.clone();
            }
            serde_json::from_value::<Antigravity>(event)
                .unwrap()
                .translate()
        };
        let event = |extra| read(extra).unwrap()["hook_event_name"].clone();
        let start = read(json!({"hookEventName": "PreInvocation"})).unwrap();
        assert_eq!(
            start,
            json!({"hook_event_name": "Invocation", "session_id": "root", "cwd": "C:/work/demo"})
        );
        let child = json!({"hookEventName": "PreInvocation", "conversationId": "c"});
        let child = read(child).unwrap();
        assert_eq!(
            (&child["session_id"], &child["agent_id"]),
            (&json!("root"), &json!("c"))
        );
        let stop = |reason: &str, idle: bool| {
            event(json!({
                "hookEventName": "Stop", "terminationReason": reason, "fullyIdle": idle
            }))
        };
        assert_eq!(stop("NO_TOOL_CALL", true), "Stop");
        assert_eq!(stop("NO_TOOL_CALL", false), "PostToolUse");
        assert_eq!(stop("ERROR", false), "StopFailure");
        assert_eq!(stop("USER_CANCELED", true), "Interrupt");
        let ask = |name: &str| {
            read(json!({"hookEventName": "PreToolUse", "toolCall": {"name": name, "args": {}}}))
        };
        assert_eq!(ask("ask_question").unwrap()["tool_name"], "AskUserQuestion");
        assert!(ask("run_command").is_none());
    }

    #[test]
    fn cursor_events_follow_the_turn_and_keep_no_prompt() {
        let read = |event: &str, status: Option<&str>| {
            serde_json::from_value::<Cursor>(json!({
                "hook_event_name": event, "conversation_id": "c-1", "status": status,
                "model": "old-name", "model_id": "claude-opus-4-7", "prompt": "secret",
                "workspace_roots": ["C:/work/demo"], "user_email": "a@example.com"
            }))
            .unwrap()
            .translate()
        };
        let event = |name, status| read(name, status).unwrap()["hook_event_name"].clone();
        assert_eq!(
            read("beforeSubmitPrompt", None).unwrap(),
            json!({
                "hook_event_name": "UserPromptSubmit", "session_id": "c-1",
                "cwd": "C:/work/demo", "model": "claude-opus-4-7"
            })
        );
        assert_eq!(event("stop", Some("completed")), "Stop");
        assert_eq!(event("stop", Some("aborted")), "Interrupt");
        assert_eq!(event("stop", Some("error")), "StopFailure");
        assert_eq!(event("sessionEnd", None), "SessionEnd");
        assert!(read("workspaceOpen", None).is_none());
    }

    #[test]
    fn cursor_hooks_get_a_version_and_a_command_for_powershell() {
        let hooks = Hooks::new(Host::Cursor, r"C:\My Apps\zenlid-hook.exe").unwrap();
        let installed = hooks.edit(b"{}", true).unwrap().unwrap();
        let value: Value = serde_json::from_slice(&installed).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(
            value["hooks"]["stop"][0]["command"],
            r#"& "C:\My Apps\zenlid-hook.exe" cursor"#
        );
        assert!(hooks.is_connected(&installed));
    }

    #[test]
    fn other_hooks_survive_connecting_and_disconnecting() {
        let foreign = json!({
            "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "other" }] }] },
            "orca": { "Stop": [] }, "version": 1
        });
        let input = serde_json::to_vec(&foreign).unwrap();
        for host in [Host::Codex, Host::Antigravity, Host::Cursor] {
            let hooks = Hooks::new(host, r"C:\My Apps\zenlid-hook.exe").unwrap();
            assert!(!hooks.is_connected(&input) && !hooks.is_connected(b"{}"));
            let installed = hooks.edit(&input, true).unwrap().unwrap();
            assert!(hooks.is_connected(&installed));
            assert!(hooks.edit(&installed, true).unwrap().is_none());
            let text = String::from_utf8(installed.clone()).unwrap();
            assert!(text.contains(r"My Apps\\zenlid-hook.exe"));
            let removed = hooks.edit(&installed, false).unwrap().unwrap();
            assert_eq!(serde_json::from_slice::<Value>(&removed).unwrap(), foreign);
            assert!(hooks.edit(&input, false).unwrap().is_none());
            assert!(hooks.edit(b"[]", true).is_err());
        }
        assert!(Hooks::new(Host::Codex, "C:/a%b/zenlid-hook.exe").is_err());
    }
}
