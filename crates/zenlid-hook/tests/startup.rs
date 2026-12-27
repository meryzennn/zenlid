use std::process::Command;

#[test]
fn passive_helper_is_silent_without_a_profile_or_during_probes() {
    for args in [&[][..], &["event"], &["event", "unexpected"]] {
        for probe in [true, false] {
            let mut command = Command::new(env!("CARGO_BIN_EXE_zenlid-hook"));
            command
                .args(args)
                .env_remove("CLAUDE_CONFIG_DIR")
                .env_remove("ZENLID_PROBE");
            if probe {
                command.env("ZENLID_PROBE", "1");
            }
            let output = command.output().expect("failed to launch zenlid-hook");
            assert!(output.status.success());
            assert!(output.stdout.is_empty());
            assert!(output.stderr.is_empty());
        }
    }
}
