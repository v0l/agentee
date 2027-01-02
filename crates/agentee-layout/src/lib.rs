pub mod access;
pub mod autoroute;
pub mod constraints;
pub mod detail;
pub mod doc;
pub mod escape;
pub mod finish;
pub mod fit;
pub mod flow;
pub mod global;
pub mod negotiate;
pub mod pinswap;
pub mod placement;
pub mod planes;
pub mod score;
pub mod search;
pub mod start;
pub mod tangle;
pub mod topo;

use agentee_core::board::Board;
use agentee_core::engine::{EngineFile, stage_of};
use agentee_core::geom::P;
use agentee_core::layout::{Layout, LayoutFile};
use agentee_core::route::{RoutedTrack, RoutedVia};
use agentee_core::schematic::Schematic;
use score::{Context, Score, Weights};
use serde::Serialize;

pub const ROUTE: &str = "route";
pub const PLANES: &str = "planes";
pub const PLACE: &str = "place";
pub const RETIRED_PLANS: &[&str] = &["detail", "escape", "tie", "global"];

#[derive(Clone)]
pub struct Model<'a> {
    pub board: &'a Board,
    pub schematic: &'a Schematic,
    pub layout: Layout,
    pub file: LayoutFile,
    pub keepouts: Vec<Vec<P>>,
    pub heat: Vec<(String, f64)>,
    pub constraints: Option<constraints::Groups>,
    pub placement: Option<placement::PlacePlan>,
    pub access: Option<access::AccessPlan>,
    pub planes: Option<planes::PlanesPlan>,
    pub global: Option<global::GlobalPlan>,
    pub detail: Option<detail::DetailPlan>,
    pub topo: Option<topo::TopoPlan>,
    pub hot: Vec<placement::Hot>,
    pub base: Option<std::sync::Arc<negotiate::Base>>,
    pub hist: Option<Vec<f32>>,
    pub warm: Option<negotiate::Warm>,
    pub pass: usize,
}

impl Model<'_> {
    pub fn ensure_base(&mut self, opts: &negotiate::Options) -> Result<(), String> {
        if self.base.is_none() {
            self.base =
                Some(std::sync::Arc::new(negotiate::Base::new(&self.layout, self.board, opts)?));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct PhaseReport {
    pub phase: String,
    pub ms: u128,
    pub reload_ms: u128,
    pub changed: bool,
    pub notes: Vec<String>,
    pub failed: Vec<String>,
    pub score: Option<Score>,
}

pub trait Phase {
    fn name(&self) -> &'static str;
    fn run(&self, model: &mut Model, cfg: &EngineFile) -> PhaseReport;
}

pub struct Config<'a> {
    pub engine: EngineFile,
    pub from: Option<String>,
    pub to: Option<String>,
    pub only: Option<String>,
    pub text: String,
    pub doc: doc::Doc,
    pub resolve: &'a dyn Fn(&LayoutFile) -> Layout,
    pub watch: Option<&'a dyn Fn(Event)>,
    pub stop: Option<&'a std::sync::atomic::AtomicBool>,
}

pub enum Event<'a> {
    Start(&'a str),
    Done(&'a PhaseReport),
}

pub struct Run<'a> {
    pub from: Option<String>,
    pub to: Option<String>,
    pub only: Option<String>,
    pub watch: Option<&'a dyn Fn(Event)>,
    pub stop: Option<&'a std::sync::atomic::AtomicBool>,
}

pub fn run_text(
    inputs: &agentee_core::project::LayoutInputs,
    text: &str,
    a: &Run,
) -> Result<RunReport, String> {
    let loaded = load(inputs, text)?;
    run_loaded(&loaded, a)
}

pub struct Loaded<'a> {
    pub inputs: &'a agentee_core::project::LayoutInputs,
    pub text: String,
    pub doc: doc::Doc,
    pub file: LayoutFile,
    pub layout: Layout,
    pub heat: Vec<(String, f64)>,
    footprints: std::collections::HashMap<&'a str, &'a agentee_core::footprint::Footprint>,
    dir: std::path::PathBuf,
}

fn resolve_file(
    inputs: &agentee_core::project::LayoutInputs,
    footprints: &std::collections::HashMap<&str, &agentee_core::footprint::Footprint>,
    dir: &std::path::Path,
    heat: &[(String, f64)],
    f: &LayoutFile,
) -> Layout {
    let cx = agentee_core::layout::Context {
        dir: dir.to_path_buf(),
        board: &inputs.board,
        schematic: &inputs.schematic,
        footprints: footprints.clone(),
        heat: heat.to_vec(),
    };
    let mut d = agentee_core::diag::Diags::new(&f.name);
    agentee_core::layout::without_checks(|| f.resolve(&cx, &mut d))
}

impl Loaded<'_> {
    pub fn resolve(&self, f: &LayoutFile) -> Layout {
        resolve_file(self.inputs, &self.footprints, &self.dir, &self.heat, f)
    }

    pub fn model(&self) -> Model<'_> {
        let keepouts: Vec<Vec<P>> = self
            .file
            .place
            .as_ref()
            .map(|s| s.keepouts.iter().map(|k| k.iter().map(|q| q.to_mm()).collect()).collect())
            .unwrap_or_default();
        Model {
            board: &self.inputs.board,
            schematic: &self.inputs.schematic,
            layout: self.layout.clone(),
            file: self.file.clone(),
            keepouts,
            heat: self.heat.clone(),
            constraints: None,
            placement: None,
            access: None,
            planes: None,
            global: None,
            detail: None,
            topo: None,
            hot: Vec::new(),
            base: None,
            hist: None,
            warm: None,
            pass: 0,
        }
    }
}

