use agentee_core::calc::{self, TraceGeometry};
use agentee_core::project::{ItemRef, Kind, Project};
use agentee_core::units::{Amps, Kelvin, Length, Ohms};
use agentee_core::{Diagnostic, Severity};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub fn load(path: &Path) -> Result<Project, String> {
    Project::load(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn load_footprints(path: &Path) -> Result<Project, String> {
    Project::load_footprints(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn load_checked(path: &Path) -> Result<Project, String> {
    if !agentee_core::vfs::exists(path) {
        return Err(format!("{}: does not exist", path.display()));
    }
    let file = match path.file_name() {
        Some(name) if Kind::of(path).is_some() && !agentee_core::vfs::is_dir(path) => Some(name),
        _ => None,
    };
    let dir = match (file, path.parent()) {
        (Some(_), Some(d)) if !d.as_os_str().is_empty() => d,
        (Some(_), _) => Path::new("."),
        (None, _) => path,
    };
    let mut p = load(dir)?;
    agentee_sim::checks::apply(&mut p);
    crate::datasheets::apply_checks(&mut p);
    crate::library::apply_checks(&mut p);
    if let Some(name) = file {
        p.retain_file(&dir.join(name));
    }
    Ok(p)
}

/// The item of a name, of the first of these kinds that has one. An item of any other kind has to do when no file of
/// these may be the one, and did not load.
pub fn find_as(p: &Project, kinds: &[&str], name: &str) -> Result<ItemRef, String> {
    let names: Vec<String> = kinds.iter().map(|k| format!("{k}:{name}")).collect();
    let named = names.iter().find(|n| p.find(n).is_some());
    let named = named.or_else(|| names.iter().find(|n| p.why_unopened(n).is_some()));
    find(p, named.map_or(name, String::as_str))
}

/// The item of a name, unless two files have it.
pub fn find(p: &Project, name: &str) -> Result<ItemRef, String> {
    let found = p.find(name);
    if let Some(why) = found.and_then(|r| p.shared_name(r)) {
        return Err(why);
    }
    found.ok_or_else(|| {
        if let Some(why) = p.why_unopened(name) {
            return why;
        }
        let mut names: Vec<&str> = p.all_refs().into_iter().map(|r| p.name_of(r)).collect();
        names.sort();
        let near: Vec<&str> = names
            .iter()
            .copied()
            .filter(|n| {
                n.to_lowercase().contains(&name.to_lowercase())
                    || name.to_lowercase().contains(&n.to_lowercase())
            })
            .take(8)
            .collect();
        if near.is_empty() {
            format!("no item named `{name}` in {}", p.root.display())
        } else {
            format!("no item named `{name}`, did you mean: {}", near.join(", "))
        }
    })
}

pub fn diagnostics(p: &Project, item: Option<ItemRef>, min: Severity) -> Vec<&Diagnostic> {
    let all: Vec<&Diagnostic> = match item {
        Some(r) => p.diags_of(r).iter().collect(),
        None => p.diagnostics(),
    };
    all.into_iter().filter(|d| d.severity >= min).collect()
}

pub fn check_report(p: &Project, item: Option<ItemRef>, min: Severity) -> (String, Value, bool) {
    let diags = diagnostics(p, item, min);
    let errors = diags.iter().filter(|d| d.severity == Severity::Error).count();
    let warnings = diags.iter().filter(|d| d.severity == Severity::Warning).count();
    let mut text = String::new();
    for d in &diags {
        text += &format!("{d}\n");
    }
    let scope = match item {
        Some(r) => p.name_of(r).to_string(),
        None => format!(
            "{} sims, {} layouts, {} schematics, {} boards, {} symbols, {} footprints",
            p.sims.len(),
            p.layouts.len(),
            p.schematics.len(),
            p.boards.len(),
            p.symbols.len(),
            p.footprints.len()
        ),
    };
    text += &format!("{scope}: {errors} errors, {warnings} warnings\n");
    let v =
        json!({ "ok": errors == 0, "errors": errors, "warnings": warnings, "diagnostics": diags });
    (text, v, errors == 0)
}

pub fn list(p: &Project) -> Value {
    let row = |r: ItemRef, kind: Kind| {
        let d = p.diags_of(r);
        json!({
            "kind": kind,
            "name": p.name_of(r),
            "file": p.path_of(r),
            "errors": d.iter().filter(|x| x.severity == Severity::Error).count(),
            "warnings": d.iter().filter(|x| x.severity == Severity::Warning).count(),
        })
    };
    let mut items = Vec::new();
    for r in p.all_refs() {
        items.push(row(r, r.kind()));
    }
    json!({ "root": p.root, "items": items, "unloadable": p.failures })
}

pub fn show(p: &Project, r: ItemRef) -> Value {
    match r {
        ItemRef::Sim(i) => {
            let s = &p.sims[i].item;
            let path = agentee_core::sim::result_path(&p.sims[i].path);
            let fdtd = s.result.as_ref().map(|r| {
                json!({
                    "ports": r.ports,
                    "freqs_hz": [r.freqs.first(), r.freqs.last(), r.freqs.len()],
                    "cells": r.cells,
                    "steps": r.steps,
                    "seconds": r.seconds,
                    "readings": r.readings,
                    "path": path,
                })
            });
            let maps = s.maps.as_ref().map(|r| {
                json!({
                    "kind": r.kind,
                    "readings": r.readings,
                    "maps": r.maps.iter().map(|m| json!({
                        "layer": m.layer,
                        "quantity": m.quantity,
                        "unit": m.unit,
                        "min": m.min,
                        "max": m.max,
                    })).collect::<Vec<_>>(),
                    "iterations": r.iterations,
                    "residual": r.residual,
                    "cells": r.cells,
                    "seconds": r.seconds,
                    "device": r.device,
                    "path": path,
                })
            });
            let channel = s.channel.as_ref().map(|r| {
                json!({
                    "kind": r.kind,
                    "bit_rate": r.bit_rate,
                    "ui_ps": r.ui_ps,
                    "rise_ps": r.rise_ps,
                    "eye": { "phases": r.eye.phases, "bins": r.eye.bins, "v_min_mv": r.eye.v_min_mv, "v_max_mv": r.eye.v_max_mv },
                    "readings": r.readings,
                    "seconds": r.seconds,
                    "path": path,
                })
            });
            json!({
                "kind": "sim",
                "file": p.sims[i].path,
                "sim": s,
                "result": fdtd.or(maps).or(channel),
                "circuit": s.circuit_result.as_ref().map(|r| json!({
                    "passed": r.passed,
                    "failures": r.failures,
                    "checks": r.checks,
                    "op": r.op,
                    "currents": r.currents,
                    "noise_rms": r.noise_rms,
                    "path": agentee_core::sim::result_path(&p.sims[i].path),
                })),
                "logic": s.logic_result.as_ref().map(|r| json!({
                    "passed": r.passed,
                    "failures": r.failures,
                    "readings": r.readings,
                    "vcd": r.vcd,
                    "path": agentee_core::sim::result_path(&p.sims[i].path),
                })),
                "diagnostics": p.sims[i].diags,
            })
        }
        ItemRef::Schematic(i) => {
            let s = &p.schematics[i].item;
            let nets: Vec<Value> = s
                .nets
                .iter()
                .map(|n| {
                    json!({
                        "name": n.name,
                        "class": n.class,
                        "style": n.style,
                        "pins": n.pins.iter().map(|r| s.pin_label(*r)).collect::<Vec<_>>(),
                        "wires": n.wires,
                        "drawn_by_hand": n.drawn_by_hand,
                    })
                })
                .collect();
            let parts: Vec<Value> = s
                .parts
                .iter()
                .map(|part| {
                    let pins: Vec<Value> = part
                        .pins()
                        .map(|(k, pin)| json!({ "number": pin.number, "name": pin.name, "at": part.pin_at(k), "outward": part.pin_outward(k) }))
                        .collect();
                    let b = part.bounds();
                    json!({
                        "ref": part.reference,
                        "value": part.value,
                        "symbol": part.symbol_name,
                        "footprint": part.footprint,
                        "at": part.at,
                        "rotation": part.rotation,
                        "mirror": part.mirror,
                        "unit": part.unit,
                        "bounds_mm": { "min": b.min, "max": b.max },
                        "pins": pins,
                    })
                })
                .collect();
            json!({ "kind": "schematic", "file": p.schematics[i].path, "name": s.name, "parts": parts, "nets": nets, "diagnostics": p.schematics[i].diags })
        }
        ItemRef::Layout(i) => {
            let l = &p.layouts[i].item;
            let parts: Vec<Value> = l
                .parts
                .iter()
                .map(|part| {
                    let pads: Vec<Value> = part
                        .pads
                        .iter()
                        .map(|q| {
                            let mut b = agentee_core::graphic::Bounds::EMPTY;
                            q.outlines.iter().flatten().for_each(|c| b.add(*c));
                            json!({ "number": q.number, "net": q.net.map(|n| l.nets[n].name.clone()), "center": b.center(), "size": b.size(), "layers": q.copper })
                        })
                        .collect();
                    json!({ "ref": part.reference, "footprint": part.footprint_name, "at": part.at, "rotation": part.rotation, "bottom": part.bottom, "pads": pads })
                })
                .collect();
            let ratsnest: Vec<Value> = l
                .ratsnest
                .iter()
                .map(|(a, b, n)| json!({ "net": l.nets[*n].name, "from": a, "to": b }))
                .collect();
            let name = |n: usize| l.nets[n].name.clone();
            let named = |item: Value| {
                let mut v = item;
                if let Some(n) = v["net"].as_u64() {
                    v["net"] = json!(name(n as usize));
                }
                v
            };
            let tracks: Vec<Value> = l.tracks.iter().map(|t| named(json!(t))).collect();
            let vias: Vec<Value> = l.vias.iter().map(|v| named(json!(v))).collect();
            let pairs: Vec<Value> = l
                .pairs
                .iter()
                .map(|pair| {
                    let mut v = json!(pair);
                    v["p"] = json!(name(pair.p));
                    v["n"] = json!(name(pair.n));
                    v["chain"] = json!(
                        pair.chain.iter().map(|&(a, b)| [name(a), name(b)]).collect::<Vec<_>>()
                    );
                    v
                })
                .collect();
            let match_groups: Vec<Value> = l
                .match_groups
                .iter()
                .map(|g| {
                    let mut v = json!(g);
                    v["nets"] = json!(g.nets.iter().map(|&n| name(n)).collect::<Vec<_>>());
                    v
                })
                .collect();
            json!({
                "kind": "layout",
                "file": p.layouts[i].path,
                "name": l.name,
                "board": l.board,
                "schematic": l.schematic,
                "outline": l.outline,
                "board_cutouts": l.board_cutouts,
                "copper_layers": l.copper,
                "parts": parts,
                "nets": l.nets,
                "tracks": tracks,
                "vias": vias,
                "zones": l.zones.iter().map(|z| json!({ "net": l.nets[z.net].name, "layer": z.layer, "islands_removed": z.islands_removed })).collect::<Vec<_>>(),
                "unrouted": ratsnest,
                "silk": l.silk,
                "title": l.title,
                "watermark": l.watermark,
                "pairs": pairs,
                "match_groups": match_groups,
                "interfaces": l.interfaces,
                "diagnostics": p.layouts[i].diags,
            })
        }
        ItemRef::Board(i) => {
            let b = &p.boards[i].item;
            json!({
                "kind": "board",
                "file": p.boards[i].path,
                "board": b,
                "copper_layers": b.stackup.copper_names(),
                "finished_thickness_mm": b.stackup.thickness().to_mm(),
                "trace_analysis": b.analyze_with(&agentee_sim::checks::FieldResolver),
                "diagnostics": p.boards[i].diags,
            })
        }
        ItemRef::Symbol(i) => {
            let s = &p.symbols[i].item;
            json!({
                "kind": "symbol",
                "file": p.symbols[i].path,
                "symbol": s,
                "diagnostics": p.symbols[i].diags,
            })
        }
        ItemRef::Footprint(i) => {
            let f = &p.footprints[i].item;
            let b = f.bounds();
            let cy = f.courtyard("F");
            json!({
                "kind": "footprint",
                "file": p.footprints[i].path,
                "footprint": f,
                "pad_numbers": f.pad_numbers(),
                "bounds_mm": { "min": b.min, "max": b.max },
                "courtyard_mm": if cy.is_empty() { Value::Null } else { json!({ "min": cy.min, "max": cy.max }) },
                "diagnostics": p.footprints[i].diags,
            })
        }
    }
}

fn write_new(
    dir: &Path,
    stem: &str,
    kind: Kind,
    text: &str,
    force: bool,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!("{}{}", agentee_kicad::file_stem(stem), kind.ext()));
    if path.exists() && !force {
        return Err(format!("{} exists, pass force to overwrite", path.display()));
    }
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

pub fn import_footprint(spec: &str, dir: &Path, force: bool) -> Result<PathBuf, String> {
    let f = agentee_kicad::import_footprint(spec)?;
    let text = toml::to_string(&f).map_err(|e| e.to_string())?;
    let header = format!("# imported from KiCad {spec}\n");
    write_new(dir, &f.name, Kind::Footprint, &(header + &text), force)
}

pub fn import_board(
    path: &Path,
    dir: &Path,
    force: bool,
) -> Result<(Vec<PathBuf>, Vec<String>), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let pro = std::fs::read_to_string(path.with_extension("kicad_pro")).ok();
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("board");
    let name = agentee_kicad::file_stem(name);
    let b = agentee_kicad::board::import_board(&text, pro.as_deref(), &name)?;
    let header = format!("# imported from KiCad {}\n", path.display());
    let mut written = Vec::new();
    let emit = |stem: &str, kind: Kind, body: String, sub: &str, written: &mut Vec<PathBuf>| {
        let d = if sub.is_empty() { dir.to_path_buf() } else { dir.join(sub) };
        write_new(&d, stem, kind, &(header.clone() + &body), force).map(|p| written.push(p))
    };
    let t = |r: Result<String, toml::ser::Error>| r.map_err(|e| e.to_string());
    emit(&name, Kind::Board, t(toml::to_string(&b.board))?, "", &mut written)?;
    emit(&name, Kind::Schematic, t(toml::to_string(&b.schematic))?, "", &mut written)?;
    emit(&name, Kind::Layout, t(toml::to_string(&b.layout))?, "", &mut written)?;
    for f in &b.footprints {
        emit(&f.name, Kind::Footprint, t(toml::to_string(f))?, "footprints", &mut written)?;
    }
    for s in &b.symbols {
        emit(&s.name, Kind::Symbol, t(toml::to_string(s))?, "symbols", &mut written)?;
    }
    let mut notes = b.notes;
    if !b.layout.zones.is_empty() {
        let fill = write_fills(&load(dir)?, &name)?;
        notes.push(format!("stored {} zone fills in the layout", fill["fills"]));
    }
    Ok((written, notes))
}

pub fn write_fills(p: &Project, name: &str) -> Result<Value, String> {
    let r = find_as(p, &["pcb"], name)?;
    let ItemRef::Layout(i) = r else {
        return Err(format!("`{name}` is not a layout"));
    };
    let entry = &p.layouts[i];
    let path = &entry.path;
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (out, report) = with_fills(&text, &entry.item, Some(path))?;
    std::fs::write(path, &out).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(report)
}

fn leading_comments(doc: &toml_edit::DocumentMut) -> String {
    let prefix = doc
        .get("fills")
        .and_then(|i| i.as_array_of_tables())
        .and_then(|a| a.get(0))
        .and_then(|t| t.decor().prefix())
        .and_then(|p| p.as_str())
        .unwrap_or_default();
    prefix.lines().map(str::trim).filter(|l| l.starts_with('#')).map(|l| format!("{l}\n")).collect()
}

fn with_fills(
    text: &str,
    layout: &agentee_core::layout::Layout,
    path: Option<&Path>,
) -> Result<(String, Value), String> {
    #[derive(serde::Serialize)]
    struct Fills {
        fills: Vec<agentee_core::layout::FillFile>,
    }
    let fills = Fills {
        fills: layout
            .fill_keys
            .iter()
            .zip(&layout.zones)
            .map(|(k, z)| agentee_core::layout::fill_file(k, z))
            .collect(),
    };
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    let lead = leading_comments(&doc);
    doc.remove("fills");
    let mut out = doc.to_string().trim_end().to_string();
    out.push('\n');
    if !lead.is_empty() {
        out += &lead;
    }
    if !fills.fills.is_empty() {
        out.push('\n');
        out += &toml::to_string(&fills).map_err(|e| e.to_string())?;
    }
    let report = json!({
        "layout": layout.name,
        "file": path,
        "fills": fills.fills.len(),
        "refilled": layout.fill_keys.iter().filter(|k| !k.stored).count(),
        "points": fills.fills.iter().flat_map(|f| &f.rings).map(|r| r.len()).sum::<usize>(),
    });
    Ok((out, report))
}

pub enum FootprintPick {
    None,
    Default,
    Spec(String),
}

pub fn import_symbol(
    spec: &str,
    dir: &Path,
    fp_dir: &Path,
    pick: FootprintPick,
    force: bool,
) -> Result<(Vec<PathBuf>, Vec<String>), String> {
    let mut s = agentee_kicad::import_symbol(spec)?;
    let mut written = Vec::new();
    let mut notes = Vec::new();
    let fp = match pick {
        FootprintPick::None => None,
        FootprintPick::Spec(f) => Some(f),
        FootprintPick::Default => match s.footprint.clone() {
            Some(f) if f.contains(':') => Some(f),
            _ => {
                let filters = if s.footprint_filters.is_empty() {
                    String::new()
                } else {
                    format!(", its footprint filters are {}", s.footprint_filters.join(" "))
                };
                notes.push(format!(
                    "`{}` names no default footprint{filters}; import one and set `footprint`",
                    s.name
                ));
                None
            }
        },
    };
    if let Some(f) = fp {
        written.push(import_footprint(&f, fp_dir, force)?);
        s.footprint = f.rsplit(':').next().map(str::to_string);
    }
    let text = toml::to_string(&s).map_err(|e| e.to_string())?;
    let header = format!("# imported from KiCad {spec}\n");
    written.insert(0, write_new(dir, &s.name, Kind::Symbol, &(header + &text), force)?);
    Ok((written, notes))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum SimTemplate {
    #[default]
    Fdtd,
    Logic,
    Circuit,
}

impl SimTemplate {
    pub fn parse(s: &str) -> Result<SimTemplate, String> {
        match s {
            "fdtd" => Ok(SimTemplate::Fdtd),
            "logic" => Ok(SimTemplate::Logic),
            "circuit" => Ok(SimTemplate::Circuit),
            _ => Err(format!("no sim template `{s}`; there is fdtd, logic and circuit")),
        }
    }
}

pub fn new_item(kind: Kind, sim: SimTemplate, name: &str, dir: &Path) -> Result<PathBuf, String> {
    let text = match kind {
        Kind::Board => crate::templates::board(name),
        Kind::Symbol => crate::templates::symbol(name),
        Kind::Footprint => crate::templates::footprint(name),
        Kind::Schematic => format!("name = \"{name}\"\n"),
        Kind::Layout => format!("name = \"{name}\"\n"),
        Kind::Sim => match sim {
            SimTemplate::Fdtd => crate::templates::fdtd_sim(name),
            SimTemplate::Logic => crate::templates::logic_sim(name),
            SimTemplate::Circuit => crate::templates::circuit_sim(name),
        },
    };
    write_new(dir, name, kind, &text, false)
}

pub fn parse<T>(s: &str, f: fn(&str) -> Result<T, String>, what: &str) -> Result<T, String> {
    f(s).map_err(|e| format!("{what}: {e}"))
}

pub fn trace_width(
    current: &str,
    copper: &str,
    rise: &str,
    internal: bool,
) -> Result<Value, String> {
    let i = parse(current, Amps::parse, "current")?;
    let t = parse(copper, Length::parse, "copper")?;
    let dt = parse(rise, Kelvin::parse, "rise")?;
    let w = calc::ipc2221_width(i.0, dt.0, t.to_mm(), !internal);
    Ok(json!({
        "current": i.to_string(),
        "copper": t.to_string(),
        "temp_rise": dt.to_string(),
        "layer": if internal { "internal" } else { "external" },
        "min_width_mm": (w * 1e4).round() / 1e4,
        "min_width_mil": (w / agentee_core::units::MM_PER_MIL * 100.0).round() / 100.0,
        "method": "IPC-2221",
    }))
}

pub fn run_sim(
    p: &Project,
    name: &str,
    dry: bool,
    progress: &mut dyn FnMut(&str, usize, f64),
) -> Result<Value, String> {
    agentee_sim::runner::run(p, name, dry, progress)
}

pub fn fetch_models(p: &Project) -> Result<Value, String> {
    let mut generated: Vec<&str> = Vec::new();
    let mut wanted: Vec<String> = Vec::new();
    for f in p.footprints.iter().map(|f| &f.item) {
        let own = f.model.as_deref().is_some_and(|m| agentee_3d::in_project(m, &p.root).is_some());
        if !own && agentee_3d::parametric::generate(f).is_some() {
            generated.push(&f.name);
        } else if let Some(m) = &f.model {
            wanted.push(m.clone());
        }
    }
    wanted.sort();
    wanted.dedup();
    let mut models = Vec::new();
    let mut heights = Vec::new();
    for m in wanted {
        let fetched = agentee_3d::found(&m, &p.root).is_none();
        let row = match agentee_3d::get(&m, &p.root, agentee_3d::Fetch::Blocking) {
            agentee_3d::Status::Ready(mesh) => {
                for e in &p.footprints {
                    if e.item.model.as_deref() != Some(m.as_str()) || e.item.height.is_some() {
                        continue;
                    }
                    if !e.path.starts_with(&p.root) {
                        continue;
                    }
                    let Some(h) = agentee_3d::model_height(&e.item, &mesh) else { continue };
                    write_height(&e.path, h)?;
                    heights.push(
                        json!({ "footprint": e.item.name, "height": (h * 100.0).round() / 100.0 }),
                    );
                }
                let hit = agentee_3d::found(&m, &p.root);
                json!({
                    "model": m,
                    "path": hit.as_ref().map(|h| &h.0),
                    "nearest": hit.and_then(|h| h.1),
                    "fetched": fetched,
                    "triangles": mesh.triangles(),
                })
            }
            agentee_3d::Status::Missing(e) => json!({ "model": m, "error": e }),
            agentee_3d::Status::Pending => json!({ "model": m, "error": "pending" }),
        };
        models.push(row);
    }
    Ok(json!({
        "cache": agentee_3d::cache_dir(),
        "generated": generated.len(),
        "models": models,
        "heights": heights,
    }))
}

fn write_height(path: &Path, h: f64) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut doc: toml_edit::DocumentMut =
        text.parse().map_err(|e| format!("{}: {e}", path.display()))?;
    doc["height"] = toml_edit::value(format!("{:.2}mm", h));
    std::fs::write(path, doc.to_string()).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn serpentine(
    from: &str,
    to: &str,
    add: &str,
    amplitude: &str,
    pitch: &str,
) -> Result<Value, String> {
    let point = |v: &str| -> Result<[f64; 2], String> {
        let parts: Vec<f64> = v
            .split(',')
            .map(|x| x.trim().parse::<f64>())
            .collect::<Result<_, _>>()
            .map_err(|_| format!("`{v}` is not x,y"))?;
        match parts.as_slice() {
            [x, y] => Ok([*x, *y]),
            _ => Err(format!("`{v}` is not x,y")),
        }
    };
    let mm = |v: &str, what| parse(v, Length::parse, what).map(Length::to_mm);
    let pts = agentee_core::layout::serpentine(
        point(from)?,
        point(to)?,
        mm(add, "add")?,
        mm(amplitude, "amplitude")?,
        mm(pitch, "pitch")?,
    )?;
    let len: f64 = pts
        .windows(2)
        .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
        .sum();
    Ok(json!({
        "points": pts.iter().map(|p| [(p[0] * 1e4).round() / 1e4, (p[1] * 1e4).round() / 1e4]).collect::<Vec<_>>(),
        "length_mm": len,
    }))
}

pub struct SparamQuery<'a> {
    pub tdr: Option<&'a str>,
    pub rise: Option<&'a str>,
    pub pair: Option<&'a str>,
    pub xtalk: Option<&'a str>,
}

fn parse_time(v: &str) -> Option<f64> {
    let v = v.trim().to_lowercase();
    for (suffix, scale) in [("fs", 1e-15), ("ps", 1e-12), ("ns", 1e-9), ("us", 1e-6), ("s", 1.0)] {
        if let Some(n) = v.strip_suffix(suffix) {
            return n.trim().parse::<f64>().ok().map(|x| x * scale);
        }
    }
    None
}

fn thin(v: &[f64], n: usize) -> Vec<f64> {
    let step = (v.len() / n.max(1)).max(1);
    v.iter().step_by(step).map(|x| (x * 1000.0).round() / 1000.0).collect()
}

pub fn sparam(p: &Project, name: &str, q: &SparamQuery) -> Result<Value, String> {
    use agentee_core::rf::Cx;
    use agentee_core::sparam as sp;
    let r = find_as(p, &["sim"], name)?;
    let ItemRef::Sim(i) = r else { return Err(format!("`{name}` is not a simulation")) };
    let res = p.sims[i].item.result.as_ref().ok_or("not run yet")?;
    let np = res.ports.len();
    let port = |n: &str| -> Result<usize, String> {
        res.ports
            .iter()
            .position(|x| x == n)
            .or_else(|| n.parse::<usize>().ok().filter(|k| *k >= 1 && *k <= np).map(|k| k - 1))
            .ok_or(format!("no port `{n}`, there is {}", res.ports.join(", ")))
    };
    let at = |k: usize| -> agentee_core::rf::Matrix {
        (0..np)
            .map(|a| (0..np).map(|b| Cx::new(res.s[a][b][k][0], res.s[a][b][k][1])).collect())
            .collect()
    };
    let full = res.excited.iter().all(|e| *e);
    let (mut worst_gain, mut worst_f, mut recip) = (0.0f64, 0.0, 0.0f64);
    if full {
        for (k, f) in res.freqs.iter().enumerate() {
            let m = at(k);
            let g = sp::passivity(&m);
            if g > worst_gain {
                worst_gain = g;
                worst_f = *f;
            }
            recip = recip.max(sp::reciprocity(&m));
        }
    }
    let fmax = *res.freqs.last().unwrap();
    let rise = match q.rise {
        Some(v) => parse_time(v).ok_or(format!("cannot read `{v}` as a time, like 35ps"))?,
        None => (1.3 / fmax).max(10e-12),
    };
    let mut out = json!({
        "sim": res.name,
        "ports": res.ports,
        "fully_excited": full,
        "passivity": if full { json!({ "largest_gain": worst_gain, "at_hz": worst_f, "passive": worst_gain <= 1.0 + 1e-3 }) } else { Value::Null },
        "reciprocity_error": if full { json!(recip) } else { Value::Null },
    });
    if let Some(t) = q.tdr {
        let k = port(t)?;
        let s11: Vec<Cx> = res.s[k][k].iter().map(|c| Cx::new(c[0], c[1])).collect();
        let st = sp::step(&res.freqs, &s11, rise, Some(40.0 * rise));
        let z0 = p.sims[i].item.ports.get(k).map(|x| x.impedance).unwrap_or(50.0);
        let z = sp::tdr_impedance(&st, z0);
        let settled: Vec<(f64, f64)> = st
            .time_ps
            .iter()
            .zip(&z)
            .filter(|(t, _)| **t > 2.0 * rise * 1e12)
            .map(|(t, z)| (*t, *z))
            .collect();
        let lo = settled.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1));
        let hi = settled.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1));
        out["tdr"] = json!({
            "port": res.ports[k],
            "rise_ps": st.rise_ps,
            "warning": st.warning,
            "lowest": lo.map(|x| json!({ "ohm": x.1, "at_ps": x.0 })),
            "highest": hi.map(|x| json!({ "ohm": x.1, "at_ps": x.0 })),
            "time_ps": thin(&st.time_ps, 400),
            "ohm": thin(&z, 400),
        });
    }
    if let Some(spec) = q.pair {
        let ids = spec.split(',').map(|x| port(x.trim())).collect::<Result<Vec<_>, _>>()?;
        let [a, b, c, d] = ids.as_slice() else {
            return Err("pair is IN+,IN-,OUT+,OUT-".into());
        };
        if !full {
            return Err("mixed mode needs every port driven".into());
        }
        let mm: Vec<[[Cx; 4]; 4]> =
            (0..res.freqs.len()).map(|k| sp::mixed_mode(&at(k), [*a, *c], [*b, *d])).collect();
        let db = |i: usize, j: usize| -> Vec<f64> {
            mm.iter().map(|m| (agentee_core::rf::db(m[i][j]) * 100.0).round() / 100.0).collect()
        };
        out["mixed_mode"] = json!({
            "freq_hz": res.freqs,
            "sdd21_db": db(1, 0),
            "sdd11_db": db(0, 0),
            "scc21_db": db(3, 2),
            "scd21_db": db(3, 0),
            "sdc21_db": db(1, 2),
        });
    }
    if let Some(spec) = q.xtalk {
        let ids = spec.split(',').map(|x| port(x.trim())).collect::<Result<Vec<_>, _>>()?;
        let [from, to] = ids.as_slice() else { return Err("xtalk is FROM,TO".into()) };
        if !res.excited[*from] {
            return Err(format!("{} was not driven", res.ports[*from]));
        }
        let s: Vec<Cx> = res.s[*to][*from].iter().map(|c| Cx::new(c[0], c[1])).collect();
        let st = sp::step(&res.freqs, &s, rise, Some(40.0 * rise));
        let peak =
            st.value.iter().copied().fold(0.0f64, |a, v| if v.abs() > a.abs() { v } else { a });
        let worst = s
            .iter()
            .zip(&res.freqs)
            .map(|(c, f)| (agentee_core::rf::db(*c), *f))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        out["crosstalk"] = json!({
            "from": res.ports[*from],
            "to": res.ports[*to],
            "worst_db": worst.map(|w| w.0),
            "worst_at_hz": worst.map(|w| w.1),
            "step_peak": peak,
            "rise_ps": st.rise_ps,
        });
    }
    Ok(out)
}

