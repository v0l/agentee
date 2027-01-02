# Changelog

All notable changes to agentee are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `route --reroute --allow-worse` (MCP `allow_worse`) writes the board also when a net has more open
  connections than before.

### Fixed

- `edit pcb` refills zones stored as `[[fills]]` again, not only as an inline `fills = [...]`.

### Changed

- `route --reroute` writes nothing when a net would have more open connections than before, and
  lists the nets under `worse`.
- `route --dry-run --reroute` routes without the old copper, as the run that writes does, and ends
  with the same exit code.
- `route --reroute` reports `removed_tracks` and `removed_vias`, and keeps the copper of a plane
  net named exactly, so a reroute of `GND` no longer drops its stitching vias.
- `layout` says so when routing anew deletes the old route of a net that the schematic no longer has.

### Fixed

- `check` and `sim` refuse an FDTD port whose pad is outside the sim's `region`, which used to fail as `the FDTD run
  went unstable`, and `check` warns when a part in `[[models]]` is outside it and so is left out.
- An FDTD run that goes unstable names the driven port, the step and the field and place that blew up, and a GPU driver
  that drops steps is an error instead of a run with empty fields.
- The `sdr` example's `sdr-usb` covers its ports and AC caps again after the board was rearranged.
- `calc impedance`, `calc impedance --target`, `show` and `check` solve an offset stripline
  (plane heights more than 5% apart, such as In1.Cu of `jlcpcb-4l-1.6mm-7628`) with the field
  solver instead of the closed form, which read 6 to 9% high. On CPU that is about 2 s for a
  width solve and 1 s for `check` on `examples/demo`. `route` and `neck` hold the impedance
  width range on those layers with the same solver.
- `calc impedance` (and the MCP `impedance` tool) refuses a differential pair with a `--coplanar-gap`, as `check` does for a net class, and points at `calc field`, instead of dropping the coplanar gap from the result.
- Piping a printing command such as `stackups`, `docs` or `list` to `head` no longer panics on a closed pipe. It ends quietly with the pipe signal, as a Unix tool should.
- `check` reports boards, schematics, layouts and sims that share a name, as it does symbols and footprints. A command
  that is given such a name, such as `fab`, `route` or `edit pcb`, lists the files and no longer takes the first one.
  So does a file that names one, such as the `board` of a cascade or the `sheets` of a schematic. One that does not
  load counts too, by the `name` in it or its file name, and the message says which file to fix.
  `view` tells them apart in the list and opens the one that is clicked.
- `fab` stops when a symbol or footprint a part uses has a file that did not load with the same
  name, as with a board, schematic, layout or sim. A broken file with an unrelated name still does
  not get in the way. A name lookup does the same for symbols and footprints.
- `route --nets '*' --reroute` no longer deletes the tracks and vias of plane nets, which it does
  not route again.
- `route --reroute` no longer deletes the old tracks and vias when it stops with an error, as with a
  mistyped via name.
- `reflow` reports an error listing both paths when two folders hold a `.reflow.toml` with the same name, instead of using whichever the search reached first.
- `layout`, `place`, `fit`, `fill`, `neck`, `tune` and `pinswap` no longer write over what somebody else saved in the
  file while they ran. They stop and name the file, as `route --reroute` does. So does `testpoints` when it fills the
  zones again.
- `edit` stops when the file it changes was saved while it ran, and writes no other file. Before, it put back the old
  text of every file of the project that was saved meanwhile. It also no longer rewrites files that have Windows line
  endings and that it did not change, and it says so when the edit is written but the zones are not filled again.
- `view` asks before a save or a run of the engine replaces what somebody else has just saved in the layout, and
  a pin swap does not write over a schematic that has changed.
- `layout --from finish` keeps the vias of the route that name no `via`, and all of a `count`. It took them out and
  routed those connections again without a word.
- `layout --from finish` stops at a via of the route whose `via` the board does not have, and names it. It took that
  out too.
- `layout` keeps `count`, `pitch` and a missing `via` of the vias in one section when it writes another.
- A via with `via = ""`, as older versions wrote it, gets the via of its net class everywhere. `check` and `view` took
  the first via of the board.
- A via with a `count` and no `pitch` is one via. It was drawn as many on one spot, next to the error about it.

## [0.7.0] - 2027-01-01

### Added

- `edit pcb untrack --layer F.Cu` keeps `untrack NET` or `untrack X,Y X,Y` to the tracks of one
  layer.

### Changed

- `fab` refuses a layout when its board, its schematic, or a symbol or footprint it uses has errors,
  not only the layout itself.
- `edit pcb untrack X,Y X,Y` refuses a span that has tracks on more than one layer instead of
  cutting all of them.

### Fixed

- `route` and `layout` join tracks of a net that leave a pad the same way. They dropped one of them
  for doubled copper, which left its connection open.
- `route` and `layout` find the way out of a pad that is a little narrower than its track; they
  could only leave it with a via.
- `route` on a grid of 0.1 mm or coarser no longer counts two small pads that lie close together as
  joined without drawing copper between them.
- `route` and `layout` end tracks at the centre of large square and round pads again, not just
  inside their edge.
- `import board` keeps every net that has a pin or copper. It left out those with one pin or none, and
  `check` then said their tracks and vias were on a net that is not in the schematic. KiCad's
  `unconnected-...` nets stay out unless copper is drawn on them.
- `import board` says how many tracks, vias and zones without a net it leaves out.
- `check` gives an error for a pad or drawing on a layer that does not exist, like `F.mask`. It gave a
  warning, and nothing at all for `*.mask`, which leaves the pad under the solder mask. `Margin`,
  `Eco1.User` and `Eco2.User` are known now.
- `fab` keeps a piece of a pour that lies in a hole of the same pour, and copper of one zone where another of its
  net has a hole. It was missing from the Gerber file, while `check` counted it as there.
- A pour no longer loses a whole piece where the clearance round a track, pad or via ends right beside the middle
  of that piece. `zone-islands` counts the pieces that were removed and not bits of them. Stored fills are stale;
  `agentee fill` refreshes them.
- A layout that names no board no longer lands on another one when its own board file does not open. The same
  holds for the schematic of a layout or a simulation, and for the layout of a simulation.
- `edit pcb -`, `edit sch -` and `edit board -` without a name no longer change another file when the right one does
  not open. They name the file to fix.
- `calc impedance` and `calc field` no longer take the stackup of another board when the right one does not open.
  `calc impedance --board` finds a board that shares its name with a layout or a schematic.
- `edit sch net --class` checks the class against the board of the schematic, and not against the first one in the
  project. It writes nothing when that board is not known.
- When it is not clear which board, schematic or layout is meant, the message lists the names to choose from, or the
  files that did not load. A schematic that names no board says so too when the only board does not open.
- `testplan` no longer takes the pad locations from the first of several layouts of a schematic, or leaves them out
  when the layout does not open. `testplan --layout` names the one to use.
- The assembly and test plan tabs of `view` and its new layout form no longer start with another board when there are
  several or one does not open, and a picked board is not swapped for another when its file breaks. The test plan tab
  lists the boards to pick from.
- `view --select` with an item that does not open says so and shows it once it is fixed, and no longer opens another.
  Going to a revision and back stays on a schematic that shares its name with a layout.
- `pinswap` also swaps a pin that the schematic gives by its name. It stayed where it was, so two
  nets could end up on one pin. Text that only looks like a pin is left alone.
- `[levels]` reads `pull_up = "1M"` as a million ohm. It was a thousandth of one, which is a short to
  the rail.
- Zone fills cached in `~/.cache/agentee/fills` by a different build of the fill code are no longer
  reused. `AGENTEE_FILL_CACHE` moves the cache.
- `view` works at phone width: the header and toolbars wrap, the details column sits below the
  drawing, LIST opens the item list as a full page and dialogs fit the window.

## [0.6.1] - 2026-12-30

### Changed

- `route` goes on up to four more times when at most eight connections are left over, and keeps the
  best result. Such a run takes longer.

### Fixed

- `edit sch add REF SYMBOL` works without a value, and new parts no longer land on top of large
  symbols. A batch error names its line.
- `edit pcb` takes the only board and schematic as `check` does, and `board` and `schematic` can
  be set when there are several.
- Unrouted pads, dropped routes, unplaced parts, overlapping symbols and thin silk now say what
  to change.
- `layout` lists the connections it left open, naming the pads.
- `route` and `layout` no longer leave a small pad open because a track of another net lies across
  its only way out; that track moves.

## [0.6.0] - 2026-12-28

### Added
- Releases ship a `.deb` for x86_64 and aarch64, published to apt.v0l.io, and an `agentee-bin` package for the AUR that declares the window libraries it loads at run time.

### Fixed
- The `.deb` depends on the window and graphics libraries, so `agentee view` starts on a clean Debian or Ubuntu.
- The layout editor shows the layer you are routing on, so a track drawn on `B.Cu` after a via is no longer invisible.
- The layout toolbar wraps the free/snap toggle to the next row in a 1280x800 window instead of drawing it off screen.
- `check` reports an error on a layout when the project has no board, instead of dropping it and exiting 0.
- `route` with only some nets named goes around pads across an isolation barrier instead of dropping the track.
- `check` and `library verify` hold a plated round hole inside an SMD pad of the same number (thermal vias) to the via annular ring, not the component hole ring.
- `check` on a single file loads the other files beside it, so it no longer reports false errors. A missing path and a wrong extension say so plainly.
- `check` no longer reports clearance errors for gaps that sit exactly on the DRC epsilon (30 false errors on `examples/hackrf-pro`).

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

[Unreleased]: https://github.com/v0l/agentee/compare/v0.7.0...HEAD
[0.7.0]: https://github.com/v0l/agentee/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/v0l/agentee/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/v0l/agentee/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/v0l/agentee/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/v0l/agentee/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/v0l/agentee/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/v0l/agentee/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/v0l/agentee/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/v0l/agentee/releases/tag/v0.1.0
