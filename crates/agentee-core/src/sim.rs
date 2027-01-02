use crate::diag::Diags;
use crate::layout::Layout;
use crate::units::Length;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrequencyFile {
    pub start: String,
    pub stop: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortFile {
    pub name: String,
    pub pad: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impedance: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelFile {
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacitor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inductor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resistor: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
}

fn one_or_many<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Names {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Names::deserialize(d)? {
        Names::One(n) => vec![n],
        Names::Many(v) => v,
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimFile {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<SimKind>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency: Option<FrequencyFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cell: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<[f64; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_steps: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_db: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excite: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<PortFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ModelFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h_top: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h_bottom: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<HeatFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mounts: Vec<MountFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supplies: Vec<SupplyFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loads: Vec<LoadFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<LinkFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub far_field: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<DeviceFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bandwidth: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub report: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<StageFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub through: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pair: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit_rate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rise: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prbs: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ctle: Option<CtleFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dfe_taps: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx: Option<IbisRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx: Option<IbisRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sinks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decaps: Vec<DecapFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vrm: Option<VrmFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schematic: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub record: Vec<crate::logic::RecordFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignore: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stimulus: Vec<crate::logic::StimulusFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expect: Vec<crate::logic::ExpectFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<crate::logic::PartModelFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_violation: Option<crate::logic::OnViolation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "one_or_many")]
    pub ground: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drives: Vec<crate::circuit::DriveFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<crate::circuit::BlockFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<crate::circuit::CheckFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ac: Option<crate::circuit::SweepFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tran: Option<crate::circuit::TranFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noise: Option<crate::circuit::NoiseFile>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecapFile {
    pub port: String,
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mount: Option<crate::rf::Mount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub esl: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub esr: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VrmFile {
    pub port: String,
    pub r: String,
    pub l: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impedance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voltage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ripple: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transient: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub enum DecapModel {
    File { path: String, mount: crate::rf::Mount },
    Rlc { c: f64, esl: f64, esr: f64 },
}

#[derive(Clone, Debug, Serialize)]
pub struct Decap {
    pub port: String,
    pub reference: String,
    pub model: DecapModel,
}

#[derive(Clone, Debug, Serialize)]
pub struct PdnSpec {
    pub sinks: Vec<String>,
    pub decaps: Vec<Decap>,
    pub vrm: Option<(String, f64, f64)>,
    pub target: Option<f64>,
    pub band: Option<(f64, f64, usize)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IbisRef {
    pub file: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CtleFile {
    pub dc_gain: f64,
    pub zero: String,
    pub poles: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChannelSpec {
    pub through: Vec<String>,
    pub differential: bool,
    pub bit_rate: f64,
    pub rise: f64,
    pub swing: f64,
    pub prbs: u32,
    pub ctle: Option<(f64, f64, Vec<f64>)>,
    pub dfe_taps: usize,
    pub tx: Option<IbisRef>,
    pub rx: Option<IbisRef>,
    pub rise_given: bool,
    pub swing_given: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Eye {
    pub phases: usize,
    pub bins: usize,
    pub v_min_mv: f64,
    pub v_max_mv: f64,
    pub counts: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChannelResult {
    pub name: String,
    pub kind: String,
    pub spec_hash: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_hash: Option<u64>,
    pub bit_rate: f64,
    pub ui_ps: f64,
    pub rise_ps: f64,
    pub pulse_time_ps: Vec<f64>,
    pub pulse_mv: Vec<f64>,
    pub eye: Eye,
    pub readings: Vec<Reading>,
    pub seconds: f64,
}

fn number_with(s: &str, units: &[(&str, f64)]) -> Option<f64> {
    let t = s.trim();
    let lower = t.to_lowercase();
    for (u, k) in units {
        if let Some(n) = lower.strip_suffix(u) {
            return n.trim().parse::<f64>().ok().map(|v| v * k);
        }
    }
    t.parse::<f64>().ok()
}

pub fn parse_time(s: &str) -> Option<f64> {
    number_with(
        s,
        &[("fs", 1e-15), ("ps", 1e-12), ("ns", 1e-9), ("us", 1e-6), ("ms", 1e-3), ("s", 1.0)],
    )
}

pub fn parse_rate(s: &str) -> Option<f64> {
    number_with(
        s,
        &[
            ("gbps", 1e9),
            ("gb/s", 1e9),
            ("gt/s", 1e9),
            ("mbps", 1e6),
            ("mb/s", 1e6),
            ("mt/s", 1e6),
            ("kbps", 1e3),
            ("bps", 1.0),
        ],
    )
}

pub fn parse_volts(s: &str) -> Option<f64> {
    number_with(s, &[("mv", 1e-3), ("v", 1.0)])
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceFile {
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    pub file: String,
    pub ports: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mount: Option<crate::rf::Mount>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub datasheet: Vec<DatasheetFile>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatasheetFile {
    pub freq: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nf: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oip3: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p1db: Option<f64>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct DatasheetRow {
    pub freq: f64,
    pub nf: Option<f64>,
    pub oip3: Option<f64>,
    pub p1db: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageFile {
    pub nf: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iip3: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p1db_in: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Device {
    pub reference: String,
    pub file: String,
    pub ports: Vec<String>,
    pub mount: Option<crate::rf::Mount>,
    pub datasheet: Vec<DatasheetRow>,
}

pub fn datasheet_at(
    rows: &[DatasheetRow],
    f: f64,
    pick: fn(&DatasheetRow) -> Option<f64>,
) -> Option<f64> {
    let pts: Vec<(f64, f64)> = rows.iter().filter_map(|r| pick(r).map(|v| (r.freq, v))).collect();
    let (first, last) = (pts.first()?, pts.last()?);
    if f < first.0 * (1.0 - 1e-9) || f > last.0 * (1.0 + 1e-9) {
        return None;
    }
    let k = pts.partition_point(|p| p.0 < f).min(pts.len() - 1);
    if k == 0 || pts[k].0 == f {
        return Some(pts[k].1);
    }
    let ((f0, a), (f1, b)) = (pts[k - 1], pts[k]);
    Some(a + (b - a) * (f - f0) / (f1 - f0))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimKind {
    #[default]
    Fdtd,
    Dc,
    Thermal,
    Cascade,
    Channel,
    Pdn,
    Logic,
    Circuit,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeatFile {
    #[serde(rename = "ref")]
    pub reference: String,
    pub power: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theta_jc: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pads: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountFile {
    #[serde(rename = "ref")]
    pub reference: String,
    pub theta: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pads: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyFile {
    pub pad: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voltage: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoadFile {
    pub pad: String,
    pub current: String,
    #[serde(default, rename = "return", skip_serializing_if = "Option::is_none")]
    pub return_pad: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkFile {
    #[serde(rename = "ref")]
    pub reference: String,
    pub resistance: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub a: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct HeatSource {
    pub part: usize,
    pub reference: String,
    pub watts: f64,
    pub theta_jc: Option<f64>,
    pub pads: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mount {
    pub part: usize,
    pub reference: String,
    pub theta: f64,
    pub pads: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PadRef {
    pub part: usize,
    pub pad: usize,
    pub label: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Supply {
    pub pad: PadRef,
    pub volts: f64,
    pub from_class: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Load {
    pub pad: PadRef,
    pub amps: f64,
    pub return_pad: Option<PadRef>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Link {
    pub reference: String,
    pub a: PadRef,
    pub b: PadRef,
    pub ohms: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct MapGrid {
    pub origin: [f64; 2],
    pub cell: f64,
    pub width: usize,
    pub height: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LayerMap {
    pub layer: String,
    pub quantity: String,
    pub unit: String,
    pub origin: [f64; 2],
    pub cell: f64,
    pub width: usize,
    pub height: usize,
    pub min: f32,
    pub max: f32,
    pub data: String,
}

impl LayerMap {
    pub fn encode(
        layer: &str,
        quantity: &str,
        unit: &str,
        grid: MapGrid,
        values: &[f32],
    ) -> LayerMap {
        let MapGrid { origin, cell, width, height } = grid;
        let finite = values.iter().filter(|v| v.is_finite());
        let min = finite.clone().fold(f32::MAX, |a, b| a.min(*b));
        let max = finite.fold(f32::MIN, |a, b| a.max(*b));
        let (min, max) = if min > max { (0.0, 0.0) } else { (min, max) };
        let span = (max - min).max(1e-30);
        let mut bytes = Vec::with_capacity(values.len() * 2);
        for v in values {
            let q: u16 = if v.is_finite() {
                1 + (((v - min) / span) * 65534.0).round().clamp(0.0, 65534.0) as u16
            } else {
                0
            };
            bytes.extend_from_slice(&q.to_le_bytes());
        }
        LayerMap {
            layer: layer.into(),
            quantity: quantity.into(),
            unit: unit.into(),
            origin,
            cell,
            width,
            height,
            min,
            max,
            data: base64(&bytes),
        }
    }

    pub fn decode(&self) -> Vec<f32> {
        let bytes = unbase64(&self.data);
        let span = self.max - self.min;
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| {
                let q = u16::from_le_bytes([b[0], b[1]]);
                if q == 0 { f32::NAN } else { self.min + (q - 1) as f32 / 65534.0 * span }
            })
            .collect()
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                out.push(B64[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub fn unbase64(s: &str) -> Vec<u8> {
    let val = |c: u8| B64.iter().position(|b| *b == c).unwrap_or(0) as u32;
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for c in bytes.chunks(4) {
        if c.len() < 4 {
            break;
        }
        let n =
            c.iter().take(4).fold(0u32, |acc, b| acc << 6 | if *b == b'=' { 0 } else { val(*b) });
        out.push((n >> 16) as u8);
        if c[2] != b'=' {
            out.push((n >> 8) as u8);
        }
        if c[3] != b'=' {
            out.push(n as u8);
        }
    }
    out
}

pub use sims_logic::Reading;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MapResult {
    pub name: String,
    pub kind: SimKind,
    pub maps: Vec<LayerMap>,
    pub readings: Vec<Reading>,
    pub iterations: usize,
    pub residual: f64,
    pub cells: usize,
    pub seconds: f64,
    pub device: String,
    pub spec_hash: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_hash: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Model {
    Capacitor(f64),
    Inductor(f64),
    Resistor(f64),
    Open,
}

#[derive(Clone, Debug, Serialize)]
pub struct Port {
    pub name: String,
    pub part: usize,
    pub pad: usize,
    pub at: [f64; 2],
    pub layer: String,
    pub reference: String,
    pub impedance: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Element {
    pub part: usize,
    pub reference: String,
    pub model: Model,
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub layer: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Sim {
    pub name: String,
    pub kind: SimKind,
    pub ambient: f64,
    pub h_top: f64,
    pub h_bottom: f64,
    pub sources: Vec<HeatSource>,
    pub mounts: Vec<Mount>,
    pub supplies: Vec<Supply>,
    pub loads: Vec<Load>,
    pub links: Vec<Link>,
    pub fields: Vec<f64>,
    pub far_field: bool,
    pub board: String,
    pub devices: Vec<Device>,
    pub bandwidth: Option<f64>,
    pub report: Vec<f64>,
    pub after: Option<StageFile>,
    pub channel_spec: Option<ChannelSpec>,
    pub pdn: Option<PdnSpec>,
    #[serde(skip)]
    pub channel: Option<ChannelResult>,
    #[serde(skip)]
    pub maps: Option<MapResult>,
    #[serde(skip)]
    pub logic: Option<crate::logic::LogicSpec>,
    #[serde(skip)]
    pub logic_result: Option<crate::logic::LogicResult>,
    #[serde(skip)]
    pub circuit: Option<crate::circuit::CircuitSpec>,
    #[serde(skip)]
    pub circuit_result: Option<crate::circuit::CircuitResult>,
    pub description: String,
    pub layout: String,
    pub start: f64,
    pub stop: f64,
    pub points: usize,
    pub cell: f64,
    pub region: Option<[f64; 4]>,
    pub max_steps: usize,
    pub end_db: f64,
    pub excite: Vec<usize>,
    pub ports: Vec<Port>,
    pub elements: Vec<Element>,
    #[serde(skip)]
    pub result: Option<SimResult>,
    pub stale: bool,
    #[serde(skip)]
    pub copper_now: Option<u64>,
    #[serde(skip)]
    pub copper_then: Option<u64>,
}

pub fn in_region(region: Option<[f64; 4]>, p: [f64; 2]) -> bool {
    region.is_none_or(|[x0, y0, x1, y1]| p[0] >= x0 && p[0] <= x1 && p[1] >= y0 && p[1] <= y1)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimResult {
    pub name: String,
    pub freqs: Vec<f64>,
    pub ports: Vec<String>,
    pub s: Vec<Vec<Vec<[f64; 2]>>>,
    pub excited: Vec<bool>,
    pub cells: usize,
    pub grid: [usize; 3],
    pub steps: Vec<usize>,
    pub dt: f64,
    pub seconds: f64,
    pub device: String,
    pub spec_hash: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_hash: Option<u64>,
    #[serde(default)]
    pub maps: Vec<LayerMap>,
    #[serde(default)]
    pub readings: Vec<Reading>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curves: Vec<Curve>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Curve {
    pub name: String,
    pub unit: String,
    pub values: Vec<Option<f64>>,
}

impl SimResult {
    pub fn db(&self, i: usize, j: usize) -> Vec<f64> {
        self.s[i][j].iter().map(|c| 10.0 * (c[0] * c[0] + c[1] * c[1]).max(1e-30).log10()).collect()
    }

    pub fn load(path: &Path) -> Option<SimResult> {
        serde_json::from_str(&crate::vfs::read_to_string(path).ok()?).ok()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimProgress {
    pub run: usize,
    pub runs: usize,
    pub port: String,
    pub steps: usize,
    pub max_steps: usize,
    pub decay_db: f64,
    pub started: u64,
    pub updated: u64,
    pub pid: u32,
    #[serde(default)]
    pub phase: String,
}

impl SimProgress {
    pub fn fraction(&self) -> f32 {
        let per = (self.steps as f32 / self.max_steps.max(1) as f32).min(1.0);
        ((self.run as f32 + per) / self.runs.max(1) as f32).min(1.0)
    }

    pub fn load(spec: &Path) -> Option<SimProgress> {
        let p: SimProgress =
            serde_json::from_str(&crate::vfs::read_to_string(&progress_path(spec)).ok()?).ok()?;
        (now() <= p.updated + 20).then_some(p)
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn progress_path(spec: &Path) -> std::path::PathBuf {
    let name = spec.file_name().and_then(|n| n.to_str()).unwrap_or("sim");
    let stem = name.strip_suffix(".sim.toml").unwrap_or(name);
    spec.with_file_name(format!("{stem}.progress.json"))
}

pub fn result_path(spec: &Path) -> std::path::PathBuf {
    let name = spec.file_name().and_then(|n| n.to_str()).unwrap_or("sim");
    let stem = name.strip_suffix(".sim.toml").unwrap_or(name);
    spec.with_file_name(format!("{stem}.result.json"))
}

pub fn parse_value(s: &str) -> Option<f64> {
    let s = s.trim().replace('µ', "u");
    let lower = s.to_ascii_lowercase();
    let body = lower.trim_end_matches(['f', 'h', 'r', 'Ω', ' ']);
    let body = body.strip_suffix("ohm").unwrap_or(body);
    let mult = |c: char| match c {
        'p' => Some(1e-12),
        'n' => Some(1e-9),
        'u' => Some(1e-6),
        'm' => Some(1e-3),
        'k' => Some(1e3),
        'g' => Some(1e9),
        _ => None,
    };
    if let Some(pos) = body.find(|c: char| c.is_ascii_alphabetic()) {
        let c = body[pos..].chars().next()?;
        let m = if &s[pos..pos + 1] == "M" { 1e6 } else { mult(c)? };
        let rest = &body[pos + 1..];
        let whole = &body[..pos];
        let v: f64 = if rest.is_empty() {
            whole.parse().ok()?
        } else {
            format!("{whole}.{rest}").parse().ok()?
        };
        return Some(v * m);
    }
    body.parse().ok()
}

pub fn cascade_hash(src: u64, board: u64, devices: &[String]) -> u64 {
    let mut h = src ^ board.rotate_left(17);
    for d in devices {
        h = h.rotate_left(7) ^ hash(d);
    }
    h
}

pub fn copper_hash(
    layout: &crate::layout::Layout,
    board: &crate::board::Board,
    region: Option<[f64; 4]>,
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: u64| {
        for b in v.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
    };
    let near = |pts: &mut dyn Iterator<Item = [f64; 2]>| match region {
        None => true,
        Some([x0, y0, x1, y1]) => {
            for p in pts {
                if p[0] >= x0 - 1.0 && p[0] <= x1 + 1.0 && p[1] >= y0 - 1.0 && p[1] <= y1 + 1.0 {
                    return true;
                }
            }
            false
        }
    };
    let f = |v: f64| (v * 1e4).round() as i64 as u64;
    let fill = |v: f64| (v * 1e3).round() as i64 as u64;
    for l in &board.stackup.layers {
        eat(f(l.thickness.to_mm()));
        eat(f(l.er));
        eat(f(l.loss_tangent));
    }
    for t in &layout.tracks {
        if near(&mut t.points.iter().copied()) {
            eat(t.net as u64);
            eat(f(t.width));
            t.layer.bytes().for_each(|b| eat(b as u64));
            t.points.iter().for_each(|p| {
                eat(f(p[0]));
                eat(f(p[1]))
            });
        }
    }
    for v in &layout.vias {
        if near(&mut std::iter::once(v.at)) {
            eat(v.net as u64);
            eat(f(v.at[0]));
            eat(f(v.at[1]));
            eat(f(v.drill));
            eat(f(v.diameter));
            v.layers.iter().flat_map(|l| l.bytes()).for_each(|b| eat(b as u64));
        }
    }
    for p in &layout.parts {
        for q in &p.pads {
            if near(&mut q.outlines.iter().flatten().copied()) {
                eat(q.net.map(|n| n as u64 + 1).unwrap_or(0));
                q.outlines.iter().flatten().for_each(|c| {
                    eat(f(c[0]));
                    eat(f(c[1]))
                });
                eat(q.copper.len() as u64);
            }
        }
    }
    for z in &layout.zones {
        eat(z.net as u64);
        z.layer.bytes().for_each(|b| eat(b as u64));
        for r in &z.rings {
            if near(&mut r.iter().copied()) {
                r.iter().for_each(|c| {
                    eat(fill(c[0]));
                    eat(fill(c[1]))
                });
            }
        }
    }
    for c in &layout.board_cutouts {
        if near(&mut c.iter().copied()) {
            c.iter().for_each(|p| {
                eat(f(p[0]));
                eat(f(p[1]))
            });
        }
    }
    h
}

pub fn hash(src: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in src.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

pub fn with_class_supplies(hash: u64, sim: &Sim) -> u64 {
    let mut h = hash;
    for s in sim.supplies.iter().filter(|s| s.from_class) {
        for b in s.volts.to_bits().to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

pub fn freq(s: &str) -> Option<f64> {
    let lower = s.trim().to_ascii_lowercase();
    let body = lower.strip_suffix("hz").unwrap_or(&lower).trim();
    let (num, m) = match body.chars().last()? {
        'k' => (&body[..body.len() - 1], 1e3),
        'm' => (&body[..body.len() - 1], 1e6),
        'g' => (&body[..body.len() - 1], 1e9),
        _ => (body, 1.0),
    };
    num.trim().parse::<f64>().ok().map(|v| v * m)
}

impl SimFile {
    fn pdn_spec(&self, d: &mut Diags) -> Option<PdnSpec> {
        if self.sinks.is_empty() {
            d.error("sinks", "name the ports on the load's power pins in `sinks`");
            return None;
        }
        let value = |v: &Option<String>, what: &str, d: &mut Diags| -> Option<f64> {
            let s = v.as_deref()?;
            let x = parse_value(s);
            if x.is_none() {
                d.error("decaps", format!("cannot read {what} `{s}`"));
            }
            x
        };
        let mut decaps = Vec::new();
        for (i, c) in self.decaps.iter().enumerate() {
            let model = match (&c.file, c.mount, &c.c) {
                (Some(f), m, None) => DecapModel::File {
                    path: f.clone(),
                    mount: m.unwrap_or(crate::rf::Mount::Series),
                },
                (None, None, Some(_)) => {
                    let cap = value(&c.c, "c", d)?;
                    DecapModel::Rlc {
                        c: cap,
                        esl: value(&c.esl, "esl", d).unwrap_or(0.0),
                        esr: value(&c.esr, "esr", d).unwrap_or(0.0),
                    }
                }
                _ => {
                    d.error(
                        format!("decaps[{i}]"),
                        "give a vendor `file` (with `mount`), or `c` with `esl` and `esr`",
                    );
                    continue;
                }
            };
            decaps.push(Decap {
                port: c.port.clone(),
                reference: c.reference.clone().unwrap_or_default(),
                model,
            });
        }
        let vrm = match &self.vrm {
            None => None,
            Some(v) => match (parse_value(&v.r), parse_value(&v.l)) {
                (Some(r), Some(l)) => Some((v.port.clone(), r, l)),
                _ => {
                    d.error("vrm", "vrm needs `r` and `l`, like \"1mohm\" and \"20nH\"");
                    None
                }
            },
        };
        let target = match &self.target {
            None => None,
            Some(t) => {
                match (&t.impedance, &t.voltage, t.ripple, &t.transient) {
                    (Some(z), _, _, _) => parse_value(z),
                    (None, Some(v), Some(r), Some(i)) => {
                        match (parse_volts(v), parse_value(i.trim_end_matches(['A', 'a']))) {
                            (Some(v), Some(i)) if i > 0.0 => Some(v * r / 100.0 / i),
                            _ => None,
                        }
                    }
                    _ => {
                        d.error("target", "give `impedance`, or `voltage`, `ripple` (percent) and `transient` (amps)");
                        None
                    }
                }
            }
        };
        let band = self.frequency.as_ref().and_then(|f| {
            Some((freq(&f.start)?, freq(&f.stop)?, f.points.unwrap_or(200).clamp(2, 5001)))
        });
        Some(PdnSpec { sinks: self.sinks.clone(), decaps, vrm, target, band })
    }

    fn channel_spec(&self, d: &mut Diags) -> Option<ChannelSpec> {
        let (through, differential) = match (self.through.len(), self.pair.len()) {
            (2, 0) => (self.through.clone(), false),
            (0, 4) => (self.pair.clone(), true),
            _ => {
                d.error(
                    "through",
                    "give `through = [FROM, TO]` or `pair = [IN+, IN-, OUT+, OUT-]`",
                );
                return None;
            }
        };
        let rate = self.bit_rate.as_deref().and_then(parse_rate);
        let Some(bit_rate) = rate.filter(|r| *r > 0.0) else {
            d.error("bit_rate", "give `bit_rate` like \"5Gbps\"");
            return None;
        };
        let rise = match self.rise.as_deref() {
            Some(r) => match parse_time(r) {
                Some(v) => v,
                None => {
                    d.error("rise", format!("cannot read `{r}` as a time"));
                    return None;
                }
            },
            None => 0.35 / bit_rate,
        };
        let swing = match self.swing.as_deref() {
            Some(v) => match parse_volts(v) {
                Some(x) => x,
                None => {
                    d.error("swing", format!("cannot read `{v}` as a voltage"));
                    return None;
                }
            },
            None => 0.8,
        };
        let ctle = match &self.ctle {
            None => None,
            Some(c) => {
                let z = freq(&c.zero);
                let poles: Option<Vec<f64>> = c.poles.iter().map(|p| freq(p)).collect();
                match (z, poles) {
                    (Some(z), Some(p)) if !p.is_empty() => Some((c.dc_gain, z, p)),
                    _ => {
                        d.error(
                            "ctle",
                            "ctle needs dc_gain in dB, a zero and at least one pole, like \"1GHz\"",
                        );
                        return None;
                    }
                }
            }
        };
        if differential && (self.tx.is_some() || self.rx.is_some()) {
            d.error(
                "tx",
                "IBIS drivers and receivers work on single-ended `through` paths for now",
            );
        }
        let prbs = self.prbs.unwrap_or(7);
        if ![7, 9, 11, 15].contains(&prbs) {
            d.error("prbs", "prbs is 7, 9, 11 or 15");
        }
        Some(ChannelSpec {
            through,
            differential,
            bit_rate,
            rise,
            swing,
            prbs,
            ctle,
            dfe_taps: self.dfe_taps.unwrap_or(0),
            tx: self.tx.clone(),
            rx: self.rx.clone(),
            rise_given: self.rise.is_some(),
            swing_given: self.swing.is_some(),
        })
    }

    fn circuit_only_fields(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.temperature.is_some() {
            v.push("temperature");
        }
        if !self.ground.is_empty() {
            v.push("ground");
        }
        if !self.drives.is_empty() {
            v.push("drives");
        }
        if !self.blocks.is_empty() {
            v.push("blocks");
        }
        if !self.checks.is_empty() {
            v.push("checks");
        }
        if self.ac.is_some() {
            v.push("ac");
        }
        if self.tran.is_some() {
            v.push("tran");
        }
        if self.noise.is_some() {
            v.push("noise");
        }
        v
    }

    fn logic_only_fields(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.schematic.is_some() {
            v.push("schematic");
        }
        if self.duration.is_some() {
            v.push("duration");
        }
        if !self.record.is_empty() {
            v.push("record");
        }
        if !self.ignore.is_empty() {
            v.push("ignore");
        }
        if !self.stimulus.is_empty() {
            v.push("stimulus");
        }
        if !self.expect.is_empty() {
            v.push("expect");
        }
        if !self.parts.is_empty() {
            v.push("parts");
        }
        if self.on_violation.is_some() {
            v.push("on_violation");
        }
        v
    }

    pub fn resolve_circuit(&self, sch: &crate::schematic::Schematic, d: &mut Diags) -> Sim {
        let spec = crate::circuit::resolve(self, sch, d);
        let mut stray: Vec<&str> = Vec::new();
        for (on, name) in [
            (self.layout.is_some(), "layout"),
            (self.frequency.is_some(), "frequency"),
            (!self.ports.is_empty(), "ports"),
            (!self.models.is_empty(), "models"),
            (self.board.is_some(), "board"),
            (self.duration.is_some(), "duration"),
            (!self.stimulus.is_empty(), "stimulus"),
            (!self.expect.is_empty(), "expect"),
            (!self.parts.is_empty(), "parts"),
            (self.on_violation.is_some(), "on_violation"),
        ] {
            if on {
                stray.push(name);
            }
        }
        if !stray.is_empty() {
            d.error(stray[0], format!("{} do not belong to kind = \"circuit\"", stray.join(", ")));
        }
        let mut sim = self.resolve_logic_with(None, SimKind::Circuit);
        sim.circuit = Some(spec);
        sim
    }

    pub fn resolve_logic(&self, sch: &crate::schematic::Schematic, d: &mut Diags) -> Sim {
        let circuit = self.circuit_only_fields();
        if !circuit.is_empty() {
            d.error(circuit[0], format!("{} belong to kind = \"circuit\"", circuit.join(", ")));
        }
        let spec = crate::logic::resolve(self, sch, d);
        let other = self.layout.is_some()
            || self.frequency.is_some()
            || !self.ports.is_empty()
            || !self.models.is_empty()
            || self.board.is_some();
        if other {
            d.error("kind", "a logic sim runs on the schematic; drop layout, frequency, ports, models and board");
        }
        self.resolve_logic_with(Some(spec), SimKind::Logic)
    }

    fn resolve_logic_with(&self, spec: Option<crate::logic::LogicSpec>, kind: SimKind) -> Sim {
        Sim {
            name: self.name.clone(),
            kind,
            ambient: 25.0,
            h_top: 10.0,
            h_bottom: 10.0,
            sources: Vec::new(),
            mounts: Vec::new(),
            supplies: Vec::new(),
            loads: Vec::new(),
            links: Vec::new(),
            fields: Vec::new(),
            far_field: false,
            board: String::new(),
            devices: Vec::new(),
            bandwidth: None,
            report: Vec::new(),
            after: None,
            channel_spec: None,
            pdn: None,
            channel: None,
            maps: None,
            logic: spec,
            logic_result: None,
            circuit: None,
            circuit_result: None,
            description: self.description.clone(),
            layout: String::new(),
            start: 0.0,
            stop: 0.0,
            points: 0,
            cell: 0.0,
            region: None,
            max_steps: 0,
            end_db: 0.0,
            excite: Vec::new(),
            ports: Vec::new(),
            elements: Vec::new(),
            result: None,
            stale: false,
            copper_now: None,
            copper_then: None,
        }
    }

    pub fn resolve(
        &self,
        layout: &Layout,
        copper: &[String],
        board: Option<&crate::board::Board>,
        d: &mut Diags,
    ) -> Sim {
        let kind = self.kind.unwrap_or_default();
        let stray = self.logic_only_fields();
        if !stray.is_empty() {
            d.error(stray[0], format!("{} belong to kind = \"logic\"", stray.join(", ")));
        }
        let circuit = self.circuit_only_fields();
        if !circuit.is_empty() {
            d.error(circuit[0], format!("{} belong to kind = \"circuit\"", circuit.join(", ")));
        }
        let fdtd = kind == SimKind::Fdtd;
        let band = self.frequency.as_ref().map(|f| (freq(&f.start), freq(&f.stop)));
        let (start, stop) = match band {
            None if !fdtd => (1e8, 1e9),
            Some((Some(a), Some(b))) if a > 0.0 && b > a => (a, b),
            _ => {
                d.error(
                    "frequency",
                    "give start and stop like \"100MHz\" and \"4GHz\", stop above start",
                );
                (1e8, 1e9)
            }
        };
        let find_pad = |spec: &str, d: &mut Diags, at: &str| -> Option<(usize, usize)> {
            let Some((r, n)) = spec.rsplit_once('.') else {
                d.error(at, format!("`{spec}` should be REF.PAD, like J1.1"));
                return None;
            };
            let Some(pi) = layout.parts.iter().position(|p| p.reference == r) else {
                d.error(at, format!("{r} is not placed in layout {}", layout.name));
                return None;
            };
            let Some(k) =
                layout.parts[pi].pads.iter().position(|q| q.number == n && !q.copper.is_empty())
            else {
                d.error(at, format!("{r} has no copper pad {n}"));
                return None;
            };
            Some((pi, k))
        };
        let center = |pi: usize, k: usize| {
            let mut b = crate::graphic::Bounds::EMPTY;
            layout.parts[pi].pads[k].outlines.iter().flatten().for_each(|c| b.add(*c));
            b.center()
        };
        let mut ports = Vec::new();
        for (i, p) in self.ports.iter().enumerate() {
            let at = format!("ports[{i}] {}", p.name);
            let Some((pi, k)) = find_pad(&p.pad, d, &at) else { continue };
            let pad = &layout.parts[pi].pads[k];
            let layer = if pad.copper.contains(&"F.Cu".to_string()) {
                "F.Cu".to_string()
            } else {
                pad.copper[0].clone()
            };
            let li = copper.iter().position(|c| *c == layer).unwrap_or(0);
            let reference = match &p.reference {
                Some(r) => r.clone(),
                None => {
                    let next = if li + 1 < copper.len() { li + 1 } else { li.saturating_sub(1) };
                    copper[next].clone()
                }
            };
            if !copper.contains(&reference) || reference == layer {
                d.error(&at, format!("reference `{reference}` must be another copper layer"));
            }
            ports.push(Port {
                name: p.name.clone(),
                part: pi,
                pad: k,
                at: center(pi, k),
                layer,
                reference,
                impedance: p.impedance.unwrap_or(50.0),
            });
        }
        for p in ports.iter().filter(|p| fdtd && !in_region(self.region, p.at)) {
            d.error(
                format!("ports {}", p.name),
                format!(
                    "{}.{} at ({:.3}, {:.3}) is outside the region, the port would have no field; grow `region` past it",
                    layout.parts[p.part].reference,
                    layout.parts[p.part].pads[p.pad].number,
                    p.at[0],
                    p.at[1]
                ),
            );
        }
        if ports.is_empty() && fdtd {
            d.error("ports", "an FDTD simulation needs at least one port");
        }
        for p in &ports {
            let covered = layout.zones.iter().any(|z| z.layer == p.reference && z.filled(p.at))
                || layout.tracks.iter().any(|t| {
                    t.layer == p.reference
                        && t.points.windows(2).any(|w| {
                            crate::geom::point_segment_distance(p.at, w[0], w[1]) <= t.width / 2.0
                        })
                });
            if fdtd && !covered {
                d.error(
                    format!("ports {}", p.name),
                    format!(
                        "{} has no copper under the pad, the port would float; pick another `reference`",
                        p.reference
                    ),
                );
            }
        }
        let part_of = |r: &str, d: &mut Diags, at: &str| -> Option<usize> {
            let i = layout.parts.iter().position(|p| p.reference == r);
            if i.is_none() {
                d.error(at, format!("{r} is not placed in layout {}", layout.name));
            }
            i
        };
        let pad_ref = |spec: &str, d: &mut Diags, at: &str| {
            find_pad(spec, d, at).map(|(part, pad)| PadRef { part, pad, label: spec.to_string() })
        };
        let unit_value = |s: &str, units: &[(&str, f64)], at: &str, d: &mut Diags| -> Option<f64> {
            let lower = s.trim().to_ascii_lowercase();
            for (u, m) in units {
                if let Some(num) = lower.strip_suffix(u)
                    && let Ok(v) = num.trim().parse::<f64>()
                {
                    return Some(v * m);
                }
            }
            let v = lower.parse::<f64>().ok();
            if v.is_none() {
                d.error(at, format!("cannot read `{s}`"));
            }
            v
        };
        let sources: Vec<HeatSource> = self
            .sources
            .iter()
            .enumerate()
            .filter_map(|(i, h)| {
                let at = format!("sources[{i}] {}", h.reference);
                let part = part_of(&h.reference, d, &at)?;
                let watts = unit_value(&h.power, &[("mw", 1e-3), ("w", 1.0)], &at, d)?;
                for n in &h.pads {
                    if !layout.parts[part].pads.iter().any(|q| &q.number == n) {
                        d.error(&at, format!("{} has no pad {n}", h.reference));
                    }
                }
                Some(HeatSource {
                    part,
                    reference: h.reference.clone(),
                    watts,
                    theta_jc: h.theta_jc,
                    pads: h.pads.clone(),
                })
            })
            .collect();
        let mounts: Vec<Mount> = self
            .mounts
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                let at = format!("mounts[{i}] {}", m.reference);
                let part = part_of(&m.reference, d, &at)?;
                if m.theta.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                    d.error(&at, "theta is the mount's thermal resistance to ambient in C/W and must be above 0");
                    return None;
                }
                for n in &m.pads {
                    if !layout.parts[part].pads.iter().any(|q| &q.number == n) {
                        d.error(&at, format!("{} has no pad {n}", m.reference));
                    }
                }
                Some(Mount { part, reference: m.reference.clone(), theta: m.theta, pads: m.pads.clone() })
            })
            .collect();
        let supplies: Vec<Supply> = self
            .supplies
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let at = format!("supplies[{i}] {}", s.pad);
                let pad = pad_ref(&s.pad, d, &at)?;
                let volts = match &s.voltage {
                    Some(v) => unit_value(v, &[("mv", 1e-3), ("v", 1.0)], &at, d)?,
                    None => class_volts(layout, board, &pad, &at, d)?,
                };
                Some(Supply { pad, volts, from_class: s.voltage.is_none() })
            })
            .collect();
        let loads: Vec<Load> = self
            .loads
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                let at = format!("loads[{i}] {}", l.pad);
                let pad = pad_ref(&l.pad, d, &at)?;
                let amps =
                    unit_value(&l.current, &[("ma", 1e-3), ("ua", 1e-6), ("a", 1.0)], &at, d)?;
                let return_pad = l.return_pad.as_ref().and_then(|r| pad_ref(r, d, &at));
                Some(Load { pad, amps, return_pad })
            })
            .collect();
        let mut links: Vec<Link> = Vec::new();
        if kind == SimKind::Dc {
            for (pi, part) in layout.parts.iter().enumerate() {
                let explicit = self.links.iter().find(|l| l.reference == part.reference);
                let prefix: String =
                    part.reference.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
                let ohms = match (explicit, prefix.as_str()) {
                    (Some(l), _) => parse_value(&l.resistance).or_else(|| {
                        d.error(
                            format!("link {}", part.reference),
                            format!("cannot read `{}`", l.resistance),
                        );
                        None
                    }),
                    (None, "R") => parse_value(&part.value),
                    (None, "L" | "FB") => Some(0.1),
                    _ => None,
                };
                let Some(ohms) = ohms else { continue };
                let (na, nb) = (
                    explicit.and_then(|l| l.a.clone()).unwrap_or_else(|| "1".into()),
                    explicit.and_then(|l| l.b.clone()).unwrap_or_else(|| "2".into()),
                );
                let a = part.pads.iter().position(|q| q.number == na && !q.copper.is_empty());
                let b = part.pads.iter().position(|q| q.number == nb && !q.copper.is_empty());
                match (a, b) {
                    (Some(a), Some(b)) => links.push(Link {
                        reference: part.reference.clone(),
                        a: PadRef { part: pi, pad: a, label: format!("{}.{na}", part.reference) },
                        b: PadRef { part: pi, pad: b, label: format!("{}.{nb}", part.reference) },
                        ohms: ohms.max(1e-6),
                    }),
                    _ if explicit.is_some() => d.error(
                        format!("link {}", part.reference),
                        format!("{} has no copper pads {na} and {nb}", part.reference),
                    ),
                    _ => {}
                }
            }
            for l in &self.links {
                if !layout.parts.iter().any(|p| p.reference == l.reference) {
                    d.error(
                        format!("link {}", l.reference),
                        format!("{} is not placed", l.reference),
                    );
                }
            }
            if supplies.is_empty() {
                d.error(
                    "supplies",
                    "a DC simulation needs at least one [[supplies]] pad with a voltage",
                );
            }
        }
        if kind == SimKind::Thermal && sources.is_empty() {
            d.error(
                "sources",
                "a thermal simulation needs at least one [[sources]] part with a power",
            );
        }
        let port_parts: Vec<usize> = ports.iter().map(|p| p.part).collect();
        let mut elements = Vec::new();
        for (pi, part) in layout.parts.iter().enumerate() {
            let explicit = self.models.iter().find(|m| m.reference == part.reference);
            let value = |s: &str, at: &str, d: &mut Diags| {
                let v = parse_value(s);
                if v.is_none() {
                    d.error(at, format!("cannot read the value `{s}`"));
                }
                v
            };
            let at = format!("model {}", part.reference);
            let model = match explicit {
                Some(m) if m.open => Model::Open,
                Some(m) => match (&m.capacitor, &m.inductor, &m.resistor) {
                    (Some(c), None, None) => {
                        value(c, &at, d).map(Model::Capacitor).unwrap_or(Model::Open)
                    }
                    (None, Some(l), None) => {
                        value(l, &at, d).map(Model::Inductor).unwrap_or(Model::Open)
                    }
                    (None, None, Some(r)) => {
                        value(r, &at, d).map(Model::Resistor).unwrap_or(Model::Open)
                    }
                    _ => {
                        d.error(
                            &at,
                            "give exactly one of capacitor, inductor, resistor, or open = true",
                        );
                        Model::Open
                    }
                },
                None => {
                    let prefix: String =
                        part.reference.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
                    let v = parse_value(&part.value);
                    match (prefix.as_str(), v) {
                        ("C", Some(v)) => Model::Capacitor(v),
                        ("L", Some(v)) => Model::Inductor(v),
                        ("R", Some(v)) => Model::Resistor(v),
                        _ => Model::Open,
                    }
                }
            };
            if model == Model::Open {
                continue;
            }
            if port_parts.contains(&pi) {
                d.warn(&at, "has a port on one of its pads, its model is dropped");
                continue;
            }
            let pads: Vec<usize> =
                (0..part.pads.len()).filter(|k| !part.pads[*k].copper.is_empty()).collect();
            let numbers: Vec<&str> = pads.iter().map(|k| part.pads[*k].number.as_str()).collect();
            let (Some(a), Some(b)) = (
                pads.iter().find(|k| part.pads[**k].number == "1"),
                pads.iter().find(|k| part.pads[**k].number == "2"),
            ) else {
                d.warn(
                    &at,
                    format!(
                        "a lumped model needs pads 1 and 2, this part has {}",
                        numbers.join(", ")
                    ),
                );
                continue;
            };
            let layer = part.pads[*a].copper[0].clone();
            let (a, b) = (center(pi, *a), center(pi, *b));
            let covered = in_region(self.region, a) || in_region(self.region, b);
            if fdtd && explicit.is_some() && !covered {
                d.warn(
                    &at,
                    format!(
                        "is at ({:.3}, {:.3}), outside the region, its model is dropped; grow `region` past it",
                        a[0], a[1]
                    ),
                );
            }
            elements.push(Element {
                part: pi,
                reference: part.reference.clone(),
                model,
                a,
                b,
                layer,
            });
        }
        let excite: Vec<usize> = if self.excite.is_empty() {
            (0..ports.len()).collect()
        } else {
            self.excite
                .iter()
                .filter_map(|n| {
                    let i = ports.iter().position(|p| &p.name == n);
                    if i.is_none() {
                        d.error("excite", format!("no port named `{n}`"));
                    }
                    i
                })
                .collect()
        };
        let fields: Vec<f64> = self
            .fields
            .iter()
            .filter_map(|f| {
                let v = freq(f);
                if v.is_none() {
                    d.error("fields", format!("cannot read the frequency `{f}`"));
                }
                v
            })
            .collect();
        if fields.len() > 4 {
            d.error("fields", "at most four field frequencies per run");
        }
        if self.far_field && fields.is_empty() {
            d.error("far_field", "far_field needs `fields`, the frequencies to compute it at");
        }
        if kind == SimKind::Pdn && self.board.is_none() {
            d.error("board", "a pdn needs `board`, the FDTD sim with ports on the rail");
        }
        if kind == SimKind::Channel && self.board.is_none() {
            d.error("board", "a channel needs `board`, the FDTD or cascade sim of the link");
        }
        if kind == SimKind::Cascade {
            if self.board.is_none() {
                d.error(
                    "board",
                    "a cascade needs `board`, the FDTD sim of the board around the devices",
                );
            }
            if self.devices.is_empty() {
                d.error("devices", "a cascade needs at least one [[devices]] entry");
            }
        } else if (self.board.is_some() && !matches!(kind, SimKind::Channel | SimKind::Pdn))
            || !self.devices.is_empty()
        {
            d.error("devices", "`board` and `devices` belong to kind = \"cascade\"");
        }
        let cell = self.cell.map(Length::to_mm).unwrap_or(if kind == SimKind::Thermal {
            0.2
        } else {
            0.05
        });
        if cell < 0.005 {
            d.error("cell", "cell is below 5 um, the run would never finish");
        }
        Sim {
            name: self.name.clone(),
            kind,
            ambient: self.ambient.unwrap_or(25.0),
            h_top: self.h_top.unwrap_or(10.0),
            h_bottom: self.h_bottom.unwrap_or(10.0),
            sources,
            mounts,
            supplies,
            loads,
            links,
            fields,
            far_field: self.far_field,
            board: self.board.clone().unwrap_or_default(),
            devices: self
                .devices
                .iter()
                .map(|x| Device {
                    reference: x.reference.clone().unwrap_or_default(),
                    file: x.file.clone(),
                    ports: x.ports.clone(),
                    mount: x.mount,
                    datasheet: x
                        .datasheet
                        .iter()
                        .filter_map(|r| {
                            let f = freq(&r.freq);
                            if f.is_none() {
                                d.error(
                                    "devices",
                                    format!("cannot read the frequency `{}`", r.freq),
                                );
                            }
                            Some(DatasheetRow { freq: f?, nf: r.nf, oip3: r.oip3, p1db: r.p1db })
                        })
                        .collect(),
                })
                .collect(),
            bandwidth: self.bandwidth.as_deref().and_then(|b| {
                let v = freq(b);
                if v.is_none() {
                    d.error("bandwidth", format!("cannot read `{b}`, give it like \"2MHz\""));
                }
                v
            }),
            report: self
                .report
                .iter()
                .filter_map(|f| {
                    let v = freq(f);
                    if v.is_none() {
                        d.error("report", format!("cannot read the frequency `{f}`"));
                    }
                    v
                })
                .collect(),
            after: self.after.clone(),
            channel_spec: (kind == SimKind::Channel).then(|| self.channel_spec(d)).flatten(),
            pdn: (kind == SimKind::Pdn).then(|| self.pdn_spec(d)).flatten(),
            channel: None,
            maps: None,
            logic: None,
            logic_result: None,
            circuit: None,
            circuit_result: None,
            description: self.description.clone(),
            layout: layout.name.clone(),
            start,
            stop,
            points: self.frequency.as_ref().and_then(|f| f.points).unwrap_or(201).clamp(2, 5001),
            cell,
            region: self.region,
            max_steps: self.max_steps.unwrap_or(150_000),
            end_db: self.end_db.unwrap_or(50.0).clamp(20.0, 120.0),
            excite,
            ports,
            elements,
            result: None,
            stale: false,
            copper_now: None,
            copper_then: None,
        }
    }
}

fn class_volts(
    layout: &Layout,
    board: Option<&crate::board::Board>,
    pad: &PadRef,
    at: &str,
    d: &mut Diags,
) -> Option<f64> {
    let Some(net) = layout.parts[pad.part].pads[pad.pad].net.map(|n| &layout.nets[n]) else {
        d.error(at, format!("{} is on no net, give the supply a `voltage`", pad.label));
        return None;
    };
    match board.and_then(|b| b.voltage_of(&net.class)) {
        Some(v) if v.ac == 0.0 => Some(v.dc),
        Some(v) => {
            d.error(
                at,
                format!(
                    "{} is on {} of netclass {} at {v}; a DC drop needs a DC `voltage` on the supply",
                    pad.label, net.name, net.class
                ),
            );
            None
        }
        None => {
            d.error(
                at,
                format!(
                    "{} is on {} of netclass {}, which has no `voltage`: give the supply a `voltage` or the class one",
                    pad.label, net.name, net.class
                ),
            );
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_read_like_a_bom() {
        assert_eq!(parse_value("100p"), Some(100e-12));
        assert!((parse_value("4k7").unwrap() - 4700.0).abs() < 1e-9);
        assert!((parse_value("10uF").unwrap() - 10e-6).abs() < 1e-18);
        assert!((parse_value("47nH").unwrap() - 47e-9).abs() < 1e-18);
        assert_eq!(parse_value("1M"), Some(1e6));
        assert_eq!(parse_value("green"), None);
        assert_eq!(freq("4GHz"), Some(4e9));
        assert_eq!(freq("100 MHz"), Some(1e8));
    }
}
