use std::process::Command;

#[test]
fn hook_placeholder_exits_silently_with_closed_stdin() {
    let output = Command::new(env!("CARGO_BIN_EXE_zenlid-hook"))
        .output()
        .expect("failed to launch zenlid-hook");

    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}
