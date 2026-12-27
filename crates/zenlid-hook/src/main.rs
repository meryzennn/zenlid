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
        let event = if arg == "--demo-notice" {
            DemoEvent::PermissionRequest
        } else if arg == "--demo-clear" {
            DemoEvent::SessionEnd
        } else {
            return;
        };
        if let Ok(elapsed) = SystemTime::now().duration_since(UNIX_EPOCH) {
            let _ = zenlid_hook::pipe::send(event, elapsed.as_millis() as u64);
        }
    }
}
