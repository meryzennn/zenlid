use serde::{Deserialize, Serialize};

pub const MAX_EVENT_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum DemoEvent {
    PermissionRequest,
    SessionEnd,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Message<'a> {
    v: u8,
    at: u64,
    event: DemoEvent,
    session_id: &'a str,
    entrypoint: &'a str,
}

impl DemoEvent {
    pub fn encode(self, unix_ms: u64) -> serde_json::Result<Vec<u8>> {
        let mut bytes = serde_json::to_vec(&Message {
            v: 1,
            at: unix_ms,
            event: self,
            session_id: "demo-01",
            entrypoint: "unknown",
        })?;
        bytes.push(b'\n');
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_EVENT_BYTES {
            return None;
        }
        let line = bytes.strip_suffix(b"\n")?;
        if line.contains(&b'\n') || line.contains(&b'\r') {
            return None;
        }
        let message: Message<'_> = serde_json::from_slice(line).ok()?;
        (message.v == 1 && message.session_id == "demo-01" && message.entrypoint == "unknown")
            .then_some(message.event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_messages_round_trip() {
        for event in [DemoEvent::PermissionRequest, DemoEvent::SessionEnd] {
            assert_eq!(DemoEvent::decode(&event.encode(17).unwrap()), Some(event));
        }
    }

    #[test]
    fn rejects_malformed_or_out_of_scope_messages() {
        assert_eq!(DemoEvent::decode(b"{bad json}\n"), None);
        assert_eq!(DemoEvent::decode(&[b' '; MAX_EVENT_BYTES + 1]), None);
        let encoded = DemoEvent::PermissionRequest.encode(17).unwrap();
        assert_eq!(DemoEvent::decode(&encoded[..encoded.len() - 1]), None);
        assert_eq!(
            DemoEvent::decode(&[encoded.as_slice(), &encoded].concat()),
            None
        );
        let message = String::from_utf8(encoded).unwrap();
        for bad in [
            message.replace("\"v\":1", "\"v\":2"),
            message.replace("demo-01", "other"),
            message.replace("\"at\":17", "\"at\":17,\"prompt\":\"synthetic\""),
        ] {
            assert_eq!(DemoEvent::decode(bad.as_bytes()), None);
        }
    }
}
