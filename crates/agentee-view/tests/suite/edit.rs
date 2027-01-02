use agentee_core::project::{ItemRef, Project};
use agentee_view::edit::{Sel, Tool};
use agentee_view::pages::{PageState, page};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use std::path::{Path, PathBuf};

const SIZE: Vec2 = Vec2::new(1200.0, 800.0);

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if p.is_dir() && (name == "footprints" || name == "symbols") {
            copy(&p, &to.join(&name));
        } else if p.is_file() && !name.contains(".sim.") && name.ends_with(".toml") {
            std::fs::copy(&p, to.join(&name)).unwrap();
        }
    }
}

fn lna() -> PathBuf {
    example("lna")
}

fn example(name: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("agentee-edit-{}-{k}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name);
    copy(&root, &dir);
    dir
}

struct Harness {
    ctx: egui::Context,
    st: PageState,
    project: Project,
    item: ItemRef,
    time: f64,
    path: PathBuf,
}

impl Harness {
    fn new(dir: &Path) -> Harness {
        let project = Project::load(dir).unwrap();
        let item = ItemRef::Layout(0);
        let path = project.layouts[0].path.clone();
        let st = PageState { panels: false, ..Default::default() };
        let ctx = egui::Context::default();
        egui_bench::install(&ctx);
        let mut h = Harness { ctx, st, project, item, time: 0.0, path };
        h.frame(vec![]);
        h.frame(vec![]);
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let (project, item, st) = (&self.project, self.item, &mut self.st);
        self.ctx.run_ui(raw, |ui| page(ui, project, item, st)).textures_delta.clear();
    }

    fn screen(&self, mm: [f64; 2]) -> Pos2 {
        self.st.view.xf(Rect::from_min_size(Pos2::ZERO, SIZE)).world(mm)
    }

    fn button(&mut self, at: Pos2, pressed: bool) {
        self.frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }

    fn click(&mut self, mm: [f64; 2]) {
        let at = self.screen(mm);
        self.frame(vec![Event::PointerMoved(at)]);
        self.button(at, true);
        self.button(at, false);
    }

    fn drag(&mut self, from: [f64; 2], to: [f64; 2]) {
        let (a, b) = (self.screen(from), self.screen(to));
        self.frame(vec![Event::PointerMoved(a)]);
        self.button(a, true);
        for k in 1..=8 {
            self.frame(vec![Event::PointerMoved(a + (b - a) * (k as f32 / 8.0))]);
        }
        self.button(b, false);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        let at = self.screen([18.0, 12.0]);
        self.frame(vec![
            Event::PointerMoved(at),
            Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers },
        ]);
    }

    fn settle(&mut self) {
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(300) {
            self.frame(vec![]);
            if !self.ed().checking()
                && !self.ed().routing()
                && !agentee_view::engine::running(self.ed())
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the editor never settled");
    }

    fn ed(&self) -> &agentee_view::edit::Editor {
        self.st.editors.get(&self.path).expect("an editor for the layout")
    }

    fn select(&mut self) {
        self.ed_mut().tool = Tool::Select;
    }

    fn ed_mut(&mut self) -> &mut agentee_view::edit::Editor {
        self.st.editors.get_mut(&self.path).unwrap()
    }

    fn file(&self) -> String {
        std::fs::read_to_string(&self.path).unwrap()
    }
}

fn part_at(p: &Project, r: &str) -> [f64; 2] {
    p.layouts[0].item.parts.iter().find(|x| x.reference == r).unwrap().at.to_mm()
}

#[test]
fn dragging_a_part_moves_it_and_saves_on_ctrl_s() {
    let dir = lna();
    let mut h = Harness::new(&dir);
    h.select();
    let before = h.file();
    let pad = {
        let l = &h.project.layouts[0].item;
        let c1 = l.parts.iter().find(|p| p.reference == "C1").unwrap();
        let mut b = agentee_core::graphic::Bounds::EMPTY;
        c1.pads[0].outlines.iter().flatten().for_each(|q| b.add(*q));
        b.center()
    };
    h.drag(pad, [pad[0] + 1.0, pad[1] - 2.0]);
    assert_eq!(h.ed().sel, Some(Sel::Part("C1".into())));
    h.settle();
    assert!(h.ed().dirty);
    assert_eq!(h.file(), before, "nothing is written before save");
    let shown = h.ed().layout(&h.project, 0).parts.iter().find(|p| p.reference == "C1").unwrap();
    let at = shown.at.to_mm();
    assert!((at[0] - 9.5).abs() < 0.03 && (at[1] - 10.0).abs() < 0.03, "{at:?}");
    h.key(Key::S, Modifiers::COMMAND);
    assert!(!h.ed().dirty);
    let saved = Project::load(&dir).unwrap();
    let moved = part_at(&saved, "C1");
    assert_eq!(moved, at);
    assert!(h.file().contains("label = { at = [9.5"), "the label follows the part");
}

#[test]
fn undo_and_redo_walk_the_edits() {
    let dir = lna();
    let mut h = Harness::new(&dir);
    let start = part_at(&h.project, "C1");
    h.ed_mut().sel = Some(Sel::Part("C1".into()));
    h.key(Key::R, Modifiers::NONE);
    h.settle();
    let turned = |h: &Harness| {
        h.ed().layout(&h.project, 0).parts.iter().find(|p| p.reference == "C1").unwrap().rotation
    };
    assert_eq!(turned(&h), 90.0);
    h.key(Key::Z, Modifiers::COMMAND);
    h.settle();
    assert_eq!(turned(&h), 0.0);
    assert!(!h.ed().dirty);
    h.key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    h.settle();
    assert_eq!(turned(&h), 90.0);
    assert_eq!(part_at(&h.project, "C1"), start);
}

#[test]
fn the_layer_being_routed_is_always_drawn() {
    let dir = example("preamp");
    let mut h = Harness::new(&dir);
    let pad = part_at(&h.project, "R5");
    let from = h.project.layouts[0]
        .item
        .tracks
        .iter()
        .map(|t| t.points[0])
        .min_by(|a, b| {
            agentee_core::geom::dist(*a, pad).total_cmp(&agentee_core::geom::dist(*b, pad))
        })
        .unwrap();
    assert!(!h.st.pcb_layers.shows("B.Cu"));
    h.key(Key::X, Modifiers::NONE);
    h.click(from);
    h.key(Key::V, Modifiers::NONE);
    assert_eq!(h.ed().layer, "B.Cu");
    assert!(h.st.pcb_layers.shows("B.Cu"), "after a via");
    h.st.pcb_layers.toggle("B.Cu");
    h.frame(vec![]);
    assert!(h.st.pcb_layers.shows("B.Cu"), "while a draft is on it");
    h.key(Key::Escape, Modifiers::NONE);
    for key in [Key::PageDown, Key::PageUp] {
        h.st.pcb_layers.hidden.extend(["F.Cu".into(), "B.Cu".into()]);
        h.key(key, Modifiers::NONE);
        let layer = h.ed().layer.clone();
        assert!(h.st.pcb_layers.shows(&layer), "after {key:?} to {layer}");
    }
    h.st.pcb_layers.hidden.push(h.ed().layer.clone());
    h.frame(vec![]);
    assert!(!h.st.pcb_layers.shows(&h.ed().layer), "hiding it with no draft is allowed");
}

#[test]
fn route_tool_draws_a_track_between_pads() {
    let dir = lna();
    let mut h = Harness::new(&dir);
    let tracks = h.project.layouts[0].item.tracks.len();
    let (a, b, net) = h.project.layouts[0].item.ratsnest.first().copied().unwrap_or_default();
    let routed = !h.project.layouts[0].item.ratsnest.is_empty();
    let (from, to) = if routed {
        (a, b)
    } else {
        let l = &h.project.layouts[0].item;
        let t = &l.tracks[0];
        (t.points[0], *t.points.last().unwrap())
    };
    h.key(Key::X, Modifiers::NONE);
    assert_eq!(h.ed().tool, Tool::Route);
    h.click(from);
    assert!(h.ed().draft.is_some(), "the route starts on copper");
    let mid = [(from[0] + to[0]) / 2.0, from[1]];
    h.click(mid);
    h.click(to);
    if h.ed().draft.is_some() {
        h.key(Key::Enter, Modifiers::NONE);
    }
    h.settle();
    let l = h.ed().layout(&h.project, 0);
    assert_eq!(l.tracks.len(), tracks + 1);
    let added = l.tracks.iter().max_by_key(|t| t.source).unwrap();
    if routed {
        assert_eq!(added.net, net);
    }
    assert!(added.points.len() >= 2);
}

#[test]
fn deleting_a_track_and_undoing_restores_the_file_text() {
    let dir = lna();
    let mut h = Harness::new(&dir);
    h.select();
    let n = h.project.layouts[0].item.tracks.len();
    let t = h.project.layouts[0].item.tracks[0].clone();
    let mid = [(t.points[0][0] + t.points[1][0]) / 2.0, (t.points[0][1] + t.points[1][1]) / 2.0];
    h.click(mid);
    assert!(matches!(h.ed().sel, Some(Sel::Track(_))), "{:?}", h.ed().sel);
    h.key(Key::Delete, Modifiers::NONE);
    h.settle();
    assert_eq!(h.ed().layout(&h.project, 0).tracks.len(), n - 1);
    h.key(Key::Z, Modifiers::COMMAND);
    h.settle();
    assert_eq!(h.ed().layout(&h.project, 0).tracks.len(), n);
    assert!(!h.ed().dirty);
}

#[test]
fn a_file_change_under_unsaved_edits_is_a_conflict() {
    let dir = lna();
    let mut h = Harness::new(&dir);
    h.ed_mut().sel = Some(Sel::Part("C1".into()));
    h.key(Key::R, Modifiers::NONE);
    h.settle();
    let text =
        h.file().replace("ref = \"C2\"\nat = [18.8, 12.0]", "ref = \"C2\"\nat = [18.9, 12.0]");
    std::fs::write(&h.path, text).unwrap();
    h.project = Project::load(&dir).unwrap();
    let ctx = h.ctx.clone();
    h.st.sync(&ctx, &h.project);
    assert!(h.ed().conflict.is_some());
    h.ed_mut().take_theirs(&ctx);
    assert!(!h.ed().dirty && h.ed().conflict.is_none());
}

#[test]
fn saving_does_not_overwrite_a_change_the_watcher_has_not_reported() {
    let dir = lna();
    let mut h = Harness::new(&dir);
    h.ed_mut().sel = Some(Sel::Part("C1".into()));
    h.key(Key::R, Modifiers::NONE);
    h.settle();
    let mine = h.ed().text();
    let theirs = format!("# theirs\n{}", h.file());
    std::fs::write(&h.path, &theirs).unwrap();
    for _ in 0..2 {
        h.key(Key::S, Modifiers::COMMAND);
        assert_eq!(h.file(), theirs);
        assert!(h.ed().dirty && h.ed().conflict.is_some());
    }
    h.ed_mut().keep_mine();
    h.key(Key::S, Modifiers::COMMAND);
    assert_eq!(h.file(), mine);
    assert!(!h.ed().dirty && h.ed().conflict.is_none());
}

#[test]
fn keeping_mine_after_undoing_every_edit_can_still_be_saved() {
    let dir = lna();
    let mut h = Harness::new(&dir);
    let first = h.file();
    h.ed_mut().sel = Some(Sel::Part("C1".into()));
    h.key(Key::R, Modifiers::NONE);
    h.settle();
    std::fs::write(&h.path, format!("# theirs\n{first}")).unwrap();
    h.key(Key::S, Modifiers::COMMAND);
    h.key(Key::Z, Modifiers::COMMAND);
    h.settle();
    h.ed_mut().keep_mine();
    h.key(Key::S, Modifiers::COMMAND);
    assert_eq!(h.file(), first);
}

#[test]
fn a_file_that_does_not_parse_cannot_be_taken_over_unsaved_edits() {
    let dir = lna();
    let mut h = Harness::new(&dir);
    h.ed_mut().sel = Some(Sel::Part("C1".into()));
    h.key(Key::R, Modifiers::NONE);
    h.settle();
    let mine = h.ed().text();
    std::fs::write(&h.path, "[broken\n").unwrap();
    h.key(Key::S, Modifiers::COMMAND);
    let ctx = h.ctx.clone();
    h.ed_mut().take_theirs(&ctx);
    assert_eq!(h.ed().text(), mine);
    assert!(h.ed().dirty && h.ed().conflict.is_some() && h.ed().error.is_some());
}

#[test]
fn keeping_mine_while_the_engine_runs_is_asked_once() {
    use agentee_view::engine;
    let dir = lna();
    let mut h = Harness::new(&dir);
    let ctx = h.ctx.clone();
    h.ed_mut().sel = Some(Sel::Part("C1".into()));
    h.key(Key::R, Modifiers::NONE);
    h.settle();
    let project = Project::load(&dir).unwrap();
    let form = engine::ResetForm { place: true, ..Default::default() };
    engine::reset(h.ed_mut(), &ctx, &project, 0, form);
    std::fs::write(&h.path, format!("# theirs\n{}", h.file())).unwrap();
    h.project = Project::load(&dir).unwrap();
    h.st.sync(&ctx, &h.project);
    assert!(h.ed().conflict.is_some());
    h.ed_mut().keep_mine();
    h.settle();
    assert!(h.ed().dirty && h.ed().conflict.is_none());
    h.key(Key::S, Modifiers::COMMAND);
    assert!(h.file() == h.ed().text());
}

#[test]
fn what_the_engine_worked_out_is_a_conflict_with_a_file_saved_meanwhile() {
    use agentee_layout::start::Reset;
    use agentee_view::engine;
    let what = Reset { routing: true, ..Default::default() };
    for place in [true, false] {
        let dir = lna();
        let file = dir.join("lna.pcb.toml");
        let bare =
            agentee_layout::start::reset(&std::fs::read_to_string(&file).unwrap(), &what).unwrap();
        std::fs::write(&file, &bare).unwrap();
        let mut h = Harness::new(&dir);
        let ctx = h.ctx.clone();
        let project = Project::load(&dir).unwrap();
        if place {
            let form = engine::ResetForm { what, place, seed: 3 };
            engine::reset(h.ed_mut(), &ctx, &project, 0, form);
        } else {
            engine::start(h.ed_mut(), &ctx, &project, 0, None, None, None);
        }
        let theirs = format!("# theirs\n{bare}");
        std::fs::write(&file, &theirs).unwrap();
        h.project = Project::load(&dir).unwrap();
        h.st.sync(&ctx, &h.project);
        h.settle();
        let mine = h.ed().text();
        assert!(mine != theirs && mine != bare, "the engine changed nothing");
        h.key(Key::S, Modifiers::COMMAND);
        assert!(h.file() == theirs, "what was saved is gone, place {place}");
        assert!(h.ed().dirty && h.ed().conflict.as_ref() == Some(&theirs));
        h.ed_mut().keep_mine();
        h.key(Key::S, Modifiers::COMMAND);
        assert!(h.file() == mine);
    }
}

#[test]
fn dragging_a_fanout_via_takes_it_out_of_the_rule() {
    use agentee_core::geom::dist;
    use agentee_core::layout::ViaSource;
    let dir = example("hdi");
    let mut h = Harness::new(&dir);
    h.select();
    for l in ["In1.Cu", "In2.Cu", "B.Cu"] {
        h.st.pcb_layers.hidden.retain(|x| x != l);
    }
    let l = &h.project.layouts[0].item;
    let v = l.vias.iter().find(|v| matches!(v.source, ViaSource::Fanout(_))).unwrap().clone();
    let to = [v.at[0] + 0.25, v.at[1] + 0.25];
    h.drag(v.at, to);
    h.settle();
    let l = h.ed().layout(&h.project, 0);
    let moved = l.vias.iter().find(|x| dist(x.at, to) < 1e-6).unwrap();
    assert!(matches!(moved.source, ViaSource::File { .. }), "{:?}", moved.source);
    assert!(!l.vias.iter().any(|x| dist(x.at, v.at) < 1e-6));
    h.ed_mut().save().unwrap();
    assert!(h.file().contains("skip_at = [["), "{}", h.file());
    let saved = Project::load(&dir).unwrap();
    let vias = &saved.layouts[0].item.vias;
    assert!(vias.iter().any(|x| dist(x.at, to) < 1e-6 && x.name == v.name));
    assert!(!vias.iter().any(|x| dist(x.at, v.at) < 1e-6));
}

#[test]
fn routing_one_connection_closes_it() {
    let dir = lna();
    let mut h = Harness::new(&dir);
    let l = &h.project.layouts[0].item;
    let t = l.tracks.iter().find(|t| l.nets[t.net].name == "LED_A").unwrap().source;
    let ctx = h.ctx.clone();
    let project = Project::load(&dir).unwrap();
    h.ed_mut().delete_track(&ctx, &project, 0, t);
    h.settle();
    let open = h.ed().layout(&h.project, 0).ratsnest.clone();
    assert_eq!(open.len(), 1, "{open:?}");
    let (a, b, n) = open[0];
    h.ed_mut().route_connection(&ctx, &project, 0, n, Some((a, b)));
    h.settle();
    h.settle();
    assert!(h.ed().note.is_none(), "{:?}", h.ed().note);
    assert!(h.ed().layout(&h.project, 0).ratsnest.is_empty());
}

#[test]
fn a_selected_track_over_a_pad_drags_before_the_pad() {
    let dir = lna();
    let mut h = Harness::new(&dir);
    h.select();
    let l = &h.project.layouts[0].item;
    let (t, part) = l
        .tracks
        .iter()
        .find_map(|t| {
            let p0 = t.points[0];
            let part = l.parts.iter().find(|p| {
                p.pads
                    .iter()
                    .any(|q| q.outlines.iter().any(|o| agentee_core::geom::point_in_polygon(p0, o)))
            })?;
            Some((t.clone(), part.reference.clone()))
        })
        .expect("a track that ends in a pad");
    let before = part_at(&h.project, &part);
    h.click(t.points[0]);
    assert_eq!(h.ed().sel, Some(Sel::Part(part.clone())), "the pad wins the first click");
    h.click(t.points[0]);
    assert_eq!(h.ed().sel, Some(Sel::Track(t.source)), "a second click cycles to the track");
    let to = [t.points[0][0], t.points[0][1] + 0.5];
    h.drag(t.points[0], to);
    h.settle();
    let l = h.ed().layout(&h.project, 0);
    let moved = l.tracks.iter().find(|x| x.source == t.source).unwrap();
    assert!(agentee_core::geom::dist(moved.points[0], to) < 0.03, "{:?}", moved.points[0]);
    let p = l.parts.iter().find(|p| p.reference == part).unwrap();
    assert_eq!(p.at.to_mm(), before);
}

#[test]
fn the_engine_runs_into_the_editor_and_waits_for_save() {
    let dir = example("hdi");
    let mut h = Harness::new(&dir);
    let before = h.file();
    let ctx = h.ctx.clone();
    let project = Project::load(&dir).unwrap();
    h.ed_mut().engine_set(&ctx, &project, 0, "detail", "rounds", Some(12.into()));
    agentee_view::engine::start(h.ed_mut(), &ctx, &project, 0, None, None, None);
    assert!(agentee_view::engine::running(h.ed()));
    h.settle();
    assert!(h.ed().dirty);
    assert_eq!(h.file(), before);
    let text = h.ed().text();
    assert!(text.contains("[engine.detail]\nrounds = 12"), "{text}");
    assert!(text.contains("# plan route"), "the engine wrote its route plan");
    h.key(Key::Z, Modifiers::COMMAND);
    h.settle();
    assert!(!h.ed().text().contains("# plan route"), "one undo takes the run back");
}

#[test]
fn reset_clears_routing_and_places_again_in_one_undo() {
    use agentee_layout::start::Reset;
    use agentee_view::engine::ResetForm;
    let dir = lna();
    let mut h = Harness::new(&dir);
    let ctx = h.ctx.clone();
    let project = Project::load(&dir).unwrap();
    let before = part_at(&project, "C1");
    let form =
        ResetForm { what: Reset { routing: true, ..Default::default() }, place: true, seed: 3 };
    agentee_view::engine::reset(h.ed_mut(), &ctx, &project, 0, form);
    h.settle();
    let l = h.ed().layout(&h.project, 0);
    assert!(l.tracks.is_empty() && !l.ratsnest.is_empty());
    let after = l.parts.iter().find(|p| p.reference == "C1").unwrap().at.to_mm();
    assert_ne!(after, before, "the placer ran");
    assert!(h.ed().layout(&h.project, 0).vias.is_empty());
    h.key(Key::Z, Modifiers::COMMAND);
    h.settle();
    assert!(!h.ed().dirty);
}

#[test]
fn a_new_layout_comes_with_every_part_placed() {
    let dir = lna();
    let project = Project::load(&dir).unwrap();
    let mut form = agentee_view::newlayout::Form::new(&project);
    assert_eq!(form.name, "lna-2");
    form.seed = 2;
    let (path, text, inputs) = agentee_view::newlayout::create(&project, &dir, &form).unwrap();
    agentee_view::newlayout::write(&path, &text, inputs.as_ref(), form.seed).unwrap();
    let p = Project::load(&dir).unwrap();
    let l = p.layouts.iter().find(|l| l.name == "lna-2").unwrap();
    assert_eq!(l.item.parts.len(), project.layouts[0].item.parts.len());
    let unplaced: Vec<_> = l.diags.iter().filter(|d| d.message.contains("is not placed")).collect();
    assert!(unplaced.is_empty(), "{unplaced:?}");
    assert!(agentee_view::newlayout::create(&p, &dir, &form).is_err(), "names stay unique");
}

/// Nets A and B leave U1 crossed, so that swapping its two pins untangles them.
fn crossed() -> PathBuf {
    let dir = lna();
    for f in ["lna.sch.toml", "lna.pcb.toml", "lna.board.toml"] {
        std::fs::remove_file(dir.join(f)).unwrap();
    }
    let mut symbol = String::from("name = \"IO\"\nreference = \"U\"\nfootprint = \"IO\"\n");
    let mut footprint = String::from("name = \"IO\"\nmount = \"smd\"\n");
    let mut sch = String::from(
        "name = \"s\"\nboard = \"b\"\n[[parts]]\nref = \"U1\"\nsymbol = \"IO\"\nat = [10.16, 20.32]\n",
    );
    for (n, net, y) in [(1, "A", -2.54), (2, "B", 2.54)] {
        symbol += &format!(
            "[[pins]]\nnumber = \"{n}\"\nname = \"IO_L{n}P_T0_14\"\ntype = \"bidirectional\"\n\
             at = [5.08, {y}]\nside = \"right\"\n"
        );
        footprint += &format!(
            "[[pads]]\nnumber = \"{n}\"\nkind = \"smd\"\nshape = \"rect\"\nat = [0, {y}]\n\
             size = [0.5, 0.5]\nlayers = [\"F.Cu\", \"F.Mask\"]\n"
        );
        sch += &format!(
            "[[parts]]\nref = \"R{n}\"\nsymbol = \"R\"\nvalue = \"1k\"\nat = [{}, 20.32]\n\
             [[nets]]\nname = \"{net}\"\npins = [\"U1.{n}\", \"R{n}.1\"]\n",
            20.32 * (n + 1) as f64
        );
    }
    let board = "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\n\
                 preset = \"jlcpcb-2l-1.6mm\"\n[[netclasses]]\nname = \"Default\"\n\
                 track_width = \"0.2mm\"\nclearance = \"0.15mm\"\n";
    let layout = "name = \"l\"\nboard = \"b\"\nschematic = \"s\"\n\
                  [[footprints]]\nref = \"U1\"\nat = [10, 10]\n\
                  [[footprints]]\nref = \"R1\"\nat = [20, 14]\n\
                  [[footprints]]\nref = \"R2\"\nat = [20, 6]\n";
    for (file, text) in [
        ("symbols/IO.sym.toml", symbol.as_str()),
        ("footprints/IO.fp.toml", &footprint),
        ("s.sch.toml", &sch),
        ("b.board.toml", board),
        ("l.pcb.toml", layout),
    ] {
        std::fs::write(dir.join(file), text).unwrap();
    }
    dir
}

/// The pin swap controls of U1.
struct Swapper {
    ctx: egui::Context,
    project: Project,
    ed: agentee_view::edit::Editor,
}

impl Swapper {
    fn frame(&mut self, events: Vec<Event>) -> Vec<(String, Pos2)> {
        fn texts(shape: &egui::Shape, seen: &mut Vec<(String, Pos2)>) {
            match shape {
                egui::Shape::Text(t) => {
                    seen.push((t.galley.text().into(), t.pos + t.galley.size() / 2.0))
                }
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, seen)),
                _ => {}
            }
        }
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        };
        let (project, ed) = (&self.project, &mut self.ed);
        let mut out =
            self.ctx.run_ui(raw, |ui| agentee_view::engine::pinswap(ui, project, 0, ed, "U1"));
        out.textures_delta.clear();
        let mut seen = Vec::new();
        out.shapes.iter().for_each(|s| texts(&s.shape, &mut seen));
        seen
    }

    fn says(&mut self, text: &str) -> bool {
        self.frame(vec![]).iter().any(|(t, _)| t.contains(text))
    }

    fn press(&mut self, label: &str) {
        let seen = self.frame(vec![]);
        let at = seen.iter().find(|(t, _)| t == label).unwrap_or_else(|| panic!("{seen:?}")).1;
        self.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            let (button, modifiers) = (PointerButton::Primary, Modifiers::NONE);
            self.frame(vec![Event::PointerButton { pos: at, button, pressed, modifiers }]);
        }
    }

    fn found(&mut self) {
        let start = std::time::Instant::now();
        while !self.says("WRITE TO THE SCHEMATIC") {
            assert!(start.elapsed() < std::time::Duration::from_secs(60), "no swap was found");
            std::thread::sleep(std::time::Duration::from_millis(10));
            agentee_view::engine::poll(&mut self.ed, &self.ctx, &self.project, 0);
        }
    }

    fn reload(&mut self, dir: &Path) {
        self.project = Project::load(dir).unwrap();
        self.ed.sync(&self.ctx, &self.project, 0);
    }
}

