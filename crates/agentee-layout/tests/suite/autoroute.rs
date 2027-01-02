use agentee_core::layout::Layout;
use agentee_core::project::{LayoutInputs, Project};
use agentee_core::route::RouteOptions;
use agentee_layout::start::{Reset, reset};
use std::path::Path;

fn stripped(example: &str, extra: &str) -> (LayoutInputs, Layout) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(example);
    let p = Project::load(&dir).unwrap();
    let i = p.layouts.iter().position(|l| l.item.name == example).unwrap();
    let inputs = p.layout_inputs(i).unwrap();
    let text = std::fs::read_to_string(&p.layouts[i].path).unwrap() + extra;
    let text = reset(&text, &Reset { routing: true, ..Default::default() }).unwrap();
    let layout = inputs.resolve(&text).unwrap().item;
    (inputs, layout)
}

fn all() -> RouteOptions {
    RouteOptions { nets: vec!["*".into()], ..Default::default() }
}

#[test]
fn routes_every_lna_connection_within_the_rules() {
    let (inputs, layout) = stripped("lna", "");
    let r = agentee_layout::autoroute::route(&layout, &inputs.board, &all()).unwrap();
    assert_eq!(r.routed, r.connections, "{:?}", r.failed);
    assert!(r.failed.is_empty());
    assert_eq!(r.per_net.values().sum::<usize>(), r.routed);
}

#[test]
fn a_glob_leaves_plane_nets_to_their_pour() {
    let (inputs, layout) = stripped("lna", "");
    let r = agentee_layout::autoroute::route(&layout, &inputs.board, &all()).unwrap();
    let planes = agentee_core::tie::plane_nets(&layout);
    assert!(!planes.is_empty());
    for n in planes {
        let name = &layout.nets[n].name;
        assert!(r.tracks.iter().all(|t| &t.net != name), "{name} was routed");
    }
}

#[test]
fn layers_hold_tracks_to_the_named_copper() {
    let (inputs, layout) = stripped("lna", "");
    let opts = RouteOptions { layers: vec!["F.Cu".into()], ..all() };
    let r = agentee_layout::autoroute::route(&layout, &inputs.board, &opts).unwrap();
    assert!(r.tracks.iter().any(|t| t.layer == "F.Cu"));
    for t in r.tracks.iter().filter(|t| t.layer != "F.Cu") {
        let len: f64 = t.points.windows(2).map(|w| agentee_core::geom::dist(w[0], w[1])).sum();
        let ends = [t.points[0], *t.points.last().unwrap()];
        let at_via = r.vias.iter().any(|v| {
            v.net == t.net && ends.iter().any(|e| agentee_core::geom::dist(*e, v.at) < 1e-6)
        });
        assert!(len < 2.0 && at_via, "{} runs {len:.2} mm on {}", t.net, t.layer);
    }
}

#[test]
fn an_unknown_layer_or_via_is_an_error() {
    let (inputs, layout) = stripped("lna", "");
    let bad = RouteOptions { layers: vec!["X.Cu".into()], ..all() };
    assert!(agentee_layout::autoroute::route(&layout, &inputs.board, &bad).is_err());
    let bad = RouteOptions { via: vec!["nope".into()], ..all() };
    assert!(agentee_layout::autoroute::route(&layout, &inputs.board, &bad).is_err());
}

#[test]
fn via_budgeted_lanes_keep_their_budget() {
    let extra = "\n[[interfaces]]\nname = \"rf\"\nnets = [\"RF_*\"]\nmax_vias = 0\n";
    let (inputs, layout) = stripped("lna", extra);
    let r = agentee_layout::autoroute::route(&layout, &inputs.board, &all()).unwrap();
    assert_eq!(r.routed, r.connections, "{:?}", r.failed);
    assert!(r.vias.iter().all(|v| !v.net.starts_with("RF_")));
}

#[test]
fn a_connection_longer_than_the_search_window_fails_at_once() {
    let (inputs, layout) = stripped("lna", "");
    let opts = RouteOptions { grid: 0.004, ..all() };
    let t = std::time::Instant::now();
    let r = agentee_layout::autoroute::route(&layout, &inputs.board, &opts).unwrap();
    let wide: Vec<_> = r.failed.iter().filter(|f| f.reason.contains("one search window")).collect();
    assert!(!wide.is_empty(), "{:?}", r.failed);
    let limit = if cfg!(debug_assertions) { 300 } else { 30 };
    assert!(t.elapsed().as_secs() < limit, "{:?}", t.elapsed());
}

#[test]
fn a_connection_left_over_gets_another_go() {
    // All of it fits on one layer, but the first go joins 25 of the 26.
    let (inputs, layout) = stripped("preamp", "");
    let opts = RouteOptions { layers: vec!["F.Cu".into()], grid: 0.1, bend_cost: 1.0, ..all() };
    let r = agentee_layout::autoroute::route(&layout, &inputs.board, &opts).unwrap();
    assert_eq!(r.routed, r.connections, "{:?}", r.failed);
}

