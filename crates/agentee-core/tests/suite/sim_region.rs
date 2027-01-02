use crate::files::copy_dir;
use agentee_core::Project;
use agentee_core::diag::Severity;
use std::path::Path;

fn said(region: &str) -> Vec<(Severity, String, String)> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("agentee-sim-region-{}-{k}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let sdr = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sdr");
    copy_dir(&sdr, &dir);
    let file = dir.join("sdr-usb.sim.toml");
    let src = std::fs::read_to_string(&file).unwrap();
    let src: Vec<String> = src
        .lines()
        .map(|l| if l.starts_with("region = ") { region.to_string() } else { l.to_string() })
        .collect();
    std::fs::write(&file, src.join("\n")).unwrap();
    let p = Project::load(&dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let sim = p.sims.iter().find(|s| s.name == "sdr-usb").unwrap();
    sim.diags.iter().map(|d| (d.severity, d.at.clone(), d.message.clone())).collect()
}

#[test]
fn a_port_or_model_outside_the_region_is_reported() {
    let list = said("region = [57.5, 43.5, 69.5, 56.5]");
    let about = |severity: Severity| -> Vec<&str> {
        list.iter()
            .filter(|(s, _, m)| *s == severity && m.contains("outside the region"))
            .map(|(_, at, _)| at.as_str())
            .collect()
    };
    let ports = ["TX1_FX+", "TX1_FX-", "RX2_FX+", "RX2_FX-", "RX2_J+", "RX2_J-"];
    assert_eq!(about(Severity::Error), ports.map(|p| format!("ports {p}")), "{list:?}");
    assert_eq!(about(Severity::Warning), ["model C88", "model C89"], "{list:?}");
    assert!(list.iter().any(|(_, _, m)| m.contains("U3.M5 at (67.500, 37.750)")), "{list:?}");
}

#[test]
fn the_shipped_usb_sim_covers_its_ports_and_models() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sdr/sdr-usb.sim.toml");
    let src = std::fs::read_to_string(src).unwrap();
    let region = src.lines().find(|l| l.starts_with("region = ")).unwrap();
    for region in [region, ""] {
        let list = said(region);
        assert!(!list.iter().any(|(_, _, m)| m.contains("outside the region")), "{list:?}");
    }
}