pub fn export(p: &Project, name: &str, out: &std::path::Path) -> Result<Value, String> {
    let ext = out.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if ext != "step" && ext != "stp" {
        return Err(format!("{}: only .step and .stp are written", out.display()));
    }
    let r = find_as(p, &["pcb"], name)?;
    let ItemRef::Layout(i) = r else {
        return Err(format!("`{name}` is not a layout"));
    };
    let layout = &p.layouts[i].item;
    let board = p.boards.iter().find(|b| b.name == layout.board).ok_or("board is missing")?;
    let r = agentee_3d::export::step(layout, &board.item, &p.root, out)?;
    Ok(json!({
        "file": r.file,
        "parts": r.parts,
        "step_models": r.step_models,
        "mesh_parts": r.meshes,
        "box_parts": r.boxes,
        "missing_models": r.missing,
    }))
}

pub fn fab(p: &Project, name: &str, out: &std::path::Path) -> Result<Value, String> {
    let r = find_as(p, &["pcb"], name)?;
    let ItemRef::Layout(i) = r else {
        return Err(format!("`{name}` is not a layout"));
    };
    let entry = &p.layouts[i];
    let errors = p.layout_faults(i);
    if !errors.is_empty() {
        return Err(format!("{} has errors, fix them first: {}", entry.name, errors.join("; ")));
    }
    let layout = &entry.item;
    let board = p.boards.iter().find(|b| b.name == layout.board).ok_or("board is missing")?;
    let sch =
        p.schematics.iter().find(|s| s.name == layout.schematic).ok_or("schematic is missing")?;
    let report = agentee_fab::package(layout, &board.item, &sch.item, out)?;
    let mut files = report.files.clone();
    for (side, show, hide) in [
        (
            "top",
            vec!["F.Fab", "F.SilkS", "Edge.Cuts"],
            vec!["In1.Cu", "In2.Cu", "B.Cu", "B.SilkS", "B.Fab"],
        ),
        (
            "bottom",
            vec!["B.Fab", "B.SilkS", "Edge.Cuts"],
            vec!["F.Cu", "In1.Cu", "In2.Cu", "F.SilkS", "F.Fab"],
        ),
    ] {
        let opts = agentee_view::RenderOptions {
            width: 2000,
            height: 1400,
            scale: 1.0,
            unit: 1,
            panels: false,
            hidden_pins: false,
            show: show.into_iter().map(String::from).collect(),
            hide: hide.into_iter().map(String::from).collect(),
            ..Default::default()
        };
        let png = agentee_view::render_png(p, r, &opts)?;
        let name = format!("assembly-{side}.png");
        std::fs::write(out.join(&name), png).map_err(|e| e.to_string())?;
        files.push(name);
    }
    let warnings = entry.diags.iter().filter(|d| d.severity == Severity::Warning).count();
    Ok(json!({
        "layout": entry.name,
        "dir": report.dir,
        "files": files,
        "parts_placed": report.parts_placed,
        "bom_lines": report.bom_lines,
        "holes": report.holes,
        "warnings": warnings,
    }))
}