/// The board with a second type of via, which is the first in its list and which no class asks for.
fn with_another_via(
    mut inputs: agentee_core::project::LayoutInputs,
) -> agentee_core::project::LayoutInputs {
    let mut other = inputs.board.vias[0].clone();
    for class in &mut inputs.board.netclasses {
        class.via = vec![other.name.clone()];
    }
    other.name = "other".into();
    inputs.board.vias.insert(0, other);
    inputs
}

/// Runs the engine on an example after `change` to the section of its route.
fn run_with(
    example: &str,
    stage: &str,
    change: impl Fn(&str) -> String,
) -> Result<agentee_layout::RunReport, String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(example);
    let p = Project::load(&dir).unwrap();
    let inputs = with_another_via(p.layout_inputs(0).unwrap());
    let text = std::fs::read_to_string(&p.layouts[0].path).unwrap();
    let (a, b) = (text.find("# plan route\n").unwrap(), text.find("# end plan route\n").unwrap());
    let text = format!("{}{}{}", &text[..a], change(&text[a..b]), &text[b..]);
    let run = agentee_layout::Run {
        from: Some(stage.into()),
        to: Some(stage.into()),
        only: None,
        watch: None,
        stop: None,
    };
    agentee_layout::run_text(&inputs, &text, &run)
}

#[test]
fn finishing_stops_at_a_via_of_an_unknown_type() {
    let run = run_with("ladder-vcf", "finish", |s| s.replacen("\"std\"", "\"sdt\"", 1));
    let Err(why) = run else { panic!("it took the via for another") };
    assert!(why.contains("the board has no via `sdt`; it has other, std"), "{why}");
}

#[test]
fn finishing_keeps_vias_of_the_route_that_name_no_type() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/ladder-vcf");
    let inputs = with_another_via(Project::load(&dir).unwrap().layout_inputs(0).unwrap());
    let spots = |text: &str| -> Vec<(usize, [f64; 2])> {
        let l = inputs.resolve(text).unwrap().item;
        assert!(l.vias.iter().all(|v| v.name == "std"), "a via got another type");
        l.vias.iter().map(|v| (v.net, v.at)).collect()
    };
    let named = run_with("ladder-vcf", "finish", |s| s.to_string()).unwrap();
    let unnamed = run_with("ladder-vcf", "finish", |s| {
        // The first two vias of a net become one row, and none has a type.
        let mut doc = s.parse::<toml_edit::DocumentMut>().unwrap();
        let vias = doc["vias"].as_array_of_tables_mut().unwrap();
        let of = |t: &toml_edit::Table| t["net"].as_str().unwrap().to_string();
        let at = |t: &toml_edit::Table, k: usize| {
            let v = t["at"].as_array().unwrap().get(k).unwrap();
            v.as_float().or(v.as_integer().map(|i| i as f64)).unwrap()
        };
        let pairs = (0..vias.len()).flat_map(|i| (i + 1..vias.len()).map(move |j| (i, j)));
        let same = |&(i, j): &(usize, usize)| of(vias.get(i).unwrap()) == of(vias.get(j).unwrap());
        let (i, j) = pairs.into_iter().find(same).unwrap();
        let step = |k| at(vias.get(j).unwrap(), k) - at(vias.get(i).unwrap(), k);
        let pitch: toml_edit::Array = [step(0), step(1)].into_iter().collect();
        let row = vias.get_mut(i).unwrap();
        row["count"] = toml_edit::value(2);
        row["pitch"] = toml_edit::value(pitch);
        vias.remove(j);
        vias.iter_mut().for_each(|t| assert!(t.remove("via").is_some()));
        // Older versions wrote no type like this.
        vias.get_mut(i).unwrap()["via"] = toml_edit::value("");
        let doc = doc.to_string();
        spots(&format!(
            "name = \"ladder-vcf\"\nboard = \"ladder-vcf\"\nschematic = \"ladder-vcf\"\n{doc}"
        ));
        doc
    })
    .unwrap();
    let (named, unnamed) = (spots(&named.text), spots(&unnamed.text));
    assert!(named.len() > 40);
    let near = |a: &(usize, [f64; 2]), b: &(usize, [f64; 2])| {
        a.0 == b.0 && agentee_core::geom::dist(a.1, b.1) < 1e-3
    };
    let moved: Vec<_> = named.iter().filter(|a| !unnamed.iter().any(|b| near(a, b))).collect();
    assert!(moved.is_empty() && named.len() == unnamed.len(), "{} moved: {moved:?}", moved.len());
}

#[test]
fn a_new_route_says_which_nets_are_gone() {
    let track =
        "\n[[tracks]]\nnet = \"GONE\"\nlayer = \"F.Cu\"\npoints = [[1.0, 1.0], [3.0, 1.0]]\n";
    let r = run_with("preamp", "global", |s| format!("{s}{track}")).unwrap();
    let notes: Vec<&String> = r.phases.iter().flat_map(|p| &p.notes).collect();
    assert!(notes.iter().any(|n| n.contains("old route of GONE is deleted")), "{notes:?}");
}
