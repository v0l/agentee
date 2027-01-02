use agentee_core::calc::{Line, TraceGeometry};
use agentee_sim::xsection::{Resolution, Stack, Trace, build, build_mode, pair_of, solve};

fn stripline(h1: f64, h2: f64, t: f64, er: f64) -> Stack {
    Stack {
        above: vec![(h1, er, 0.0)],
        below: vec![(h2, er, 0.0)],
        plane_above: true,
        plane_below: true,
        copper: t,
        fill_er: er,
        mask: None,
    }
}

fn geometry(h1: f64, h2: f64, t: f64, er: f64) -> TraceGeometry {
    TraceGeometry::Stripline { h1_mm: h1, h2_mm: h2, er, t_mm: t }
}

#[test]
fn offset_stripline_single_ended_matches_field_solver() {
    let (h1, t, er) = (0.2104, 0.0152, 4.425);
    for ratio in [1.0, 2.0, 3.0, 4.0, 5.0, 6.0] {
        let h2 = h1 * ratio;
        for w in [0.1, 0.2, 0.306108, 0.5, 0.8] {
            let (g, d) = build(
                &stripline(h1, h2, t, er),
                &Trace { width: w, diff_gap: None, coplanar_gap: None },
                &Resolution::FAST,
            )
            .unwrap();
            let field = solve(g, d, agentee_sim::gpu::gpu(), 1e-8).z0;
            let formula = geometry(h1, h2, t, er).single_ended(w);
            let err = (formula - field) / field;
            eprintln!(
                "ratio {ratio} w {w}: formula {formula:.3} field {field:.3} ({:+.2}%)",
                err * 100.0
            );
            assert!(err.abs() < 0.015, "ratio {ratio} w {w}: {formula} vs field {field}");
        }
    }
}

#[test]
fn offset_stripline_pairs_match_field_solver() {
    let (h1, t, er) = (0.2104, 0.0152, 4.425);
    for (h2, w, gap) in [
        (0.2104, 0.15, 0.15),
        (0.2104, 0.2, 0.15),
        (0.2104, 0.2, 0.2),
        (0.2104, 0.3, 0.2),
        (0.2104, 0.15, 0.1),
        (0.2104, 0.3, 0.1),
        (1.065, 0.15, 0.1),
        (1.065, 0.3, 0.1),
        (1.065, 0.1, 0.15),
        (1.065, 0.5, 0.3),
        (1.065, 0.5, 0.15),
        (1.065, 0.2, 0.2),
        (1.065, 0.3, 0.2),
        (0.4208, 0.2, 0.15),
        (0.6312, 0.2, 0.15),
        (0.6312, 0.3, 0.2),
        (0.4208, 0.15, 0.1),
        (0.4208, 0.3, 0.1),
        (0.4208, 0.5, 0.15),
        (0.4208, 0.5, 0.3),
        (0.4208, 0.2, 0.2),
        (0.6312, 0.15, 0.1),
        (0.6312, 0.15, 0.15),
        (0.6312, 0.5, 0.3),
        (0.8416, 0.15, 0.1),
        (0.8416, 0.2, 0.15),
        (0.8416, 0.3, 0.2),
        (0.8416, 0.5, 0.15),
    ] {
        let stack = stripline(h1, h2, t, er);
        let trace = Trace { width: w, diff_gap: Some(gap), coplanar_gap: None };
        let (go, _) = build_mode(&stack, &trace, &Resolution::FAST, false).unwrap();
        let (ge, _) = build_mode(&stack, &trace, &Resolution::FAST, true).unwrap();
        let field = pair_of(
            &solve(go, true, agentee_sim::gpu::gpu(), 1e-8),
            &solve(ge, true, agentee_sim::gpu::gpu(), 1e-8),
        )
        .z_diff;
        let formula = geometry(h1, h2, t, er).impedance(w, Line::differential(gap));
        let err = (formula - field) / field;
        eprintln!(
            "h2 {h2} w {w} gap {gap}: formula {formula:.3} field {field:.3} ({:+.2}%)",
            err * 100.0
        );
        assert!(err.abs() < 0.02, "h2 {h2} w {w} gap {gap}: {formula} vs field {field}");
    }
}