pub fn drc(p: &Project, name: &str, list: bool) -> Result<(String, Value), String> {
    use agentee_core::drc;
    let r = find_as(p, &["pcb"], name)?;
    let (board, setup, diags) = match r {
        ItemRef::Layout(i) => {
            let e = &p.layouts[i];
            let b = p
                .boards
                .iter()
                .find(|b| b.name == e.item.board)
                .ok_or_else(|| format!("board `{}` is missing", e.item.board))?;
            let setup = drc::Setup::of(&drc::Ctx::of_layout(&b.item, &e.item));
            let diags: Vec<&Diagnostic> = e.diags.iter().filter(|d| d.rule.is_some()).collect();
            (&b.item, setup, diags)
        }
        ItemRef::Board(i) => (&p.boards[i].item, drc::Setup::of_board(&p.boards[i].item), vec![]),
        _ => return Err(format!("`{name}` is not a layout or a board")),
    };
    if list {
        let rules = drc::status(board, &setup);
        let mut text = String::new();
        for r in &rules {
            let state = match (r.enabled, r.applies) {
                (false, _) => "disabled".to_string(),
                (true, true) => format!("applies ({})", r.when),
                (true, false) => format!("skipped, needs {}", r.when),
            };
            let sev = format!("{:?}", r.severity).to_lowercase();
            let cat = serde_json::to_value(r.category).unwrap_or_default();
            text += &format!(
                "{:<22} {:<9} {:<8} {state}: {}\n",
                r.id,
                cat.as_str().unwrap_or_default(),
                sev,
                r.summary
            );
        }
        return Ok((text, json!({ "setup": setup, "rules": rules })));
    }
    let mut text = String::new();
    for d in &diags {
        text += &format!("{d}\n");
    }
    let errors = diags.iter().filter(|d| d.severity == Severity::Error).count();
    text += &format!("{}: {errors} DRC errors, {} DRC diagnostics\n", p.name_of(r), diags.len());
    Ok((text, json!({ "setup": setup, "diagnostics": diags })))
}

pub struct FieldQuery<'a> {
    pub board: Option<&'a str>,
    pub layer: &'a str,
    pub width: Option<&'a str>,
    pub netclass: Option<&'a str>,
    pub gap: Option<&'a str>,
    pub coplanar_gap: Option<&'a str>,
    pub mask: bool,
    pub fine: bool,
    pub sweep: Option<&'a str>,
}

/// The name of a file as the project has it, for one that can also be given as `KIND:NAME` and in any letter case.
fn name_in<'a>(p: &'a Project, kind: Kind, name: &'a str) -> &'a str {
    let short = crate::edit::stem(kind);
    let name = match name.split_once(':') {
        Some((k, n)) if k == short || k == kind.name() => n,
        _ => name,
    };
    p.find(&format!("{short}:{name}")).map_or(name, |r| p.name_of(r))
}

/// The board of a name, or the only one.
fn board_of<'a>(
    p: &'a Project,
    name: Option<&'a str>,
) -> Result<&'a agentee_core::board::Board, String> {
    p.board(name.map(|n| name_in(p, Kind::Board, n))).map(|b| &b.item)
}

pub fn field_solve(p: &Project, q: &FieldQuery) -> Result<Value, String> {
    let board = board_of(p, q.board)?;
    let class = q
        .netclass
        .map(|n| board.netclasses.iter().find(|c| c.name == n).ok_or(format!("no netclass `{n}`")))
        .transpose()?;
    let len = |s: Option<&str>, what| {
        s.map(|v| parse(v, Length::parse, what).map(Length::to_mm)).transpose()
    };
    let width = len(q.width, "width")?
        .or(class.map(|c| c.track_width.to_mm()))
        .ok_or("give width or netclass")?;
    let trace = agentee_sim::xsection::Trace {
        width,
        diff_gap: len(q.gap, "gap")?.or(class.and_then(|c| c.diff_gap.map(Length::to_mm))),
        coplanar_gap: len(q.coplanar_gap, "coplanar_gap")?
            .or(class.and_then(|c| c.coplanar_gap.map(Length::to_mm))),
    };
    let t0 = std::time::Instant::now();
    let r = agentee_sim::xsection::line(board, q.layer, &trace, q.mask, q.fine)?;
    let loss = match q.sweep {
        None => None,
        Some(spec) => {
            let parts: Vec<&str> = spec.split(',').map(str::trim).collect();
            let [a, b, n] = parts.as_slice() else {
                return Err("sweep is START,STOP,POINTS like 10MHz,20GHz,21".into());
            };
            let f = |v: &str| agentee_core::sim::freq(v).ok_or(format!("cannot read `{v}`"));
            let (a, b) = (f(a)?, f(b)?);
            let n: usize = n.parse().map_err(|_| format!("cannot read `{n}` as a count"))?;
            let freqs: Vec<f64> = (0..n.max(1))
                .map(|k| if n <= 1 { a } else { a * (b / a).powf(k as f64 / (n - 1) as f64) })
                .collect();
            let model = agentee_sim::loss::Model {
                roughness: agentee_sim::loss::Roughness {
                    rms_um: board.stackup.roughness_um,
                    huray_radius_um: board.stackup.huray.map(|h| h.0),
                    huray_ratio: board.stackup.huray.map(|h| h.1),
                },
                ..Default::default()
            };
            Some(agentee_sim::loss::line(board, q.layer, &trace, q.mask, q.fine, &model, &freqs)?)
        }
    };
    let pair = match trace.diff_gap {
        Some(_) => Some(agentee_sim::xsection::pair(board, q.layer, &trace, q.mask, q.fine)?),
        None => None,
    };
    let geometry = board.stackup.geometry(q.layer);
    let line = calc::Line { diff_gap_mm: trace.diff_gap, coplanar_gap_mm: trace.coplanar_gap };
    let formula = geometry.map(|g| (g.impedance(width, line) * 100.0).round() / 100.0);
    Ok(json!({
        "board": board.name,
        "layer": q.layer,
        "width_mm": width,
        "diff_gap_mm": trace.diff_gap,
        "coplanar_gap_mm": trace.coplanar_gap,
        "solder_mask": q.mask,
        "field": r,
        "pair": pair,
        "loss": loss,
        "closed_form_uncoated_ohm": formula,
        "seconds": (t0.elapsed().as_secs_f64() * 1000.0).round() / 1000.0,
    }))
}

pub struct ImpedanceQuery<'a> {
    pub project: Option<&'a Project>,
    pub board: Option<&'a str>,
    pub layer: Option<&'a str>,
    pub width: Option<&'a str>,
    pub gap: Option<&'a str>,
    pub coplanar_gap: Option<&'a str>,
    pub target: Option<&'a str>,
    pub h: Option<&'a str>,
    pub er: Option<f64>,
    pub t: Option<&'a str>,
}

