use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_agentee")
}

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("agentee-edit-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("symbols")).unwrap();
    std::fs::create_dir_all(d.join("footprints")).unwrap();
    crate::copy::copy_files(
        &crate::copy::example_dir("lna"),
        &d,
        &[
            "symbols/R.sym.toml",
            "symbols/C.sym.toml",
            "footprints/R_0402_1005Metric.fp.toml",
            "footprints/C_0402_1005Metric.fp.toml",
        ],
    );
    d
}

fn run(d: &Path, args: &[&str]) -> (String, String, bool) {
    let out = Command::new(bin()).args(args).current_dir(d).output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.success(),
    )
}

fn edit(d: &Path, args: &[&str]) -> String {
    let mut all = vec!["edit"];
    all.extend_from_slice(args);
    let (out, err, ok) = run(d, &all);
    assert!(ok, "agentee {all:?} failed: {err}{out}");
    out
}

fn sch(d: &Path, file: &str) -> String {
    std::fs::read_to_string(d.join(file)).unwrap()
}

#[test]
fn adds_parts_and_nets_by_pin_name() {
    let d = dir("sch");
    std::fs::write(
        d.join("b.board.toml"),
        "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\npreset = \"jlcpcb-2l-1.6mm\"\n\
         [[netclasses]]\nname = \"Default\"\ntrack_width = \"0.2mm\"\nclearance = \"0.15mm\"\n\
         [[netclasses]]\nname = \"Signal\"\ntrack_width = \"0.2mm\"\nclearance = \"0.15mm\"\n\
         [[netclasses]]\nname = \"Power\"\ntrack_width = \"0.5mm\"\nclearance = \"0.15mm\"\n",
    )
    .unwrap();
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\nboard = \"b\"\n").unwrap();

    edit(&d, &["sch", "t", "add", "R1", "R", "1k", "--footprint", "R_0402_1005Metric"]);
    edit(&d, &["sch", "t", "add", "R2", "R", "10k"]);
    edit(&d, &["sch", "t", "net", "MID", "R1.2", "R2.1", "--class", "Signal"]);
    edit(&d, &["sch", "t", "nc", "R2.2"]);

    let text = sch(&d, "t.sch.toml");
    assert!(text.contains("ref = \"R1\""), "{text}");
    assert!(text.contains("symbol = \"R\""), "{text}");
    assert!(text.contains("pins = [\"R1.2\", \"R2.1\"]"), "{text}");
    assert!(text.contains("class = \"Signal\""), "{text}");
    assert!(text.contains("no_connect = [\"R2.2\"]"), "{text}");
    assert!(text.contains("at = [5.08, 0.0]"), "{text}");
}

#[test]
fn add_takes_a_ref_and_symbol_with_no_value() {
    let d = dir("novalue");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    edit(&d, &["sch", "t", "add", "R7", "R", "--footprint", "R_0402_1005Metric"]);
    let text = sch(&d, "t.sch.toml");
    assert!(text.contains("ref = \"R7\""), "{text}");
    assert!(!text.contains("value"), "{text}");
}

#[test]
fn a_batch_error_names_the_line_it_is_on() {
    let d = dir("lineno");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    for bad in ["add R2 nothing", "net A R9.1", "add R2 R --rotation", "net A \"R1.1"] {
        std::fs::write(d.join("cmds"), format!("# parts\nadd R1 R 1k\n{bad}\n")).unwrap();
        let (_, err, ok) = run(&d, &["edit", "sch", "t", "cmds"]);
        assert!(!ok && err.contains("line 3: "), "{bad}: {err}");
    }
}

const TWO_LAYER: &str = "fab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\npreset = \"jlcpcb-2l-1.6mm\"\n\
     [[netclasses]]\nname = \"Default\"\ntrack_width = \"0.2mm\"\nclearance = \"0.15mm\"\n";

#[test]
fn a_new_layout_takes_the_only_board_and_schematic_as_check_does() {
    let d = dir("onlyrefs");
    std::fs::write(d.join("b.board.toml"), format!("name = \"b\"\n{TWO_LAYER}")).unwrap();
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    std::fs::write(d.join("l.pcb.toml"), "name = \"l\"\n").unwrap();
    edit(&d, &["sch", "t", "add", "R1", "R", "1k", "--footprint", "R_0402_1005Metric"]);
    edit(&d, &["sch", "t", "net", "A", "R1.1"]);
    edit(&d, &["sch", "t", "nc", "R1.2"]);
    let (out, _, _) = run(&d, &["edit", "pcb", "l", "place", "R1", "5,5"]);
    assert!(out.contains("R1 placed at 5,5"), "{out}");
    run(&d, &["silk", "l"]);
    edit(&d, &["pcb", "l", "zone", "A", "--layers", "B.Cu"]);

    std::fs::write(d.join("c.board.toml"), format!("name = \"c\"\n{TWO_LAYER}")).unwrap();
    std::fs::write(d.join("u.sch.toml"), "name = \"u\"\n").unwrap();
    let (_, err, ok) = run(&d, &["edit", "pcb", "l", "zone", "A", "--layers", "F.Cu"]);
    assert!(!ok && err.contains("agentee edit pcb l schematic NAME"), "{err}");
    run(&d, &["edit", "pcb", "l", "schematic", "t"]);
    let (_, err, ok) = run(&d, &["edit", "pcb", "l", "zone", "A", "--layers", "F.Cu"]);
    assert!(!ok && err.contains("agentee edit pcb l board NAME"), "{err}");
    edit(&d, &["pcb", "l", "board", "b"]);
}