#[test]
fn a_pin_swap_is_not_written_over_a_schematic_that_was_reloaded() {
    for (theirs, while_searching) in [(true, true), (true, false), (false, true), (false, false)] {
        let dir = crossed();
        let file = dir.join("s.sch.toml");
        let read = || std::fs::read_to_string(&file).unwrap();
        let ctx = egui::Context::default();
        egui_bench::install(&ctx);
        let project = Project::load(&dir).unwrap();
        let ed = agentee_view::edit::Editor::open(&project, 0).unwrap();
        let mut s = Swapper { ctx, project, ed };
        s.press("PINSWAP");
        if !while_searching {
            s.found();
        }
        // Somebody swaps the pins by hand, or saves another file.
        let swapped = read()
            .replace("\"U1.1\"", "\"U1.x\"")
            .replace("\"U1.2\"", "\"U1.1\"")
            .replace("\"U1.x\"", "\"U1.2\"");
        if theirs {
            std::fs::write(&file, &swapped).unwrap();
        } else {
            let layout = dir.join("l.pcb.toml");
            let text = std::fs::read_to_string(&layout).unwrap();
            std::fs::write(&layout, text + "# theirs\n").unwrap();
        }
        s.reload(&dir);
        s.found();
        s.press("WRITE TO THE SCHEMATIC");
        assert!(
            read() == swapped,
            "theirs {theirs}, while searching {while_searching}: {}",
            read()
        );
        assert_eq!(s.says("s.sch.toml changed since it was read"), theirs);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