pub fn impedance(q: &ImpedanceQuery) -> Result<Value, String> {
    let (geometry, board, layer) = match (q.h, q.er) {
        (Some(h), Some(er)) => (
            TraceGeometry::Microstrip {
                h_mm: parse(h, Length::parse, "h")?.to_mm(),
                er,
                t_mm: parse(q.t.unwrap_or("1oz"), Length::parse, "t")?.to_mm(),
            },
            None,
            None,
        ),
        _ => {
            let p = q.project.ok_or("give a project with a board, or --h and --er")?;
            let board = board_of(p, q.board)?;
            let layer = q.layer.unwrap_or("F.Cu");
            let geometry = board.stackup.geometry(layer).ok_or_else(|| {
                format!(
                    "`{layer}` is not a copper layer of {} ({})",
                    board.name,
                    board.stackup.copper_names().join(", ")
                )
            })?;
            (geometry, Some(board), Some(layer))
        }
    };
    let gap = calc::Line {
        diff_gap_mm: q.gap.map(|g| parse(g, Length::parse, "gap")).transpose()?.map(Length::to_mm),
        coplanar_gap_mm: q
            .coplanar_gap
            .map(|g| parse(g, Length::parse, "coplanar_gap"))
            .transpose()?
            .map(Length::to_mm),
    };
    if gap.coplanar_gap_mm.is_some() && !geometry.is_external() {
        return Err("coplanar_gap is only modelled on outer layers".into());
    }
    let mut v = json!({ "geometry": geometry, "line": gap });
    if let Some(w) = q.width {
        let w = parse(w, Length::parse, "width")?;
        v["width_mm"] = json!(w.to_mm());
        let z = match (board, layer) {
            (Some(board), Some(layer)) if geometry.needs_field_solver() => {
                v["solver"] = json!("field");
                agentee_sim::checks::impedance_of(
                    board,
                    layer,
                    &agentee_sim::xsection::Trace {
                        width: w.to_mm(),
                        diff_gap: gap.diff_gap_mm,
                        coplanar_gap: gap.coplanar_gap_mm,
                    },
                    false,
                )?
            }
            _ => geometry.impedance(w.to_mm(), gap),
        };
        v["impedance_ohm"] = json!((z * 100.0).round() / 100.0);
    }
    if let Some(t) = q.target {
        let t = parse(t, Ohms::parse, "target")?;
        v["target_ohm"] = json!(t.0);
        if geometry.needs_field_solver() {
            let (Some(board), Some(layer)) = (board, layer) else {
                return Err("offset stripline needs a board to solve with the field solver".into());
            };
            let trace = agentee_sim::xsection::Trace {
                width: 0.2,
                diff_gap: gap.diff_gap_mm,
                coplanar_gap: gap.coplanar_gap_mm,
            };
            v["width_for_target_mm"] =
                match agentee_sim::checks::width_for_field(board, layer, &trace, t.0, false) {
                    Ok(w) => {
                        v["solver"] = json!("field");
                        json!((w * 1e4).round() / 1e4)
                    }
                    Err(_) => Value::Null,
                };
        } else {
            v["width_for_target_mm"] = match geometry.width_for(t.0, gap) {
                Some(w) => json!((w * 1e4).round() / 1e4),
                None => Value::Null,
            };
        }
    }
    if q.width.is_none() && q.target.is_none() {
        return Err("give width, target, or both".into());
    }
    Ok(v)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OldCopper {
    Keep,
    Replace,
    ReplaceAnyway,
}

impl OldCopper {
    pub fn new(reroute: bool, allow_worse: bool) -> Self {
        match (reroute, allow_worse) {
            (false, _) => OldCopper::Keep,
            (true, false) => OldCopper::Replace,
            (true, true) => OldCopper::ReplaceAnyway,
        }
    }
}

fn without_copper(text: &str, gone: impl Fn(&str) -> bool) -> Result<String, String> {
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    for key in ["tracks", "vias"] {
        if let Some(arr) = doc.get_mut(key).and_then(|v| v.as_array_of_tables_mut()) {
            arr.retain(|t| !gone(t.get("net").and_then(|v| v.as_str()).unwrap_or("")));
        }
    }
    Ok(doc.to_string())
}

pub fn route(
    p: &Project,
    name: &str,
    opts: &agentee_core::route::RouteOptions,
    old: OldCopper,
    write: bool,
) -> Result<Value, String> {
    let r = find_as(p, &["pcb"], name)?;
    let ItemRef::Layout(i) = r else {
        return Err(format!("`{name}` is not a layout"));
    };
    let entry = &p.layouts[i];
    let layout = &entry.item;
    let board = p.boards.iter().find(|b| b.name == layout.board).ok_or("board is missing")?;
    let header = format!("agentee route {}", opts.nets.join(" "));
    let mut refused = false;
    let mut worse = Vec::new();
    let mut removed_tracks = 0;
    let mut removed_vias = 0;
    let mut actual_written = write;
    let result = match old {
        OldCopper::Keep => {
            let result = agentee_layout::autoroute::route(layout, &board.item, opts)?;
            if write {
                append_route(&entry.path, &header, &result)?;
            }
            result
        }
        OldCopper::Replace | OldCopper::ReplaceAnyway => {
            let planes = agentee_core::tie::plane_nets(layout);
            let wanted = agentee_core::route::wanted_nets(layout, &opts.nets)
                .into_iter()
                .filter(|n| !planes.contains(n))
                .collect::<Vec<_>>();
            removed_tracks = layout.tracks.iter().filter(|t| wanted.contains(&t.net)).count();
            removed_vias = layout.vias.iter().filter(|v| wanted.contains(&v.net)).count();
            let gone = |net: &str| match layout.nets.iter().position(|n| n.name == net) {
                Some(n) => wanted.contains(&n),
                None => opts.nets.iter().any(|g| agentee_core::layout::glob(g, net)),
            };
            let path = &entry.path;
            let read =
                || std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()));
            let before = read()?;
            let bare = without_copper(&before, gone)?;
            let inputs = p.layout_inputs(i)?;
            let open = inputs.resolve(&bare)?.item;
            let result = agentee_layout::autoroute::route(&open, &board.item, opts)?;
            let after = bare + &route_text(&header, &result);
            let routed = inputs.resolve(&after)?.item;
            worse = layout
                .nets
                .iter()
                .zip(&routed.nets)
                .filter(|(was, is)| is.unrouted > was.unrouted)
                .map(|(was, is)| {
                    json!({ "net": is.name, "open_before": was.unrouted, "open_after": is.unrouted })
                })
                .collect();
            refused = !worse.is_empty() && old == OldCopper::Replace;
            if write && !refused && after != before {
                if read()? != before {
                    return Err(format!(
                        "{} changed while its nets were routed; nothing is written",
                        path.display()
                    ));
                }
                std::fs::write(path, &after).map_err(|e| format!("{}: {e}", path.display()))?;
            }
            actual_written = write && !refused && after != before;
            result
        }
    };
    let mut report = json!({
        "layout": entry.name,
        "written": actual_written,
        "removed_tracks": removed_tracks,
        "removed_vias": removed_vias,
        "connections": result.connections,
        "routed": result.routed,
        "tracks": result.tracks.len(),
        "vias": result.vias.len(),
        "failed": result.failed,
        "worse": worse,
    });
    if refused {
        report["not_written"] = json!(
            "the nets in `worse` would have more open connections than before; `--allow-worse` (MCP `allow_worse`) writes it anyway"
        );
    }
    Ok(report)
}

pub fn tie(p: &Project, name: &str, nets: &[String], write: bool) -> Result<Value, String> {
    let i = layout_index(p, name)?;
    let entry = &p.layouts[i];
    let board = p.boards.iter().find(|b| b.name == entry.item.board).ok_or("board is missing")?;
    let r = agentee_core::tie::tie(&entry.item, &board.item, nets)?;
    if write {
        let routed = agentee_core::route::RouteResult {
            tracks: r.tracks.clone(),
            vias: r.vias.clone(),
            ..Default::default()
        };
        append_route(&entry.path, "agentee tie", &routed)?;
    }
    Ok(json!({
        "layout": entry.name,
        "written": write,
        "tied": r.tied,
        "already": r.already,
        "vias": r.vias.len(),
        "failed": r.failed,
    }))
}

fn append_route(
    path: &Path,
    header: &str,
    result: &agentee_core::route::RouteResult,
) -> Result<(), String> {
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    std::io::Write::write_all(&mut file, route_text(header, result).as_bytes())
        .map_err(|e| e.to_string())
}

fn route_text(header: &str, result: &agentee_core::route::RouteResult) -> String {
    if result.tracks.is_empty() && result.vias.is_empty() {
        return String::new();
    }
    let f = |v: f64| {
        let s = format!("{:.4}", v);
        let s = s.trim_end_matches('0');
        if s.ends_with('.') { format!("{s}0") } else { s.to_string() }
    };
    let pt = |q: [f64; 2]| format!("[{}, {}]", f(q[0]), f(q[1]));
    let mut text = format!("\n# {header}\n");
    for t in &result.tracks {
        let pts: Vec<String> = t.points.iter().map(|q| pt(*q)).collect();
        let width = t.width.map(|w| format!("width = {}\n", f(w))).unwrap_or_default();
        text += &format!(
            "\n[[tracks]]\nnet = \"{}\"\nlayer = \"{}\"\n{width}points = [{}]\n",
            t.net,
            t.layer,
            pts.join(", ")
        );
    }
    for v in &result.vias {
        text +=
            &format!("\n[[vias]]\nnet = \"{}\"\nat = {}\nvia = \"{}\"\n", v.net, pt(v.at), v.via);
    }
    text
}

pub fn tune(
    p: &Project,
    name: &str,
    opts: &agentee_core::tune::TuneOptions,
    write: bool,
) -> Result<Value, String> {
    let r = find_as(p, &["pcb"], name)?;
    let ItemRef::Layout(i) = r else {
        return Err(format!("`{name}` is not a layout"));
    };
    let entry = &p.layouts[i];
    let board = p.boards.iter().find(|b| b.name == entry.item.board).ok_or("board is missing")?;
    let result = agentee_core::tune::tune(&entry.item, &board.item, opts)?;
    if write && !result.edits.is_empty() {
        let path = &entry.path;
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
        let tracks = doc
            .get_mut("tracks")
            .and_then(|v| v.as_array_of_tables_mut())
            .ok_or("the layout has no [[tracks]]")?;
        let round = |v: f64| (v * 1e4).round() / 1e4;
        for e in &result.edits {
            let t = tracks.get_mut(e.track).ok_or("track index out of range")?;
            let mut arr = toml_edit::Array::new();
            for q in &e.points {
                let mut pt = toml_edit::Array::new();
                pt.push(round(q[0]));
                pt.push(round(q[1]));
                arr.push(pt);
            }
            t["points"] = toml_edit::value(arr);
        }
        std::fs::write(path, doc.to_string()).map_err(|e| e.to_string())?;
    }
    Ok(json!({
        "layout": entry.name,
        "written": write,
        "tuned": result.tuned,
        "failed": result.failed,
        "over": result.over,
        "tracks_changed": result.edits.len(),
    }))
}

pub fn neck(
    root: &Path,
    name: &str,
    opts: &agentee_core::neck::NeckOptions,
    write: bool,
) -> Result<Value, String> {
    let mut p = agentee_core::layout::without_fills(|| load(root))?;
    let r = find_as(&p, &["pcb"], name)?;
    let ItemRef::Layout(i) = r else {
        return Err(format!("`{name}` is not a layout"));
    };
    let entry = &p.layouts[i];
    let board = p.boards.iter().find(|b| b.name == entry.item.board).ok_or("board is missing")?;
    let result = agentee_core::neck::neck(&entry.item, &board.item, opts)?;
    let layout_name = entry.name.clone();
    let path = entry.path.clone();
    let has_zones = !entry.item.zones.is_empty();
    let mut fills = Value::Null;
    if write && !result.edits.is_empty() {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
        let tracks = doc
            .get_mut("tracks")
            .and_then(|v| v.as_array_of_tables_mut())
            .ok_or("the layout has no [[tracks]]")?;
        let round = |v: f64| (v * 1e6).round() / 1e6;
        let points = |pts: &[[f64; 2]]| {
            let mut arr = toml_edit::Array::new();
            for q in pts {
                let mut pt = toml_edit::Array::new();
                pt.push(round(q[0]));
                pt.push(round(q[1]));
                arr.push(pt);
            }
            toml_edit::value(arr)
        };
        let mut added = Vec::new();
        for e in &result.edits {
            let t = tracks.get_mut(e.track).ok_or("track index out of range")?;
            t["points"] = points(&e.points);
            for n in &e.necks {
                let mut neck = toml_edit::Table::new();
                for key in ["net", "layer"] {
                    if let Some(v) = t.get(key) {
                        neck[key] = v.clone();
                    }
                }
                neck["width"] = toml_edit::value(round(n.width));
                neck["points"] = points(&n.points);
                added.push(neck);
            }
        }
        for neck in added {
            tracks.push(neck);
        }
        let mut text = doc.to_string();
        if has_zones {
            p.relayout(i, &text)?;
            let (filled, report) = with_fills(&text, &p.layouts[i].item, Some(&path))?;
            text = filled;
            fills = report["fills"].clone();
        }
        std::fs::write(&path, text).map_err(|e| e.to_string())?;
    }
    Ok(json!({
        "layout": layout_name,
        "written": write,
        "necked": result.necked,
        "failed": result.failed,
        "tracks_changed": result.edits.len(),
        "tracks_added": result.edits.iter().map(|e| e.necks.len()).sum::<usize>(),
        "fills": fills,
    }))
}