pub fn unrouted(
    inputs: &agentee_core::project::LayoutInputs,
    text: &str,
) -> Result<Vec<String>, String> {
    let file = doc::Doc::new(text)?.file();
    let cx = agentee_core::layout::Context {
        dir: inputs.path.parent().map(std::path::Path::to_path_buf).unwrap_or_default(),
        board: &inputs.board,
        schematic: &inputs.schematic,
        footprints: inputs.footprints.iter().map(|(n, f)| (n.as_str(), f)).collect(),
        heat: agentee_core::place::thermal_heat(&inputs.sims, &file.name),
    };
    let mut d = agentee_core::diag::Diags::new(&file.name);
    file.resolve(&cx, &mut d);
    Ok(d.list
        .iter()
        .filter(|d| d.rule.as_deref() == Some("unrouted"))
        .filter(|d| d.severity == agentee_core::diag::Severity::Error)
        .map(|d| format!("{}: [unrouted] {}", d.at, d.message))
        .collect())
}

pub fn load<'a>(
    inputs: &'a agentee_core::project::LayoutInputs,
    text: &str,
) -> Result<Loaded<'a>, String> {
    let doc = doc::Doc::new(text)?;
    let file = doc.file();
    let heat = agentee_core::place::thermal_heat(&inputs.sims, &file.name);
    let footprints: std::collections::HashMap<&str, &agentee_core::footprint::Footprint> =
        inputs.footprints.iter().map(|(n, f)| (n.as_str(), f)).collect();
    let dir = inputs.path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let layout = agentee_core::layout::keeping_floating(|| {
        resolve_file(inputs, &footprints, &dir, &heat, &file)
    });
    Ok(Loaded { inputs, text: text.to_string(), doc, file, layout, heat, footprints, dir })
}

pub fn run_loaded(l: &Loaded, a: &Run) -> Result<RunReport, String> {
    run_doc(l, l.doc.clone(), l.model(), a)
}

pub(crate) fn run_doc(
    l: &Loaded,
    doc: doc::Doc,
    mut model: Model,
    a: &Run,
) -> Result<RunReport, String> {
    let resolve = |f: &LayoutFile| l.resolve(f);
    let cfg = Config {
        engine: doc.base.engine.clone().unwrap_or_default(),
        from: a.from.clone(),
        to: a.to.clone(),
        only: a.only.clone(),
        text: l.text.clone(),
        doc,
        resolve: &resolve,
        watch: a.watch,
        stop: a.stop,
    };
    run(&mut model, &cfg)
}

#[derive(Clone, Debug, Serialize)]
pub struct RunReport {
    pub time: TimeReport,
    pub phases: Vec<PhaseReport>,
    pub score: Score,
    pub skipped: Vec<String>,
    #[serde(skip)]
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub constraints: Option<constraints::Groups>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<placement::PlacePlan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access: Option<access::AccessPlan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planes: Option<planes::PlanesPlan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub global: Option<global::GlobalPlan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<detail::DetailPlan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topo: Option<topo::TopoPlan>,
}

pub fn plane_nets(file: &LayoutFile) -> Vec<String> {
    file.zones.iter().map(|z| z.net.clone()).collect()
}

pub fn score_of(model: &Model) -> Score {
    let weights = Weights::from_file(&model.layout.engine.score);
    let planes = plane_nets(&model.file);
    let tangle = model.layout.engine.tangle.clone().map(|t| t.weights).unwrap_or_default();
    Score::measure(
        &Context {
            board: model.board,
            schematic: model.schematic,
            layout: &model.layout,
            overflow: model.global.as_ref().map(|g| g.overflow),
            access: model.access.as_ref().filter(|a| a.pads > 0).map(|a| a.stuck.len()),
            copper_overlap: model.detail.as_ref().map(|d| d.overlap_left),
            keepouts: &model.keepouts,
            heat: &model.heat,
            planes: &planes,
            tangle: &tangle,
        },
        &weights,
    )
}

type Snapshot =
    (usize, doc::Doc, Option<detail::DetailPlan>, Option<negotiate::Warm>, Option<Vec<f32>>, u32);

#[derive(Clone)]
struct DriverState {
    doc: doc::Doc,
    bare: Option<(u64, Layout)>,
    reports: Vec<PhaseReport>,
    skipped: Vec<String>,
    discarded: Vec<(String, f64)>,
    search: negotiate::Spend,
    unfilled: bool,
}

struct Driver<'c, 'a> {
    cfg: &'c Config<'a>,
    st: DriverState,
}

impl std::ops::Deref for Driver<'_, '_> {
    type Target = DriverState;
    fn deref(&self) -> &DriverState {
        &self.st
    }
}

