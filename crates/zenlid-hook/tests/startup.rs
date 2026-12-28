use std::process::Command;

#[test]
fn passive_helper_is_silent_without_a_profile_or_during_probes() {
    let root = std::env::temp_dir().join(format!("zenlid-passive-{}", std::process::id()));
    for args in [
        &[][..],
        &["event"],
        &["event", "unexpected"],
        &["statusline"],
    ] {
        for probe in [true, false] {
            let mut command = Command::new(env!("CARGO_BIN_EXE_zenlid-hook"));
            command
                .args(args)
                .env("CLAUDE_CONFIG_DIR", &root)
                .env("APPDATA", &root)
                .env("LOCALAPPDATA", &root)
                .env("USERPROFILE", &root)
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

#[cfg(windows)]
#[test]
fn explicit_connect_fails_closed_and_probe_cannot_edit_a_profile() {
    let root = std::env::temp_dir().join(format!("zenlid-no-cli-{}", std::process::id()));
    for probe in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_zenlid-hook"));
        command
            .arg("connect")
            .env("CLAUDE_CONFIG_DIR", &root)
            .env("APPDATA", &root)
            .env("LOCALAPPDATA", &root)
            .env("USERPROFILE", &root)
            .env("PATH", &root)
            .env_remove("ZENLID_PROBE");
        if probe {
            command.env("ZENLID_PROBE", "1");
        }
        let output = command.output().expect("launch management CLI");
        assert_eq!(output.status.success(), probe);
        assert_eq!(output.stderr.is_empty(), probe);
        assert!(output.stdout.is_empty());
        assert!(!root.exists());
    }
}
