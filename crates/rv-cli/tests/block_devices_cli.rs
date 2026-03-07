use serde_json::Value;
use std::process::Command;

fn rv_cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_rv-cli")
}

#[test]
fn block_devices_json_returns_array() {
    let output = Command::new(rv_cli_bin())
        .args(["block-devices", "--json"])
        .output()
        .expect("run block-devices json command");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    let value: Value = serde_json::from_str(&stdout).expect("parse block devices json");
    assert!(value.is_array());
}