impl std::ops::DerefMut for Driver<'_, '_> {
    fn deref_mut(&mut self) -> &mut DriverState {
        &mut self.st
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TimeReport {
    pub total_ms: f64,
    pub reload_ms: f64,
    pub stages: Vec<(String, f64)>,
    pub discarded: Vec<(String, f64)>,
    pub search: negotiate::Spend,
}

impl TimeReport {
    pub fn table(&self) -> String {
        let s = |v: f64| format!("{:>8.1} s", v / 1000.0);
        let mut t = format!("{:<52}{}\n", "time", s(self.total_ms));
        for (name, ms) in &self.stages {
            t += &format!("  {:<50}{}\n", name, s(*ms));
        }
        t += &format!("  {:<50}{}\n", "resolving the file again", s(self.reload_ms));
        let thrown = self.discarded.iter().map(|d| d.1).fold(0.0, |a, b| a + b);
        t += &format!("{:<52}{}\n", "thrown away", s(thrown));
        for (what, ms) in &self.discarded {
            t += &format!("  {:<50}{}\n", what, s(*ms));
        }
        if self.search.work_ms > 0.0 {
            t += "detail search\n";
            for line in self.search.summary().lines() {
                t += &format!("  {line}\n");
            }
        }
        t
    }
}

fn ms_since(t: std::time::Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

impl Driver<'_, '_> {
    fn stopped(&self) -> bool {
        self.cfg.stop.is_some_and(|s| s.load(std::sync::atomic::Ordering::Relaxed))
    }

    fn reload_unfilled(&mut self, model: &mut Model) -> Result<u128, String> {
        let t = std::time::Instant::now();
        model.file = self.doc.file();
        model.layout = agentee_core::layout::without_fills(|| (self.cfg.resolve)(&model.file));
        model.base = None;
        model.hist = None;
        model.warm = None;
        self.unfilled = true;
        Ok(t.elapsed().as_millis())
    }

    fn reload(&mut self, model: &mut Model) -> Result<u128, String> {
        let t = std::time::Instant::now();
        self.unfilled = false;
        model.file = self.doc.file();
        model.layout = (self.cfg.resolve)(&model.file);
        model.base = None;
        model.hist = None;
        model.warm = None;
        Ok(t.elapsed().as_millis())
    }

    fn start(&self, name: &str) -> std::time::Instant {
        if let Some(w) = self.cfg.watch {
            w(Event::Start(name));
        }
        std::time::Instant::now()
    }

    fn done(&mut self, model: &Model, mut r: PhaseReport, t0: std::time::Instant, reload_ms: u128) {
        r.ms = t0.elapsed().as_millis().saturating_sub(reload_ms);
        r.reload_ms = reload_ms;
        r.score = Some(score_of(model));
        if let Some(w) = self.cfg.watch {
            w(Event::Done(&r));
        }
        self.reports.push(r);
    }

    fn step(&mut self, model: &mut Model, p: &dyn Phase) {
        let t0 = self.start(p.name());
        let r = p.run(model, &self.cfg.engine);
        self.done(model, r, t0, 0);
    }

    #[track_caller]
    fn write_route(&mut self, model: &mut Model) -> Result<u128, String> {
        let site = std::panic::Location::caller().line();
        let Some(d) = model.detail.as_ref() else { return Ok(0) };
        let key = self.doc.version_except(ROUTE);
        if self.bare.as_ref().is_none_or(|b| b.0 != key) {
            let f = self.doc.file_without(Some(ROUTE));
            self.bare = Some((key, (self.cfg.resolve)(&f)));
        }
        let bare = &self.bare.as_ref().expect("resolved above").1;
        let held = agentee_core::route::hold_to_rules(
            bare,
            model.board,
            agentee_core::route::RouteResult {
                tracks: d.tracks.clone(),
                vias: d.vias.clone(),
                ..Default::default()
            },
        );
        self.doc.set(ROUTE, route_section(&held.tracks, &held.vias));
        let ms = self.reload(model)?;
        if std::env::var("AGENTEE_UNROUTED_DEBUG").is_ok() {
            let mut worst: Vec<(usize, &str)> = model
                .layout
                .nets
                .iter()
                .filter(|n| n.unrouted > 0)
                .map(|n| (n.unrouted, n.name.as_str()))
                .collect();
            worst.sort_by_key(|w| std::cmp::Reverse(w.0));
            let total: usize = worst.iter().map(|w| w.0).sum();
            eprintln!(
                "write at {site}: {total} unrouted, dropped by rules: {:?}, worst {:?}",
                held.failed.iter().map(|f| (&f.net, &f.reason)).collect::<Vec<_>>(),
                &worst[..worst.len().min(5)]
            );
        }
        Ok(ms)
    }
}

impl<'c, 'a> Driver<'c, 'a> {
    fn new(cfg: &'c Config<'a>) -> Self {
        Driver {
            cfg,
            st: DriverState {
                doc: cfg.doc.clone(),
                bare: None,
                reports: Vec::new(),
                skipped: Vec::new(),
                discarded: Vec::new(),
                search: negotiate::Spend::default(),
                unfilled: false,
            },
        }
    }
}

impl Driver<'_, '_> {
    fn begin(&mut self, model: &mut Model, has: &dyn Fn(&str) -> bool) -> Result<(), String> {
        if has("global") || has("topo") || has("detail") {
            self.note_gone(model);
            for p in std::iter::once(ROUTE).chain(RETIRED_PLANS.iter().copied()) {
                self.doc.strip(p);
            }
        }
        if has("access") {
            self.doc.strip(PLANES);
        }
        if self.doc.version() != self.cfg.doc.version() {
            self.reload(model)?;
        }
        if has("finish") && !has("topo") && !has("detail") {
            let route = self.doc.section(ROUTE).map(|s| route_from_section(s, model));
            model.detail = route.transpose()?;
        }
        Ok(())
    }

    /// Says which nets lose their old route for good: the schematic no longer has them, so they are
    /// not routed again.
    fn note_gone(&mut self, model: &Model) {
        let Some(s) = self.doc.section(ROUTE) else { return };
        let nets = s.tracks.iter().map(|t| &t.net).chain(s.vias.iter().map(|v| &v.net));
        let gone: std::collections::BTreeSet<&str> = nets
            .map(String::as_str)
            .filter(|n| !model.layout.nets.iter().any(|x| x.name == *n))
            .collect();
        if gone.is_empty() {
            return;
        }
        let names = gone.into_iter().collect::<Vec<_>>().join(", ");
        let note =
            format!("the old route of {names} is deleted, the schematic has no net of that name");
        let t0 = self.start("route");
        let r = PhaseReport { phase: "route".into(), notes: vec![note], ..Default::default() };
        self.done(model, r, t0, 0);
    }

    fn place_stage(&mut self, model: &mut Model, pass: u32) -> Result<(), String> {
        let d = self;
        let cfg = d.cfg;
        let t0 = d.start("place");
        model.pass = pass as usize;
        let r = placement::Place.run(model, &cfg.engine);
        let mut reload_ms = 0;
        if let Some(plan) = &model.placement
            && !plan.moves.is_empty()
        {
            d.doc.moves(&plan.moves);
            if plan.under.is_empty() {
                d.doc.strip(PLACE);
            } else {
                let mut s = doc::Section::default();
                for u in &plan.under {
                    if let Some((layer, from, width)) = &u.stub {
                        s.track(&u.net, layer, Some(*width), &[*from, u.at]);
                    }
                    s.via(&u.net, u.at, &u.via);
                }
                d.doc.set(PLACE, s);
            }
            d.doc.board_texts(&plan.texts);
            reload_ms = d.reload_unfilled(model)?;
            let (moved, failing) = model.layout.settle_labels(model.board);
            if !moved.is_empty() {
                d.doc.labels(&moved);
                model.layout.apply_labels(&moved);
                model.file = d.doc.file();
            }
            if !failing.is_empty() {
                d.doc.hide_labels(&failing);
                model.file = d.doc.file();
                reload_ms += d.reload_unfilled(model)?;
            }
        }
        model.hot.clear();
        d.done(model, r, t0, reload_ms);

        Ok(())
    }

    fn access_stage(
        &mut self,
        model: &mut Model,
        dopts: &negotiate::Options,
    ) -> Result<(), String> {
        let d = self;
        let cfg = d.cfg;
        let t0 = d.start("access");
        let mut r = access::Access.run(model, &cfg.engine);
        let mut reload_ms = 0;
        if let Some(section) = planes_section(model) {
            d.doc.set(PLANES, section);
            reload_ms = d.reload(model)?;
        } else if d.unfilled {
            reload_ms = d.reload(model)?;
        }
        match model.ensure_base(dopts) {
            Ok(()) => access::pin_access(model, &mut r, dopts),
            Err(e) => r.failed.push(e),
        }
        d.done(model, r, t0, reload_ms);
        Ok(())
    }

    fn global_stage(
        &mut self,
        model: &mut Model,
        dopts: &negotiate::Options,
    ) -> Result<(), String> {
        if self.unfilled {
            self.reload(model)?;
        }
        let t0 = self.start("global");
        let r = match model.ensure_base(dopts) {
            Ok(()) => global::Global.run(model, &self.cfg.engine),
            Err(e) => PhaseReport { phase: "global".into(), failed: vec![e], ..Default::default() },
        };
        self.done(model, r, t0, 0);
        Ok(())
    }

    fn detail_stage(
        &mut self,
        model: &mut Model,
        dopts: &negotiate::Options,
    ) -> Result<(), String> {
        if self.unfilled {
            self.reload(model)?;
        }
        self.step(model, &detail::Detail);
        if let Some(x) = &model.detail {
            self.search.absorb(&x.spend);
        }
        self.close_route(model, dopts)
    }

    fn topo_stage(
        &mut self,
        model: &mut Model,
        dopts: &negotiate::Options,
        guides_detail: bool,
    ) -> Result<(), String> {
        if self.unfilled {
            self.reload(model)?;
        }
        self.step(model, &topo::Topo);
        if guides_detail {
            return Ok(());
        }
        model.detail = model.topo.as_ref().map(topo::TopoPlan::as_detail);
        self.close_route(model, dopts)
    }

    fn close_route(&mut self, model: &mut Model, dopts: &negotiate::Options) -> Result<(), String> {
        self.write_route(model)?;
        for _ in 0..2 {
            if self.stopped() || !repair(self, model, dopts)? {
                break;
            }
        }
        Ok(())
    }

    fn finish_stage(
        &mut self,
        model: &mut Model,
        dopts: &negotiate::Options,
    ) -> Result<(), String> {
        let d = self;
        let cfg = d.cfg;
        agentee_core::layout::drop_floating();
        let t0 = d.start("finish");
        let mut reload_ms = d.reload(model)?;
        let snap = Snap::of(model);
        let mut r = finish::Finish.run(model, &cfg.engine);
        if r.changed {
            reload_ms += d.write_route(model)?;
            if finish::check_spread(model, &cfg.engine, &mut r) {
                reload_ms += d.write_route(model)?;
            }
            reload_ms += d.held(model, &snap, "spread", &mut r)?;
        }
        let before = r.changed;
        r.changed = false;
        let snap = Snap::of(model);
        finish::tune(model, &mut r);
        if r.changed {
            reload_ms += d.write_route(model)?;
            reload_ms += d.held(model, &snap, "tune", &mut r)?;
        }
        let tuned = r.changed;
        r.changed = false;
        let snap = Snap::of(model);
        finish::neck(model, &mut r);
        finish::dedouble(model, &mut r);
        finish::trim_pours(model, &mut r);
        if r.changed {
            reload_ms += d.write_route(model)?;
            reload_ms += d.held(model, &snap, "neck, dedouble and pour trim", &mut r)?;
        }
        let snap = Snap::of(model);
        let mut joined = finish::close_joints(model, &cfg.engine, &mut r);
        finish::drop_fragments(model, &mut r);
        joined |= finish::close_joints(model, &cfg.engine, &mut r);
        if joined || r.changed {
            finish::dedouble(model, &mut r);
            r.changed = true;
            reload_ms += d.write_route(model)?;
            reload_ms += d.held(model, &snap, "joint closing", &mut r)?;
        }
        let snap = Snap::of(model);
        if finish::sink_into_pours(model, &cfg.engine, &mut r) {
            r.changed = true;
            reload_ms += d.write_route(model)?;
            reload_ms += d.held(model, &snap, "sinking into pours", &mut r)?;
        }
        let snap = Snap::of(model);
        let mut last = finish::widen(model, &cfg.engine, &mut r);
        last |= finish::tidy_tracks(model, &mut r);
        let kept = r.changed;
        r.changed = false;
        finish::drop_fragments(model, &mut r);
        last |= r.changed;
        r.changed |= kept;
        if last {
            r.changed = true;
            reload_ms += d.write_route(model)?;
            reload_ms += d.held(model, &snap, "widening and tidying", &mut r)?;
        }
        let snap = Snap::of(model);
        if finish::drop_vias(model, &mut r) {
            r.changed = true;
            reload_ms += d.write_route(model)?;
            reload_ms += d.held(model, &snap, "via dropping", &mut r)?;
        }
        r.changed |= before || tuned;
        d.done(model, r, t0, reload_ms);
        for _ in 0..2 {
            if d.stopped() || !repair(d, model, dopts)? {
                break;
            }
        }
        let t0 = d.start("finish");
        let mut r = PhaseReport { phase: "finish".into(), ..Default::default() };
        let mut ms = 0;
        let snap = Snap::of(model);
        if finish::drop_vias(model, &mut r) {
            r.changed = true;
            ms = d.write_route(model)?;
            ms += d.held(model, &snap, "via dropping", &mut r)?;
        }
        d.done(model, r, t0, ms);
        Ok(())
    }

    fn held(
        &mut self,
        model: &mut Model,
        s: &Snap,
        step: &str,
        r: &mut PhaseReport,
    ) -> Result<u128, String> {
        let now = unrouted_by_net(model);
        let worse: Vec<String> = now
            .iter()
            .zip(&s.unrouted)
            .enumerate()
            .filter(|(_, (n, w))| n > w)
            .map(|(i, _)| model.layout.nets[i].name.clone())
            .collect();
        if worse.is_empty() {
            return Ok(0);
        }
        let Some(plan) = model.detail.as_mut() else { return Ok(0) };
        plan.tracks.retain(|t| !worse.contains(&t.net));
        plan.tracks.extend(s.tracks.iter().filter(|t| worse.contains(&t.net)).cloned());
        plan.vias.retain(|v| !worse.contains(&v.net));
        plan.vias.extend(s.vias.iter().filter(|v| worse.contains(&v.net)).cloned());
        let mut ms = self.write_route(model)?;
        let was: usize = s.unrouted.iter().sum();
        let after: usize = unrouted_by_net(model).iter().sum();
        if after > was {
            let plan = model.detail.as_mut().expect("detail plan");
            plan.tracks = s.tracks.clone();
            plan.vias = s.vias.clone();
            ms += self.write_route(model)?;
            r.notes
                .push(format!("{step} undone: it left more pads unjoined once the pours refilled"));
        } else {
            r.notes.push(format!(
                "{step} undone on {}: they had more pads unjoined once the pours refilled",
                worse.join(", ")
            ));
        }
        Ok(ms)
    }

    fn report(
        mut self,
        model: &mut Model,
        started: std::time::Instant,
    ) -> Result<RunReport, String> {
        if self.unfilled {
            self.reload(model)?;
        }
        let Driver { cfg, st: d } = self;
        let score = score_of(model);
        let mut stages: Vec<(String, f64)> = Vec::new();
        for r in &d.reports {
            match stages.iter_mut().find(|x| x.0 == r.phase) {
                Some(x) => x.1 += r.ms as f64,
                None => stages.push((r.phase.clone(), r.ms as f64)),
            }
        }
        let time = TimeReport {
            total_ms: ms_since(started),
            reload_ms: d.reports.iter().map(|r| r.reload_ms as f64).sum(),
            stages,
            discarded: d.discarded,
            search: d.search,
        };
        Ok(RunReport {
            time,
            phases: d.reports,
            score,
            skipped: d.skipped,
            text: d.doc.write(&cfg.text)?,
            constraints: model.constraints.clone(),
            placement: model.placement.clone(),
            access: model.access.clone(),
            planes: model.planes.clone(),
            global: model.global.clone(),
            detail: model.detail.clone(),
            topo: model.topo.clone(),
        })
    }
}

#[derive(Clone)]
pub struct Branch<'l> {
    pub model: Model<'l>,
    st: DriverState,
}

fn branch_config<'a>(
    l: &Loaded,
    engine: &EngineFile,
    resolve: &'a dyn Fn(&LayoutFile) -> Layout,
    stop: Option<&'a std::sync::atomic::AtomicBool>,
) -> Config<'a> {
    Config {
        engine: engine.clone(),
        from: None,
        to: None,
        only: None,
        text: l.text.clone(),
        doc: l.doc.clone(),
        resolve,
        watch: None,
        stop,
    }
}

