# PyraJoint

Calculator and 3D-printed fitting generator for pipe-frame pyramids and
geodesic domes (PVC, EMT, copper, wood dowel; US and metric sizes).

**Try the web version at: [PyraJoint](https://www.zewind.com/pyrajoint/)**

![PyraJoint](images/pyrajoint_cover.jpg)

- Shapes: mathematical (Great Pyramid, Kepler, equilateral, phi edge …),
  historical (Khafre, Red Pyramid, Cestius, Nubian …) or any edge/face angle.
- Dimensions, joint angles, cut lengths with fitting allowances, and a
  cutting plan for stock lengths.
- Drag the pyramid in 3D, or type any size, length or angle.
- Bases with 3 to 8 sides.
- Generates OpenSCAD corner and top fittings (and fit-test rings) for any
  pipe size and angle.
- Star tetrahedron (merkaba) from pipe: corner and crossing fittings and
  the cut list.
- Square and rectangular wood (square dowels, 1x2, 2x2, battens) for pyramids,
  domes and star tetrahedrons: square-socket fittings turned to the wood.
- Cutting templates (PDF) for pipe soldered or welded without fittings:
  wrap round each pipe end, mark, cut.
- Printed models (Shell: walls with an open bottom, for domes too flat on top for vase mode): solid pyramid for vase mode, rod-frame and double
  pyramids, star tetrahedron frame.
- Geodesic domes, 1V (Magidome style), 2V and 3V, sized by floor diameter: strut lengths and
  cut list, hub types, and an OpenSCAD hub for each type.
- Desktop app (Windows, macOS, Linux), web version, and a command-line tool.

## Run it

Desktop app:

    cargo run --release

Command line:

    cargo run --release --bin pyrajoint-cli -- calc --base 6ft --preset egyptian-edge
    cargo run --release --bin pyrajoint-cli -- scad --preset phi-edge --out fittings
    cargo run --release --bin pyrajoint-cli -- dome --freq 3 --diameter 16ft --out hubs
    cargo run --release --bin pyrajoint-cli -- star --edge 6ft --out star
    cargo run --release --bin pyrajoint-cli -- templates --pipe cu-3/4 --base 6ft --out templates.pdf
    cargo run --release --bin pyrajoint-cli -- model --kind double --preset phi-edge --size 2in
    cargo run --release --bin pyrajoint-cli -- help

Web version (needs, once: `rustup target add wasm32-unknown-unknown` and
`cargo install wasm-pack`): run **build_web.bat**. It builds into
`web\site\pkg`. To view it on your own computer:

    cd web\site
    python -m http.server 8000

and open http://localhost:8000. For your website, copy everything in
`web\site`, with its folders, into a folder on the site.

OpenSCAD on the web: the web version gives the same .scad files the desktop
saves to OpenSCAD's own WebAssembly build. It runs in the background in the
browser, and its STL files are what the 3D view of the fittings and models
shows and what you download. Put that build in `web\site\openscad` once:
`README.txt` in that folder says how, and what its license asks of you when
you publish the site. It is about 10 MB and is loaded the first time a fitting
is shown or an STL file asked for. Without it, the site still works, with
PyraJoint's own quick previews and no STL files.

## Build files for release

Done automatically by GitHub Actions (`.github/workflows`):

| Workflow | When | Produces |
|---|---|---|
| CI | every push to main | runs the tests |
| Web | every push to main | `pyrajoint-web` artifact; optional GitHub Pages |
| Release | pushing a tag like `v0.5.0` | Windows, macOS and Linux downloads on a GitHub Release |

See PUBLISHING.md for the step-by-step.

## Files

- `src/lib.rs` geometry, presets, pipe sizes, fit and cut calculations
- `src/scad.rs` OpenSCAD fitting generator
- `src/units.rs` length parsing and formatting
- `src/bin/gui.rs` desktop and web app (egui)
- `src/models.rs` printed models and the star tetrahedron
- `src/templates.rs` wrap-around cutting templates (PDF)
- `src/mesh.rs` solids and meshing, for the desktop's 3D view of the parts
- `src/viewer.rs` draws the 3D views; also reads STL files for the web version
- `src/parts.rs` the printed parts as solids, for that view
- `src/dome.rs` geodesic dome geometry
- `src/main.rs` command-line tool
- `web/` the web version: a small crate that includes src/bin/gui.rs,
  and `web/site/`, the page: `index.html`, and `stl.js`, `openscad_worker.js`
  and `openscad_run.js`, which run OpenSCAD; `build_web.bat` builds it
- `tools/licenses.py` writes THIRD_PARTY_LICENSES.txt; run it after updating
  libraries

## License

© 2026 David Bunch. PyraJoint is free software under the GNU General Public
License, version 3 or later (LICENSE.txt), with no warranty. The files and
fittings you make with it are yours to use, change, share and sell on any
terms; COPYRIGHT.txt says so formally.

The web version comes with OpenSCAD, a separate program under the GNU General
Public License (version 2 or later); see `web/site/openscad/README.txt`. The
desktop program doesn't contain OpenSCAD. PyraJoint is built with open-source
libraries and fonts, listed with their licenses in THIRD_PARTY_LICENSES.txt.