pub fn silk(root: &std::path::Path, name: &str, hide: bool, write: bool) -> Result<Value, String> {
    let mut moved: std::collections::BTreeMap<String, usize> = Default::default();
    let mut hidden: Vec<String> = Vec::new();
    let mut left: Vec<String> = Vec::new();
    for pass in 0..8 {
        let p = load(root)?;
        let r = find_as(&p, &["pcb"], name)?;
        let ItemRef::Layout(i) = r else {
            return Err(format!("`{name}` is not a layout"));
        };
        let entry = &p.layouts[i];
        let fixes = &entry.item.label_fixes;
        left = fixes.iter().map(|f| f.reference.clone()).collect();
        if fixes.is_empty() || !write {
            if !write {
                return Ok(json!({ "layout": entry.name, "written": false, "fixes": fixes }));
            }
            break;
        }
        let path = &entry.path;
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
        let parts = doc
            .get_mut("footprints")
            .and_then(|v| v.as_array_of_tables_mut())
            .ok_or("the layout has no [[footprints]]")?;
        let mut changed = 0;
        for f in fixes {
            let Some(t) = parts
                .iter_mut()
                .find(|t| t.get("ref").and_then(|v| v.as_str()) == Some(f.reference.as_str()))
            else {
                continue;
            };
            let tries = moved.entry(f.reference.clone()).or_default();
            *tries += 1;
            let mut label =
                t.get("label").and_then(|v| v.as_inline_table()).cloned().unwrap_or_default();
            match f.at {
                Some(at) if *tries <= 3 => {
                    let mut pt = toml_edit::Array::new();
                    pt.push((at[0] * 100.0).round() / 100.0);
                    pt.push((at[1] * 100.0).round() / 100.0);
                    label.insert("at", pt.into());
                    if f.rotation != 0.0 {
                        label.insert("rotation", f.rotation.into());
                    } else {
                        label.remove("rotation");
                    }
                }
                _ if hide => {
                    label.insert("hide", true.into());
                    hidden.push(f.reference.clone());
                }
                _ => continue,
            }
            t["label"] = toml_edit::value(label);
            changed += 1;
        }
        std::fs::write(path, doc.to_string()).map_err(|e| e.to_string())?;
        if changed == 0 || pass == 7 {
            break;
        }
    }
    hidden.sort();
    hidden.dedup();
    Ok(json!({
        "layout": name,
        "written": true,
        "moved": moved.keys().filter(|k| !hidden.contains(k)).collect::<Vec<_>>(),
        "hidden": hidden,
        "still_failing": left,
    }))
}

pub struct TestpointOptions {
    pub nets: Vec<String>,
    pub side: Option<String>,
    pub pitch: f64,
    pub write: bool,
}

fn layout_index(p: &Project, name: &str) -> Result<usize, String> {
    match find_as(p, &["pcb"], name)? {
        ItemRef::Layout(i) => Ok(i),
        _ => Err(format!("`{name}` is not a layout")),
    }
}

fn design_sheets(p: &Project, root: &str) -> Result<Vec<PathBuf>, String> {
    let mut names = vec![root.to_string()];
    let mut k = 0;
    while k < names.len() {
        for e in &p.schematics {
            if e.item.parent.as_deref() == Some(names[k].as_str()) && !names.contains(&e.name) {
                names.push(e.name.clone());
            }
        }
        k += 1;
    }
    names.iter().map(|n| p.schematic(Some(n)).map(|e| e.path.clone())).collect()
}

fn edit_toml(path: &Path) -> Result<toml_edit::DocumentMut, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.parse().map_err(|e| format!("{}: {e}", path.display()))
}

fn add_to_sheet(path: &Path, reference: &str, net: &str) -> Result<bool, String> {
    let mut doc = edit_toml(path)?;
    let Some(nets) = doc.get_mut("nets").and_then(|v| v.as_array_of_tables_mut()) else {
        return Ok(false);
    };
    let Some(entry) = nets.iter_mut().find(|t| t.get("name").and_then(|v| v.as_str()) == Some(net))
    else {
        return Ok(false);
    };
    let Some(pins) = entry.get_mut("pins").and_then(|v| v.as_array_mut()) else {
        return Ok(false);
    };
    pins.push(format!("{reference}.1"));
    let at = |t: &toml_edit::Table| -> Option<(f64, f64)> {
        let a = t.get("at")?.as_array()?;
        let n = |v: &toml_edit::Value| v.as_float().or_else(|| v.as_integer().map(|i| i as f64));
        Some((n(a.get(0)?)?, n(a.get(1)?)?))
    };
    let parts = doc.get("parts").and_then(|v| v.as_array_of_tables());
    let is_tp = |t: &toml_edit::Table| {
        t.get("symbol").and_then(|v| v.as_str()) == Some(agentee_core::testpoint::SYMBOL)
    };
    let placed: Vec<(f64, f64)> =
        parts.map(|a| a.iter().filter_map(at).collect()).unwrap_or_default();
    let others: Vec<(f64, f64)> =
        parts.map(|a| a.iter().filter(|t| !is_tp(t)).filter_map(at).collect()).unwrap_or_default();
    let x = others.iter().map(|p| p.0).fold(0.0, f64::max) + 12.7;
    let x = (x / 2.54).ceil() * 2.54;
    let top = others.iter().map(|p| p.1).fold(f64::MAX, f64::min);
    let top = if top == f64::MAX { 20.32 } else { (top / 2.54).round() * 2.54 };
    let y = (0..)
        .map(|k| top + k as f64 * 7.62)
        .find(|y| !placed.iter().any(|p| (p.0 - x).abs() < 2.54 && (p.1 - y).abs() < 5.08))
        .unwrap_or(top);
    let mut part = toml_edit::Table::new();
    part["ref"] = toml_edit::value(reference);
    part["symbol"] = toml_edit::value(agentee_core::testpoint::SYMBOL);
    part["value"] = toml_edit::value("TP");
    part["footprint"] = toml_edit::value(agentee_core::testpoint::PAD_FOOTPRINT);
    let mut pt = toml_edit::Array::new();
    pt.push((x * 100.0).round() / 100.0);
    pt.push((y * 100.0).round() / 100.0);
    part["at"] = toml_edit::value(pt);
    match doc.get_mut("parts").and_then(|v| v.as_array_of_tables_mut()) {
        Some(a) => a.push(part),
        None => {
            let mut a = toml_edit::ArrayOfTables::new();
            a.push(part);
            doc["parts"] = toml_edit::Item::ArrayOfTables(a);
        }
    }
    std::fs::write(path, doc.to_string()).map_err(|e| e.to_string())?;
    Ok(true)
}

fn ensure_library(root: &Path, p: &Project) -> Result<Vec<String>, String> {
    use agentee_core::testpoint as tp;
    let mut written = Vec::new();
    if !p.footprints.iter().any(|f| f.item.name == tp::PAD_FOOTPRINT) {
        let path = root.join("footprints").join(format!("{}.fp.toml", tp::PAD_FOOTPRINT));
        std::fs::create_dir_all(root.join("footprints")).map_err(|e| e.to_string())?;
        std::fs::write(&path, tp::PAD_FOOTPRINT_TOML).map_err(|e| e.to_string())?;
        written.push(path.display().to_string());
    }
    if !p.symbols.iter().any(|s| s.item.name == tp::SYMBOL) {
        let path = root.join("symbols").join(format!("{}.sym.toml", tp::SYMBOL));
        std::fs::create_dir_all(root.join("symbols")).map_err(|e| e.to_string())?;
        std::fs::write(&path, tp::SYMBOL_TOML).map_err(|e| e.to_string())?;
        written.push(path.display().to_string());
    }
    Ok(written)
}

type Placed = (String, String, [f64; 2], Option<String>, Option<[f64; 2]>, bool);

fn unjoined(layout: &agentee_core::layout::Layout, placed: &[Placed]) -> Vec<String> {
    placed
        .iter()
        .filter(|(r, ..)| {
            let pads = layout.parts.iter().filter(|q| q.reference == *r).flat_map(|q| &q.pads);
            pads.into_iter().any(|x| {
                let c = agentee_core::testpoint::pad_center(x);
                layout.ratsnest.iter().any(|(a, b, n)| {
                    Some(*n) == x.net
                        && (agentee_core::geom::dist(*a, c) < 1e-3
                            || agentee_core::geom::dist(*b, c) < 1e-3)
                })
            })
        })
        .map(|(r, ..)| r.clone())
        .collect()
}