impl<'l> Loaded<'l> {
    pub fn root(&'l self, stages: &[String], engine: &EngineFile) -> Result<Branch<'l>, String> {
        let resolve = |f: &LayoutFile| self.resolve(f);
        let cfg = branch_config(self, engine, &resolve, None);
        let mut model = self.model();
        model.file.engine = Some(engine.clone());
        model.layout.engine = engine.clone();
        let mut d = Driver::new(&cfg);
        let has = |s: &str| stages.iter().any(|x| x == s);
        d.begin(&mut model, &has)?;
        Ok(Branch { model, st: d.st })
    }

    pub fn advance(
        &'l self,
        parent: &Branch<'l>,
        engine: &EngineFile,
        stage: &str,
        stop: Option<&std::sync::atomic::AtomicBool>,
    ) -> Result<Branch<'l>, String> {
        agentee_core::layout::keeping_floating(|| {
            let resolve = |f: &LayoutFile| self.resolve(f);
            let cfg = branch_config(self, engine, &resolve, stop);
            let mut model = parent.model.clone();
            model.file.engine = Some(engine.clone());
            model.layout.engine = engine.clone();
            let mut d = Driver { cfg: &cfg, st: parent.st.clone() };
            let dopts = detail::options(engine);
            match stage {
                "constraints" => d.step(&mut model, &constraints::Constraints),
                "place" => d.place_stage(&mut model, 0)?,
                "access" => d.access_stage(&mut model, &dopts)?,
                "global" => d.global_stage(&mut model, &dopts)?,
                "topo" => {
                    let guides = engine.phases().iter().any(|p| p == "detail");
                    d.topo_stage(&mut model, &dopts, guides)?
                }
                "detail" => d.detail_stage(&mut model, &dopts)?,
                "finish" => d.finish_stage(&mut model, &dopts)?,
                other => return Err(format!("no stage `{other}`")),
            }
            Ok(Branch { model, st: d.st })
        })
    }

