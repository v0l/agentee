use agentee_core::board::{Board, BoardFile};
use agentee_core::calc::TraceGeometry;
use agentee_core::diag::Diags;
use agentee_sim::checks;
use agentee_sim::xsection::Trace;

fn board() -> Board {
    let src = r#"
name = "inner"
[stackup]
preset = "jlcpcb-4l-1.6mm-7628"
[[netclasses]]
name = "Inner"
track_width = "0.3mm"
impedance = "50ohm"
layers = ["In1.Cu"]
"#;
    let file: BoardFile = toml::from_str(src).unwrap();
    let mut d = Diags::new("inner");
    file.resolve(&mut d)
}

#[test]
fn offset_inner_layer_is_checked_by_field_solver() {
    let b = board();
    let g = b.stackup.geometry("In1.Cu").unwrap();
    assert!(matches!(g, TraceGeometry::Stripline { .. }));
    assert!(g.needs_field_solver());
    let trace = Trace { width: 0.3, diff_gap: None, coplanar_gap: None };
    let z = checks::impedance_of(&b, "In1.Cu", &trace, false).unwrap();
    eprintln!("field z0 at 0.3mm: {z:.3}");
    assert!((45.0..49.0).contains(&z), "{z}");
    let w = checks::width_for_field(&b, "In1.Cu", &trace, 50.0, false).unwrap();
    eprintln!("field width for 50 ohm: {w:.4}");
    let z2 = checks::impedance_of(&b, "In1.Cu", &Trace { width: w, ..trace }, false).unwrap();
    assert!((z2 - 50.0).abs() / 50.0 < 0.01, "w {w} z {z2}");
    let diags = checks::board(&b);
    assert!(diags.iter().any(|(_, _, m)| m.contains("field solver")), "{diags:?}");
}
