use agentee_core::project::Project;
use agentee_layout::negotiate::{Options, Rules};

const SYMBOL: &str = r#"name = "S1"
reference = "U"
[[pins]]
number = "1"
type = "passive"
at = [0.0, 0.0]
side = "left"
length = 1.27
unit = 1
"#;

const BOARD: &str = r#"name = "t"
fab = "jlcpcb"
[outline]
size = [30, 20]
[stackup]
preset = "jlcpcb-4l-1.6mm-7628"
[[vias]]
name = "std"
drill = "0.3mm"
diameter = "0.6mm"
[[netclasses]]
name = "Default"
track_width = "0.2mm"
clearance = "0.15mm"
via = "std"
voltage = "3.3V"
[[netclasses]]
name = "RF"
track_width = "0.3mm"
clearance = "0.2mm"
via = "std"
voltage = "3.3V"
impedance = "50ohm"
layers = ["F.Cu"]
"#;

fn layout_with_pad_copper(
    copper: &str,
) -> (agentee_core::layout::Layout, agentee_core::board::Board) {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("agentee-rules-{}-{k}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("symbols")).unwrap();
    std::fs::create_dir_all(dir.join("footprints")).unwrap();
    std::fs::write(dir.join("symbols/S1.sym.toml"), SYMBOL).unwrap();
    std::fs::write(
        dir.join("footprints/ONE.fp.toml"),
        format!(
            "name = \"ONE\"\nmount = \"smd\"\n[[pads]]\nnumber = \"1\"\nkind = \"smd\"\nshape = \"rect\"\nat = [0.0, 0.0]\nsize = [0.5, 0.5]\nlayers = [{copper}]\n"
        ),
    )
    .unwrap();
    std::fs::write(dir.join("t.board.toml"), BOARD).unwrap();
    let sch = "name = \"t\"\nboard = \"t\"\n\n[[parts]]\nref = \"U1\"\nsymbol = \"S1\"\nvalue = \"x\"\nfootprint = \"ONE\"\nat = [10.0, 10.0]\n\n[[parts]]\nref = \"U2\"\nsymbol = \"S1\"\nvalue = \"x\"\nfootprint = \"ONE\"\nat = [20.0, 10.0]\n\n[[nets]]\nname = \"RF1\"\nclass = \"RF\"\npins = [\"U1.1\", \"U2.1\"]\n";
    let pcb = "name = \"t\"\nboard = \"t\"\nschematic = \"t\"\n\n[[footprints]]\nref = \"U1\"\nat = [5.0, 10.0]\n\n[[footprints]]\nref = \"U2\"\nat = [25.0, 10.0]\n";
    std::fs::write(dir.join("t.sch.toml"), sch).unwrap();
    std::fs::write(dir.join("t.pcb.toml"), pcb).unwrap();
    let p = Project::load(&dir).unwrap();
    let i = p.layouts.iter().position(|l| l.item.name == "t").unwrap();
    let inputs = p.layout_inputs(i).unwrap();
    let layout = p.layouts[i].item.clone();
    let _ = std::fs::remove_dir_all(&dir);
    (layout, inputs.board)
}

fn rf_narrowest(copper: &str) -> (Vec<f64>, Vec<String>, f64) {
    let (layout, board) = layout_with_pad_copper(copper);
    let n = layout.nets.iter().position(|x| x.name == "RF1").unwrap();
    let rules = Rules::new(&layout, &board, &Options::default(), &[n]).unwrap();
    let rule = rules.nets[n].as_ref().unwrap();
    (rule.narrowest.clone(), layout.copper.clone(), rules.min_width)
}

#[test]
fn unlisted_field_solved_layer_keeps_the_fab_minimum() {
    let (narrowest, copper, min_width) = rf_narrowest("\"F.Cu\"");
    let in1 = copper.iter().position(|c| c == "In1.Cu").unwrap();
    assert!(
        board_stackup_is_field_solved(&copper),
        "test needs an offset inner layer, got {copper:?}"
    );
    assert_eq!(narrowest[in1], min_width);
    let f = copper.iter().position(|c| c == "F.Cu").unwrap();
    assert!(narrowest[f] > min_width, "{narrowest:?} on {copper:?}");
}

#[test]
fn a_pad_on_an_unlisted_layer_restores_its_neck_range() {
    let (narrowest, copper, min_width) = rf_narrowest("\"F.Cu\", \"In1.Cu\"");
    let in1 = copper.iter().position(|c| c == "In1.Cu").unwrap();
    assert!(
        narrowest[in1] > min_width && narrowest[in1] < 0.3,
        "In1.Cu narrowest {} with min {min_width} on {copper:?}",
        narrowest[in1]
    );
}

fn board_stackup_is_field_solved(copper: &[String]) -> bool {
    copper.iter().any(|c| c.starts_with("In"))
}