fn drop_testpoints(layout: &Path, dropped: &[Placed]) -> Result<(), String> {
    let point = |v: &toml_edit::Value| -> Option<[f64; 2]> {
        let a = v.as_array()?;
        let n = |v: &toml_edit::Value| v.as_float().or_else(|| v.as_integer().map(|i| i as f64));
        Some([n(a.get(0)?)?, n(a.get(1)?)?])
    };
    let same = |a: Option<[f64; 2]>, b: [f64; 2]| {
        a.is_some_and(|a| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3)
    };
    let text = |t: &toml_edit::Table, k: &str| t.get(k).and_then(|v| v.as_str()).map(String::from);
    let mut doc = edit_toml(layout)?;
    if let Some(a) = doc.get_mut("footprints").and_then(|v| v.as_array_of_tables_mut()) {
        a.retain(|t| !dropped.iter().any(|(r, ..)| text(t, "ref").as_deref() == Some(r)));
    }
    if let Some(a) = doc.get_mut("tracks").and_then(|v| v.as_array_of_tables_mut()) {
        a.retain(|t| {
            let pts: Vec<Option<[f64; 2]>> = t
                .get("points")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().map(point).collect())
                .unwrap_or_default();
            !dropped.iter().any(|(_, net, at, _, stub, _)| {
                text(t, "net").as_deref() == Some(net)
                    && pts.len() == 2
                    && same(pts[0], *at)
                    && stub.is_some_and(|v| same(pts[1], v))
            })
        });
    }
    if let Some(a) = doc.get_mut("vias").and_then(|v| v.as_array_of_tables_mut()) {
        a.retain(|t| {
            let at = t.get("at").and_then(|v| v.as_value()).and_then(point);
            !dropped.iter().any(|(_, net, _, _, stub, via)| {
                *via && text(t, "net").as_deref() == Some(net) && stub.is_some_and(|v| same(at, v))
            })
        });
    }
    std::fs::write(layout, doc.to_string()).map_err(|e| e.to_string())?;
    let mut sheets: Vec<&String> = dropped.iter().filter_map(|d| d.3.as_ref()).collect();
    sheets.sort();
    sheets.dedup();
    for sheet in sheets {
        let path = Path::new(sheet);
        let mut doc = edit_toml(path)?;
        let gone: Vec<&str> =
            dropped.iter().filter(|d| d.3.as_ref() == Some(sheet)).map(|d| d.0.as_str()).collect();
        if let Some(a) = doc.get_mut("parts").and_then(|v| v.as_array_of_tables_mut()) {
            a.retain(|t| !gone.iter().any(|r| text(t, "ref").as_deref() == Some(*r)));
        }
        if let Some(a) = doc.get_mut("nets").and_then(|v| v.as_array_of_tables_mut()) {
            for t in a.iter_mut() {
                if let Some(pins) = t.get_mut("pins").and_then(|v| v.as_array_mut()) {
                    pins.retain(|p| {
                        !gone.iter().any(|r| p.as_str() == Some(format!("{r}.1").as_str()))
                    });
                }
            }
        }
        std::fs::write(path, doc.to_string()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn testpoints(root: &Path, name: &str, o: &TestpointOptions) -> Result<Value, String> {
    use agentee_core::layout::without_fills;
    use agentee_core::testpoint as tp;
    let p = without_fills(|| load(root))?;
    let i = layout_index(&p, name)?;
    let entry = &p.layouts[i];
    let layout = &entry.item;
    let had_fills = layout.fill_keys.iter().any(|k| k.stored || k.stale);
    let board = &p.boards.iter().find(|b| b.name == layout.board).ok_or("board is missing")?.item;
    let mut spec = layout.test.clone();
    if let Some(side) = &o.side {
        let mut d = agentee_core::diag::Diags::new("test");
        let file = tp::TestFile { side: Some(side.clone()), ..Default::default() };
        spec.side = file.resolve(&mut d).side;
        if !d.list.is_empty() {
            return Err(format!("side `{side}` is not F or B"));
        }
    }
    if !o.nets.is_empty() {
        spec.nets = o.nets.clone();
    }
    let mut targets = Vec::new();
    let mut have = Vec::new();
    let mut exempt = Vec::new();
    for (ni, net) in layout.nets.iter().enumerate() {
        if !tp::wanted(&spec, board, net)
            || !layout.parts.iter().any(|p| p.pads.iter().any(|q| q.net == Some(ni)))
        {
            continue;
        }
        if tp::has_access(&spec, &layout.parts, &layout.vias, ni) {
            have.push(net.name.clone());
        } else if let Some(why) = tp::exempt(board, &layout.pairs, ni, net) {
            exempt.push(format!("{} ({why})", net.name));
        } else {
            targets.push(ni);
        }
    }
    let spots = tp::place(layout, board, &spec, &targets, o.pitch);
    let mut used: Vec<u32> = p
        .schematics
        .iter()
        .flat_map(|s| s.item.parts.iter())
        .filter_map(|q| q.reference.strip_prefix("TP").and_then(|n| n.parse().ok()))
        .collect();
    let mut next = || {
        let n = (1..).find(|n| !used.contains(n)).unwrap_or(1);
        used.push(n);
        format!("TP{n}")
    };
    let sheets = design_sheets(&p, &layout.schematic)?;
    let mut placed = Vec::new();
    let mut failed = Vec::new();
    for s in &spots {
        let net = layout.nets[s.net].name.clone();
        let Some(at) = s.at else {
            failed.push(
                json!({ "net": net, "reason": "no clear spot on the probe side near its copper" }),
            );
            continue;
        };
        let reference = next();
        let mut sheet = None;
        if o.write {
            for path in &sheets {
                if add_to_sheet(path, &reference, &net)? {
                    sheet = Some(path.display().to_string());
                    break;
                }
            }
            if sheet.is_none() {
                failed.push(json!({ "net": net, "reason": "no schematic sheet lists this net" }));
                continue;
            }
        }
        placed.push((reference, net, at, sheet, s.stub, s.via.is_some()));
    }
    let base = json!({
        "layout": entry.name,
        "side": spec.side,
        "already_probed": have,
        "exempt": exempt,
    });
    let listed = |placed: &[Placed]| -> Vec<Value> {
        placed
            .iter()
            .map(|(r, n, a, s, stub, via)| {
                json!({ "ref": r, "net": n, "at": a, "sheet": s, "stub": stub, "via": via.then_some(stub) })
            })
            .collect()
    };
    if !o.write || placed.is_empty() {
        let mut out = base;
        out["written"] = json!(false);
        out["placed"] = json!(listed(&placed));
        out["failed"] = json!(failed);
        return Ok(out);
    }
    let library = ensure_library(entry.path.parent().unwrap_or(root), &p)?;
    let f = |v: f64| (v * 1e4).round() / 1e4;
    let mut text = format!("\n# agentee testpoints {}", o.nets.join(" ")).trim_end().to_string();
    text.push('\n');
    for (r, _, at, ..) in &placed {
        text += &format!("\n[[footprints]]\nref = \"{r}\"\nat = [{}, {}]\n", f(at[0]), f(at[1]));
        if spec.bottom() {
            text += "side = \"bottom\"\n";
        }
    }
    for (_, net, at, _, stub, via) in &placed {
        let Some(v) = stub else { continue };
        text += &format!(
            "\n[[tracks]]\nnet = \"{net}\"\nlayer = \"{}\"\npoints = [[{}, {}], [{}, {}]]\n",
            spec.copper(),
            f(at[0]),
            f(at[1]),
            f(v[0]),
            f(v[1])
        );
        if *via {
            text += &format!("\n[[vias]]\nnet = \"{net}\"\nat = [{}, {}]\n", f(v[0]), f(v[1]));
        }
    }
    let path = entry.path.clone();
    let layout_name = entry.name.clone();
    drop(p);
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    std::io::Write::write_all(&mut file, text.as_bytes()).map_err(|e| e.to_string())?;

    let mut p = load(root)?;
    let i = layout_index(&p, &layout_name)?;
    let mut layout = p.layouts[i].item.clone();
    let board = &p.boards.iter().find(|b| b.name == layout.board).ok_or("board is missing")?.item;
    let pads: Vec<(usize, Vec<Vec<[f64; 2]>>)> = layout
        .parts
        .iter()
        .filter(|q| placed.iter().any(|(r, ..)| *r == q.reference))
        .flat_map(|q| q.pads.iter().filter_map(|x| x.net.map(|n| (n, x.outlines.clone()))))
        .collect();
    let on_pad = |c: [f64; 2], n: usize| {
        pads.iter().any(|(pn, o)| {
            *pn == n
                && o.iter().any(|ring| {
                    agentee_core::geom::point_in_polygon(c, ring)
                        || agentee_core::drc::edge_distance(ring, c) < 1e-3
                })
        })
    };
    layout.ratsnest.retain(|(a, b, n)| on_pad(*a, *n) || on_pad(*b, *n));
    let route_nets: Vec<String> = {
        let mut v: Vec<String> =
            layout.ratsnest.iter().map(|(_, _, n)| layout.nets[*n].name.clone()).collect();
        v.sort();
        v.dedup();
        v
    };
    let routed = if route_nets.is_empty() {
        agentee_core::route::RouteResult::default()
    } else {
        let opts = agentee_core::route::RouteOptions { nets: route_nets, ..Default::default() };
        agentee_layout::autoroute::route(&layout, board, &opts)?
    };
    append_route(&path, "agentee testpoints routes", &routed)?;

    let mut labels: std::collections::BTreeMap<String, Value> = Default::default();
    let mut sheets_changed = false;
    let mut i = i;
    for pass in 0..2 {
        if sheets_changed {
            p = without_fills(|| load(root))?;
            i = layout_index(&p, &layout_name)?;
        } else {
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let carried = with_fills(&text, &p.layouts[i].item, None)?.0;
            without_fills(|| p.relayout(i, &carried))?;
        }
        let mut dropped_now = false;
        if pass == 0 {
            let unjoined = unjoined(&p.layouts[i].item, &placed);
            let (dropped, kept): (Vec<Placed>, Vec<Placed>) =
                placed.into_iter().partition(|(r, ..)| unjoined.contains(r));
            placed = kept;
            if !dropped.is_empty() {
                drop_testpoints(&path, &dropped)?;
                dropped_now = true;
                sheets_changed = true;
            }
            for (r, net, ..) in &dropped {
                failed.push(json!({ "net": net, "reason": format!("the router found no path from {r} to the net's copper, so it was taken out again") }));
            }
        }
        let fixes: Vec<_> = p.layouts[i]
            .item
            .label_fixes
            .iter()
            .filter(|f| placed.iter().any(|(r, ..)| *r == f.reference))
            .cloned()
            .collect();
        if !fixes.is_empty() {
            let mut doc = edit_toml(&path)?;
            if let Some(parts) = doc.get_mut("footprints").and_then(|v| v.as_array_of_tables_mut())
            {
                for fx in &fixes {
                    let Some(t) = parts.iter_mut().find(|t| {
                        t.get("ref").and_then(|v| v.as_str()) == Some(fx.reference.as_str())
                    }) else {
                        continue;
                    };
                    let mut label = toml_edit::InlineTable::new();
                    for key in ["text", "hide"] {
                        if let Some(v) = t
                            .get("label")
                            .and_then(|l| l.get(key))
                            .and_then(toml_edit::Item::as_value)
                        {
                            label.insert(key, v.clone());
                        }
                    }
                    match fx.at {
                        Some(at) if pass == 0 => {
                            let mut pt = toml_edit::Array::new();
                            pt.push((at[0] * 100.0).round() / 100.0);
                            pt.push((at[1] * 100.0).round() / 100.0);
                            label.insert("at", pt.into());
                            if fx.rotation != 0.0 {
                                label.insert("rotation", fx.rotation.into());
                            }
                            labels.insert(fx.reference.clone(), json!({ "moved": at }));
                        }
                        _ => {
                            label.insert("hide", true.into());
                            labels.insert(fx.reference.clone(), json!({ "hidden": true }));
                        }
                    }
                    t["label"] = toml_edit::value(label);
                }
                std::fs::write(&path, doc.to_string()).map_err(|e| e.to_string())?;
            }
        }
        if fixes.is_empty() && !dropped_now {
            break;
        }
    }
    let refilled = if had_fills {
        if sheets_changed {
            p = without_fills(|| load(root))?;
            i = layout_index(&p, &layout_name)?;
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        p.relayout(i, &text)?;
        let (out, report) = with_fills(&text, &p.layouts[i].item, Some(&path))?;
        std::fs::write(&path, out).map_err(|e| format!("{}: {e}", path.display()))?;
        Some(report)
    } else {
        None
    };
    let mut out = base;
    out["written"] = json!(true);
    out["placed"] = json!(listed(&placed));
    out["failed"] = json!(failed);
    out["library"] = json!(library);
    out["connections"] = json!(routed.connections);
    out["routed"] = json!(routed.routed);
    out["tracks"] = json!(routed.tracks.len());
    out["vias"] = json!(routed.vias.len());
    out["unrouted"] = json!(routed.failed);
    out["labels"] = json!(labels);
    out["fills"] = json!(refilled);
    Ok(out)
}

pub struct PlaceArgs {
    pub parts: Vec<String>,
    pub keep_placed: bool,
    pub side: String,
    pub seed: u64,
    pub write: bool,
}

struct Solved {
    path: std::path::PathBuf,
    text: String,
    layout: String,
    stale_copper: usize,
    load_ms: u128,
    solve_ms: u128,
    right: f64,
    r: agentee_core::place::PlaceResult,
}

fn solve_place(root: &Path, name: &str, a: &PlaceArgs) -> Result<Solved, String> {
    use agentee_core::place as pl;
    let sides = match a.side.to_ascii_uppercase().as_str() {
        "F" | "TOP" => pl::Sides::Top,
        "B" | "BOTTOM" => pl::Sides::Bottom,
        "BOTH" => pl::Sides::Both,
        other => return Err(format!("side `{other}` is not F, B or both")),
    };
    let started = std::time::Instant::now();
    let g = agentee_core::project::Project::load_geometry(root)
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let p = &g.project;
    let short = name.strip_prefix("pcb:").unwrap_or(name);
    let named: Vec<&(PathBuf, _)> =
        g.layouts.iter().filter(|(_, f)| f.name == name || f.name == short).collect();
    let unopened = p.unopened_as(Kind::Layout, short);
    let (path, file) = match named.as_slice() {
        [one] if unopened.is_empty() => *one,
        [] => {
            if let Some(why) = p.why_unopened(&format!("pcb:{short}")) {
                return Err(why);
            }
            let names: Vec<&str> = g.layouts.iter().map(|(_, f)| f.name.as_str()).collect();
            return Err(format!("no layout named `{name}`, there is {}", names.join(", ")));
        }
        many => {
            let files = many.iter().map(|(f, _)| f.as_path());
            return Err(agentee_core::project::shared(
                Kind::Layout,
                short,
                &p.root,
                files,
                &unopened,
            ));
        }
    };
    let mut d = agentee_core::diag::Diags::new(&file.name);
    let picked = (
        p.pick_board(file.board.as_deref(), &mut d),
        p.pick_schematic(file.schematic.as_deref(), &mut d),
    );
    let (Some(board), Some(sch)) = picked else {
        let why: Vec<String> = d.list.iter().map(|x| x.message.clone()).collect();
        return Err(format!("{}: {}", path.display(), why.join(", ")));
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut fast: Vec<String> = file.interfaces.iter().flat_map(|f| f.nets.clone()).collect();
    for pr in &file.pairs {
        fast.push(pr.p.clone());
        fast.push(pr.n.clone());
    }
    let heat = pl::thermal_heat(&g.sims, &file.name);
    let footprints: std::collections::HashMap<&str, &agentee_core::footprint::Footprint> =
        p.footprints.iter().map(|e| (e.name.as_str(), &e.item)).collect();
    let spec = file.place.clone().unwrap_or_default();
    let outline = board.outline.as_ref().map(|o| o.points()).unwrap_or_default();
    let cutouts: Vec<Vec<[f64; 2]>> = board.cutouts.iter().map(|c| c.points()).collect();
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let (graphics, artwork) = file.artwork_of(&dir, &mut d);
    let input = pl::PlaceInput {
        board,
        outline: &outline,
        cutouts: &cutouts,
        schematic: sch,
        footprints: &footprints,
        placements: &file.footprints,
        spec: &spec,
        fast_nets: fast,
        heat,
        silk: pl::board_silk(&graphics, &artwork),
        texts: pl::movable_texts(&graphics),
        tracks: &file.tracks,
        vias: &file.vias,
        budgets: pl::budgets(&file.interfaces),
        regions: pl::regions(&file.zones),
    };
    let opts = pl::PlaceOptions {
        parts: a.parts.clone(),
        keep_placed: a.keep_placed,
        sides,
        seed: a.seed,
        ..Default::default()
    };
    let load_ms = started.elapsed().as_millis();
    let r = pl::place(&input, &opts)?;
    let solve_ms = started.elapsed().as_millis() - load_ms;
    Ok(Solved {
        path: path.clone(),
        text,
        layout: file.name.clone(),
        stale_copper: file.tracks.len() + file.vias.len(),
        load_ms,
        solve_ms,
        right: outline.iter().map(|q| q[0]).fold(f64::MIN, f64::max),
        r,
    })
}

pub fn place(root: &Path, name: &str, a: &PlaceArgs) -> Result<Value, String> {
    let started = std::time::Instant::now();
    let Solved { path, text, layout: layout_name, stale_copper, load_ms, solve_ms, right, r } =
        solve_place(root, name, a)?;
    let mut out = json!({
        "layout": layout_name,
        "written": false,
        "placed": r.placements.len(),
        "kept": r.kept,
        "failed": r.failed,
        "edges": r.edges,
        "clusters": r.clusters,
        "hand_placement": r.before,
        "result": r.after,
        "annealing_moves_accepted": r.moves,
        "label_room": r.labels,
        "texts_moved": r.texts_moved,
        "texts_stuck": r.texts_stuck,
        "hot_spread": r.hot_spread,
        "load_ms": load_ms,
        "solve_ms": solve_ms,
    });
    if stale_copper > 0 {
        out["note"] = json!(format!(
            "{stale_copper} tracks and vias in the file were left alone and may no longer reach their pads"
        ));
    }
    let parked: Vec<&agentee_core::place::Placement> = r
        .placements
        .iter()
        .filter(|p| r.failed.contains(&p.reference) && p.at[0] > right)
        .collect();
    if !parked.is_empty() {
        let refs: Vec<&str> = parked.iter().map(|p| p.reference.as_str()).collect();
        out["left_off_board"] = json!(
            parked.iter().map(|p| json!({ "ref": p.reference, "at": p.at })).collect::<Vec<_>>()
        );
        out["failed_note"] = json!(format!(
            "{} found no legal spot and sit right of the board; place them by hand or free room and run again",
            refs.join(", ")
        ));
    }
    if !a.write {
        out["placements"] = json!(r.placements);
        return Ok(out);
    }
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    agentee_layout::start::write_placements(&mut doc, &r.placements)?;
    agentee_layout::start::move_board_texts(&mut doc, &r.texts_moved);
    std::fs::write(&path, doc.to_string()).map_err(|e| format!("{}: {e}", path.display()))?;
    let p = load(root)?;
    let i = layout_index(&p, &layout_name)?;
    let layout = &p.layouts[i].item;
    let board = &p.boards.iter().find(|b| b.name == layout.board).ok_or("board is missing")?.item;
    let (moved, failing) = layout.settle_labels(board);
    if !moved.is_empty() {
        agentee_layout::start::write_labels(&mut doc, &moved)?;
        std::fs::write(&path, doc.to_string()).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    out["labels_moved"] = json!(moved.len());
    out["labels_failing"] = json!(failing);
    let fills = write_fills(&p, &layout_name)?;
    out["written"] = json!(true);
    out["fills"] = fills["fills"].clone();
    out["total_ms"] = json!(started.elapsed().as_millis());
    Ok(out)
}

pub struct StackupQuery<'a> {
    pub fab: Option<&'a str>,
    pub layers: Option<usize>,
    pub thickness_mm: Option<f64>,
    pub search: Option<&'a str>,
}

pub fn stackups(q: &StackupQuery) -> Vec<&'static agentee_core::stackups::StackupPreset> {
    let has =
        |hay: &str, needle: &str| hay.to_ascii_lowercase().contains(&needle.to_ascii_lowercase());
    agentee_core::stackups::stackup_presets()
        .iter()
        .filter(|p| q.fab.is_none_or(|f| p.fab.eq_ignore_ascii_case(f)))
        .filter(|p| q.layers.is_none_or(|n| p.copper_layers == n))
        .filter(|p| q.thickness_mm.is_none_or(|t| (p.thickness_mm - t).abs() <= 0.1 * t))
        .filter(|p| q.search.is_none_or(|s| has(&p.name, s) || has(&p.description, s)))
        .collect()
}

pub fn stackups_text(list: &[&agentee_core::stackups::StackupPreset]) -> String {
    let w = list.iter().map(|p| p.name.len()).max().unwrap_or(0);
    let mut t: String = list
        .iter()
        .map(|p| format!("{:w$}  {:.2} mm  {}\n", p.name, p.thickness_mm, p.description))
        .collect();
    t.push_str(&format!("{} presets\n", list.len()));
    t
}

pub fn stackup(name: &str) -> Result<Value, String> {
    let p = agentee_core::stackups::find_stackup_preset(name).ok_or_else(|| {
        format!(
            "no stackup preset `{name}`, close: {}",
            agentee_core::stackups::suggest_stackup_presets(name, 5).join(", ")
        )
    })?;
    let mut v = serde_json::to_value(p).unwrap_or_default();
    v["layers"] = serde_json::to_value(&p.layers).unwrap_or_default();
    Ok(v)
}

pub struct LayoutArgs {
    pub progress: bool,
    pub from: Option<String>,
    pub to: Option<String>,
    pub only: Option<String>,
    pub write: bool,
    pub search: Option<agentee_layout::search::Ask>,
}

pub fn layout_engine(root: &Path, name: &str, a: &LayoutArgs) -> Result<Value, String> {
    let p = load(root)?;
    let i = layout_index(&p, name)?;
    let path = p.layouts[i].path.clone();
    let inputs = p.layout_inputs(i)?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (text, seeded) = seed_unplaced(root, name, &p, i, a, text)?;
    agentee_layout::negotiate::show_progress(a.progress);
    let started = std::time::Instant::now();
    let progress = |e: agentee_layout::Event| {
        let at = started.elapsed().as_secs_f64();
        match e {
            agentee_layout::Event::Start(stage) => eprintln!("{at:7.1} s  {stage} ..."),
            agentee_layout::Event::Done(r) => eprintln!(
                "{at:7.1} s  {} done in {:.1} s{}",
                r.phase,
                r.ms as f64 / 1000.0,
                r.notes.first().map(|n| format!(": {n}")).unwrap_or_default()
            ),
        }
    };
    let run = agentee_layout::Run {
        from: a.from.clone(),
        to: a.to.clone(),
        only: a.only.clone(),
        watch: a.progress.then_some(&progress as &dyn Fn(agentee_layout::Event)),
        stop: None,
    };
    let searched = a
        .search
        .as_ref()
        .map(|ask| agentee_layout::search::search(&inputs, &text, &run, ask))
        .transpose()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let r = match &searched {
        Some(s) => s.run.clone(),
        None => agentee_layout::run_text(&inputs, &text, &run)
            .map_err(|e| format!("{}: {e}", path.display()))?,
    };
    if a.write && (seeded.is_some() || r.text != text) {
        std::fs::write(&path, &r.text).map_err(|e| e.to_string())?;
    }
    let mut v = serde_json::to_value(&r).unwrap_or_default();
    if let Some(parts) = seeded {
        v["placed_first"] = json!(parts);
    }
    v["unrouted"] = json!(agentee_layout::unrouted(&inputs, &r.text)?);
    v["score_table"] = json!(r.score.table());
    v["time_table"] = json!(r.time.table());
    if let Some(s) = searched {
        v["search_table"] = json!(s.table());
        v["search"] = serde_json::to_value(&s).unwrap_or_default();
    }
    Ok(v)
}

fn place_stage_runs(engine: &agentee_core::engine::EngineFile, a: &LayoutArgs) -> bool {
    let stages = engine.phases();
    let at = |n: &Option<String>| {
        n.as_deref()
            .and_then(agentee_core::engine::stage_of)
            .and_then(|s| stages.iter().position(|x| x == s))
    };
    let Some(place) = stages.iter().position(|s| s == "place") else { return false };
    if a.only.is_some() {
        return at(&a.only) == Some(place);
    }
    at(&a.from).is_none_or(|f| f <= place) && at(&a.to).is_none_or(|t| t >= place)
}

fn seed_unplaced(
    root: &Path,
    name: &str,
    p: &agentee_core::project::Project,
    i: usize,
    a: &LayoutArgs,
    text: String,
) -> Result<(String, Option<Vec<String>>), String> {
    let layout = &p.layouts[i].item;
    if !place_stage_runs(&layout.engine, a) {
        return Ok((text, None));
    }
    let Some(sch) = p.schematics.iter().find(|s| s.name == layout.schematic) else {
        return Ok((text, None));
    };
    let unplaced: Vec<String> = sch
        .item
        .parts
        .iter()
        .filter(|q| q.footprint.is_some())
        .map(|q| q.reference.clone())
        .filter(|r| !layout.parts.iter().any(|q| &q.reference == r))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    if unplaced.is_empty() {
        return Ok((text, None));
    }
    let seed = layout.engine.place.as_ref().and_then(|q| q.seed).unwrap_or(1);
    let args = PlaceArgs {
        parts: unplaced.clone(),
        keep_placed: true,
        side: "F".into(),
        seed,
        write: false,
    };
    let solved = solve_place(root, name, &args)?;
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    agentee_layout::start::write_placements(&mut doc, &solved.r.placements)?;
    Ok((doc.to_string(), Some(unplaced)))
}

pub struct FitArgs {
    pub ask: agentee_layout::fit::Ask,
    pub write: bool,
}

pub fn fit(root: &Path, name: &str, a: &FitArgs) -> Result<Value, String> {
    let p = load(root)?;
    let i = layout_index(&p, name)?;
    let path = p.layouts[i].path.clone();
    let inputs = p.layout_inputs(i)?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let r = agentee_layout::fit::fit(&inputs, &text, &a.ask)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut v = serde_json::to_value(&r).unwrap_or_default();
    v["table"] = json!(r.table());
    if a.write
        && let Some(best) = r.best_trial()
    {
        let board = &p.layouts[i].item.board;
        let entry = p.boards.iter().find(|b| &b.name == board).ok_or("board is missing")?;
        let src = std::fs::read_to_string(&entry.path)
            .map_err(|e| format!("{}: {e}", entry.path.display()))?;
        let mut doc: toml_edit::DocumentMut = src.parse().map_err(|e| format!("{e}"))?;
        let outline = doc
            .get_mut("outline")
            .and_then(|o| o.as_table_like_mut())
            .filter(|o| o.get("size").is_some())
            .ok_or("only a board with an [outline] size can be resized, edit the points by hand")?;
        let mut size = toml_edit::Array::new();
        size.push(best.width);
        size.push(best.height);
        outline.insert("size", toml_edit::value(size));
        std::fs::write(&entry.path, doc.to_string())
            .map_err(|e| format!("{}: {e}", entry.path.display()))?;
        let bare = agentee_layout::start::reset(
            &text,
            &agentee_layout::start::Reset { routing: true, ..Default::default() },
        )?;
        let placed = agentee_layout::write_moves(&bare, &best.moves)?;
        std::fs::write(&path, placed).map_err(|e| format!("{}: {e}", path.display()))?;
        silk(root, name, false, true)?;
        v["written"] = json!([entry.path.display().to_string(), path.display().to_string()]);
    }
    Ok(v)
}

pub fn pinswap(
    root: &Path,
    name: &str,
    part: &str,
    seed: u64,
    write: bool,
) -> Result<Value, String> {
    let p = load(root)?;
    let i = layout_index(&p, name)?;
    let entry = &p.layouts[i];
    let layout = &entry.item;
    let board = &p.boards.iter().find(|b| b.name == layout.board).ok_or("board is missing")?.item;
    let sch = &p
        .schematics
        .iter()
        .find(|s| s.name == layout.schematic)
        .ok_or("the layout's schematic is missing")?
        .item;
    let text = std::fs::read_to_string(&entry.path)
        .map_err(|e| format!("{}: {e}", entry.path.display()))?;
    let file: agentee_core::layout::LayoutFile = agentee_core::project::parse(&text)
        .map_err(|(at, m)| format!("{}: {at}: {m}", entry.path.display()))?;
    let r = agentee_layout::pinswap::run(layout, board, sch, &file, part, seed)?;
    let mut v = serde_json::to_value(&r).unwrap_or_default();
    if write && !r.swaps.is_empty() {
        let mut edited = Vec::new();
        for s in &p.schematics {
            let at = |e: String| format!("{}: {e}", s.path.display());
            let src = std::fs::read_to_string(&s.path).map_err(|e| at(e.to_string()))?;
            if let Some(out) =
                agentee_layout::pinswap::rewrite(&src, sch, part, &r.swaps).map_err(at)?
            {
                edited.push((&s.path, out));
            }
        }
        for (path, out) in &edited {
            std::fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        let written: Vec<_> = edited.iter().map(|(path, _)| path.display().to_string()).collect();
        v["written"] = json!(written);
    }
    Ok(v)
}

pub struct PartsQuery<'a> {
    pub boards: u32,
    pub alternatives: bool,
    pub distributors: &'a [String],
    pub farnell_store: Option<&'a str>,
    pub refs: &'a [String],
    pub config: Option<&'a Path>,
}

fn parts_schematic<'a>(
    p: &'a Project,
    name: &str,
) -> Result<&'a agentee_core::schematic::Schematic, String> {
    let r = find_as(p, &["pcb", "sch"], name)?;
    match r {
        ItemRef::Layout(i) => {
            let s = &p.layouts[i].item.schematic;
            Ok(&p
                .schematics
                .iter()
                .find(|e| &e.name == s)
                .ok_or("the layout's schematic is missing")?
                .item)
        }
        ItemRef::Schematic(i) => Ok(&p.schematics[i].item),
        _ => Err(format!("`{name}` is not a layout or schematic")),
    }
}

pub(crate) struct Distributors {
    mouser: Option<agentee_parts::mouser::Mouser>,
    farnell: Option<agentee_parts::farnell::Farnell>,
    digikey: Option<agentee_parts::digikey::DigiKey>,
}

impl Distributors {
    pub(crate) fn open(q: &PartsQuery) -> Result<Self, String> {
        use agentee_parts::digikey::{DigiKey, Locale};
        use agentee_parts::{farnell::Farnell, mouser::Mouser};
        let cfg = agentee_parts::config::load(q.config)?;
        let wants = |d: &str| {
            q.distributors.is_empty()
                || q.distributors.iter().any(|w| w.replace('-', "").eq_ignore_ascii_case(d))
        };
        let store = q.farnell_store.unwrap_or(cfg.farnell_store()).to_string();
        let currency = cfg.farnell.as_ref().and_then(|f| f.currency.as_deref());
        let d = Distributors {
            mouser: cfg.mouser_key().filter(|_| wants("mouser")).map(Mouser::new),
            farnell: cfg
                .farnell_key()
                .filter(|_| wants("farnell"))
                .map(|k| Farnell::new(k, &store, currency)),
            digikey: cfg.digikey_keys().filter(|_| wants("digikey")).map(|(id, secret)| {
                let c = cfg.digikey.as_ref();
                DigiKey::new(
                    id,
                    secret,
                    Locale {
                        site: c.and_then(|c| c.site.as_deref()),
                        language: c.and_then(|c| c.language.as_deref()),
                        currency: c.and_then(|c| c.currency.as_deref()),
                        sandbox: c.is_some_and(|c| c.sandbox),
                    },
                )
            }),
        };
        if d.mouser.is_none() && d.farnell.is_none() && d.digikey.is_none() {
            return Err(format!(
                "no distributor API key for {} in {}",
                if q.distributors.is_empty() {
                    "Mouser, Farnell or DigiKey".to_string()
                } else {
                    q.distributors.join(", ")
                },
                agentee_parts::config::default_path()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            ));
        }
        Ok(d)
    }

    pub(crate) fn list(&self) -> Vec<&dyn agentee_parts::Distributor> {
        let mut v: Vec<&dyn agentee_parts::Distributor> = Vec::new();
        if let Some(m) = &self.mouser {
            v.push(m);
        }
        if let Some(f) = &self.farnell {
            v.push(f);
        }
        if let Some(d) = &self.digikey {
            v.push(d);
        }
        v
    }
}

fn bom_lines(
    p: &Project,
    name: &str,
    q: &PartsQuery,
) -> Result<Vec<agentee_parts::BomLine>, String> {
    let mut lines = agentee_parts::bom(parts_schematic(p, name)?);
    if !q.refs.is_empty() {
        lines.retain(|l| l.refs.iter().any(|r| q.refs.iter().any(|w| w == r)));
    }
    Ok(lines)
}

pub fn parts(p: &Project, name: &str, q: &PartsQuery) -> Result<agentee_parts::Report, String> {
    let lines = bom_lines(p, name, q)?;
    let d = Distributors::open(q)?;
    let lib = crate::library::open(Some(&p.root));
    let opts = agentee_parts::Options {
        boards: q.boards.max(1),
        alternatives: q.alternatives,
        ..Default::default()
    };
    Ok(agentee_parts::report(&lines, &d.list(), &opts, &lib))
}

pub fn order(
    p: &Project,
    name: &str,
    q: &PartsQuery,
    spares: bool,
    dir: &Path,
) -> Result<Value, String> {
    use agentee_parts::order;
    let lines = bom_lines(p, name, q)?;
    let d = Distributors::open(q)?;
    let lib = crate::library::open(Some(&p.root));
    let sources = d.list();
    let (rows, errors) = order::plan(order::items(&lines, q.boards, spares, &lib), &sources);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let stem = name.rsplit(':').next().unwrap_or(name);
    let write = |file: String, text: String| -> Result<String, String> {
        let path = dir.join(&file);
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path.display().to_string())
    };
    let mut files = vec![write(format!("{stem}-order.csv"), order::order_sheet(&rows))?];
    let mut sites = serde_json::Map::new();
    for s in &sources {
        let site = s.name();
        files.push(write(
            format!("{stem}-{}.csv", site.to_lowercase()),
            order::site_sheet(&rows, site),
        )?);
        let mine: Vec<_> = rows.iter().filter(|r| r.source.as_deref() == Some(site)).collect();
        let total: f64 = mine.iter().filter_map(|r| r.picks.get(site)).map(|p| p.total).sum();
        sites.insert(
            site.to_string(),
            json!({ "order_top_lines": mine.len(), "total": (total * 100.0).round() / 100.0 }),
        );
    }
    let elsewhere: Vec<Value> = rows
        .iter()
        .filter(|r| r.source.is_none())
        .map(|r| json!({ "refs": r.item.refs.join(" "), "mpn": r.item.mpn, "source": r.elsewhere() }))
        .collect();
    Ok(json!({ "boards": q.boards.max(1), "files": files, "sites": sites, "elsewhere": elsewhere }))
}