#[test]
fn added_parts_do_not_land_on_each_other() {
    let d = dir("spacing");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    let side = |first: u32| {
        (first..first + 8)
            .map(|n| format!("{{ number = \"{n}\", name = \"P{n}\", type = \"passive\" }}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    std::fs::write(
        d.join("symbols/BIG.sym.toml"),
        format!(
            "name = \"BIG\"\nreference = \"U\"\n[[bodies]]\nleft = [{}]\nright = [{}]\n",
            side(1),
            side(9)
        ),
    )
    .unwrap();
    let mut out = String::new();
    for (r, s) in [("R1", "R"), ("U1", "BIG"), ("U2", "BIG"), ("C1", "C")] {
        out = edit(&d, &["sch", "t", "add", r, s]);
    }
    assert!(!out.contains("body overlaps"), "{out}\n{}", sch(&d, "t.sch.toml"));
}

#[test]
fn unrouted_names_the_pads_narrower_than_the_class_track_and_the_fix() {
    let d = dir("neck");
    let wide = TWO_LAYER.replace("track_width = \"0.2mm\"", "track_width = \"1mm\"");
    std::fs::write(d.join("b.board.toml"), format!("name = \"b\"\n{wide}")).unwrap();
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    std::fs::write(d.join("l.pcb.toml"), "name = \"l\"\n").unwrap();
    for r in ["R1", "R2", "R3"] {
        edit(&d, &["sch", "t", "add", r, "R", "--footprint", "R_0402_1005Metric"]);
    }
    edit(&d, &["sch", "t", "net", "A", "R1.1", "R2.1", "R3.1"]);
    edit(&d, &["sch", "t", "nc", "R1.2", "R2.2", "R3.2"]);
    for (r, at) in [("R1", "5,5"), ("R2", "10,5"), ("R3", "20,15")] {
        run(&d, &["edit", "pcb", "l", "place", r, at]);
    }
    let (before, _, _) = run(&d, &["check"]);
    assert!(before.contains("[unrouted]") && !before.contains("neckdown"), "{before}");
    run(&d, &["edit", "pcb", "l", "track", "A", "F.Cu", "4.49,5", "9.49,5"]);
    let (after, _, _) = run(&d, &["check"]);
    assert!(after.contains("R3.1 is narrower than the 1 mm track of class Default"), "{after}");
    assert!(after.contains("agentee edit board b class Default --neckdown 2mm"), "{after}");
}

#[test]
fn warnings_from_a_first_board_say_what_to_do_next() {
    let d = dir("nextstep");
    let fp = d.join("footprints/R_0402_1005Metric.fp.toml");
    let thin = std::fs::read_to_string(&fp).unwrap()
        + "\n[[graphics]]\nkind = \"line\"\nstart = [0.0, 1.0]\nend = [1.0, 1.0]\nwidth = 0.12\nlayer = \"F.SilkS\"\n";
    std::fs::write(&fp, thin).unwrap();
    std::fs::write(d.join("b.board.toml"), format!("name = \"b\"\n{TWO_LAYER}")).unwrap();
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    std::fs::write(d.join("l.pcb.toml"), "name = \"l\"\n").unwrap();
    for r in ["R1", "R2"] {
        edit(
            &d,
            &["sch", "t", "add", r, "R", "--footprint", "R_0402_1005Metric", "--at", "5.08,5.08"],
        );
    }
    let (check, _, _) = run(&d, &["check"]);
    assert!(check.contains("set `width = 0.15` or more on those [[graphics]]"), "{check}");
    assert!(check.contains("agentee edit sch t move R1 X,Y"), "{check}");
    assert!(check.contains("`agentee edit pcb l place R1 X,Y`"), "{check}");
    let (_, err, ok) = run(&d, &["edit", "sch", "t", "nc", "R1.1"]);
    assert!(!err.contains("--flag"), "{err} {ok}");
    let (_, err, _) = run(&d, &["edit", "pcb", "l", "board", "b", "c"]);
    assert!(err.contains("`c` is one word too many") && err.contains("help"), "{err}");
    let (out, _, _) = run(&d, &["edit", "sch", "t", "note", "x"]);
    assert!(out.contains("`agentee check` lists them"), "{out}");
}

#[test]
fn layout_names_the_unrouted_pads_it_leaves() {
    let d = dir("layoutopen");
    std::fs::write(d.join("b.board.toml"), format!("name = \"b\"\n{TWO_LAYER}")).unwrap();
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    std::fs::write(d.join("l.pcb.toml"), "name = \"l\"\n").unwrap();
    for r in ["R1", "R2"] {
        edit(&d, &["sch", "t", "add", r, "R", "--footprint", "R_0402_1005Metric"]);
    }
    edit(&d, &["sch", "t", "net", "A", "R1.1", "R2.1"]);
    edit(&d, &["sch", "t", "nc", "R1.2", "R2.2"]);
    let (out, err, ok) = run(&d, &["layout", "l", "--to", "place", "--dry-run"]);
    assert!(ok && out.contains("net A: [unrouted] 1 unrouted: "), "{out}{err}");
    let (out, err, _) = run(&d, &["layout", "l", "--dry-run"]);
    assert!(!out.contains("[unrouted]"), "{out}{err}");
}

#[test]
fn pin_names_resolve_to_numbers() {
    let d = dir("pinnames");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    let out = edit(&d, &["sch", "t", "add", "R1", "R", "1k"]);
    assert!(!out.contains("\"R1.2\""), "no facts in text mode: {out}");
    edit(&d, &["sch", "t", "net", "A", "R1.2"]);
    let text = sch(&d, "t.sch.toml");
    assert!(text.contains("pins = [\"R1.2\"]"), "{text}");
}

#[test]
fn one_load_for_a_whole_script() {
    let d = dir("script");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    let script = d.join("build.txt");
    std::fs::write(
        &script,
        "# a divider\nadd R1 R 1k --footprint R_0402_1005Metric\nadd R2 R 10k\n\
         net MID R1.2 R2.1\nnc R2.2\nnote \"voltage divider\"\n",
    )
    .unwrap();
    let out = run(&d, &["edit", "sch", script.to_str().unwrap()]);
    assert!(out.2, "{}", out.1);
    let text = sch(&d, "t.sch.toml");
    assert!(text.contains("ref = \"R2\""), "{text}");
    assert!(text.contains("pins = [\"R1.2\", \"R2.1\"]"), "{text}");
    assert!(text.contains("description = \"voltage divider\""), "{text}");
}

#[test]
fn a_script_names_its_item_when_there_are_several() {
    let d = dir("named-script");
    std::fs::write(d.join("a.sch.toml"), "name = \"a\"\n").unwrap();
    std::fs::write(d.join("b.sch.toml"), "name = \"b\"\n").unwrap();

    let (_, err, ok) = run(&d, &["edit", "sch", "-"]);
    assert!(!ok);
    assert!(err.contains("agentee edit sch NAME -") && err.contains("a, b"), "{err}");

    let mut child = Command::new(bin())
        .args(["edit", "sch", "b", "-"])
        .current_dir(&d)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(
        child.stdin.as_mut().unwrap(),
        b"add R1 R 1k\nadd R2 R 10k\nnet MID R1.2 R2.1\n",
    )
    .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(sch(&d, "b.sch.toml").contains("pins = [\"R1.2\", \"R2.1\"]"));
    assert_eq!(sch(&d, "a.sch.toml"), "name = \"a\"\n");

    let script = d.join("build.txt");
    std::fs::write(&script, "nc R2.2\n").unwrap();
    edit(&d, &["sch", "b", script.to_str().unwrap()]);
    assert!(sch(&d, "b.sch.toml").contains("no_connect = [\"R2.2\"]"));
}

#[test]
fn a_pin_moves_when_it_joins_another_net() {
    let d = dir("move");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    edit(&d, &["sch", "t", "add", "R1", "R", "1k"]);
    edit(&d, &["sch", "t", "add", "R2", "R", "10k"]);
    edit(&d, &["sch", "t", "net", "A", "R1.1", "R1.2"]);
    edit(&d, &["sch", "t", "net", "B", "R2.1", "R1.2"]);
    let text = sch(&d, "t.sch.toml");
    assert!(text.contains("pins = [\"R1.1\"]"), "{text}");
    assert!(text.contains("pins = [\"R2.1\", \"R1.2\"]"), "{text}");
    let count = |net: &str| -> usize {
        sch(&d, "t.sch.toml")
            .split("name = \"")
            .find(|chunk| chunk.starts_with(&format!("{net}\"")))
            .and_then(|chunk| chunk.split_once("pins = ["))
            .and_then(|(_, rest)| rest.split_once(']'))
            .map(|(pins, _)| pins.split(',').count())
            .unwrap_or(0)
    };
    assert_eq!(count("A"), 1, "R1.1 is the only pin left on A");
    assert_eq!(count("B"), 2, "R1.2 moved to B");
}

#[test]
fn comments_and_formatting_survive() {
    let d = dir("keep");
    std::fs::write(
        d.join("t.sch.toml"),
        "# the top sheet\nname = \"t\"  # trailing note\n\n[[parts]]\nref = \"R1\"\n\
         symbol = \"R\"\nvalue = \"1k\"\nat = [10.16, 20.32]\n",
    )
    .unwrap();
    edit(&d, &["sch", "t", "net", "A", "R1.1"]);
    let text = sch(&d, "t.sch.toml");
    assert!(text.contains("# the top sheet"), "{text}");
    assert!(text.contains("# trailing note"), "{text}");
    assert!(text.contains("at = [10.16, 20.32]"), "{text}");
}

#[test]
fn board_and_layout_edits_write_the_keys() {
    let d = dir("pcb");
    std::fs::write(
        d.join("b.board.toml"),
        "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\npreset = \"jlcpcb-2l-1.6mm\"\n\
         [[vias]]\nname = \"std\"\ndrill = \"0.3mm\"\ndiameter = \"0.6mm\"\n\
         [[netclasses]]\nname = \"Default\"\ntrack_width = \"0.2mm\"\nclearance = \"0.15mm\"\nvia = \"std\"\n",
    )
    .unwrap();
    std::fs::write(
        d.join("t.sch.toml"),
        "name = \"t\"\nboard = \"b\"\n[[parts]]\nref = \"R1\"\nsymbol = \"R\"\nvalue = \"1k\"\nat = [10.16, 20.32]\n\
         footprint = \"R_0402_1005Metric\"\n[[parts]]\nref = \"R2\"\nsymbol = \"R\"\nvalue = \"10k\"\nat = [20.32, 20.32]\n\
         footprint = \"R_0402_1005Metric\"\n\
         [[nets]]\nname = \"A\"\nclass = \"Default\"\npins = [\"R1.1\", \"R2.1\"]\n\
         [[nets]]\nname = \"GND\"\nclass = \"Default\"\nstyle = \"power\"\npins = [\"R1.2\", \"R2.2\"]\n",
    )
    .unwrap();
    std::fs::write(d.join("t.pcb.toml"), "name = \"t\"\nboard = \"b\"\nschematic = \"t\"\n")
        .unwrap();

    edit(
        &d,
        &[
            "board",
            "b",
            "class",
            "Power",
            "--track-width",
            "0.5mm",
            "--current",
            "1A",
            "--via",
            "std",
        ],
    );
    let board = std::fs::read_to_string(d.join("b.board.toml")).unwrap();
    assert!(board.contains("name = \"Power\""), "{board}");
    assert!(board.contains("current = \"1A\""), "{board}");

    run(
        &d,
        &[
            "edit",
            "board",
            "b",
            "class",
            "Mains",
            "--track-width",
            "0.5mm",
            "--voltage",
            "230VAC",
            "--via",
            "std",
        ],
    );
    let board = std::fs::read_to_string(d.join("b.board.toml")).unwrap();
    assert!(board.contains("voltage = \"230VAC\""), "{board}");
    let (_, err, ok) = run(&d, &["edit", "board", "b", "class", "Mains", "--voltage", "230 amps"]);
    assert!(!ok && err.contains("unknown voltage unit"), "{err}");
    run(
        &d,
        &[
            "edit",
            "board",
            "b",
            "class",
            "Mains",
            "--own-voltage",
            "15VDC",
            "--description",
            "line, neutral and the fuse",
        ],
    );
    let board = std::fs::read_to_string(d.join("b.board.toml")).unwrap();
    assert!(board.contains("own_voltage = \"15VDC\""), "{board}");
    assert!(board.contains("description = \"line, neutral and the fuse\""), "{board}");

    edit(&d, &["board", "b", "outline", "--size", "40,25", "--corner-radius", "2mm"]);
    let board = std::fs::read_to_string(d.join("b.board.toml")).unwrap();
    assert!(board.contains("size = [40.0, 25.0]"), "{board}");

    let script = d.join("pcb.txt");
    std::fs::write(
        &script,
        "place R1 10,10\nplace R2 12,10\ntrack A F.Cu 10,9.5 12,9.5\nvia GND 11,8 --via std\n         zone GND --layers F.Cu --priority 1\n",
    )
    .unwrap();
    let out = run(&d, &["edit", "pcb", script.to_str().unwrap()]);
    assert!(out.0.contains("A"), "the track and zone did not land: {}\n{}", out.0, out.1);
    let pcb = std::fs::read_to_string(d.join("t.pcb.toml")).unwrap();
    for want in [
        "ref = \"R1\"",
        "at = [10.0, 10.0]",
        "[[tracks]]",
        "points = [[10.0, 9.5], [12.0, 9.5]]",
        "[[vias]]",
        "via = \"std\"",
        "[[zones]]",
        "priority = 1",
    ] {
        assert!(pcb.contains(want), "missing {want} in\n{pcb}");
    }

    run(&d, &["edit", "pcb", "t", "title", "Buggy Guard v1.0"]);
    let pcb = std::fs::read_to_string(d.join("t.pcb.toml")).unwrap();
    assert!(pcb.contains("title = \"Buggy Guard v1.0\""), "{pcb}");
    let first_table = pcb.find('[').unwrap();
    assert!(pcb.find("title =").unwrap() < first_table, "title must stay a top level key\n{pcb}");
    run(&d, &["edit", "pcb", "t", "title", "Buggy Guard v1.1", "--at", "20,4", "--size", "2mm"]);
    let pcb = std::fs::read_to_string(d.join("t.pcb.toml")).unwrap();
    assert!(
        pcb.contains("title = { text = \"Buggy Guard v1.1\", at = [20.0, 4.0], size = \"2mm\" }"),
        "{pcb}"
    );
    run(&d, &["edit", "pcb", "t", "title", "--clear"]);
    assert!(!std::fs::read_to_string(d.join("t.pcb.toml")).unwrap().contains("title"));
}

#[test]
fn a_zone_outline_and_a_cutout_take_every_point_after_the_flag() {
    let d = dir("outline");
    std::fs::write(
        d.join("b.board.toml"),
        "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\npreset = \"jlcpcb-2l-1.6mm\"\n\
         [[vias]]\nname = \"std\"\ndrill = \"0.3mm\"\ndiameter = \"0.6mm\"\n\
         [[netclasses]]\nname = \"Default\"\ntrack_width = \"0.2mm\"\nclearance = \"0.15mm\"\nvia = \"std\"\n",
    )
    .unwrap();
    std::fs::write(
        d.join("t.sch.toml"),
        "name = \"t\"\nboard = \"b\"\n[[parts]]\nref = \"R1\"\nsymbol = \"R\"\nvalue = \"1k\"\nat = [10.16, 20.32]\n\
         footprint = \"R_0402_1005Metric\"\n\
         [[nets]]\nname = \"GND\"\nclass = \"Default\"\nstyle = \"power\"\npins = [\"R1.1\", \"R1.2\"]\n",
    )
    .unwrap();
    std::fs::write(
        d.join("t.pcb.toml"),
        "name = \"t\"\nboard = \"b\"\nschematic = \"t\"\n[[footprints]]\nref = \"R1\"\nat = [20, 10]\n",
    )
    .unwrap();

    run(
        &d,
        &[
            "edit",
            "pcb",
            "t",
            "zone",
            "GND",
            "--outline",
            "1,1",
            "9,1",
            "9,6",
            "1,6",
            "--layers",
            "F.Cu",
            "--priority",
            "2",
        ],
    );
    let pcb = sch(&d, "t.pcb.toml");
    assert!(pcb.contains("outline = [[1.0, 1.0], [9.0, 1.0], [9.0, 6.0], [1.0, 6.0]]"), "{pcb}");
    assert!(pcb.contains("layers = [\"F.Cu\"]"), "{pcb}");

    run(&d, &["edit", "pcb", "t", "zone", "GND", "--layers", "B.Cu", "--outline", "2,2 8,2 8,5"]);
    let pcb = sch(&d, "t.pcb.toml");
    assert!(pcb.contains("outline = [[2.0, 2.0], [8.0, 2.0], [8.0, 5.0]]"), "{pcb}");
    assert!(
        pcb.contains("outline = [[1.0, 1.0], [9.0, 1.0], [9.0, 6.0], [1.0, 6.0]]"),
        "a second outline is a second pour\n{pcb}"
    );

    run(
        &d,
        &["edit", "pcb", "t", "zone", "GND", "--layers", "F.Cu,B.Cu", "--outline", "2,2 8,2 8,5"],
    );
    let pcb = sch(&d, "t.pcb.toml");
    assert_eq!(pcb.matches("[[zones]]").count(), 2, "the same outline replaces its pour\n{pcb}");
    assert!(pcb.contains("layers = [\"F.Cu\", \"B.Cu\"]"), "{pcb}");

    run(&d, &["edit", "board", "b", "cutout", "--point", "12,4", "16,4", "16,8"]);
    let board = std::fs::read_to_string(d.join("b.board.toml")).unwrap();
    assert!(board.contains("points = [[12.0, 4.0], [16.0, 4.0], [16.0, 8.0]]"), "{board}");

    run(
        &d,
        &[
            "edit", "pcb", "t", "cutout", "--point", "20,2", "26,2", "26,6", "20,6", "--layers",
            "B.Cu",
        ],
    );
    let pcb = sch(&d, "t.pcb.toml");
    assert!(pcb.contains("[[cutouts]]"), "{pcb}");
    assert!(pcb.contains("points = [[20.0, 2.0], [26.0, 2.0], [26.0, 6.0], [20.0, 6.0]]"), "{pcb}");

    run(&d, &["edit", "pcb", "t", "cutout", "--point", "20,2", "26,2", "26,6", "20,6"]);
    run(&d, &["edit", "pcb", "t", "cutout", "--point", "2,2", "4,2", "4,4"]);
    let pcb = sch(&d, "t.pcb.toml");
    assert_eq!(pcb.matches("[[cutouts]]").count(), 2, "the same points replace a cutout\n{pcb}");
    assert!(!pcb.contains("layers = [\"B.Cu\"]"), "{pcb}");

    let (_, err, ok) = run(&d, &["edit", "pcb", "t", "uncutout", "10,10"]);
    assert!(!ok && err.contains("no cutout at 10,10"), "{err}");
    let (out, _, _) = run(&d, &["edit", "pcb", "t", "uncutout", "22,4"]);
    assert!(out.contains("removed 1 cutouts"), "{out}");
    let pcb = sch(&d, "t.pcb.toml");
    assert_eq!(pcb.matches("[[cutouts]]").count(), 1, "{pcb}");
    assert!(pcb.contains("points = [[2.0, 2.0], [4.0, 2.0], [4.0, 4.0]]"), "{pcb}");

    run(
        &d,
        &[
            "edit", "pcb", "t", "keepout", "--point", "10,10", "14,10", "14,14", "--layers",
            "F.Cu", "--nets", "GND",
        ],
    );
    let pcb = sch(&d, "t.pcb.toml");
    assert!(
        pcb.contains("[[keepouts]]\npoints = [[10.0, 10.0], [14.0, 10.0], [14.0, 14.0]]\nlayers = [\"F.Cu\"]\nnets = [\"GND\"]"),
        "{pcb}"
    );
    let (_, err, ok) =
        run(&d, &["edit", "pcb", "t", "keepout", "--point", "1,1", "2,1", "2,2", "--nets", "NOPE"]);
    assert!(!ok && err.contains("NOPE"), "{err}");
    let (_, err, ok) =
        run(&d, &["edit", "pcb", "t", "keepout", "--point", "1,1", "2,1", "2,2", "--nets", "X*"]);
    assert!(!ok && err.contains("X*"), "{err}");
    let (out, err, _) = run(
        &d,
        &["edit", "pcb", "t", "keepout", "--point", "1,1", "2,1", "2,2", "--nets", "G?D,GN*"],
    );
    let pcb = sch(&d, "t.pcb.toml");
    assert!(pcb.contains("nets = [\"G?D\", \"GN*\"]"), "{out}{err}{pcb}");
    run(&d, &["edit", "pcb", "t", "unkeepout", "1.8,1.2"]);
    let (out, _, _) = run(&d, &["edit", "pcb", "t", "unkeepout", "13,11"]);
    assert!(out.contains("removed 1 keepouts"), "{out}");
    assert!(!sch(&d, "t.pcb.toml").contains("[[keepouts]]"));
}

#[test]
fn bad_input_is_refused_and_nothing_is_written() {
    let d = dir("bad");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    let before = sch(&d, "t.sch.toml");
    for args in [
        vec!["sch", "t", "add", "R1", "NoSuchSymbol"],
        vec!["sch", "t", "net", "A", "R1.1"],
        vec!["sch", "t", "add", "R1", "R", "1k", "--at", "north"],
        vec!["sch", "nope", "add", "R1", "R", "1k"],
        vec!["sch", "t", "add", "R1", "R", "1k", "--colour", "red"],
    ] {
        let mut all = vec!["edit"];
        all.extend(args.iter().copied());
        let out = Command::new(bin()).args(&all).current_dir(&d).output().unwrap();
        assert!(!out.status.success(), "agentee {all:?} should have failed");
        assert!(!String::from_utf8_lossy(&out.stderr).is_empty(), "{all:?} said nothing");
        assert_eq!(before, sch(&d, "t.sch.toml"), "{all:?} wrote the file anyway");
    }
}

#[test]
fn a_class_is_allowed_before_the_board_exists() {
    let d = dir("nobody");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    edit(&d, &["sch", "t", "add", "R1", "R", "1k"]);
    edit(&d, &["sch", "t", "net", "VCC", "R1.1", "--class", "Power"]);
    assert!(sch(&d, "t.sch.toml").contains("class = \"Power\""));
    std::fs::write(
        d.join("b.board.toml"),
        "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\npreset = \"jlcpcb-2l-1.6mm\"\n\
         [[netclasses]]\nname = \"Default\"\ntrack_width = \"0.2mm\"\nclearance = \"0.15mm\"\n",
    )
    .unwrap();
    let (_, err, ok) = run(&d, &["edit", "sch", "t", "net", "VCC", "R1.1", "--class", "Nope"]);
    assert!(!ok, "a class the board does not have must be refused");
    assert!(err.contains("Nope"), "{err}");
}

#[test]
fn an_unknown_item_is_refused_with_the_names_it_has() {
    let d = dir("two");
    std::fs::write(d.join("a.sch.toml"), "name = \"a\"\n").unwrap();
    std::fs::write(d.join("b.sch.toml"), "name = \"b\"\n").unwrap();
    let (_, err, ok) = run(&d, &["edit", "sch", "nope", "add", "R1", "R", "1k"]);
    assert!(!ok, "an unknown schematic must fail");
    assert!(err.contains("no schematic named `nope`"), "{err}");
    assert!(err.contains("there is a, b"), "{err}");
    assert_eq!(sch(&d, "a.sch.toml"), "name = \"a\"\n");
    assert_eq!(sch(&d, "b.sch.toml"), "name = \"b\"\n");
}

#[test]
fn a_part_on_a_child_sheet_can_be_placed() {
    let d = dir("hier");
    std::fs::write(
        d.join("b.board.toml"),
        "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\npreset = \"jlcpcb-2l-1.6mm\"\n\
         [[vias]]\nname = \"std\"\ndrill = \"0.3mm\"\ndiameter = \"0.6mm\"\n\
         [[netclasses]]\nname = \"Default\"\ntrack_width = \"0.2mm\"\nclearance = \"0.15mm\"\nvia = \"std\"\n",
    )
    .unwrap();
    std::fs::write(
        d.join("top.sch.toml"),
        "name = \"top\"\nboard = \"b\"\nsheets = [\"power\", \"rf\"]\n",
    )
    .unwrap();
    std::fs::write(
        d.join("power.sch.toml"),
        "name = \"power\"\nboard = \"b\"\nsheets = [\"reg\"]\n\
         [[parts]]\nref = \"U1\"\nsymbol = \"R\"\nvalue = \"1k\"\nat = [10.16, 20.32]\n",
    )
    .unwrap();
    std::fs::write(
        d.join("reg.sch.toml"),
        "name = \"reg\"\nboard = \"b\"\n[[parts]]\nref = \"U2\"\nsymbol = \"R\"\nvalue = \"1k\"\n\
         at = [20.32, 20.32]\n",
    )
    .unwrap();
    std::fs::write(d.join("rf.sch.toml"), "name = \"rf\"\nboard = \"b\"\n").unwrap();
    std::fs::write(d.join("p.pcb.toml"), "name = \"p\"\nboard = \"b\"\nschematic = \"top\"\n")
        .unwrap();

    let (out, _, _) = run(&d, &["edit", "pcb", "p", "--json", "place", "U1", "12,8"]);
    assert!(out.contains("\"U1 placed at 12,8\""), "{out}");
    assert!(out.contains("sheet power"), "the sheet should be named: {out}");
    let (out, err, _) = run(&d, &["edit", "pcb", "p", "place", "U2", "14,8"]);
    assert!(!err.starts_with("error:"), "a part two sheets down must place: {err}");
    assert!(out.contains("U2 placed"), "{out}");
    assert!(sch(&d, "p.pcb.toml").contains("ref = \"U2\""));
    assert!(!sch(&d, "p.pcb.toml").contains("power"));

    let (_, err, ok) = run(&d, &["edit", "pcb", "p", "place", "R9", "1,1"]);
    assert!(!ok, "a part of no sheet must fail");
    assert!(err.contains("not a part of schematic `top` or of any sheet it lists"), "{err}");
}

#[test]
fn a_net_on_a_child_sheet_is_known_to_the_layout() {
    let d = dir("hiernet");
    std::fs::write(
        d.join("b.board.toml"),
        "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\npreset = \"jlcpcb-2l-1.6mm\"\n\
         [[vias]]\nname = \"std\"\ndrill = \"0.3mm\"\ndiameter = \"0.6mm\"\n\
         [[netclasses]]\nname = \"Default\"\ntrack_width = \"0.2mm\"\nclearance = \"0.15mm\"\nvia = \"std\"\n\
         [[netclasses]]\nname = \"Power\"\ntrack_width = \"0.5mm\"\nclearance = \"0.15mm\"\nvia = \"std\"\n",
    )
    .unwrap();
    std::fs::write(d.join("top.sch.toml"), "name = \"top\"\nboard = \"b\"\nsheets = [\"power\"]\n")
        .unwrap();
    std::fs::write(
        d.join("power.sch.toml"),
        "name = \"power\"\nboard = \"b\"\n[[parts]]\nref = \"U1\"\nsymbol = \"R\"\nvalue = \"1k\"\nat = [10.16, 20.32]\n\
         [[nets]]\nname = \"VCC\"\nclass = \"Power\"\npins = [\"U1.1\"]\n\
         [[nets]]\nname = \"GND\"\nclass = \"Power\"\nstyle = \"power\"\npins = [\"U1.2\"]\n",
    )
    .unwrap();
    std::fs::write(d.join("p.pcb.toml"), "name = \"p\"\nboard = \"b\"\nschematic = \"top\"\n")
        .unwrap();

    for args in [
        vec!["track", "VCC", "F.Cu", "5,5", "6,6"],
        vec!["via", "GND", "7,7"],
        vec!["zone", "VCC", "--layers", "F.Cu"],
    ] {
        let mut all = vec!["edit", "pcb", "p"];
        all.extend(args.iter().copied());
        let (out, err, _) = run(&d, &all);
        assert!(!err.starts_with("error:"), "agentee {all:?} refused a real net: {err}");
        assert!(out.contains("VCC") || out.contains("GND"), "{out}");
    }
    let pcb = sch(&d, "p.pcb.toml");
    assert!(pcb.contains("net = \"VCC\""), "{pcb}");
    assert!(pcb.contains("net = \"GND\""), "{pcb}");

    let before = sch(&d, "p.pcb.toml");
    let (_, err, ok) = run(&d, &["edit", "pcb", "p", "track", "VCD", "F.Cu", "5,5", "6,6"]);
    assert!(!ok, "a net of no sheet must be refused, not invented");
    assert!(err.contains("`VCD` is not a net of top or its sheets"), "{err}");
    assert!(err.contains("it has GND, VCC"), "{err}");
    assert_eq!(before, sch(&d, "p.pcb.toml"), "the file changed on a refused net");
}

#[test]
fn help_lists_the_commands() {
    let d = dir("help");
    let (out, _, ok) = run(&d, &["edit", "sch", "help"]);
    assert!(ok, "edit sch help");
    for want in ["add", "net", "connect", "nc", "move", "set"] {
        assert!(out.contains(want), "sch help misses {want}: {out}");
    }
    let (out, _, _) = run(&d, &["edit", "pcb", "help"]);
    for want in [
        "place",
        "track",
        "via",
        "zone",
        "cutout",
        "uncutout",
        "keepout",
        "unkeepout",
        "pair",
        "stitch",
        "fanout",
        "watermark",
        "title",
    ] {
        assert!(out.contains(want), "pcb help misses {want}: {out}");
    }
    let (out, _, _) = run(&d, &["edit", "board", "help"]);
    for want in ["class", "unclass", "via", "outline", "cutout", "stackup", "domain", "barrier"] {
        assert!(out.contains(want), "board help misses {want}: {out}");
    }
}

#[test]
fn domains_and_barriers_are_edited_by_name() {
    let d = dir("domains");
    std::fs::write(
        d.join("b.board.toml"),
        "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\npreset = \"jlcpcb-2l-1.6mm\"\n\
         [[netclasses]]\nname = \"Default\"\ntrack_width = \"0.2mm\"\nclearance = \"0.15mm\"\n\
         [[netclasses]]\nname = \"Mains\"\ntrack_width = \"0.5mm\"\nclearance = \"0.5mm\"\n",
    )
    .unwrap();
    let board = |d: &Path| sch(d, "b.board.toml");
    let (_, err, ok) = run(&d, &["edit", "board", "b", "domain", "pri", "--classes", "Nope"]);
    assert!(!ok && err.contains("Nope"), "{err}");
    let (_, err, ok) = run(&d, &["edit", "board", "b", "domain", "pri"]);
    assert!(!ok && err.contains("--classes"), "{err}");
    edit(&d, &["board", "b", "domain", "pri", "--classes", "Mains", "--nets", "PGND,LLC_*"]);
    edit(&d, &["board", "b", "domain", "sec", "--nets", "GND_SEC"]);
    edit(&d, &["board", "b", "domain", "pri", "--description", "mains side"]);
    let text = board(&d);
    assert!(
        text.contains("[[domains]]\nname = \"pri\"\nclasses = [\"Mains\"]\nnets = [\"PGND\", \"LLC_*\"]\ndescription = \"mains side\""),
        "{text}"
    );
    let (_, err, ok) =
        run(&d, &["edit", "board", "b", "barrier", "pri", "nope", "--clearance", "4mm"]);
    assert!(!ok && err.contains("no domain `nope`"), "{err}");
    let (_, err, ok) = run(&d, &["edit", "board", "b", "barrier", "pri", "sec"]);
    assert!(!ok && err.contains("--clearance"), "{err}");
    edit(&d, &["board", "b", "barrier", "pri", "sec", "--clearance", "4mm", "--creepage", "6.4mm"]);
    edit(&d, &["board", "b", "barrier", "sec", "pri", "--pollution-degree", "3"]);
    let text = board(&d);
    assert_eq!(text.matches("[[barriers]]").count(), 1, "{text}");
    assert!(
        text.contains("between = [\"pri\", \"sec\"]\nclearance = \"4mm\"\ncreepage = \"6.4mm\"\npollution_degree = 3"),
        "{text}"
    );
    let (out, _, ok) = run(&d, &["check"]);
    assert!(ok, "{out}");
    edit(&d, &["board", "b", "unbarrier", "sec", "pri"]);
    assert!(!board(&d).contains("[[barriers]]"));
    edit(&d, &["board", "b", "barrier", "pri", "sec", "--clearance", "4mm"]);
    let out = edit(&d, &["board", "b", "undomain", "sec"]);
    assert!(out.contains("and its 1 barriers"), "{out}");
    let text = board(&d);
    assert!(!text.contains("[[barriers]]") && !text.contains("\"sec\""), "{text}");
}

#[test]
fn list_shows_the_item() {
    let d = dir("list");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    edit(&d, &["sch", "t", "add", "R1", "R", "1k"]);
    edit(&d, &["sch", "t", "net", "A", "R1.1", "R1.2"]);
    let (out, _, ok) = run(&d, &["edit", "sch", "t", "--list"]);
    assert!(ok);
    assert!(out.contains("\"R1\""), "{out}");
    assert!(out.contains("\"A\""), "{out}");
    assert!(out.contains("\"R1.2\""), "{out}");
}

#[test]
fn fab_refuses_errors_in_what_the_layout_is_made_of_and_nothing_else() {
    let d = std::env::temp_dir().join(format!("agentee-fab-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    crate::copy::copy(
        &crate::copy::example_dir("lna"),
        &d,
        crate::copy::Options { toml_only: true, ..Default::default() },
    );
    let (_, err, ok) = run(&d, &["fab", "lna", "--out", "good"]);
    assert!(ok, "{err}");

    let hole = d.join("footprints/MountingHole_2.2mm_M2_Pad_Via.fp.toml");
    let text = std::fs::read_to_string(&hole).unwrap();
    std::fs::write(&hole, text.replace("size = [0.7, 0.7]", "size = [0.42, 0.42]")).unwrap();
    let refused = |what: &str| {
        let (_, err, ok) = run(&d, &["fab", "lna", "--out", "bad"]);
        assert!(!ok && err.contains(what), "{what}: {err}");
        assert!(!d.join("bad").exists(), "no files for a board that was refused");
    };
    refused("footprint MountingHole_2.2mm_M2_Pad_Via: ");
    std::fs::write(&hole, text).unwrap();

    let board = std::fs::read_to_string(d.join("lna.board.toml")).unwrap();
    let thin = "\n[[vias]]\nname = \"thin\"\ndrill = \"0.3mm\"\ndiameter = \"0.36mm\"\n";
    std::fs::write(d.join("lna.board.toml"), format!("{board}{thin}")).unwrap();
    refused("board lna: ");
    std::fs::write(d.join("lna.board.toml"), &board).unwrap();

    let sheet = std::fs::read_to_string(d.join("lna.sch.toml")).unwrap();
    let ghost = "\n[[nets]]\nname = \"GHOST\"\npins = [\"U1.99\"]\n";
    std::fs::write(d.join("lna.sch.toml"), format!("{sheet}{ghost}")).unwrap();
    refused("schematic lna: ");

    // A sheet two levels down that names a missing one: its parts would be left out in silence.
    let top = sheet.replacen("name = \"lna\"\n", "name = \"lna\"\nsheets = [\"mid\"]\n", 1);
    std::fs::write(d.join("lna.sch.toml"), top).unwrap();
    std::fs::write(d.join("mid.sch.toml"), "name = \"mid\"\nsheets = [\"deep\"]\n").unwrap();
    std::fs::write(d.join("deep.sch.toml"), "name = \"deep\"\nsheets = [\"ghost\"]\n").unwrap();
    refused("schematic deep: no schematic named `ghost`");
    std::fs::remove_file(d.join("mid.sch.toml")).unwrap();
    std::fs::remove_file(d.join("deep.sch.toml")).unwrap();
    std::fs::write(d.join("lna.sch.toml"), &sheet).unwrap();

    // A second board with stricter rules places the same footprints.
    let other = |t: &str| {
        t.replace("name = \"lna\"", "name = \"gen\"")
            .replace("board = \"lna\"", "board = \"gen\"")
            .replace("schematic = \"lna\"", "schematic = \"gen\"")
    };
    let pcb = std::fs::read_to_string(d.join("lna.pcb.toml")).unwrap();
    std::fs::write(d.join("gen.board.toml"), other(&board).replace("jlcpcb\"", "generic\""))
        .unwrap();
    std::fs::write(d.join("gen.sch.toml"), other(&sheet)).unwrap();
    std::fs::write(d.join("gen.pcb.toml"), other(&pcb)).unwrap();
    let (_, err, ok) = run(&d, &["fab", "gen", "--out", "strict"]);
    assert!(!ok && err.contains("annular ring"), "{err}");
    let (_, err, ok) = run(&d, &["fab", "lna", "--out", "again"]);
    assert!(ok, "lna is held to another board's rules: {err}");
}

#[test]
fn keeps_every_repeated_field() {
    let d = dir("fields");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    edit(
        &d,
        &[
            "sch",
            "t",
            "add",
            "R1",
            "R",
            "1k",
            "--field",
            "mfr=Yageo",
            "--field",
            "mpn=RC0402FR-071KL",
        ],
    );
    let s = sch(&d, "t.sch.toml");
    assert!(s.contains("mfr = \"Yageo\"") && s.contains("mpn = \"RC0402FR-071KL\""), "{s}");
    edit(
        &d,
        &["sch", "t", "set", "R1", "--field", "mfr=Vishay", "--field", "mpn=CRCW04021K00FKED"],
    );
    let s = sch(&d, "t.sch.toml");
    assert!(s.contains("mfr = \"Vishay\"") && s.contains("mpn = \"CRCW04021K00FKED\""), "{s}");
    edit(&d, &["sch", "t", "set", "R1", "--field", "spares=0"]);
    let s = sch(&d, "t.sch.toml");
    assert!(
        s.contains("fields = { mfr = \"Vishay\", mpn = \"CRCW04021K00FKED\", spares = \"0\" }"),
        "{s}"
    );
    let (_, err, ok) =
        run(&d, &["edit", "sch", "t", "set", "R1", "--value", "2k", "--value", "3k"]);
    assert!(!ok && err.contains("more than once"), "{err}");
}

#[test]
fn untrack_takes_only_the_named_net_or_span() {
    let d = dir("untrack");
    std::fs::write(
        d.join("b.board.toml"),
        "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\npreset = \"jlcpcb-2l-1.6mm\"\n",
    )
    .unwrap();
    std::fs::write(
        d.join("t.sch.toml"),
        "name = \"t\"\nboard = \"b\"\n[[parts]]\nref = \"R1\"\nsymbol = \"R\"\nvalue = \"1k\"\nat = [10.16, 20.32]\n\
         [[nets]]\nname = \"A\"\npins = [\"R1.1\"]\n[[nets]]\nname = \"B\"\npins = [\"R1.2\"]\n",
    )
    .unwrap();
    std::fs::write(
        d.join("t.pcb.toml"),
        "name = \"t\"\nboard = \"b\"\nschematic = \"t\"\n\
         [[tracks]]\nnet = \"A\"\nlayer = \"F.Cu\"\npoints = [[1, 1], [2, 1], [3, 1], [4, 1]]\n\
         [[tracks]]\nnet = \"B\"\nlayer = \"F.Cu\"\npoints = [[1, 5], [2, 5]]\n",
    )
    .unwrap();
    let (out, _, _) = run(&d, &["edit", "pcb", "t", "untrack", "2,1", "3,1"]);
    assert!(out.contains("cut the span from 1 tracks"), "{out}");
    let pcb = sch(&d, "t.pcb.toml");
    assert!(pcb.contains("points = [[1, 1], [2, 1]]"), "{pcb}");
    assert!(pcb.contains("points = [[3, 1], [4, 1]]"), "{pcb}");
    assert!(pcb.contains("net = \"B\""), "{pcb}");

    let (out, _, _) = run(&d, &["edit", "pcb", "t", "untrack", "A"]);
    assert!(out.contains("removed 2 tracks"), "{out}");
    let pcb = sch(&d, "t.pcb.toml");
    assert!(!pcb.contains("net = \"A\""), "{pcb}");
    assert!(pcb.contains("points = [[1, 5], [2, 5]]"), "{pcb}");

    let (_, err, ok) = run(&d, &["edit", "pcb", "t", "untrack", "A"]);
    assert!(!ok && err.contains("no track of net `A`"), "{err}");
}

#[test]
fn label_sets_and_clears_the_silk_reference() {
    let d = dir("label");
    std::fs::write(
        d.join("b.board.toml"),
        "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\npreset = \"jlcpcb-2l-1.6mm\"\n\
         [[netclasses]]\nname = \"Default\"\ntrack_width = \"0.2mm\"\nclearance = \"0.15mm\"\n",
    )
    .unwrap();
    std::fs::write(
        d.join("t.sch.toml"),
        "name = \"t\"\nboard = \"b\"\n[[parts]]\nref = \"R1\"\nsymbol = \"R\"\nvalue = \"1k\"\nat = [10.16, 20.32]\n\
         footprint = \"R_0402_1005Metric\"\n",
    )
    .unwrap();
    std::fs::write(
        d.join("t.pcb.toml"),
        "name = \"t\"\nboard = \"b\"\nschematic = \"t\"\n[[footprints]]\nref = \"R1\"\nat = [10, 10]\n",
    )
    .unwrap();
    let pcb = || std::fs::read_to_string(d.join("t.pcb.toml")).unwrap();

    edit(&d, &["pcb", "t", "label", "R1", "--text", "RX", "--size", "0.8mm"]);
    assert!(pcb().contains("label = { text = \"RX\", size = \"0.8mm\" }"), "{}", pcb());
    edit(&d, &["pcb", "t", "label", "R1", "--hide"]);
    assert!(pcb().contains("text = \"RX\", size = \"0.8mm\", hide = true"), "{}", pcb());
    edit(&d, &["pcb", "t", "label", "R1", "--show"]);
    assert!(pcb().contains("text = \"RX\", size = \"0.8mm\", hide = false"), "{}", pcb());
    edit(&d, &["pcb", "t", "label", "R1", "--clear", "hide"]);
    assert!(pcb().contains("label = { text = \"RX\", size = \"0.8mm\" }"), "{}", pcb());
    edit(&d, &["pcb", "t", "label", "R1", "--at", "10,8.5", "--clear", "text,size"]);
    assert!(pcb().contains("label = { at = [10.0, 8.5] }"), "{}", pcb());
    let (out, _, _) = run(&d, &["edit", "pcb", "t", "label", "R1", "--clear", "at"]);
    assert!(out.contains("R1 label back to the footprint's"), "{out}");
    assert!(!pcb().contains("label"), "{}", pcb());

    let before = pcb();
    for args in [
        vec!["pcb", "t", "label", "R9", "--text", "X"],
        vec!["pcb", "t", "label", "R1", "--text", " "],
        vec!["pcb", "t", "label", "R1", "--hide", "--show"],
        vec!["pcb", "t", "label", "R1", "--clear", "colour"],
    ] {
        let mut all = vec!["edit"];
        all.extend(args.iter().copied());
        let (_, err, ok) = run(&d, &all);
        assert!(!ok && !err.is_empty(), "agentee {all:?} should have failed");
        assert_eq!(before, pcb(), "{all:?} wrote the file anyway");
    }
}

#[test]
fn a_net_goes_on_the_sheet_that_holds_its_pins() {
    let d = dir("netsheet");
    let part = |r: &str| {
        format!("\n[[parts]]\nref = \"{r}\"\nsymbol = \"R\"\nvalue = \"1k\"\nat = [0, 0]\n")
    };
    std::fs::write(
        d.join("other.sch.toml"),
        format!("name = \"other\"\n{}\n[[nets]]\nname = \"+5V\"\npins = [\"R9.1\"]\n", part("R9")),
    )
    .unwrap();
    std::fs::write(d.join("top.sch.toml"), "name = \"top\"\nsheets = [\"power\", \"mcu\"]\n")
        .unwrap();
    std::fs::write(
        d.join("mcu.sch.toml"),
        format!("name = \"mcu\"\n{}\n[[nets]]\nname = \"+5V\"\npins = [\"U2.1\"]\n", part("U2")),
    )
    .unwrap();
    std::fs::write(d.join("power.sch.toml"), format!("name = \"power\"\n{}", part("R67"))).unwrap();

    edit(&d, &["sch", "power", "net", "+5V", "R67.1"]);
    assert!(
        sch(&d, "power.sch.toml").contains("pins = [\"R67.1\"]"),
        "{}",
        sch(&d, "power.sch.toml")
    );
    edit(&d, &["sch", "power", "net", "+5V", "U2.2"]);
    assert!(
        sch(&d, "mcu.sch.toml").contains("pins = [\"U2.1\", \"U2.2\"]"),
        "{}",
        sch(&d, "mcu.sch.toml")
    );
    assert!(sch(&d, "other.sch.toml").contains("pins = [\"R9.1\"]"));

    let script = d.join("build.txt");
    std::fs::write(&script, "add R3 R 1k\nnet +5V R3.1\n").unwrap();
    edit(&d, &["sch", "power", script.to_str().unwrap()]);
    assert!(
        sch(&d, "power.sch.toml").contains("pins = [\"R67.1\", \"R3.1\"]"),
        "{}",
        sch(&d, "power.sch.toml")
    );

    let (_, err, ok) = run(&d, &["edit", "sch", "power", "net", "SPAN", "R67.2", "U2.2"]);
    assert!(!ok && err.contains("R67 is on power and U2 on mcu"), "{err}");
}

#[test]
fn each_unit_of_a_part_is_placed_and_wired() {
    let d = dir("units");
    let mut sym = String::from("name = \"DUAL\"\nreference = \"U\"\n");
    for (i, (n, name, unit)) in [
        ("3", "+", 1),
        ("2", "-", 1),
        ("1", "", 1),
        ("5", "+", 2),
        ("6", "-", 2),
        ("7", "", 2),
        ("8", "V+", 3),
        ("4", "V-", 3),
    ]
    .iter()
    .enumerate()
    {
        sym += &format!(
            "[[pins]]\nnumber = \"{n}\"\nname = \"{name}\"\ntype = \"passive\"\nat = [-7.62, {}]\nside = \"left\"\nunit = {unit}\n",
            i as f64 * 2.54
        );
    }
    std::fs::write(d.join("symbols/DUAL.sym.toml"), sym).unwrap();
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();

    let script = "add U1 DUAL X --unit 1 --at 25.4,25.4\nadd U1 DUAL X --unit 2 --at 50.8,25.4\n\
                  add U1 DUAL X --unit 3 --at 76.2,25.4\nnet VCC U1.8\nnet OUT U1.7 U1.6\n\
                  move U1 50.8,50.8 --unit 2\nset U1 TL072\n";
    let out = Command::new(bin())
        .args(["edit", "sch", "t", "-"])
        .current_dir(&d)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut c| {
            use std::io::Write;
            c.stdin.take().unwrap().write_all(script.as_bytes())?;
            c.wait_with_output()
        })
        .unwrap();
    let text = sch(&d, "t.sch.toml");
    assert!(text.contains("\"U1.8\""), "{text}\n{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("\"U1.7\", \"U1.6\""), "{text}");
    assert!(text.contains("at = [50.8, 50.8]"), "{text}");
    assert_eq!(text.matches("\"TL072\"").count(), 3, "{text}");
    assert_eq!(text.matches("unit = ").count(), 3, "{text}");

    let (_, err, ok) = run(&d, &["edit", "sch", "t", "add", "U1", "DUAL", "X", "--unit", "2"]);
    assert!(!ok && err.contains("unit 2 of `U1` is already placed"), "{err}");
    let (_, err, ok) = run(&d, &["edit", "sch", "t", "add", "U1", "DUAL", "X"]);
    assert!(!ok && err.contains("--unit N"), "{err}");
}

#[test]
fn removing_the_first_pin_leaves_the_list_tidy() {
    let d = dir("tidy");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    edit(&d, &["sch", "t", "add", "R1", "R", "1k"]);
    edit(&d, &["sch", "t", "add", "R2", "R", "1k"]);
    edit(&d, &["sch", "t", "add", "R3", "R", "1k"]);
    edit(&d, &["sch", "t", "net", "MID", "R1.1", "R2.1", "R3.1"]);
    edit(&d, &["sch", "t", "nc", "R1.2", "R2.2"]);
    edit(&d, &["sch", "t", "remove", "R1"]);
    let text = sch(&d, "t.sch.toml");
    assert!(text.contains("pins = [\"R2.1\", \"R3.1\"]"), "{text}");
    assert!(text.contains("no_connect = [\"R2.2\"]"), "{text}");
}

#[test]
fn an_edit_refills_zones_stored_as_fills_tables() {
    let d = example("ladder-vcf", "refill-tables");
    let (out, _, _) = run(&d, &["edit", "pcb", "ladder-vcf", "place", "RV1", "3,3"]);
    assert!(out.contains("ladder-vcf: refilled 1 zones"), "{out}");
}

pub fn example(name: &str, tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("agentee-edit-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    crate::copy::copy(
        &crate::copy::example_dir(name),
        &d,
        crate::copy::Options { shallow: true, skip_3d_models: true, ..Default::default() },
    );
    d
}

#[test]
fn a_reroute_that_fails_leaves_the_file_alone() {
    let d = example("lna", "reroutefails");
    let before = sch(&d, "lna.pcb.toml");
    let (out, err, ok) = run(&d, &["route", "lna", "--nets", "*", "--reroute", "--via", "typo"]);
    assert!(!ok && err.contains("`typo` is not a via"), "{out}{err}");
    assert!(sch(&d, "lna.pcb.toml") == before, "the file changed");
}

#[test]
fn a_reroute_writes_a_worse_board_only_when_told_to() {
    let d = example("lna", "rerouteworse");
    let before = sch(&d, "lna.pcb.toml");
    let worse = ["route", "lna", "--nets", "*", "--reroute", "--layers", "F.Cu"];
    let (out, err, ok) = run(&d, &worse);
    let report: serde_json::Value =
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {err}"));
    assert!(!ok && report["written"] == false && report["not_written"].is_string(), "{out}");
    let nets = report["worse"].as_array().unwrap();
    assert!(!nets.is_empty(), "{out}");
    assert!(nets.iter().all(|n| n["open_after"].as_u64() > n["open_before"].as_u64()), "{out}");
    assert!(sch(&d, "lna.pcb.toml") == before, "the file changed");
    let (out, ..) = run(&d, &[&worse[..], &["--allow-worse"]].concat());
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(report["written"] == true && report.get("not_written").is_none(), "{out}");
    assert!(sch(&d, "lna.pcb.toml") != before, "the file did not change");
}

#[test]
fn a_dry_run_of_a_reroute_ends_as_the_run_that_writes() {
    let d = example("preamp", "reroutedry");
    let before = sch(&d, "preamp.pcb.toml");
    // The track of SK1 finds a way on the bottom, and cuts the ground there in two.
    let args = ["route", "preamp", "--nets", "SK1", "--reroute", "--layers", "B.Cu"];
    for (more, ends_well) in [(&[][..], false), (&["--allow-worse"][..], true)] {
        let args = [&args[..], more].concat();
        let (dry, err, dry_ok) = run(&d, &[&args[..], &["--dry-run"]].concat());
        assert!(sch(&d, "preamp.pcb.toml") == before, "a dry run changed the file");
        let (real, _, real_ok) = run(&d, &args);
        let mut dry: serde_json::Value =
            serde_json::from_str(&dry).unwrap_or_else(|e| panic!("{e}: {err}"));
        let mut real: serde_json::Value = serde_json::from_str(&real).unwrap();
        assert_eq!(real["failed"], serde_json::json!([]));
        assert_eq!(real["worse"][0]["net"], "GND", "{real}");
        assert_eq!((dry_ok, real_ok), (ends_well, ends_well), "{args:?}: {dry}");
        assert_eq!((&dry["written"], &real["written"]), (&false.into(), &ends_well.into()));
        dry["written"] = true.into();
        real["written"] = true.into();
        assert_eq!(dry, real);
    }
}

#[test]
fn a_reroute_does_not_trade_one_open_net_for_another() {
    let d = example("lna", "reroutetrade");
    let mut doc: toml_edit::DocumentMut = sch(&d, "lna.pcb.toml").parse().unwrap();
    let tracks = doc["tracks"].as_array_of_tables_mut().unwrap();
    tracks.retain(|t| t.get("net").and_then(|v| v.as_str()) != Some("LED_A"));
    let before = doc.to_string();
    std::fs::write(d.join("lna.pcb.toml"), &before).unwrap();
    let args = ["route", "lna", "--nets", "*", "--reroute", "--layers", "F.Cu"];
    let (out, err, ok) = run(&d, &args);
    let report: serde_json::Value =
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {err}"));
    let worse: Vec<&str> =
        report["worse"].as_array().unwrap().iter().filter_map(|n| n["net"].as_str()).collect();
    assert!(!ok && report["written"] == false, "{out}");
    assert_eq!(worse, ["VCC"], "LED_A was open and is joined now");
    assert!(sch(&d, "lna.pcb.toml") == before, "the file changed");
}

#[test]
fn a_reroute_replaces_the_nets_it_routes_and_no_plane_net() {
    let d = example("lna", "rerouteplane");
    let stray =
        "\n[[tracks]]\nnet = \"RENAMED\"\nlayer = \"F.Cu\"\npoints = [[1.0, 1.0], [2.0, 1.0]]\n";
    std::fs::write(d.join("lna.pcb.toml"), sch(&d, "lna.pcb.toml") + stray).unwrap();
    let nets = |of_plane: bool| -> Vec<String> {
        let text = sch(&d, "lna.pcb.toml");
        let doc: toml_edit::DocumentMut = text.parse().unwrap();
        ["tracks", "vias"]
            .iter()
            .filter_map(|k| doc.get(k)?.as_array_of_tables())
            .flat_map(|a| a.iter())
            .map(|t| t.to_string())
            .filter(|t| t.contains("net = \"GND\"") == of_plane)
            .collect()
    };
    let ground = nets(true);
    assert!(!ground.is_empty());
    let (out, err, ok) = run(&d, &["route", "lna", "--nets", "*", "--reroute"]);
    assert!(ok, "{out}{err}");
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(report["routed"].as_u64() > Some(0) && report["routed"] == report["connections"]);
    assert_eq!(nets(true), ground);
    assert!(!nets(false).iter().any(|t| t.contains("RENAMED")), "copper of a net that is gone");
}

#[test]
fn remove_net_takes_the_word_net() {
    let d = dir("removenet");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\n").unwrap();
    edit(&d, &["sch", "t", "add", "R1", "R", "1k"]);
    edit(&d, &["sch", "t", "net", "P_COM", "R1.1"]);
    edit(&d, &["sch", "t", "net", "MID", "R1.2"]);
    edit(&d, &["sch", "t", "remove", "net", "P_COM", "MID"]);
    let text = sch(&d, "t.sch.toml");
    assert!(!text.contains("P_COM") && !text.contains("MID"), "{text}");
    assert!(text.contains("ref = \"R1\""), "{text}");
    let (_, err, ok) = run(&d, &["edit", "sch", "t", "remove", "net", "R1"]);
    assert!(!ok && err.contains("no net `R1`"), "{err}");
}

#[test]
fn a_file_that_does_not_load_is_not_edited() {
    let d = dir("unloadable");
    std::fs::write(d.join("t.sch.toml"), "name = \"t\"\ntitle = \"x\"\n").unwrap();
    let before = sch(&d, "t.sch.toml");
    let (out, err, ok) = run(&d, &["edit", "sch", "t", "add", "R1", "R", "1k"]);
    assert!(!ok, "{out}");
    assert!(err.contains("title"), "{err}");
    assert_eq!(before, sch(&d, "t.sch.toml"));
}

#[test]
fn untrack_takes_one_layer_and_never_guesses_between_two() {
    let d = dir("untrack-layer");
    std::fs::write(
        d.join("b.board.toml"),
        "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\npreset = \"jlcpcb-2l-1.6mm\"\n",
    )
    .unwrap();
    std::fs::write(
        d.join("t.sch.toml"),
        "name = \"t\"\nboard = \"b\"\n[[parts]]\nref = \"R1\"\nsymbol = \"R\"\nvalue = \"1k\"\nat = [10.16, 20.32]\n\
         [[nets]]\nname = \"A\"\npins = [\"R1.1\"]\n",
    )
    .unwrap();
    let layout = "name = \"t\"\nboard = \"b\"\nschematic = \"t\"\n\
         [[tracks]]\nnet = \"A\"\nlayer = \"F.Cu\"\npoints = [[1, 1], [2, 1]]\n\
         [[tracks]]\nnet = \"A\"\nlayer = \"B.Cu\"\npoints = [[1, 1], [2, 1]]\n";
    std::fs::write(d.join("t.pcb.toml"), layout).unwrap();
    let untrack = |rest: &[&str]| run(&d, &[&["edit", "pcb", "t", "untrack"], rest].concat());

    let (_, err, ok) = untrack(&["1,1", "2,1"]);
    assert!(!ok && err.contains("F.Cu and B.Cu") && err.contains("--layer"), "{err}");
    let (_, err, ok) = untrack(&["1,1", "2,1", "--layer", "Fr.Cu"]);
    assert!(!ok && err.contains("not a copper layer"), "{err}");
    assert_eq!(sch(&d, "t.pcb.toml"), layout, "a refused command writes nothing");

    let (out, _, _) = untrack(&["1,1", "2,1", "--layer", "F.Cu"]);
    assert!(out.contains("cut the span from 1 tracks"), "{out}");
    let pcb = sch(&d, "t.pcb.toml");
    assert!(!pcb.contains("F.Cu") && pcb.contains("B.Cu"), "{pcb}");
    let (_, err, ok) = untrack(&["A", "--layer", "F.Cu"]);
    assert!(!ok && err.contains("no track of net `A` on F.Cu"), "{err}");
}
