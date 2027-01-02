use agentee_core::board::Board;
use agentee_core::calc::Line;

pub fn formula_impedance(board: &Board, layer: &str, width_mm: f64, line: Line) -> f64 {
    board.stackup.geometry(layer).map_or(f64::NAN, |g| g.impedance(width_mm, line))
}

pub fn formula_width_for(board: &Board, layer: &str, line: Line, target: f64) -> Option<f64> {
    board.stackup.geometry(layer).and_then(|g| g.width_for(target, line))
}