pub fn parts_text(r: &agentee_parts::Report) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let refs = |v: &[String]| {
        if v.len() > 4 {
            format!("{} .. {} ({})", v[0], v[v.len() - 1], v.len())
        } else {
            v.join(" ")
        }
    };
    for l in &r.lines {
        let mpn = l.bom.mpn.as_deref().unwrap_or("no mpn");
        let _ = writeln!(s, "{}  {}  {}  x{}", refs(&l.bom.refs), l.bom.value, mpn, l.need);
        match &l.chosen {
            Some(c) => {
                let _ = writeln!(
                    s,
                    "  now      {:<8} {:<26} {:>6} @ {:.4} = {:.2} {}  ({} in stock)",
                    c.distributor, c.sku, c.buy, c.unit, c.total, c.currency, c.stock
                );
            }
            None => {
                let _ = writeln!(s, "  now      no stocked offer");
            }
        }
        if let Some(n) = &l.self_stock {
            let _ = writeln!(s, "  shelf    {n} in your own stock");
        }
        for a in &l.alternatives {
            let saves = a.saves.map(|v| format!(", saves {v:.2}")).unwrap_or_default();
            let _ = writeln!(
                s,
                "  cheaper  {:<8} {:<26} {:>6} @ {:.4} = {:.2} {}{}  {} {}, {}",
                a.part.distributor,
                a.part.sku,
                a.part.buy,
                a.part.unit,
                a.part.total,
                a.part.currency,
                saves,
                a.part.manufacturer,
                a.part.mpn,
                a.why
            );
        }
        for n in &l.notes {
            let _ = writeln!(s, "  note     {n}");
        }
    }
    let _ = writeln!(s);
    for (cur, t) in &r.totals {
        let _ = writeln!(
            s,
            "total {cur}: {:.2} as chosen, {:.2} with the cheaper picks ({} lines priced, {} boards)",
            t.chosen, t.cheapest, t.lines_priced, r.boards
        );
    }
    let calls: Vec<String> = r.calls.iter().map(|(k, v)| format!("{k} {v}")).collect();
    let _ = writeln!(s, "API calls: {}", calls.join(", "));
    for e in &r.errors {
        let _ = writeln!(s, "error: {e}");
    }
    s
}

