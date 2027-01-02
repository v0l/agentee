use crate::xsection::{self, Line, Trace};
use agentee_core::board::{Board, Solver};
use agentee_core::diag::{Diagnostic, Severity};
use agentee_core::project::Project;
use agentee_core::units::Length;

pub fn is_offset(board: &Board, layer: &str) -> bool {
    board.stackup.geometry(layer).is_some_and(|g| g.needs_field_solver())
}

pub fn impedance_of(board: &Board, layer: &str, trace: &Trace, mask: bool) -> Result<f64, String> {
    if let Some(gap) = trace.diff_gap {
        return Ok(xsection::pair(
            board,
            layer,
            &Trace { diff_gap: Some(gap), ..trace.clone() },
            mask,
            false,
        )?
        .z_diff);
    }
    Ok(xsection::line(board, layer, trace, mask, false)?.z0)
}

pub fn width_for_field(
    board: &Board,
    layer: &str,
    trace: &Trace,
    target: f64,
    mask: bool,
) -> Result<f64, String> {
    let z = |w: f64| -> Result<f64, String> {
        impedance_of(board, layer, &Trace { width: w, ..trace.clone() }, mask)
    };
    let (mut w0, mut w1) = (trace.width, trace.width * 1.15);
    let (mut z0, mut z1) = (z(w0)?, z(w1)?);
    for _ in 0..12 {
        if (z1 - target).abs() / target < 0.002 {
            return Ok(w1);
        }
        if (z1 - z0).abs() < 1e-9 {
            break;
        }
        let w2 = (w1 + (target - z1) * (w1 - w0) / (z1 - z0))
            .clamp(trace.width / 4.0, trace.width * 4.0);
        (w0, z0) = (w1, z1);
        w1 = w2;
        z1 = z(w1)?;
    }
    if (z1 - target).abs() / target < 0.002 {
        return Ok(w1);
    }
    Err(format!("field solver did not reach {target} ohm on {layer}: {z1:.2} ohm at {w1} mm"))
}

pub struct FieldResolver;

impl agentee_core::board::ImpedanceResolver for FieldResolver {
    fn impedance(
        &self,
        board: &Board,
        layer: &str,
        width_mm: f64,
        line: agentee_core::calc::Line,
    ) -> f64 {
        let trace = Trace {
            width: width_mm,
            diff_gap: line.diff_gap_mm,
            coplanar_gap: line.coplanar_gap_mm,
        };
        match board.stackup.geometry(layer) {
            Some(g) if g.needs_field_solver() => {
                impedance_of(board, layer, &trace, false).unwrap_or(f64::NAN)
            }
            _ => crate::impedance::formula_impedance(board, layer, width_mm, line),
        }
    }
    fn width_for(
        &self,
        board: &Board,
        layer: &str,
        seed_mm: f64,
        line: agentee_core::calc::Line,
        target: f64,
    ) -> Option<f64> {
        let trace = Trace {
            width: seed_mm,
            diff_gap: line.diff_gap_mm,
            coplanar_gap: line.coplanar_gap_mm,
        };
        match board.stackup.geometry(layer) {
            Some(g) if g.needs_field_solver() => {
                width_for_field(board, layer, &trace, target, false).ok()
            }
            _ => crate::impedance::formula_width_for(board, layer, line, target),
        }
    }
}
pub fn width_for(
    board: &Board,
    layer: &str,
    trace: &Trace,
    target: f64,
    mask: bool,
) -> Result<(f64, Line), String> {
    let z = |w: f64| -> Result<Line, String> {
        xsection::line(board, layer, &Trace { width: w, ..trace.clone() }, mask, false)
    };
    let (mut w0, mut w1) = (trace.width, trace.width * 1.15);
    let (mut z0, mut z1) = (z(w0)?.z0, z(w1)?.z0);
    for _ in 0..12 {
        if (z1 - target).abs() / target < 0.002 || (z1 - z0).abs() < 1e-9 {
            break;
        }
        let w2 = (w1 + (target - z1) * (w1 - w0) / (z1 - z0))
            .clamp(trace.width / 4.0, trace.width * 4.0);
        (w0, z0) = (w1, z1);
        w1 = w2;
        z1 = z(w1)?.z0;
    }
    let fine = xsection::line(board, layer, &Trace { width: w1, ..trace.clone() }, mask, true)?;
    Ok((w1, fine))
}

fn field_solve(
    layer: &str,
    n: &agentee_core::board::Netclass,
    board: &Board,
) -> Vec<(Severity, String, String)> {
    let mut out = Vec::new();
    let Some(target) = n.impedance else {
        return vec![(
            Severity::Warning,
            format!("netclass {}", n.name),
            "`solver = \"field\"` without an `impedance` target".into(),
        )];
    };
    let at = format!("netclass {} on {layer}", n.name);
    let trace = Trace {
        width: n.width_on(layer).to_mm(),
        diff_gap: n.diff_gap.map(Length::to_mm),
        coplanar_gap: n.coplanar_gap.map(Length::to_mm),
    };
    let z0 = match impedance_of(board, layer, &trace, true) {
        Ok(z) => z,
        Err(e) => {
            out.push((Severity::Error, at, e));
            return out;
        }
    };
    let tol = target.0 * n.impedance_tolerance.0 / 100.0;
    if (z0 - target.0).abs() <= tol {
        out.push((
            Severity::Info,
            at.clone(),
            format!("field solver: {z0:.1} ohm with solder mask"),
        ));
        return out;
    }
    let hint = match width_for_field(board, layer, &trace, target.0, true) {
        Ok(w) => {
            let key = if n.widths.contains_key(layer) {
                format!("widths.{layer:?}")
            } else {
                "track_width".to_string()
            };
            format!(", use {key} = \"{}\"", Length::mm(w))
        }
        Err(_) => String::new(),
    };
    out.push((
        Severity::Error,
        at,
        format!(
            "field solver gives {z0:.1} ohm with solder mask, outside {target} +/- {}{hint}",
            n.impedance_tolerance
        ),
    ));
    out
}

pub fn board(board: &Board) -> Vec<(Severity, String, String)> {
    let mut out = Vec::new();
    for n in board.netclasses.iter() {
        let explicit = n.solver == Solver::Field;
        for layer in &n.layers {
            if (explicit || is_offset(board, layer)) && n.impedance.is_some() {
                out.extend(field_solve(layer, n, board));
            } else if explicit && n.impedance.is_none() {
                out.push((
                    Severity::Warning,
                    format!("netclass {}", n.name),
                    "`solver = \"field\"` without an `impedance` target".into(),
                ));
            }
        }
    }
    out
}

pub fn apply(project: &mut Project) {
    for e in &mut project.boards {
        for (severity, at, message) in board(&e.item) {
            e.diags.push(Diagnostic {
                severity,
                file: Some(e.path.clone()),
                item: e.name.clone(),
                at,
                message,
                rule: None,
            });
        }
    }
}