    pub fn conclude(
        &'l self,
        mut b: Branch<'l>,
        engine: &EngineFile,
        started: std::time::Instant,
    ) -> Result<RunReport, String> {
        let resolve = |f: &LayoutFile| self.resolve(f);
        let cfg = branch_config(self, engine, &resolve, None);
        let d = Driver { cfg: &cfg, st: b.st };
        d.report(&mut b.model, started)
    }
}

impl Branch<'_> {
    pub fn score(&self) -> Score {
        score_of(&self.model)
    }
}

fn selected(cfg: &Config) -> Result<Vec<String>, String> {
    let wanted = cfg.engine.phases();
    let pick = |n: &str| -> Result<usize, String> {
        let s = stage_of(n).ok_or_else(|| format!("no stage `{n}`"))?;
        wanted
            .iter()
            .position(|w| w == s)
            .ok_or_else(|| format!("stage `{n}` is not in the configured stages"))
    };
    if let Some(o) = &cfg.only {
        return Ok(vec![wanted[pick(o)?].clone()]);
    }
    let start = cfg.from.as_deref().map(pick).transpose()?.unwrap_or(0);
    let end = cfg.to.as_deref().map(pick).transpose()?.unwrap_or(wanted.len().saturating_sub(1));
    Ok(wanted.get(start..=end).map(|s| s.to_vec()).unwrap_or_default())
}

