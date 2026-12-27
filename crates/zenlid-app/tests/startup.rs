use std::process::Command;

#[test]
fn app_placeholder_exits_without_output() {
    let output = Command::new(env!("CARGO_BIN_EXE_zenlid"))
        .output()
        .expect("failed to launch zenlid");

    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}
