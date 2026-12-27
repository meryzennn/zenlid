fn main() {
    #[cfg(windows)]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        use zenlid_core::DemoEvent;

        if std::env::var_os("ZENLID_PROBE").is_some() {
            return;
        }
        let mut args = std::env::args_os().skip(1);
        let (Some(arg), None) = (args.next(), args.next()) else {
            return;
        };
        let Ok(elapsed) = SystemTime::now().duration_since(UNIX_EPOCH) else {
            return;
        };
        let unix_ms = elapsed.as_millis() as u64;
        let event = if arg == "event" {
            let _ = zenlid_hook::pipe::send_claude(unix_ms);
            return;
        } else if arg == "--demo-notice" {
            DemoEvent::PermissionRequest
        } else if arg == "--demo-clear" {
            DemoEvent::SessionEnd
        } else {
            return;
        };
        let _ = zenlid_hook::pipe::send(event, unix_ms);
    }
}
