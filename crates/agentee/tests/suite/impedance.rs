use std::path::Path;
use std::process::Command;

fn solve(target: &str) -> std::process::Output {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    Command::new(env!("CARGO_BIN_EXE_agentee"))
        .args(["calc", "impedance", "--layer", "In1.Cu", "--target", target])
        .env("AGENTEE_NO_GPU", "1")
        .current_dir(&demo)
        .output()
        .unwrap()
}

#[test]
fn offset_target_width_is_found_far_from_any_fixed_seed() {
    for target in ["20ohm", "90ohm"] {
        let out = solve(target);
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(v["width_for_target_mm"].is_f64(), "{target}: {v}");
    }
}

#[test]
fn unreachable_offset_target_says_why() {
    let out = solve("500ohm");
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("500 ohm"), "{err}");
}