pub fn run(model: &mut Model, cfg: &Config) -> Result<RunReport, String> {
    agentee_core::layout::keeping_floating(|| run_phases(model, cfg))
}

fn run_phases(model: &mut Model, cfg: &Config) -> Result<RunReport, String> {
    let chosen = selected(cfg)?;
    let has = |s: &str| chosen.iter().any(|x| x == s);
    let routes = has("global") || has("topo") || has("detail");
    let started = std::time::Instant::now();
    let mut d = Driver::new(cfg);
    d.begin(model, &has)?;
    let dopts = detail::options(&cfg.engine);
    if has("constraints") {
        d.step(model, &constraints::Constraints);
    }
    let place_rounds = if has("place") { cfg.engine.place_rounds.unwrap_or(3).max(1) } else { 1 };
    let rounds = cfg.engine.rounds.unwrap_or(3).max(1);
    let mut best_pass: Option<Snapshot> = None;
    let mut best_pass_ms: Option<(u32, f64)> = None;
    for pass in 0..place_rounds {
        let tp = std::time::Instant::now();
        let already = d.discarded.len();
        if d.stopped() {
            d.skipped.push("stopped".into());
            break;
        }
        if has("place") {
            if pass > 0 && model.hot.is_empty() {
                break;
            }
            d.place_stage(model, pass)?;
        }
        if has("access") && !d.stopped() {
            d.access_stage(model, &dopts)?;
        }
        if routes {
            if d.unfilled {
                d.reload(model)?;
            }
            let reps = if has("place") && place_rounds > 1 { 1 } else { rounds };
            route_reps(&mut d, model, &has, &dopts, reps, pass, None);
        }
        model.hot = model.global.as_ref().map(|g| g.hot.clone()).unwrap_or_default();
        if let Some(x) = &model.detail {
            let tile = model.global.as_ref().map(|g| g.tile).unwrap_or(1.0);
            for f in &x.failed {
                model.hot.push(placement::Hot {
                    at: [(f.from[0] + f.to[0]) / 2.0, (f.from[1] + f.to[1]) / 2.0],
                    size: tile,
                    overflow: 0.5,
                });
            }
        }
        if !has("place") {
            break;
        }
        let missing = model.detail.as_ref().map(|x| x.connections - x.routed).unwrap_or(usize::MAX);
        let step = (model.detail.as_ref().map(|x| x.connections).unwrap_or(0) / 100).max(1);
        let gained = best_pass.as_ref().is_none_or(|b| missing + step <= b.0);
        let pass_ms = ms_since(tp) - d.discarded[already..].iter().map(|x| x.1).sum::<f64>();
        if best_pass.as_ref().is_none_or(|b| missing < b.0) {
            best_pass = Some((
                missing,
                d.doc.clone(),
                model.detail.clone(),
                model.warm.clone(),
                model.hist.clone(),
                pass,
            ));
            if let Some((k, t)) = best_pass_ms.replace((pass, pass_ms)) {
                d.discarded.push((
                    format!("placement pass {}, the rest, beaten by a later pass", k + 1),
                    t,
                ));
            }
        } else {
            d.discarded.push((
                format!("placement pass {}, the rest, routed less than the best pass", pass + 1),
                pass_ms,
            ));
        }
        if !gained {
            break;
        }
    }
    if let Some((_, doc, plan, warm, hist, pass)) = best_pass {
        if doc.version() != d.doc.version() {
            d.doc = doc;
            d.reload(model)?;
            model.detail = plan.clone();
            model.warm = warm;
            model.hist = hist;
        }
        let clean = plan.as_ref().is_some_and(|x| x.overlap_left == 0 && x.failed.is_empty());
        if routes && place_rounds > 1 && rounds > 1 && !clean && !d.stopped() {
            let start = plan.map(|p| (p.routed, p));
            route_reps(&mut d, model, &has, &dopts, rounds - 1, pass, start);
        }
    }
    if has("topo") || has("detail") {
        d.close_route(model, &dopts)?;
    }
    if has("finish") && !d.stopped() {
        d.finish_stage(model, &dopts)?;
    }
    d.report(model, started)
}

fn route_reps(
    d: &mut Driver,
    model: &mut Model,
    has: &dyn Fn(&str) -> bool,
    dopts: &negotiate::Options,
    reps: u32,
    pass: u32,
    start: Option<(usize, detail::DetailPlan)>,
) {
    let cfg = d.cfg;
    let mut best = start.as_ref().map(|s| s.0).unwrap_or(0);
    let mut kept: Option<detail::DetailPlan> = start.map(|s| s.1);
    let mut kept_rep: Option<(u32, f64)> = None;
    let first = if kept.is_some() { 1 } else { 0 };
    for rep in first..first + reps {
        let tr = std::time::Instant::now();
        if d.stopped() {
            d.skipped.push("stopped".into());
            break;
        }
        if has("global") {
            let t0 = d.start("global");
            let r = match model.ensure_base(dopts) {
                Ok(()) => global::Global.run(model, &cfg.engine),
                Err(e) => {
                    PhaseReport { phase: "global".into(), failed: vec![e], ..Default::default() }
                }
            };
            d.done(model, r, t0, 0);
        }
        if has("topo") {
            if d.unfilled && d.reload(model).is_err() {
                break;
            }
            d.step(model, &topo::Topo);
            if !has("detail") {
                model.detail = model.topo.as_ref().map(topo::TopoPlan::as_detail);
            }
        }
        if has("detail") {
            d.step(model, &detail::Detail);
            if let Some(x) = &model.detail {
                d.search.absorb(&x.spend);
            }
        }
        let rep_ms = ms_since(tr);
        let routed = model.detail.as_ref().map(|x| x.routed).unwrap_or(0);
        let clean =
            model.detail.as_ref().is_some_and(|x| x.overlap_left == 0 && x.failed.is_empty());
        let step = (model.detail.as_ref().map(|x| x.connections).unwrap_or(0) / 100).max(1);
        let label = |k: u32, why: &str| format!("pass {} route {}, {why}", pass + 1, k + 1);
        if routed < best + step && kept.is_some() {
            if routed > best {
                kept = model.detail.clone();
                if let Some((k, t)) = kept_rep.replace((rep, rep_ms)) {
                    d.discarded.push((label(k, "beaten by the next route"), t));
                }
            } else {
                d.discarded.push((label(rep, "routed no more than the one before"), rep_ms));
            }
            break;
        }
        if let Some((k, t)) = kept_rep.replace((rep, rep_ms)) {
            d.discarded.push((label(k, "beaten by the next route"), t));
        }
        best = routed;
        kept = model.detail.clone();
        if clean || !has("global") || !has("detail") {
            break;
        }
    }
    if kept.is_some() {
        model.detail = kept;
    }
}

