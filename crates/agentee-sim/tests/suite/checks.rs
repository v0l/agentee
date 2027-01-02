use agentee_core::Project;
use agentee_core::board::{Board, BoardFile};
use agentee_core::calc::TraceGeometry;
use agentee_core::diag::Diags;
use agentee_core::neck::{NeckOptions, NeckResult, neck};
use agentee_sim::checks;
use agentee_sim::xsection::Trace;
use std::path::Path;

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

#[test]
fn class_without_impedance_on_offset_layer_gets_no_field_warning() {
    let src = r#"
name = "inner"
[stackup]
preset = "jlcpcb-4l-1.6mm-7628"
[[netclasses]]
name = "Plain"
track_width = "0.3mm"
layers = ["In1.Cu"]
"#;
    let file: BoardFile = toml::from_str(src).unwrap();
    let mut d = Diags::new("inner");
    let b = file.resolve(&mut d);
    assert!(checks::board(&b).is_empty(), "{:?}", checks::board(&b));
}

#[test]
fn width_for_field_errors_when_target_unreachable() {
    let b = board();
    let trace = Trace { width: 0.3, diff_gap: None, coplanar_gap: None };
    assert!(checks::width_for_field(&b, "In1.Cu", &trace, 0.1, false).is_err());
    assert!(checks::width_for_field(&b, "In1.Cu", &trace, 500.0, false).is_err());
}

#[test]
fn offset_layer_keeps_an_impedance_width_range() {
    let b = board();
    let class = b.netclass("Inner").unwrap();
    let (lo, hi) = b.impedance_widths(&checks::FieldResolver, class, "In1.Cu", 0.5).unwrap();
    assert!(lo < 0.29 && hi > 0.31, "{lo} {hi}");
    let z = |w| {
        let trace = Trace { width: w, diff_gap: None, coplanar_gap: None };
        checks::impedance_of(&b, "In1.Cu", &trace, false).unwrap()
    };
    assert!((z(lo) / z(0.3) - 1.05).abs() < 0.01, "{lo}");
    assert!((z(hi) / z(0.3) - 0.95).abs() < 0.01, "{hi}");
}

fn neck_into_pad(pad: f64) -> NeckResult {
    let dir = std::env::temp_dir().join(format!("agentee-sim-neck-{}-{pad}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("symbols")).unwrap();
    std::fs::create_dir_all(dir.join("footprints")).unwrap();
    let lna = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lna");
    std::fs::copy(lna.join("symbols/R.sym.toml"), dir.join("symbols/R.sym.toml")).unwrap();
    let put = |name: &str, text: String| std::fs::write(dir.join(name), text).unwrap();
    let pads: String = [("1", -1.0), ("2", 1.0)]
        .map(|(n, x)| {
            format!(
                "[[pads]]\nnumber = \"{n}\"\nkind = \"tht\"\nshape = \"circle\"\nat = [{x}, 0.0]\nsize = [{pad}, {pad}]\ndrill = 0.1\nlayers = [\"*.Cu\"]\n"
            )
        })
        .concat();
    put("footprints/T.fp.toml", format!("name = \"T\"\n{pads}"));
    put(
        "t.board.toml",
        "name = \"t\"\nfab = \"jlcpcb\"\n[outline]\nsize = [20, 14]\n[stackup]\npreset = \"jlcpcb-4l-1.6mm-7628\"\n[[netclasses]]\nname = \"Inner\"\ntrack_width = \"0.3mm\"\nimpedance = \"47ohm\"\nlayers = [\"In1.Cu\"]\n"
            .into(),
    );
    put(
        "t.sch.toml",
        "name = \"t\"\nboard = \"t\"\n[[parts]]\nref = \"R1\"\nsymbol = \"R\"\nvalue = \"x\"\nfootprint = \"T\"\nat = [10.16, 20.32]\n[[nets]]\nname = \"S\"\nclass = \"Inner\"\npins = [\"R1.1\"]\n"
            .into(),
    );
    put(
        "t.pcb.toml",
        "name = \"t\"\nboard = \"t\"\nschematic = \"t\"\n[[footprints]]\nref = \"R1\"\nat = [6.0, 7.0]\n[[tracks]]\nnet = \"S\"\nlayer = \"In1.Cu\"\npoints = [[5.0, 7.0], [5.0, 11.0]]\n"
            .into(),
    );
    let p = Project::load(&dir).unwrap();
    let (layout, board) = (&p.layouts[0].item, &p.boards[0].item);
    neck(layout, board, &NeckOptions::default(), &checks::FieldResolver).unwrap()
}

#[test]
fn neck_narrower_than_the_offset_layer_impedance_allows_is_refused() {
    let narrow = neck_into_pad(0.2);
    assert!(narrow.necked.is_empty(), "{:?}", narrow.necked);
    assert!(narrow.failed[0].why.contains("class impedance"), "{:?}", narrow.failed);
    let fits = neck_into_pad(0.28);
    assert_eq!(fits.necked.len(), 1, "{:?}", fits.failed);
}

#[test]
fn formula_error_by_height_ratio() {
    let (t, er) = (0.035, 4.4);
    for ratio in [1.0, 1.05, 1.1] {
        let (h1, h2) = (0.3, 0.3 * ratio);
        for w in [0.2, 0.4] {
            let g = TraceGeometry::Stripline { h1_mm: h1, h2_mm: h2, er, t_mm: t };
            let formula = g.single_ended(w);
            let stack = agentee_sim::xsection::Stack {
                above: vec![(h1, er, 0.0)],
                below: vec![(h2, er, 0.0)],
                plane_above: true,
                plane_below: true,
                copper: t,
                fill_er: er,
                mask: None,
            };
            let (grid, diff) = agentee_sim::xsection::build(
                &stack,
                &Trace { width: w, diff_gap: None, coplanar_gap: None },
                &agentee_sim::xsection::Resolution::FAST,
            )
            .unwrap();
            let field = agentee_sim::xsection::solve(grid, diff, agentee_sim::gpu::gpu(), 1e-8).z0;
            let err = (formula - field) / field * 100.0;
            eprintln!("ratio {ratio} w {w}: formula {formula:.3} field {field:.3} err {err:+.2}%");
            if ratio < 1.06 {
                assert!(err.abs() < 1.0, "ratio {ratio} w {w}: {err}%");
            }
        }
    }
}