pub fn bom_cost(
    p: &Project,
    name: &str,
    boards: &[u32],
    q: &PartsQuery,
) -> Result<agentee_parts::cost::BomCost, String> {
    let counts = agentee_parts::cost::counts(boards);
    let most = *counts.last().unwrap_or(&1);
    let r = parts(p, name, &PartsQuery { boards: most, alternatives: false, ..*q })?;
    Ok(agentee_parts::cost::of(name, &counts, &r))
}

pub struct AssembleArgs {
    pub built: Option<u32>,
    pub images: Option<PathBuf>,
    pub consume: bool,
    pub steps: Vec<usize>,
}

pub fn assemble(p: &Project, name: &str, a: &AssembleArgs) -> Result<Value, String> {
    use agentee_parts::assembly;
    let i = layout_index(p, name)?;
    let entry = &p.layouts[i];
    let layout = &entry.item;
    let sch = &p
        .schematics
        .iter()
        .find(|s| s.name == layout.schematic)
        .ok_or("the layout's schematic is missing")?
        .item;
    let lib = crate::library::open(Some(&p.root));
    let groups = assembly::groups(layout, sch, &lib);
    let mut images = Vec::new();
    if let Some(dir) = &a.images {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut b = agentee_core::graphic::Bounds::EMPTY;
        for q in &layout.outline {
            b.add(*q);
        }
        let m = 2.0;
        let region =
            (!b.is_empty()).then(|| [b.min[0] - m, b.min[1] - m, b.max[0] + m, b.max[1] + m]);
        let r = find(p, &format!("pcb:{}", entry.name))?;
        for g in &groups {
            let (show, hide) = match g.side {
                assembly::Side::Top => (
                    vec!["F.Fab", "F.SilkS", "Edge.Cuts"],
                    vec!["In1.Cu", "In2.Cu", "B.Cu", "B.SilkS", "B.Fab"],
                ),
                assembly::Side::Bottom => (
                    vec!["back", "B.Fab", "B.SilkS", "Edge.Cuts"],
                    vec!["F.Cu", "In1.Cu", "In2.Cu", "F.SilkS", "F.Fab"],
                ),
            };
            let opts = agentee_view::RenderOptions {
                width: 1400,
                height: 1000,
                panels: false,
                show: show.into_iter().map(String::from).collect(),
                hide: hide.into_iter().map(String::from).collect(),
                region,
                focus: g.refs.clone(),
                ..Default::default()
            };
            let png = agentee_view::render_png(p, r, &opts)?;
            let path = dir.join(format!("{:02}-{}.png", g.step, g.side.name()));
            std::fs::write(&path, png).map_err(|e| format!("{}: {e}", path.display()))?;
            images.push(path.display().to_string());
        }
    }
    let unplaced: Vec<String> = agentee_parts::bom(sch)
        .into_iter()
        .flat_map(|l| l.refs)
        .filter(|r| !layout.parts.iter().any(|q| &q.reference == r))
        .collect();
    let mut out = json!({
        "layout": entry.name,
        "groups": groups,
        "parts": groups.iter().map(|g| g.refs.len()).sum::<usize>(),
        "sheet": assembly::sheet(&groups),
    });
    if !images.is_empty() {
        out["images"] = json!(images);
    }
    if !unplaced.is_empty() {
        out["not_on_the_layout"] = json!(unplaced);
    }
    let missing: Vec<&str> = groups
        .iter()
        .filter(|g| g.library.is_none())
        .flat_map(|g| g.refs.iter().map(String::as_str))
        .collect();
    if let Some(boards) = a.built {
        out["built"] = json!(boards);
        out["used"] = json!(assembly::use_up(&groups, &lib, boards)?);
        if !missing.is_empty() {
            out["not_counted"] = json!(missing);
        }
    }
    if a.consume {
        let picked: Vec<usize> = (0..groups.len())
            .filter(|&k| a.steps.is_empty() || a.steps.contains(&groups[k].step))
            .collect();
        let shelf = assembly::shelf_save(&groups, &picked, &lib)?;
        out["consumed"] = json!(shelf.takes);
        if !shelf.skipped.is_empty() {
            out["skipped"] = json!(shelf.skipped);
        }
    }
    Ok(out)
}

pub fn assemble_text(v: &Value) -> String {
    let mut s = v["sheet"].as_str().unwrap_or_default().to_string();
    for u in v["used"].as_array().into_iter().flatten() {
        let short = u["short"].as_u64().unwrap_or(0);
        s += &format!(
            "{}: took {}, {} left{}\n",
            u["library"].as_str().unwrap_or_default(),
            u["took"],
            u["left"],
            if short > 0 { format!(", {short} short") } else { String::new() }
        );
    }
    for t in v["consumed"].as_array().into_iter().flatten() {
        let short = t["short"].as_u64().unwrap_or(0);
        s += &format!(
            "{}: {} -> {}{}\n",
            t["label"].as_str().unwrap_or_default(),
            t["before"],
            t["after"],
            if short > 0 { format!(", {short} short") } else { String::new() }
        );
    }
    for t in v["skipped"].as_array().into_iter().flatten() {
        s += &format!("{}: no own stock, skipped\n", t["label"].as_str().unwrap_or_default());
    }
    if let Some(n) = v["not_counted"].as_array().filter(|a| !a.is_empty()) {
        s += &format!(
            "not in the library, so not taken off stock: {}\n",
            n.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" ")
        );
    }
    if let Some(n) = v["not_on_the_layout"].as_array() {
        s += &format!(
            "on the schematic but not the layout: {}\n",
            n.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" ")
        );
    }
    for i in v["images"].as_array().into_iter().flatten() {
        s += &format!("{}\n", i.as_str().unwrap_or_default());
    }
    s
}

pub struct TestplanOutput {
    pub summary: Value,
    pub text: Option<String>,
}

pub fn testplan(
    root: &Path,
    name: &str,
    layout: Option<&str>,
    format: Option<&str>,
) -> Result<TestplanOutput, String> {
    use agentee_core::testplan as tp;
    let p = load(root)?;
    let entry = p.schematic(Some(name_in(&p, Kind::Schematic, name)))?;
    let plan = tp::plan_for(&p, entry, layout.map(|n| name_in(&p, Kind::Layout, n)))?;
    if plan.rows.is_empty() {
        return Err(format!("`{name}` has no test points (TP parts or TestPoint footprints)"));
    }
    let path = tp::path_for(&entry.path, &entry.name);
    std::fs::write(&path, plan.to_toml()?).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = match format {
        Some("md") => Some(plan.to_markdown()),
        Some("csv") => Some(plan.to_csv()),
        Some(other) => return Err(format!("format `{other}` is not md or csv")),
        None => None,
    };
    let summary = json!({
        "file": path,
        "summary": plan.summary,
        "points": plan.rows.len(),
        "unknown": plan.unknown(),
        "assumed": plan.assumed(),
    });
    Ok(TestplanOutput { summary, text })
}

pub fn testplan_measured(
    root: &Path,
    name: &str,
    measured: &Path,
) -> Result<agentee_core::testplan::Comparison, String> {
    use agentee_core::testplan as tp;
    let p = load(root)?;
    let entry = p.schematic(Some(name_in(&p, Kind::Schematic, name)))?;
    let path = tp::path_for(&entry.path, &entry.name);
    let src = std::fs::read_to_string(&path)
        .map_err(|e| format!("{}: {e}; run `agentee testplan {name}` first", path.display()))?;
    let plan = tp::Plan::parse(&src).map_err(|e| format!("{}: {e}", path.display()))?;
    let csv =
        std::fs::read_to_string(measured).map_err(|e| format!("{}: {e}", measured.display()))?;
    Ok(plan.compare(&tp::parse_measured(&csv)?))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_plan_end_marker_before_the_fills_survives_a_refill() {
        let text = "name = \"x\"\n\n# plan route\n[[tracks]]\nnet = \"A\"\nlayer = \"F.Cu\"\npoints = [[0, 0], [1, 0]]\n# end plan route\n\n[[fills]]\nzone = 0\nlayer = \"B.Cu\"\nhash = \"0\"\nrings = []\n";
        let doc: toml_edit::DocumentMut = text.parse().unwrap();
        assert_eq!(super::leading_comments(&doc), "# end plan route\n");
    }

    #[test]
    fn a_new_test_point_takes_a_free_spot_in_the_column() {
        let dir = std::env::temp_dir().join(format!("agentee-tp-sheet-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mcu.sch.toml");
        let tp = |r: &str, y: f64| {
            format!(
                "\n[[parts]]\nref = \"{r}\"\nsymbol = \"TestPoint\"\nvalue = \"TP\"\nat = [22.86, {y}]\n"
            )
        };
        let text = format!(
            "name = \"mcu\"\n\n[[parts]]\nref = \"R1\"\nsymbol = \"R\"\nvalue = \"1k\"\nat = [10.16, 10.16]\n{}{}\n[[nets]]\nname = \"A\"\npins = [\"R1.1\"]\n",
            tp("TP1", 10.16),
            tp("TP2", 25.4)
        );
        std::fs::write(&path, text).unwrap();
        assert!(super::add_to_sheet(&path, "TP3", "A").unwrap());
        assert!(super::add_to_sheet(&path, "TP4", "A").unwrap());
        let doc: toml_edit::DocumentMut = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        let at = |r: &str| {
            let t = doc["parts"]
                .as_array_of_tables()
                .unwrap()
                .iter()
                .find(|t| t["ref"].as_str() == Some(r))
                .unwrap();
            let a = t["at"].as_array().unwrap();
            [a.get(0).unwrap().as_float().unwrap(), a.get(1).unwrap().as_float().unwrap()]
        };
        assert_eq!(at("TP3"), [22.86, 17.78]);
        assert_eq!(at("TP4"), [22.86, 33.02]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
