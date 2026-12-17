# Changelog

All notable changes to agentee are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- Releases ship a `.deb` for x86_64 and aarch64, published to apt.v0l.io, and an `agentee-bin` package for the AUR.

## [0.5.0] - 2026-11-16

### Added
- `testplan NAME [--md|--csv]` (CLI and MCP) writes `NAME.testplan.toml`: the expected reading, tolerance, conditions and bring-up order for every test point, derived from the schematic, with `unknown` where there is no model. `--md` prints a procedure with checkboxes, `--csv` a fixture list. `check` reports `testplan-missing` and `testplan-stale`.
- `testplan NAME --measured FILE.csv` compares readings (`ref` and `measured` columns, as `--csv` writes them) with the plan: pass or fail per pad and by how much, and exits 1 on any failure.
- `testplan` covers digital, clock, RF and power-off checks: logic levels from a logic sim, pull ups and receiver V_IH/V_IL (else `depends on firmware` with the pin names), crystal and oscillator frequency with ppm, RF level from an RF sim result with a probe warning, and an `[[unpowered]]` list (rail to ground resistance, continuity between pads on one net, protection diode drop) printed first in `--md`. `--measured` passes a logic pad that reads a valid high or low and fails one in the forbidden band.
- `agentee view` has a `test plan` tab (`--select "test plan"`): test point pads in bring-up order, with the expected reading, basis, conditions and sources in the details panel.
- Hand assembly saves the new on-shelf stock: a `save stock` key (or `S`) previews and subtracts each placed group from the part's own stock, never below zero, once per group, with a put back on undo. `assemble NAME --consume [--steps 1,2]` does the same from the CLI and MCP.
- `reflow` (CLI and MCP) works out a board's reflow profile from `NAME.reflow.toml`: every part's sourced limits (library `[reflow]` table, package defaults marked assumed) and the paste window give the stages, the limiting part and margins, hot and cold joints from a thermal model, double sided pass order and MSL floor life, oven setpoints, thermocouple advice, a CSV and an SVG plot. A conflict names the parts and offers options. `examples/lna` has a worked profile.
- `history` in the viewer opens the project as it was at any earlier commit, read from git into memory, so a board ordered at a commit can be reopened for assembly without a checkout. Saving is blocked while viewing a revision. `working copy` goes back.

- `autoroute` picks its time limit from the board's profile (#199).
- The LNA library parts take their reflow limits from the exact datasheets.

### Fixed
- Errors show as a toast in the viewer.
- The viewer tests no longer panic on egui 0.37.

## [0.4.1] - 2026-11-01

### Fixed
- Copy and paste work again and links open in the browser, which the egui 0.37 bump had broken.

## [0.4.0] - 2026-10-31

### Added
- Circuit sims check transient peak, RMS, frequency and THD, plot a spectrum, and check harmonic
  and conducted emissions. Varistor and potentiometer blocks, surge and burst drives, and a logic
  simulator.
- Op-amp models with per-rail headroom, slew rate, bias current, PSRR and 1/f noise, settling,
  and no windup on unnamed outputs.
- Through-hole op-amp preamp and Eurorack transistor ladder VCF examples.
- `edit sch` places and wires every unit of a multi-unit part.
- `own_voltage` on a net class, for nets that ride together.
- Slot widths are checked in footprints and by `library verify`.
- An optional topology stage in `layout`.
- `layout` reports progress on stderr, and sims show their solver stages.
- The icon is embedded in the Windows binary.
- `library fill` pins a missing datasheet and 3D model from the symbol's URL, the distributors,
  KiCad and EasyEDA. `--like` takes the EasyEDA model of a part in the same package.
- `library set --symbol` and `--footprint` swap a part's symbol or footprint.
- `library intake` adds the parts in a distributor bag to your own stock from its 2D barcode
  (DigiKey, Mouser, LCSC). Own stock and a shelf bin are recorded per part and subtracted from
  what needs ordering.
- `library assets` searches every source for a symbol, footprint, 3D model or datasheet:
  the KiCad libraries, EasyEDA, and the distributors. A source is one `AssetSource` impl.
- `library add --model easyeda:CODE` takes a model found by that search.
- A library tab in the viewer, with an on-shelf filter, footprint, 3D and symbol previews,
  and fix match and add part dialogs. Add part searches each of the four assets and previews
  the part beside the form.
- `assemble` and an assembly tab in the viewer step through the hand assembly groups of a
  layout.
- `edit board domain` and `barrier`, `edit sch remove net`, and globs in keepout nets.
- A `ground` key on circuit sims.
- `place` reports the parts it leaves off the board.

### Changed
- `layout` prints the detail router's grid size and a count of nets searched every 10 s, so a long detail stage shows it is working.
- The viewer's layout editor starts with no tool, so a drag pans; `select` is a toggle (key S)
  a tab beside `pan`, `route` and `via`, and front/back, free/snap and board/parts are tabs too.
- Tracks route to pads by the footprint's clearance, which holds inside the courtyard, and
  waivers cover pairs.
- The placer pulls bridging passives from both pins, keeps isolation domains on their side, and
  uses the back of the board under through-hole parts.
- The 3D view renders with wgpu, and FDTD runs on the sims field engine.
- Hiding a copper layer shows the others.
- Farnell queries back off on its rate limit, datasheet links stay with their maker, and
  `library find` keeps makers apart.

