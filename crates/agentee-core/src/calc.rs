use serde::Serialize;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Line {
    pub diff_gap_mm: Option<f64>,
    pub coplanar_gap_mm: Option<f64>,
}

impl Line {
    pub const SINGLE: Line = Line { diff_gap_mm: None, coplanar_gap_mm: None };

    pub fn differential(gap_mm: f64) -> Line {
        Line { diff_gap_mm: Some(gap_mm), coplanar_gap_mm: None }
    }

    pub fn coplanar(gap_mm: f64) -> Line {
        Line { diff_gap_mm: None, coplanar_gap_mm: Some(gap_mm) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TraceGeometry {
    Microstrip { h_mm: f64, er: f64, t_mm: f64 },
    Stripline { h1_mm: f64, h2_mm: f64, er: f64, t_mm: f64 },
}

impl TraceGeometry {
    pub fn is_external(&self) -> bool {
        matches!(self, TraceGeometry::Microstrip { .. })
    }

    pub fn copper_mm(&self) -> f64 {
        match *self {
            TraceGeometry::Microstrip { t_mm, .. } | TraceGeometry::Stripline { t_mm, .. } => t_mm,
        }
    }

    pub fn single_ended(&self, w_mm: f64) -> f64 {
        match *self {
            TraceGeometry::Microstrip { h_mm, er, t_mm } => microstrip_z0(w_mm, t_mm, h_mm, er),
            TraceGeometry::Stripline { h1_mm, h2_mm, er, t_mm } => {
                stripline_z0(w_mm, t_mm, h1_mm, h2_mm, er)
            }
        }
    }

    pub fn differential(&self, w_mm: f64, gap_mm: f64) -> f64 {
        let z0 = self.single_ended(w_mm);
        match *self {
            TraceGeometry::Microstrip { h_mm, .. } => {
                2.0 * z0 * (1.0 - 0.48 * (-0.96 * gap_mm / h_mm).exp())
            }
            TraceGeometry::Stripline { h1_mm, h2_mm, .. } => {
                let (lo, hi) = if h1_mm <= h2_mm { (h1_mm, h2_mm) } else { (h2_mm, h1_mm) };
                let off = 1.0 - 2.0 * lo / (lo + hi);
                let x = gap_mm / lo;
                let y = w_mm / lo;
                let coupling = (-0.3281 - 1.9092 * x - 0.3596 * y
                    + 0.1185 * off
                    + 1.3595 * off * x
                    + 0.2877 * off * y
                    + 0.1553 * x * x
                    - 0.4123 * off * off
                    - 0.491 * off * off * x)
                    .exp();
                2.0 * z0 * (1.0 - coupling)
            }
        }
    }

    pub fn impedance(&self, w_mm: f64, line: Line) -> f64 {
        match (line.diff_gap_mm, line.coplanar_gap_mm, *self) {
            (Some(g), _, _) => self.differential(w_mm, g),
            (None, Some(s), TraceGeometry::Microstrip { h_mm, er, t_mm }) => {
                gcpw_z0(w_mm, s, h_mm, er, t_mm)
            }
            _ => self.single_ended(w_mm),
        }
    }

    pub fn eeff(&self, w_mm: f64) -> f64 {
        match *self {
            TraceGeometry::Microstrip { h_mm, er, .. } => hj_eeff(w_mm / h_mm, er),
            TraceGeometry::Stripline { er, .. } => er,
        }
    }

    pub fn width_for(&self, target: f64, line: Line) -> Option<f64> {
        solve_decreasing(|w| self.impedance(w, line), target, 0.01, 20.0)
    }

    pub fn relative(&self, w_mm: f64, nominal_mm: f64, line: Line) -> f64 {
        self.impedance(w_mm, line) / self.impedance(nominal_mm, line)
    }

    pub fn gap_floor(&self, w_mm: f64, line: Line, allow: f64) -> Option<f64> {
        let TraceGeometry::Microstrip { h_mm, .. } = *self else { return None };
        if line.diff_gap_mm.is_some() {
            return None;
        }
        let nominal = self.impedance(w_mm, line);
        let f = |s: f64| -self.impedance(w_mm, Line::coplanar(s)) / nominal;
        let far = line.coplanar_gap_mm.unwrap_or(COPLANAR_REACH * h_mm);
        Some(solve_decreasing(f, -(1.0 - allow), 1e-3, far).unwrap_or(1e-3))
    }

    pub fn width_range(&self, nominal_mm: f64, line: Line, allow: f64) -> (f64, f64) {
        let f = |w: f64| self.relative(w, nominal_mm, line);
        let lo = solve_decreasing(f, 1.0 + allow, 1e-3, nominal_mm).unwrap_or(0.0);
        let hi = solve_decreasing(f, 1.0 - allow, nominal_mm, 20.0).unwrap_or(f64::INFINITY);
        (lo, hi)
    }
}

fn hj_z01(u: f64) -> f64 {
    let f = 6.0 + (2.0 * PI - 6.0) * (-(30.666 / u).powf(0.7528)).exp();
    60.0 * (f / u + (1.0 + 4.0 / (u * u)).sqrt()).ln()
}

fn hj_eeff(u: f64, er: f64) -> f64 {
    let a = 1.0
        + ((u.powi(4) + (u / 52.0).powi(2)) / (u.powi(4) + 0.432)).ln() / 49.0
        + (1.0 + (u / 18.1).powi(3)).ln() / 18.7;
    let b = 0.564 * ((er - 0.9) / (er + 3.0)).powf(0.053);
    (er + 1.0) / 2.0 + (er - 1.0) / 2.0 * (1.0 + 10.0 / u).powf(-a * b)
}

fn thick_u(w: f64, t: f64, h: f64, er: f64) -> f64 {
    let u = w / h;
    if t <= 0.0 {
        return u;
    }
    let th = t / h;
    let coth = 1.0 / (6.517 * u).sqrt().tanh();
    let du1 = th / PI * (1.0 + 4.0 * std::f64::consts::E / (th * coth * coth)).ln();
    u + 0.5 * (1.0 + 1.0 / (er - 1.0).max(0.0).sqrt().cosh()) * du1
}

pub fn microstrip_z0(w: f64, t: f64, h: f64, er: f64) -> f64 {
    let ur = thick_u(w, t, h, er);
    hj_z01(ur) / hj_eeff(ur, er).sqrt()
}

fn symmetric_stripline_z0(w: f64, t: f64, b: f64, er: f64) -> f64 {
    let x = t / b;
    let dw = if x > 0.0 {
        let m = 2.0 / (1.0 + 2.0 / 3.0 * x / (1.0 - x));
        x / (PI * (1.0 - x))
            * (1.0
                - 0.5 * ((x / (2.0 - x)).powi(2) + (0.0796 * x / (w / b + 1.1 * x)).powf(m)).ln())
    } else {
        0.0
    };
    let k = 4.0 / (PI * (w / (b - t) + dw));
    30.0 / er.sqrt() * (1.0 + k * (2.0 * k + ((2.0 * k).powi(2) + 6.27).sqrt())).ln()
}

pub fn stripline_z0(w: f64, t: f64, h1: f64, h2: f64, er: f64) -> f64 {
    if (h1 - h2).abs() < 1e-12 {
        return symmetric_stripline_z0(w, t, 2.0 * h1 + t, er);
    }
    let (lo, hi) = if h1 <= h2 { (h1, h2) } else { (h2, h1) };
    let c_hat = 0.5
        * (cohn_c(w, 2.0 * lo + t) * thickness_factor(w, t, 2.0 * lo + t)
            + cohn_c(w, 2.0 * hi + t) * thickness_factor(w, t, 2.0 * hi + t))
        / (1.0 - 0.159 * (1.0 - 2.0 * lo / (lo + hi)).powf(1.7) * (-0.85 * w / (lo + hi)).exp());
    376.73 / (er.sqrt() * c_hat)
}

fn cohn_c(w: f64, b: f64) -> f64 {
    let k = (PI * w / (2.0 * b)).tanh();
    4.0 * elliptic_k(k) / elliptic_k((1.0 - k * k).sqrt())
}

fn thickness_factor(w: f64, t: f64, b: f64) -> f64 {
    if t <= 0.0 {
        return 1.0;
    }
    symmetric_stripline_z0(w, 0.0, b, 1.0) / symmetric_stripline_z0(w, t, b, 1.0)
}

fn elliptic_k(k: f64) -> f64 {
    let (mut a, mut b) = (1.0, (1.0 - k * k).max(0.0).sqrt());
    for _ in 0..40 {
        let (an, bn) = ((a + b) / 2.0, (a * b).sqrt());
        a = an;
        b = bn;
        if (a - b).abs() < 1e-15 {
            break;
        }
    }
    PI / (2.0 * a)
}

fn k_ratio(k: f64) -> f64 {
    elliptic_k(k) / elliptic_k((1.0 - k * k).sqrt())
}

pub const COPLANAR_REACH: f64 = 5.0;

pub fn gcpw_z0(w: f64, s: f64, h: f64, er: f64, t: f64) -> f64 {
    let wide = thick_u(w, t, h, er) * h;
    let k = w / (w + 2.0 * s);
    let k3 = (PI * wide / (4.0 * h)).tanh() / (PI * (wide + 2.0 * s) / (4.0 * h)).tanh();
    let (r, r3) = (k_ratio(k), k_ratio(k3));
    let walls = if t > 0.0 { t / s } else { 0.0 };
    let z = 60.0 * PI / ((r + walls + r3) * (r + walls + er * r3)).sqrt();
    z.min(microstrip_z0(w, t, h, er))
}

const IPC2221_EXTERNAL: f64 = 0.048;
const IPC2221_INTERNAL: f64 = 0.024;

pub fn ipc2221_width(amps: f64, rise_c: f64, copper_mm: f64, external: bool) -> f64 {
    let k = if external { IPC2221_EXTERNAL } else { IPC2221_INTERNAL };
    let area_mil2 = (amps / (k * rise_c.powf(0.44))).powf(1.0 / 0.725);
    let t_mil = copper_mm / crate::units::MM_PER_MIL;
    area_mil2 / t_mil * crate::units::MM_PER_MIL
}

pub fn ipc2221_current(width_mm: f64, rise_c: f64, copper_mm: f64, external: bool) -> f64 {
    let k = if external { IPC2221_EXTERNAL } else { IPC2221_INTERNAL };
    let area_mil2 = (width_mm / crate::units::MM_PER_MIL) * (copper_mm / crate::units::MM_PER_MIL);
    k * rise_c.powf(0.44) * area_mil2.powf(0.725)
}

fn solve_decreasing(f: impl Fn(f64) -> f64, target: f64, lo: f64, hi: f64) -> Option<f64> {
    let (mut lo, mut hi) = (lo, hi);
    if f(lo) < target || f(hi) > target {
        return None;
    }
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(0.5 * (lo + hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grounded_coplanar_tracks_the_field_solver() {
        let thin = |w, s| gcpw_z0(w, s, 0.0764, 3.91, 0.035);
        let thick = |w, s| gcpw_z0(w, s, 0.2104, 4.4, 0.035);
        for (z, field) in [
            (thin(0.12, 0.25), 52.66),
            (thin(0.12, 0.15), 51.52),
            (thin(0.12, 0.1), 49.51),
            (thin(0.09, 0.25), 60.17),
            (thin(0.2, 0.25), 39.82),
            (thin(0.12, 0.8), 53.12),
            (thick(0.3, 0.2), 51.64),
            (thick(0.3, 0.1), 45.6),
            (thick(0.3, 0.6), 55.47),
            (thick(0.15, 0.2), 69.42),
            (thick(1.0, 0.2), 25.0),
        ] {
            assert!((z / field - 1.0).abs() < 0.04, "{z} against {field}");
        }
    }

    #[test]
    fn width_ratio_tracks_the_field_solver_on_a_thin_core() {
        let g = TraceGeometry::Microstrip { h_mm: 0.0764, er: 3.91, t_mm: 0.035 };
        let line = Line::coplanar(0.25);
        assert!((g.relative(0.09, 0.12, line) - 1.143).abs() < 0.02);
        assert!((g.relative(0.20, 0.12, line) - 0.756).abs() < 0.02);
        let (lo, hi) = g.width_range(0.12, line, 0.05);
        assert!((g.relative(lo, 0.12, line) - 1.05).abs() < 1e-6, "{lo}");
        assert!((g.relative(hi, 0.12, line) - 0.95).abs() < 1e-6, "{hi}");
        assert!(lo < 0.12 && hi > 0.12);
    }

    #[test]
    fn microstrip_on_jlc_7628_is_about_fifty_ohm_at_a_third_of_a_mm() {
        let z = microstrip_z0(0.35, 0.035, 0.2104, 4.4);
        assert!((46.0..54.0).contains(&z), "{z}");
    }

    #[test]
    fn microstrip_on_1_6mm_fr4_is_about_fifty_ohm_at_three_mm() {
        let z = microstrip_z0(2.9, 0.035, 1.51, 4.5);
        assert!((47.0..54.0).contains(&z), "{z}");
    }

    #[test]
    fn symmetric_stripline_matches_the_ipc_form() {
        let z = stripline_z0(0.15, 0.0152, 0.2, 0.2, 4.4);
        let direct = symmetric_stripline_z0(0.15, 0.0152, 0.4152, 4.4);
        assert!((z - direct).abs() < 1e-9);
    }

    #[test]
    fn offset_stripline_matches_field_solver_on_demo_stackup() {
        for (w, want) in [(0.306108, 46.98), (0.2, 56.95), (0.1, 72.79), (0.5, 35.77)] {
            let z = stripline_z0(w, 0.0152, 0.2104, 1.065, 4.425);
            assert!((z - want).abs() / want < 0.01, "w {w}: {z} vs {want}");
            assert!((stripline_z0(w, 0.0152, 1.065, 0.2104, 4.425) - z).abs() < 1e-9);
        }
        let g = TraceGeometry::Stripline { h1_mm: 0.2104, h2_mm: 1.065, er: 4.425, t_mm: 0.0152 };
        let d = g.differential(0.2, 0.15);
        assert!((d - 84.94).abs() / 84.94 < 0.02, "{d}");
        let wd = g.width_for(90.0, Line::differential(0.15)).unwrap();
        assert!((g.differential(wd, 0.15) - 90.0).abs() < 0.01);
    }

    #[test]
    fn width_solver_inverts_impedance() {
        let g = TraceGeometry::Microstrip { h_mm: 0.2104, er: 4.4, t_mm: 0.035 };
        let w = g.width_for(50.0, Line::SINGLE).unwrap();
        assert!((g.single_ended(w) - 50.0).abs() < 0.01);
        let wd = g.width_for(90.0, Line::differential(0.15)).unwrap();
        assert!((g.differential(wd, 0.15) - 90.0).abs() < 0.01);
    }

    #[test]
    fn elliptic_k_matches_known_values() {
        assert!((elliptic_k(0.0) - PI / 2.0).abs() < 1e-12);
        assert!((elliptic_k(0.5_f64.sqrt()) - 1.854_074_677_301_372).abs() < 1e-9);
    }

    #[test]
    fn gcpw_matches_a_published_fifty_ohm_line() {
        let z = gcpw_z0(1.6, 0.345, 1.6, 4.7, 0.0);
        assert!((z - 50.0).abs() < 1.5, "{z}");
        assert!(gcpw_z0(0.33, 0.1, 0.2104, 4.4, 0.035) < gcpw_z0(0.33, 0.2, 0.2104, 4.4, 0.035));
    }

    #[test]
    fn ipc2221_round_trips() {
        let w = ipc2221_width(1.0, 10.0, 0.035, true);
        assert!((0.25..0.45).contains(&w), "{w}");
        assert!((ipc2221_current(w, 10.0, 0.035, true) - 1.0).abs() < 1e-6);
        assert!(ipc2221_width(1.0, 10.0, 0.035, false) > w * 2.0);
    }
}