struct Snap {
    tracks: Vec<RoutedTrack>,
    vias: Vec<RoutedVia>,
    unrouted: Vec<usize>,
}

impl Snap {
    fn of(model: &Model) -> Snap {
        let (tracks, vias) =
            model.detail.as_ref().map(|d| (d.tracks.clone(), d.vias.clone())).unwrap_or_default();
        Snap { tracks, vias, unrouted: unrouted_by_net(model) }
    }
}

fn unrouted_by_net(model: &Model) -> Vec<usize> {
    model.layout.nets.iter().map(|n| n.unrouted).collect()
}

fn repair(d: &mut Driver, model: &mut Model, opts: &negotiate::Options) -> Result<bool, String> {
    if model.detail.is_none() {
        return Ok(false);
    }
    let stray: Vec<String> =
        model.layout.nets.iter().filter(|n| n.unrouted > 0).map(|n| n.name.clone()).collect();
    if stray.is_empty() {
        return Ok(false);
    }
    let t0 = d.start("detail");
    let o = negotiate::Options { nets: stray.clone(), pour_joins: true, ..opts.clone() };
    let mut r = PhaseReport { phase: "detail".into(), ..Default::default() };
    let mut gained = false;
    match negotiate::Base::new(&model.layout, model.board, &o) {
        Ok(base) => {
            let out = negotiate::route_on(&model.layout, &base, &o, &negotiate::Guide::default());
            d.search.absorb(&out.spend);
            let res = out.result;
            r.notes.push(format!(
                "repair on the refilled pours: {} nets, {} of {} connections",
                stray.len(),
                res.routed,
                res.connections
            ));
            r.failed = res.failed.iter().map(|f| format!("{}: {}", f.net, f.reason)).collect();
            gained = res.routed > 0;
            let plan = model.detail.as_mut().expect("detail plan");
            plan.failed.retain(|f| !stray.contains(&f.net));
            plan.failed.extend(res.failed);
            plan.tracks.extend(res.tracks);
            plan.vias.extend(res.vias);
        }
        Err(e) => r.failed.push(e),
    }
    let ms = if gained { d.write_route(model)? } else { 0 };
    r.changed = gained;
    if !gained {
        d.discarded.push(("repair that joined nothing".into(), ms_since(t0)));
    }
    d.done(model, r, t0, ms);
    Ok(gained)
}

fn stitching_of(model: &Model) -> Option<agentee_core::layout::StitchFile> {
    if !model.file.stitching.is_empty() {
        return None;
    }
    let b = model.board;
    let outer = [model.layout.copper.first(), model.layout.copper.last()];
    let ground = model
        .file
        .zones
        .iter()
        .filter(|z| z.layers.iter().any(|l| outer.contains(&Some(l))))
        .map(|z| z.net.as_str())
        .find(|n| agentee_core::place::is_ground(n))?;
    let rf: Vec<String> = model
        .layout
        .nets
        .iter()
        .filter(|n| agentee_core::place::is_rf_class(b, &n.class))
        .filter(|n| b.netclasses.iter().any(|c| c.name == n.class && c.coplanar_gap.is_some()))
        .map(|n| n.name.clone())
        .collect();
    (!rf.is_empty()).then(|| agentee_core::layout::StitchFile {
        net: ground.to_string(),
        via: None,
        pitch: None,
        outline: None,
        margin: None,
        fence: rf,
        offset: None,
        skip_at: Vec::new(),
    })
}

fn planes_section(model: &Model) -> Option<doc::Section> {
    let zones = model.planes.as_ref().map(|p| p.zones.as_slice()).unwrap_or_default();
    let mut s = doc::Section::default();
    s.stitching.extend(stitching_of(model));
    for z in zones {
        s.zones.push(agentee_core::layout::ZoneFile {
            net: z.net.clone(),
            layers: vec![z.layer.clone()],
            outline: Some(
                z.outline
                    .iter()
                    .map(|q| {
                        let r = |v: f64| (v * 1e4).round() / 1e4;
                        agentee_core::units::Point::mm(r(q[0]), r(q[1]))
                    })
                    .collect(),
            ),
            clearance: None,
            min_width: None,
            priority: Some(z.priority),
            min_island_area: None,
            pad_connection: None,
            relief_gap: None,
            spoke_width: None,
            relief_tht_only: false,
        });
    }
    (!s.is_empty()).then_some(s)
}