### Fixed
- `layout` detail is twice as fast on a large board (ubench `main`, 41 min to 19 min): a net's remaining pads are no longer searched again once one is known unreachable, and the soft-overlap map is built in runs.
- `layout` detail no longer stalls on a connection longer than one search window (ubench `main`), and holds its soft-overlap map in runs: 18 GB instead of over 50 GB on that board.
- `layout` detail no longer searches for a pad with no legal exit, which on a crowded board ran each search to the end of its window. It fails the connection at once.
- The 3d button in the viewer works again; it shared a widget id with the route tool button.
- Commas in `edit board` descriptions are kept.
- Holes and fiducials no longer warn about a missing pin, and KiCad MP pads need no symbol pin.
- Refilling zones keeps the plan's end marker, and a plan section with no end marker is refused.
- `edit sch` refuses a file that does not load, and tidies pin lists.
- `layout` places parts that have no footprint entry.
- A part a distributor lists as `NO_LONGER_MANUFACTURED` or not recommended is no longer treated
  as active, so `library find` and `library add` agree on stock.
- A BJT or MOSFET block reads its polarity from the symbol's description and keywords too, so an
  `MMBT3906` with no "PNP" in its value simulates as a PNP.
- Loading a project is three times faster (ubench `hardware` from 25 s to 8 s): the schematic
  wire search steers toward its targets and silk label spots are searched on every core, with
  the same wires and the same findings.
- `library use` writes all of a part's files or none.
- `library add` points the symbol's datasheet at the pinned one.
- A footprint's 3D model that KiCad lacks is also looked for in Espressif's kicad-libraries, and
  a `--model` that cannot be found says which model replaced it.

### Changed
- egui and eframe 0.37, which keeps the window running on Wayland when its workspace is hidden.

## [0.3.0] - 2026-10-12

### Added
- `route` runs a negotiated detail router, with coupled pairs and via budgets. A pair's
  `max_uncoupled` defaults to 20% of its length.
- ERC by pin type.
- Analog circuit simulation.
- `datasheet` with a shared cache, a parts library with stock snapshots, and DigiKey beside
  Farnell (#12, #13, #14). `library find` looks in the library first, then at stocked parts.
  EasyEDA models and LCSC numbers come into the library.
- Placement rules for power, protection, feedback loops, sheets and board edges, thermal mounts,
  and model heights for the placer.
- Routing keepouts, per-finding DRC waivers, and a dangling via check.
- Fab notes for IPC class, hole tolerance, pads and marking.
- Zone and cutout outlines from point lists, `uncutout`, and one tie via per pour island.
- An open button in the viewer, and net names throughout `show pcb`.
- When a 3D model is missing the nearest KiCad body is used, and vendor models are fitted to the
  footprint by its pads.
- Board design practice for the agent skill, in `practice.md`.

### Changed
- The 3D view uses the egui_bench viewer.
- Routing steers away from filled and plugged vias.

### Fixed
- `tie` skips pads already joined to the plane (#9), stacked pads of one contact are not
  overlaps (#10), and locked parts stay obstacles (#11).
- Silk is checked again after the last label pass.
- Footprint holes inside their own pad must be filled.
- Imported pads that reach the board edge are marked.

## [0.2.0] - 2026-10-08

### Added
- One set of copper rules for DRC and for every tool that adds copper: route, tie, test points,
  fanout, stitching, tune, neck and the placer all keep to it, through keepouts and per-layer
  green zones.
- Isolation domains, barriers, creepage and spark gap footprints, with routing kept off the
  barriers.
- Net class voltages set spacing, with supplies, rails and ratings. Every net class needs one.
- Logic levels, STEP export, and NPTH clearance when routing.
- Parts turn to face their connections and are placed on the back, BGA decoupling included.
- Pin pours for runs of same-net pins, signal segments on plane layers, and plane cuts that give
  way to critical tracks.
- `layout --search` over engine settings, a beam search over engine stages, and a smallest-board
  search.
- A back view in the 2D layout, focused renders with rulers and crop, and the board title in the
  silk. The 3D view zooms toward the pointer and reloads changed models.
- Named batch edits and an MCP edit tool.
- Order sheets and a BOM cost table.
- The build hash in `--version`.

### Changed
- Routing uses fewer vias and retries nets that failed.
- The place stage is faster.

### Fixed
- Pour islands cut off from their net are dropped, and every open net is repaired after finish.
- Fanout vias fit inside their pad and skip pins beside a bigger same-net pad.
- Routes end on pad centres (#5) and price inner pours of other nets (#1). Test pads stub
  straight to copper (#2). `show` carries map and channel readings (#3). `untrack` takes only its
  net or span (#4). Touching pads of one net are one terminal (#6). Bottom parts are placed on
  the bottom (#7). Hole gaps count slots (#8).
- Farnell parsing, and a repeated `--field` keeps every value.

## [0.1.0] - 2026-10-06

First release.

### Added
- Designs as plain TOML: board specs with stackup, fab rules, vias and net classes, schematic
  symbols, footprints, schematics, layouts and FDTD simulations.
- `check` for the whole project: stackup, impedance and current per net class and layer,
  connectivity and clearance, exiting 1 on errors.
- `agentee edit` for schematics, layouts and board specs, keeping the file's comments and layout,
  one command at a time or a list at once.
- KiCad symbol and footprint import and search, and KiCad 3D model download.
- Impedance and trace width calculators, a GPU field solver for trace cross-sections, and a GPU
  3D FDTD that writes S-parameters as JSON and Touchstone.
- Zone fill, ground and supply ties, autorouting, and `agentee layout`, an engine that places
  and routes a board.
- A live viewer that reloads on save, with hand placement, routing and vias saved back into the
  TOML, and a 3D view. `render` writes the same picture as a PNG.
- An MCP server and an agent skill.
- Demo, LNA, HDI and HackRF Pro examples.

[Unreleased]: https://github.com/v0l/agentee/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/v0l/agentee/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/v0l/agentee/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/v0l/agentee/releases/tag/v0.1.0
