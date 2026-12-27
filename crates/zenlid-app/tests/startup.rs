#![cfg(windows)]

#[test]
fn native_notch_creates_and_renders_all_three_shapes() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_zenlid"))
        .arg("--smoke-test")
        .output()
        .expect("failed to launch zenlid");

    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}