fn round4(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

pub fn route_section(tracks: &[RoutedTrack], vias: &[RoutedVia]) -> doc::Section {
    let mut s = doc::Section::default();
    for tr in tracks {
        let pts: Vec<P> = tr.points.iter().map(|q| [round4(q[0]), round4(q[1])]).collect();
        s.track(&tr.net, &tr.layer, tr.width.map(round4), &pts);
    }
    for v in vias {
        s.via(&v.net, [round4(v.at[0]), round4(v.at[1])], &v.via);
    }
    s
}

fn route_from_section(s: &doc::Section, model: &Model) -> Result<detail::DetailPlan, String> {
    let mut plan = detail::DetailPlan::default();
    for t in &s.tracks {
        plan.tracks.push(RoutedTrack {
            net: t.net.clone(),
            layer: t.layer.clone(),
            width: t.width.map(|w| w.to_mm()),
            points: t.points.iter().map(|q| q.to_mm()).collect(),
        });
    }
    for v in &s.vias {
        let class = model.layout.nets.iter().find(|n| n.name == v.net).map_or("", |n| &n.class);
        let via = match (v.type_on(model.board, class), v.type_name()) {
            (Some(spec), Some(n)) if spec.name != n => {
                let have: Vec<&str> = model.board.vias.iter().map(|x| x.name.as_str()).collect();
                Err(format!(
                    "the board has no via `{n}`; it has {}. Correct the name, or route anew with `layout --from global`",
                    have.join(", ")
                ))
            }
            (Some(spec), _) => Ok(&spec.name),
            (None, _) => Err("the board defines no [[vias]]".into()),
        };
        let via =
            via.map_err(|why| format!("the via of {} at {}: {why}", v.net, pt(v.at.to_mm())))?;
        let one = |at| RoutedVia { net: v.net.clone(), at, via: via.clone() };
        plan.vias.extend(v.spots().map(one));
    }
    Ok(plan)
}

pub fn route_toml(tracks: &[RoutedTrack], vias: &[RoutedVia]) -> String {
    let mut t = String::new();
    for tr in tracks {
        t += &track_toml(&tr.net, &tr.layer, tr.width, &tr.points);
    }
    for v in vias {
        t += &via_toml(&v.net, v.at, &v.via);
    }
    t
}

fn fmt(v: f64) -> String {
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0');
    if s.ends_with('.') { format!("{s}0") } else { s.to_string() }
}

pub(crate) fn pt(q: P) -> String {
    format!("[{}, {}]", fmt(q[0]), fmt(q[1]))
}

pub(crate) fn track_toml(net: &str, layer: &str, width: Option<f64>, points: &[P]) -> String {
    let pts: Vec<String> = points.iter().map(|q| pt(*q)).collect();
    let w = width.map(|w| format!("width = {}\n", fmt(w))).unwrap_or_default();
    format!(
        "\n[[tracks]]\nnet = \"{net}\"\nlayer = \"{layer}\"\n{w}points = [{}]\n",
        pts.join(", ")
    )
}

pub(crate) fn via_toml(net: &str, at: P, via: &str) -> String {
    format!("\n[[vias]]\nnet = \"{net}\"\nat = {}\nvia = \"{via}\"\n", pt(at))
}

pub fn routed_toml(r: &agentee_core::route::RouteResult) -> String {
    let mut t = String::new();
    for tr in &r.tracks {
        t += &track_toml(&tr.net, &tr.layer, tr.width, &tr.points);
    }
    for v in &r.vias {
        t += &via_toml(&v.net, v.at, &v.via);
    }
    t
}

pub fn strip_plan(text: &str, phase: &str) -> String {
    let start = format!("# plan {phase}\n");
    let end = format!("# end plan {phase}\n");
    let mut kept = text.to_string();
    while let (Some(a), Some(b)) = (kept.find(&start), kept.find(&end)) {
        if b < a {
            break;
        }
        kept = format!("{}{}", &kept[..a], &kept[b + end.len()..]);
    }
    kept
}

pub fn write_plan(text: &str, phase: &str, body: &str) -> String {
    let kept = strip_plan(text, phase);
    format!("{}\n\n# plan {phase}\n{body}\n# end plan {phase}\n", kept.trim_end_matches('\n'))
}

pub fn write_moves(text: &str, moves: &[placement::Move]) -> Result<String, String> {
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    let parts = doc
        .get_mut("footprints")
        .and_then(|v| v.as_array_of_tables_mut())
        .ok_or("[[footprints]] is not an array of tables")?;
    for m in moves {
        let Some(t) = parts
            .iter_mut()
            .find(|t| t.get("ref").and_then(|v| v.as_str()) == Some(m.reference.as_str()))
        else {
            continue;
        };
        let num = |v: &toml_edit::Value| v.as_float().or_else(|| v.as_integer().map(|i| i as f64));
        let point_of = |i: Option<&toml_edit::Item>| -> Option<P> {
            let a = i?.as_array()?;
            Some([num(a.get(0)?)?, num(a.get(1)?)?])
        };
        let old_at = point_of(t.get("at"));
        let old_rot = t.get("rotation").and_then(|v| v.as_value()).and_then(num).unwrap_or(0.0);
        let mut pt = toml_edit::Array::new();
        pt.push(m.at[0]);
        pt.push(m.at[1]);
        t["at"] = toml_edit::value(pt);
        let rot = m.rotation.rem_euclid(360.0);
        if rot.abs() < 1e-6 {
            t.remove("rotation");
        } else {
            t["rotation"] = toml_edit::value(rot);
        }
        if m.bottom {
            t["side"] = toml_edit::value("bottom");
        } else {
            t.remove("side");
        }
        if m.hide_label {
            let mut hidden = toml_edit::InlineTable::new();
            if let Some(own) = t.get("label").and_then(|l| l.get("text")).and_then(|v| v.as_value())
            {
                hidden.insert("text", own.clone());
            }
            hidden.insert("hide", true.into());
            t["label"] = toml_edit::value(hidden);
            continue;
        }
        let label = t.get_mut("label").and_then(|l| l.as_table_like_mut());
        if let (Some(label), Some(from)) = (label, old_at)
            && let Some(la) = point_of(label.get("at"))
        {
            let off = agentee_core::geom::rotate(
                [la[0] - from[0], la[1] - from[1]],
                m.rotation - old_rot,
            );
            let mut q = toml_edit::Array::new();
            q.push(((m.at[0] + off[0]) * 1e4).round() / 1e4);
            q.push(((m.at[1] + off[1]) * 1e4).round() / 1e4);
            label.insert("at", toml_edit::value(q));
        }
    }
    Ok(doc.to_string())
}
