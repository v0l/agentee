use std::path::{Path, PathBuf};
use std::process::Command;

/// A design in which nets A and B leave U1 crossed, so that swapping its two pins untangles them.
fn schematic(name: &str) -> String {
    let mut t = format!(
        "name = \"{name}\"\nboard = \"b\"\n\n[[parts]]\nref = \"U1\"\nsymbol = \"IO\"\nat = [10.16, 20.32]\n"
    );
    for (i, net) in ["A", "B"].iter().enumerate() {
        let r = i + 1;
        t += &format!(
            "\n[[parts]]\nref = \"R{r}\"\nsymbol = \"R\"\nvalue = \"1k\"\nat = [{}, 20.32]\n\
             \n[[nets]]\nname = \"{net}\"\npins = [\"U1.{r}\", \"R{r}.1\"]\n",
            20.32 * (r + 1) as f64
        );
    }
    t
}

fn project(case: &str, mine: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("agentee-pinswap-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    for f in ["symbols", "footprints"] {
        std::fs::create_dir_all(d.join(f)).unwrap();
    }
    let lna = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lna");
    for f in ["symbols/R.sym.toml", "footprints/R_0402_1005Metric.fp.toml"] {
        std::fs::copy(lna.join(f), d.join(f)).unwrap();
    }
    let mut symbol = String::from("name = \"IO\"\nreference = \"U\"\nfootprint = \"IO\"\n");
    let mut footprint = String::from("name = \"IO\"\nmount = \"smd\"\n");
    for (n, y) in [(1, -2.54), (2, 2.54)] {
        symbol += &format!(
            "\n[[pins]]\nnumber = \"{n}\"\nname = \"IO_L{n}P_T0_14\"\ntype = \"bidirectional\"\n\
             at = [5.08, {y}]\nside = \"right\"\n"
        );
        footprint += &format!(
            "\n[[pads]]\nnumber = \"{n}\"\nkind = \"smd\"\nshape = \"rect\"\nat = [0, {y}]\n\
             size = [0.5, 0.5]\nlayers = [\"F.Cu\", \"F.Mask\"]\n"
        );
    }
    let write = |name: &str, text: &str| std::fs::write(d.join(name), text).unwrap();
    write("symbols/IO.sym.toml", &symbol);
    write("footprints/IO.fp.toml", &footprint);
    write(
        "b.board.toml",
        "name = \"b\"\nfab = \"jlcpcb\"\n[outline]\nsize = [30, 20]\n[stackup]\n\
         preset = \"jlcpcb-2l-1.6mm\"\n[[netclasses]]\nname = \"Default\"\ntrack_width = \"0.2mm\"\n\
         clearance = \"0.15mm\"\n",
    );
    write("mine.sch.toml", mine);
    write(
        "l.pcb.toml",
        "name = \"l\"\nboard = \"b\"\nschematic = \"mine\"\n\
         [[footprints]]\nref = \"U1\"\nat = [10, 10]\n\
         [[footprints]]\nref = \"R1\"\nat = [20, 14]\n\
         [[footprints]]\nref = \"R2\"\nat = [20, 6]\n",
    );
    d
}

/// The schematic after `pinswap --write` swapped the two pins of U1.
fn swapped(case: &str, mine: &str) -> String {
    let d = project(case, mine);
    let out = Command::new(env!("CARGO_BIN_EXE_agentee"))
        .args(["pinswap", "l", "--part", "U1", "--write"])
        .current_dir(&d)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(d.join("mine.sch.toml")).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    text
}

#[test]
fn a_pin_swap_follows_a_pin_given_by_its_name() {
    let text = swapped("name", &schematic("mine").replace("\"U1.1\"", "\"U1.IO_L1P_T0_14\""));
    assert!(text.contains("[\"U1.2\", \"R1.1\"]"), "{text}");
    assert!(text.contains("[\"U1.1\", \"R2.1\"]"), "{text}");
}

#[test]
fn a_pin_swap_follows_a_pin_in_single_quotes() {
    let text = swapped("quotes", &schematic("mine").replace("\"U1.1\"", "'U1.1'"));
    assert!(text.contains("\"U1.2\", \"R1.1\""), "{text}");
    assert!(text.contains("[\"U1.1\", \"R2.1\"]"), "{text}");
}

#[test]
fn a_pin_swap_leaves_text_that_only_looks_like_a_pin() {
    let mine = schematic("mine").replacen("value = \"1k\"", "value = \"U1.1\"", 1);
    let text = swapped("value", &mine);
    assert!(text.contains("[\"U1.2\", \"R1.1\"]"), "{text}");
    assert!(text.contains("value = \"U1.1\""), "{text}");
}

#[test]
fn a_pin_swap_follows_nets_in_an_inline_list() {
    let full = schematic("mine");
    let parts: String = full
        .split("\n\n")
        .filter(|t| t.starts_with("[[parts]]"))
        .map(|t| format!("\n{t}\n"))
        .collect();
    let mine = format!(
        "name = \"mine\"\nboard = \"b\"\nnets = [\n  {{ name = \"A\", pins = [\"U1.1\", \"R1.1\"] }},\n  \
         {{ name = \"B\", pins = [\"U1.2\", \"R2.1\"] }},\n]\n{parts}"
    );
    let text = swapped("inline", &mine);
    assert!(text.contains("[\"U1.2\", \"R1.1\"]"), "{text}");
    assert!(text.contains("[\"U1.1\", \"R2.1\"]"), "{text}");
}

#[cfg(unix)]
#[test]
fn a_pin_swap_keeps_a_schematic_that_was_saved_meanwhile() {
    let d = project("saved", &schematic("mine"));
    let theirs = schematic("mine")
        .replace("\"U1.1\"", "\"U1.x\"")
        .replace("\"U1.2\"", "\"U1.1\"")
        .replace("\"U1.x\"", "\"U1.2\"");
    let args = ["pinswap", "l", "--part", "U1", "--write"];
    let (code, said) = crate::saved_meanwhile::saved_while_loading(&d, &args, 1, || {
        std::fs::write(d.join("mine.sch.toml"), &theirs).unwrap()
    });
    let text = std::fs::read_to_string(d.join("mine.sch.toml")).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    assert!(text == theirs, "the pins were swapped back, exit {code:?}: {text}");
    assert!(code == Some(2) && said.contains("mine.sch.toml changed since it was read"), "{said}");
}
