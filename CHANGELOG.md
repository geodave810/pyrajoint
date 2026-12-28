# Changelog

## v0.30.1
- Web version: build_web.bat can put a link back to your own site at the top of
  the page. The address goes in home_link.txt, which git ignores, so copies
  built by GitHub or by others don't have it.

## v0.30.0
- Screw holes for round pipe: a "Screw hole" setting for pyramid corners and
  tops, dome hubs and star joints, like the one for square and rectangular
  wood. One hole per socket, halfway along the pipe in it: on the outside of a
  pyramid or star, on the inside of a dome. Off unless you turn it on (command
  line: --screw 4mm). Stops and cut lengths are unchanged.
- GitHub releases include the web version, pyrajoint-web.zip.

## v0.29.1
- PyraJoint is now free software under the GNU General Public License, version
  3 or later (LICENSE.txt, COPYRIGHT.txt). The files and fittings people make
  with it are theirs, to use, change, share and sell on any terms.
- Help > Licenses and About link to the source code on GitHub.
- The web version still makes STL files and the desktop version .scad files.

## v0.29.0
- Dome hubs for round pipe: teardrop sockets. Each socket is a teardrop inside
  and out, with a 45 degree point (its tip rounded, 1 mm radius) and the same
  wall all round, so there is no flat strip along the ceiling. The pipe still
  sits in the round part; stops and cut lengths are unchanged. Turn it off
  with "Teardrop sockets" under Printed fittings (command line:
  --round-sockets) to get the round ones back.
- Pyramid corners for square and rectangular wood:
  - Nothing starts printing in mid-air any more. A small wedge was left
    hanging inside, where the three sockets' channels meet.
  - The corner stands on its two base sockets. With the sloping piece on edge
    and the base flat, the sloping socket's root reached lower and held the
    base about 1 mm off the bed.
- Tops for square and rectangular wood: the hollow's ceiling is one smooth
  peak. A thin ring hung from it near the stops. On low pyramids the peak is a
  little flatter than 45 degrees (35 at the least).
- Star tetrahedron corners for wood are solid in the middle again: hollow, they
  had a flat ceiling and a wedge starting in mid-air. Crossings stay hollow.
- New test: cuts wood corners, tops and star joints into layers and checks
  that nothing starts in mid-air and that they stand flat on the bed.

## v0.28.2
- Dome hubs for round pipe: the point standing in the middle of the hub's
  floor is gone. The sockets now run into a smooth round middle with the same
  45 degree roof as their own. Stops and cut lengths are unchanged.
- Web version: while OpenSCAD makes a part, the 3D view shows the seconds so
  far or, once that tab's part has been made before, about how far along it
  is. OpenSCAD doesn't report its progress, so this is an estimate from the
  time the last one took.
- New test: no dome hub, round or wood, has anything standing in its middle.

## v0.28.1
- Star tetrahedron: the 3D views respond as quickly as the other tabs. The
  sockets' stops were worked out again several times for every picture drawn,
  which was slowest on the web.
- Square and rectangular wood: dome hubs are now hollow in the middle, like
  the round ones, and so are the star tetrahedron's corners and crossings. The
  wood stops against a 45 degree taper all round; cut lengths are unchanged.
- Tops for square and rectangular wood: the stops no longer overhang. The step
  is a 45 degree taper on the inner side and both edges, and the outer side,
  which is a ceiling when printed, has no step. The hollow ends in a 45 degree
  peak instead of a small flat ceiling.
- LICENSE.txt: free for noncommercial use; commercial use needs David Bunch's
  written permission.
- New test: wood tops have no ceiling flatter than 36 degrees, in three sizes
  and three angles.

## v0.28.0
- Web version: the 3D view of the fittings and printed models now shows
  OpenSCAD's own result, the same STL you download, instead of our own quick
  mesh of the same design.
  - OpenSCAD runs in the background, so the page stays usable while it works.
  - A part that has been shown is remembered: downloading its STL, or going
    back to it, needs no new work.
  - If OpenSCAD's files aren't on the site, or it can't make a part, the quick
    preview is shown with a note saying why.
  - New files in web/site: stl.js, openscad_worker.js and openscad_run.js.
- Licenses: LICENSE.txt (PyraJoint, all rights reserved) and
  THIRD_PARTY_LICENSES.txt (OpenSCAD, fonts and libraries), OpenSCAD's license
  and source notice in web/site/openscad, and Help > Licenses. They are copied
  into the web site and the desktop downloads. See PUBLISHING.md for what to
  fill in before publishing.
- The desktop program's 3D view and all .scad files are unchanged.

## v0.27.2
- Fixed: tops for square and rectangular wood had little or no room for the
  wood. The bottom was cut off too high, so the inner side of each socket
  was short (1") or missing altogether (1x2 on edge), and the ceiling of the
  hollow middle cut into the sockets' outer corners. Tops printed from
  earlier versions should be printed again.
  - Each socket is now the socket depth deep on its axis and at least 60% of
    that on its inner side, so the tops are taller and wider than before.
  - The wood stops against a plain step all round.
  - The wood's cut lengths have not changed.
- New tests push the real piece of wood into every socket of every pyramid,
  dome and star joint, in several sizes, angles and both ways up.

## v0.27.1
- Printed frame models (pyramid, double pyramid, dome, star) follow the wood:
  with square or rectangular wood chosen they are made of bars in the wood's
  proportions, turned the way the wood is set to lie, instead of round rods.
  Both the 3D view and the saved file (.scad / STL). The rod size is the
  bars' wide side. CLI: `model --kind frame --pipe lum-1x2`.
- Star tetrahedron, Frame tab: crossings are drawn as cross-shaped fittings
  in line with the two pieces they join.
- No more empty "Fit rings" tab for square and rectangular wood (its fit
  test is a .scad file only).

## v0.27.0
- Dome hubs (round pipe): the lip at each socket mouth is now a full ring.
  The pointed roof of the bore used to run right through it and leave a
  notch; it now stops one wall thickness short of the mouth, where the bore
  is plain round. Changes the hub .scad files: test one hub before printing
  a set.
- 3D view:
  - Fittings already drawn are remembered, so going back to one (H1, H2,
    H3, ...) shows it at once, until something about it changes.
  - The Frame tab is drawn like the fittings: solid, shaded pipes, boards
    and joints that hide each other correctly, for all three shapes and for
    the solid and shell model previews.

## v0.26.1
- 3D view of the dome hubs cleaned up:
  - Socket mouths are smooth and the specks along the sockets are gone. The
    view now looks closer by itself along knife edges and thin lips.
  - The hubs are drawn with the same slanted supports as the .scad files
    (the view still had the old straight-down ones).
  - Same for the wood hubs' screw holes and thin edges.
- Every fitting is drawn once, at full detail, instead of a rough version
  first. It is also quicker than before for nearly all of them.
- Web: same full detail as the desktop program (it stopped at medium), made
  a little at a time with a percentage, so the page doesn't freeze.
- The .scad and STL files are unchanged.

## v0.26.0
- 3D view of the fittings and printed models redrawn from scratch:
  - Edges and corners are straight and sharp (they were saw-toothed), and
    holes are round. The mesh is fine along edges and curves and coarse on
    flat faces.
  - No more dark slashes across flat faces: the view now has a proper
    depth buffer.
  - Smooth shading on round parts, darker recesses, thin edge lines and
    anti-aliasing, sharp on high-resolution screens.
  - A quick version shows first and the fine one replaces it; the window
    stays usable meanwhile.
  - The bed grid no longer crosses the part when seen from underneath.
- The view's wood joints have the same rounded corners as the .scad files.
- The .scad and STL files are unchanged.

## v0.25.1
- Wood rectangle on domes has its own orientation setting (Wood > Struts),
  separate from pyramids and stars. Dome struts now lie flat by default,
  wide side out, since they are short; "On edge" is still there.
  Pyramids and stars keep sloping pieces on edge by default.
  - Hubs, stops, fit-test sockets and the 3D view follow the dome setting;
    setups save it (rect_dome_flat).
  - CLI: `dome` lays struts flat unless `--on-edge`.

## v0.25.0
- Wood rectangle: the sloping pieces now stand on edge by default (narrow
  side on top, wide side vertical), which is stiffer for the load; pyramid
  base pieces still lie flat. Both can be changed under Wood:
  "Base pieces" Flat / On edge and "Sloping pieces" (or "Struts" for domes
  and stars) On edge / Flat. Setups save the choice.
  - Every joint (pyramid corner and top, dome hubs, star hubs, fit-test
    sockets) now sizes each socket for the way its own piece is turned,
    and the pipe stops are worked out per socket.
  - Hollow joints: the inside channels are kept within the joint's core,
    so they no longer break through the inner faces when sockets are
    turned different ways.
  - Cutting templates and saw settings follow each piece's orientation.
  - CLI: `--on-edge` turns base pieces on edge, `--flat` lays sloping
    pieces flat.
- 3D view:
  - Pan: right-drag, middle-drag or Shift-drag moves the model.
  - View > Standard views: Front, Back, Left, Right, Top, Bottom,
    Isometric.
  - View > Centre the 3D view; Reset view also clears the pan.

## v0.24.0
- Cutting templates for square and rectangular wood (pyramids and star
  tetrahedrons, Advanced > Cutting or `pyrajoint-cli templates --pipe sq-3/4`):
  - The template is the wood's four faces laid out side by side, fold lines
    at the corners, each face named (BOTTOM / TOP / OUTSIDE / INSIDE / SIDE)
    and its straight cut line drawn; wrap it round the end and mark.
  - The cut list gives mitre-saw settings for every cut that shapes an end
    (mitre and bevel, which face goes on the saw table); mirror-image cuts
    are listed once, marked x2.
  - Pyramid: base pieces lie with a face on the floor, edge pieces face
    out; every joint mitred on the plane halfway between the pieces.
  - Star: every piece faces out from the centre; the half pieces butt
    square against the side of the piece running through.
- The square/rectangular wood types are now called "Wood rectangle (US)"
  and "Wood rectangle (metric)" (squares included).

## v0.23.3
- 3D views turn all the way round in any direction, including right
  underneath (the tilt used to stop just below level). Upside down,
  left-right dragging is flipped so the model still turns the way the mouse
  moves. View > Default view puts it back.

## v0.23.2
- 3D view, printed models: the solid pyramid is drawn open underneath, as
  it prints in vase mode (like the dome). Shells, pyramid and dome, also
  show their inside faces and the wall's thickness round the bottom, at
  the wall thickness set, scaled to the view.

## v0.23.1
- Pyramid shell: the inside now runs all the way down to the open bottom.
  The cutting blocks were sized from the model's scale, which is 1 for the
  pyramid file (it is drawn in mm), so they only reached partway; they are
  now sized from the model's size. (Dome shells were not affected.)

## v0.23.0
- New printed-model style: Shell, for pyramids and geodesic domes. Walls
  of a set thickness (default 2 mm, square to the faces) and an open
  bottom, printed normally rather than in vase mode. A thick wall prints at
  slopes too low for vase mode (each layer sits mostly on the one below),
  so the flat top of a dome prints.
  - Inside, faces flatter than `inside_slope` (30 deg; the top of a 2V or
    3V dome) give way to a peak at that slope, so the inside has no
    ceiling flatter than 30 deg; the top is a little thicker there. Set it
    to 0 in the .scad to follow the faces everywhere, or 45 to be strict.
  - Shown in the 3D view's model tab; CLI `model --kind shell` and
    `--kind dome-shell` with `--wall`.

## v0.22.0
- Square-wood pyramid corners and tops are hollow: each socket runs on to
  the centre as a channel 2 mm smaller all round (`lip`), so the walls round
  the wood do the work. 3/4" square: about a third less plastic; 1x2
  corner: about half.
  - The wood's stop is the 45 deg taper from socket to channel (corner
    sockets), or for the top's steeply-down sockets their vertical end wall
    (a taper there would hang almost flat).
  - Corner: the two flat channels run on through the corner to just inside
    the other socket's outer wall, so the corner itself is hollow.
  - Top: the channels start a little past the centre and the hollow ends in
    a 45 deg peak a wall's thickness under the rounded point.
  - `hollow = false` in the .scad gives the solid joints.

## v0.21.2
- Square-wood pyramid top: the space between the four sockets no longer
  ends in a flat ceiling underneath. The fill between the sockets runs only
  as far as their inner edges stay above the point where the sockets' inner
  faces meet below the centre, and that point is part of the fill, so the
  space rises to a point sloping like the sockets.
- The top's rounded point is sized to touch the sockets' outer faces (the
  wood's depth), so rectangular wood gets no bulge or notch there.

## v0.21.1
- Square-wood pyramid corners print as they stand on the floor: base
  sockets flat on the bed, the edge socket rising, no props. The two base
  sockets' outer sides meet at a slightly rounded outside corner (2 mm),
  and anything poking past them is trimmed.
- Square-wood pyramid tops print point up, as they sit on the pyramid: a
  rounded point (a ball touching the sockets' outer faces, like the round
  tops), sockets angling down to the bed and cut flush there.
- Sockets pointing steeply down end in a vertical wall at the wood's
  innermost edge instead of a flat end that would overhang; the wood stops
  at the same place.
- Sockets rising or falling more than 45 deg get no roof (their ceiling is
  already steep enough to print).
- Square pyramid fit-test sockets lie flat, like the corners' base sockets.

## v0.21.0
- Square and rectangular wood: tighter stop distances. The wood is now
  checked as the box it is, turned the way each socket turns it, and the
  bores (roofs included) as their real five-sided outline, instead of
  treating the wood as round with its diagonal as the diameter. Square wood
  stops 10-20% nearer the hub centre (smaller hubs, less plastic, longer
  struts); rectangular wood on edge much nearer (1x2: 40 -> 31 mm). Wide
  rectangular wood laid flat is limited by the wood itself.
- 3D view: square and rectangular wood struts are drawn as boxes, turned
  the way the sockets hold them. The fitting tabs show the square-socket
  hubs (blind sockets, roofs, screw holes, props).
- Square wood for pyramids and star tetrahedrons:
  - Pyramid corners and top: square sockets; base pieces lie with a face on
    the floor, edge pieces with a face square to the vertical plane through
    the pyramid's axis. Printed outside face down, sockets rising, on
    slanted props.
  - Star tetrahedron corners (print point down) and crossings (print flat,
    four sockets level): every piece faces out from the star's centre.
  - Cut lists use the new stops. Fit-test sockets are square
    (fit_sockets_*.scad).
- Roofs and screw holes go on whichever side of each socket faces up when
  printed (general sockets, not only dome hubs).
- Wood settings (wide side out / on edge, screw hole) in every mode.
- Wrap templates hidden for wood (they are for round pipe).

## v0.20.4
- Dome hubs: the core between the sockets gets 45 deg supports too (a
  slightly smaller copy slid down and in from 12 directions, kept inside
  the core's footprint), so its underside no longer hangs flat between the
  socket inlets.

## v0.20.3
- Cleaner dome hub and fit-test STLs (Netfabb still found sliver edges):
  - The hub core and the props are built from copies of the sockets 0.2-0.3
    mm smaller that stop short of the mouth, so they never share a surface
    with the sockets themselves.
  - Hubs and test sockets sit 0.3 mm into the bed before the bed cut, so the
    cut never runs exactly along an edge or touching point.
  - Square-wood sockets are blind: the wood goes in to the stop distance and
    rests on the socket's end. No stop ridge, and no bores meeting inside.

## v0.20.2
- Dome hubs and fit-test sockets: the props and skirts are now built from
  copies moved wholly below the bed, hulled and then cut at the bed,
  instead of copies squashed to 0.001 of their height. The squashed copies
  left paper-thin slivers in the STL that repair tools flagged.
- Square wood: the screw hole has its own checkbox, in a "Square wood
  sockets" group apart from "Each hub type its own pipe stop".
- Web: the browser tab shows the version (PyraJoint vX.Y.Z).

## v0.20.1
- Dome fit-test sockets (round and square): the label tab sits just in
  front of each socket's footprint instead of under its prop, so the
  clearance number shows in full.

## v0.20.0
- Square and rectangular wood for geodesic domes. New types Wood square
  (US): 3/8", 1/2", 3/4", 1" square, 1x2 (3/4" x 1-1/2"), 2x2 (1-1/2");
  Wood square (metric): 10-30 mm square, 19x38, 25x38, 25x50 mm battens.
  Listed only in dome mode for now.
  - Hubs get square sockets, each turned so a flat face of the wood lies on
    the dome's surface; rectangular wood wide side out or on edge.
  - 45 deg gable roof over each socket (no bridging), stop ridge across the
    floor, screw hole through the inside face (screw_d, default 4 mm),
    slanted props as on the round hubs.
  - Stop distances use the wood's diagonal so the corners clear.
  - Square fit-test sockets (clearances 0.1-1.0 mm).
  - Measured wide/narrow sizes; stock lengths 8 ft, 10 ft, 36", 48" (US)
    and 2.4, 3, 1, 2 m (metric).
  - CLI: --pipe sq-3/4 / lum-1x2 / msq-20 / mbat-19x38, --on-edge, --screw.

## v0.19.0
- Metric wood dowels: 6, 8, 10, 12, 14, 15, 16, 18, 20, 22, 25, 28 and 30 mm,
  with stock lengths of 1 m, 2 m, 1.2 m and 2.4 m.
- Pipe types listed US first (PVC, EMT, copper, dowel), then metric.
  Saved setups are unaffected (they store the pipe by name).

## v0.18.3
- Dome fit-test sockets use the same slanted round prop as the hubs
  (skirt_overhang, 45 deg), so they print and fit like the real sockets.

## v0.18.2
- Dome hub skirts are now slanted round props: each socket slid down onto
  the bed along a skirt_overhang (45 deg) slope and hulled to the socket,
  kept inside the socket's footprint. The underside has the socket's own
  curve instead of square corners, so it uses less plastic than the v0.18.1
  flat trim and still prints without support. skirt_overhang = 0 gives the
  old straight-down skirts.

## v0.18.1
- Dome hubs: skirts trimmed. Under each socket the skirt is cut by a
  plane sloping in at skirt_overhang (45 deg from vertical) that just
  touches the socket's underside, so it holds the socket up and prints
  without support with much less plastic. Set skirt_overhang = 0 in the
  .scad for the old full skirts. (Thanks to David's cone-cut test on the
  1V H2 hub; on 1V hubs the slope meets the bed about 13.7 mm out for
  3/8" dowel.)

## v0.18.0
- Stock length picked under the pipe Type and Size, from the lengths that
  pipe is usually sold in: US PVC 10/20 ft, EMT 10 ft, US copper 10/20/5/2
  ft, metric PVC 3/4/6 m, metric copper 3/5/2 m, metric steel conduit 3 m,
  dowels 36/48/72". Or Custom length. Changing the pipe type moves to its
  usual length unless a custom one is set. (Was under Advanced > Cutting.)
- Domes can be sized by a strut: pick the strut letter (A..E) and give its
  cut length or centre-to-centre length; the floor diameter and the other
  struts follow. Buttons 1-4 set the cut length for that many struts from
  one stock stick (less blade kerf).

## v0.17.1
- Pipe picker split in two: Type (PVC Sch 40, EMT, copper, metric PVC,
  metric copper, metric steel conduit, wood dowel, custom diameter), then
  Size within that type. Changing the type picks the size nearest the
  current diameter.

## v0.17.0
- 1V geodesic dome (3/4 of an icosahedron; the style sold as Magidome):
  11 hubs, 25 struts all the same length, a level pentagon base and a
  tall shape (height about 0.81 x floor diameter). Every hub has the
  same socket layout, 5 sockets 72 deg apart, each tilted 31.7 deg below
  the hub's face; the 5 base hubs use 4 of them. Dome mode, printed dome
  models and `pyrajoint-cli dome --freq 1 --portion 3/4`.

## v0.16.0
- Cutting templates for pipe soldered or welded together without
  fittings (Advanced > Cutting, pyramid and star tetrahedron; also
  `pyrajoint-cli templates`). A PDF: a cut list page (how many of each
  pipe, the length to cut on its longest side, which template goes on
  each end) and one full-size wrap-around template per different end.
  - Pipes meeting at a joint are mitred on the plane halfway between
    them, so same-size pipes meet face to face however many there are.
  - Star tetrahedron: one tetrahedron's pipes run through the crossings;
    the other's halves get a saddle cut that fits round them (fit to the
    inside of the pipe wall if you give the wall thickness).
  - Paper thickness (default 0.1 mm): the pattern is drawn round the
    middle of the paper as it lies on the pipe, pi x (OD + paper), so it
    closes up when wrapped. Printer scale correction and a 100 mm check
    bar on every page. Letter or A4; big pipes split over pages.
  - Marks: PIPE END edge, TOP line (draw one straight line along the pipe
    so both ends line up), 90 deg lines, seam underneath, tape overlap.

## v0.15.0
- Web STL files now come from OpenSCAD itself: the page hands OpenSCAD's
  WebAssembly build the same .scad files the desktop version saves, so the
  STL files match what OpenSCAD makes on your computer (clean facets, sharp
  edges, the older design too). Put openscad.js and openscad.wasm from
  openscad.org (WebAssembly WEB package) in web\site\openscad once.
- My own mesher is kept only for the quick 3D view of the parts; the
  pyrajoint-cli stl command is gone (use OpenSCAD on the desktop).
- Fit rings: use_font = false draws the numbers with plain strokes, for
  OpenSCAD builds without fonts (the web one); the desktop still uses text().
- Copyright: David Bunch, at the bottom of the window and in Help > About.

## v0.14.0
- 3D view of the printed parts: tabs above the view (Frame, then Corner,
  Top, Fit rings, or the star's Corner and Crossing, or each dome hub, and
  the Printed model). Each shows the part as it sits on the print bed;
  drag to turn, scroll to zoom.
- Web version makes STL files instead of .scad (no OpenSCAD needed): the
  same buttons and File menu item download one STL per part. They are
  made a step at a time, so the page keeps working, with progress at the
  bottom. The desktop program still writes the OpenSCAD source files.
- New: PyraJoint can mesh its parts itself (src/mesh.rs, src/parts.rs):
  each part is described as a solid, meshed with marching tetrahedra and
  simplified to within 0.02 mm. The meshes are closed. STL uses the
  simple build (fins, ridges, inner sphere) for corners and tops, the hub
  design for domes. Fit-ring labels use a simple built-in stroke font.
- `pyrajoint-cli stl --kind pyramid|star|dome` writes the STL files too.
- Version on the right of the menu bar; copyright line at the bottom
  right (change COPYRIGHT at the top of src/bin/gui.rs).

## v0.13.1
- Web version now builds the same way as your other web projects:
  run build_web.bat (wasm-pack) and it builds into web\site\pkg; view it
  with python -m http.server 8000 in web\site. Trunk and the old
  index.html are gone; the page is web/site/index.html. The GitHub web
  workflow uses the same command.
- web/ is a small crate that includes the desktop app's src/bin/gui.rs,
  so the window and the web page stay the same program.
- The web page shows the main program's version (Cargo.toml at the top),
  whatever web/Cargo.toml says.

## v0.13.0
- Printed geodesic domes (dome mode, Advanced > Printed models, and
  `pyrajoint-cli model --kind dome-solid|dome-frame`):
  - solid, for vase mode: the hull of the hub positions, one flat face per
    triangle, sized by floor diameter,
  - rod frame: each strut the hull of two spheres, sized across the outside
    of the base rods, standing on its base ring.
  Both follow the dome settings (2V/3V, portion, levelled base), and the
  .scad keeps the size as a setting at the top. "Show in the 3D view" draws
  the solid one with its triangles filled in.

## v0.12.3
- Double frame: with Show in the 3D view on, the inner pyramid's top has
  its own handle; drag it up or down to change the inner angle (works with
  any shape, preset or custom). The readout shows the inner edge angle and
  height while dragging.
- Inner angle presets beside the angle box: 38.15 (90 - 51.854),
  90 - outer, 45, 51.85, and half the outer height.

## v0.12.2
- Printed models can show in the 3D view (Advanced > Printed models >
  Show in the 3D view): Solid draws the pyramid as a shaded solid, Double
  frame adds the inner pyramid on the same corners. Shown at the pyramid's
  size, in its proportions; dragging the top and corners still works.

## v0.12.1
- Star crossing .scad gave OpenSCAD warnings (NaN in cross(), undefined
  values). The fins worked out a low point for every pair of sockets
  before checking that both point down; for two sockets pointing straight
  away from each other there is no such point. Pairs are now checked
  first. The shapes are unchanged.

## v0.12.0
- Star tetrahedron (merkaba) mode, third choice at the top of the left
  panel (and `pyrajoint-cli star`). Size by each tetrahedron's edge.
  8 corners (3 sockets, 60 deg apart), 6 crossings (4 sockets in a plane,
  90 deg) where the edges of the two tetrahedra cross at their middles, and
  24 pipes of one length. 3D view, dimensions, cut list and stick plan, and
  .scad files for the corner, the crossing and fit-test rings. Fittings use
  the simple build: corners print joint up with the sockets leaning down
  35.3 deg; crossings print as an X standing on two legs with a fin.
- Printed models (Advanced > Printed models, and `pyrajoint-cli model`):
  - solid pyramid for vase mode (base side),
  - rod frame pyramid, sphere corners hulled along each edge, sized across
    the outside of the rods (like Pyramid4ParametricSphereCorners),
  - double frame: a second pyramid on the same base corners, 38.15 deg by
    default (the 2" double pyramid is phi edge 64.09 + 38.15),
  - star tetrahedron frame, printed with a face of its cube on the bed.
  All take the sides and angle from the pyramid settings.
- Hub files no longer warn about an unknown support_w.

## v0.11.1
- Small domes (or anything with many short pieces) no longer push the 3D
  view off the window. The stick plan listed every piece one by one
  ("B 2 3/4\" + B 2 3/4\" + ..."), and that one long line widened the
  results panel until the view had no room. Runs of the same piece are now
  counted ("35 × B 2 3/4\""), in the window and in the copied cut list,
  and neither side panel can grow past about half the window.

## v0.11.0
- Geodesic domes in the window: pick Pyramid or Geodesic dome at the top
  of the left panel.
  - 2V (half) or 3V (5/8 or 3/8), level-the-base option for 3V, floor
    diameter in ft/in/mm with standard sizes, ceiling check.
  - 3D view of the whole dome, struts coloured by letter, hubs as dots;
    point at a hub to see its type. Legend with each strut's count and
    length.
  - Tables: dome size, struts (count, centre to centre, cut), hubs
    (count, sockets, base, mirrored, pipe stop) and the stick plan, with
    Copy for the strut list.
  - Save (or download, on the web) one .scad per hub type plus fit-test
    sockets. Option for each hub type to have its own pipe stop.
  - Saved in .pyramid setup files too. Help > Geodesic domes.
- Hub pipe stops now keep a full wall between neighbouring sockets, like
  the corners and tops (2V 3/4" PVC: 28.4 mm from the hub centre).

## v0.10.1
- Fins showed up only on larger pipes. The rod on the bed ran straight
  across under the low point and had to hit both socket walls; on small
  pipes (3/8" dowel) the 25 mm sockets splay out so far that it missed
  them, so no fin was made (a thicker support_w raised the rod just enough
  to hit, and then its ends could poke out past the walls). Now each rod
  end sits in the middle of its socket's wall at the point nearest the low
  point, so it always lands in the wall and never sticks out. Where that
  makes the fin lean, it is kept only up to relief_overhang (40 deg) from
  vertical.

## v0.10.0
- Simple build (new default, corners and tops): every socket is a pipe
  with a sphere on its joint end. The outer pipes are joined (with fins),
  the inner pipes are joined, the inner is cut out of the outer and the
  bottom is cut flush with the bed. No more hull between the sockets, shell
  supports or pointed relief. The stop ridges stay.
- Fins: between each pair of sockets the outer pipes meet in a ridge with a
  low point hanging in the air. A fin (hull of a small octagon sphere at
  that point and a rod on the bed reaching into both sockets' walls,
  support_w thick) holds it up, like the PipeTest sketch (for two pipes
  20 mm ID, 6 mm wall, 22.5 deg each side, it puts the point at 33.97 mm
  below the centre, as the sketch does). A point where three or more
  pipes meet is not a low point and gets no fin.
- Corner sockets now run past the bed and are cut flush too, so each mouth
  stands on an oval instead of touching the bed at one point; the axes
  reach the bed socket_depth past the deepest pipe end.
- simple = false (or --simple off / untick in the window) gives the older
  hull + shell support design. --fins off / fins = false drops the fins.

## v0.9.3
- Full wall between neighbouring sockets. Pipe stops used to be set only
  so the pipes themselves missed each other, which left the wall between
  two sockets almost nothing right at the pipe ends (on 7 and 8 sides the
  bores actually broke into each other). Now each socket keeps the full
  wall thickness from its neighbours, at the top and at the corners.
  The fittings get a little longer; with the default allowances the cut
  list follows. 3/4" PVC at 51.85 deg, 4 sides: corner base 13.96 -> 14.96,
  corner edge 21.80 -> 23.89, top 27.96 -> 30.81 mm. 8 sides: top 61.41 mm.
- The top's pointed relief no longer cuts into any socket's wall; it only
  removes the flat underside between them.

## v0.9.2
- 7- and 8-sided (heptagon and octagon) bases in the window, as well as
  on the command line (--sides 7 / 8).
  - Their top fittings get long: with 7 or 8 pipes crowding together at
    the apex, the pipes have to stop 48 mm (7) or 55 mm (8) from the
    centre for 3/4" PVC at 51.85 deg. Checked for floating points: none.
  - Their corners lean 65-72 deg from vertical on the bed (the window
    shows its warning), so the inside top of each socket may sag a little.

## v0.9.1
- Top fittings: no more floating point inside the joint. The flat ends of
  the socket bores met at the joint centre and left a point hanging down,
  which sliced as a little floating island. A bore-sized sphere at the
  centre now rounds the inside to match the outside top, with an even wall.
  Switch off with inner_sphere = false at the top of the .scad.
- Corners unchanged (outside-up corners already print cleanly).

## v0.9.0
- Geodesic domes (command line for now: `pyrajoint-cli dome`): 2V 1/2,
  3V 5/8 and 3V 3/8, sized by floor diameter.
  - Icosahedron-based (Class I, method 1), standing on a 5-way top hub;
    strut factors match the published tables (2V 0.54653/0.61803,
    3V 0.34862/0.40355/0.41241; 3V 5/8 counts 30 A, 55 B, 80 C).
  - 3V bases aren't flat; the higher base hubs are lowered onto the lowest
    base level (--no-level to skip). Struts within 1 mm share a letter.
  - Hubs grouped by socket layout (H1, H2, ...), with counts and how many
    are mirror images (mirror those in the slicer).
  - Pipe stops worked out per hub; by default every hub uses the largest,
    so each strut letter has one cut length (--mixed-stops to keep them
    separate). Cut list and stick plan for all struts.
  - --out DIR writes one .scad per hub type, printed outside face down:
    sockets angle up toward the dome centre, solid skirts to the bed under
    every socket, teardrop bores, stop ridges on the socket floors.
    Plus fit-test sockets printed at the hubs' average angle.
- Cut planner takes any list of pieces (plan_pieces).

## v0.8.0
- Pyramids with 3, 5 or 6 sides as well as 4 (Shape > Base; CLI --sides).
  A 3-sided base with equilateral faces is a regular tetrahedron: one pipe
  length and four identical 3-way joints.
  - Geometry: height, edge length, slant, all joint angles (now also the
    angle between base pipes at a corner), dihedral, room fit and the
    editable dimensions table work for any number of sides.
  - Presets keep their meaning: face/edge angles stay the same; equilateral,
    phi-edge and height = base are worked out for the base shape.
    Equilateral faces on 6 sides are refused (flat).
  - Cut list: n base and n edge pipes.
  - Fittings: corner base sockets at the base corner angle (60°, 108°,
    120°), pipe stops worked out for any angle, top with n sockets, the
    top's support and relief as n-sided shapes. 4-sided output unchanged.
  - Warning when the corner's sockets lean more than 55° on the bed
    (happens with 5 and 6 sides).
  - .scad files get `sides`; file names get _5sided etc. when not square.

## v0.7.2
- Top relief reworked to match hand-tuned tests: a single upward
  four-sided point (corners on the x/y axes) starting just below the flat
  underside, sized from the flat square (corners at stop*cos(e) - R*sin(e)
  from the centre, x sqrt(2) + 15%). Its faces overhang relief_overhang
  from vertical, default 40° (GUI, CLI --relief-overhang, .scad).
  3/4" PVC 51.85°: d = 14.1, h = 6.0 at z = 9.35; 3/8" dowel 42°: d = 2.7.

## v0.7.1
- Top fitting: pointed relief under the joint. A four-sided point (corners
  toward the sockets) is cut up into the flat underside where the sockets
  join, so the ceiling over the support's hollow slopes instead of being a
  flat overhang. Sized to reach the socket bores. On by default; GUI
  "Pointed relief under the top's joint", CLI --top-relief on|off,
  .scad top_relief.

## v0.7.0
- Top fitting: support under the joint between the four sockets, the same
  hollow shell design as the corner's: a square band on the bed whose
  rounded corners touch the inner edge of each socket end, walls rising into
  the joint, same wall / rounding / chamfer settings. On by default; GUI
  "Support under the top's joint", CLI --top-support on|off,
  .scad top_support. Skipped automatically when the socket ends leave no
  room between them.
- The corner and top supports share one shell_support module in the .scad.

## v0.6.9
- Fit ring label tabs: plate with 3 mm rounded corners, joined to the ring
  by a wedge from the centre of its base (cut clear of the bore), and
  1.5 mm closer to the ring.

## v0.6.8
- Fit test rings are tilted to the same lean as the corner's sockets (about
  42-47° from vertical, worked out from the pyramid angle) and stand on a
  flat oval base (cut all the way across), so they test the fit you
  actually get on an angled socket. 10 mm of fit length on the short side.
  File name now includes the angle (fit_rings_<pipe>_<angle>deg.scad).
  `lean = 0` in the .scad gives vertical rings.
- Fit ring labels: tabs at least 15 mm wide and 3.5 mm text, so "+0.25"
  stays on the tab on small dowel rings.

## v0.6.7
- Corner support: the inside bottom chamfer and the hollow are one shape,
  so the chamfer runs straight into the inner walls (no small step on the
  sides where the walls lean inward).

## v0.6.6
- Corner support: the outline on the bed is now exactly the rounded
  triangle from socket end to socket end; the 0.75 mm chamfer widens upward
  from it to the walls (before, the chamfer pulled the bed outline 0.75 mm
  in, so the corners stopped short of the sockets).

## v0.6.5
- Corner support: rounded outer corners now reach the original corner point
  at each socket end (the rounding no longer pulls the band away from the
  socket).
- Corner support: the outside bottom chamfer is now a 45° cone that follows
  a wall leaning outward instead of stopping at a flat ledge (the small
  overhang under the long side of small corners).

## v0.6.4
- Corner support: rounded corners on the base triangle (outside 1.25 mm,
  inside cut-out 0.5 mm radius) and a 0.75 mm 45° chamfer on both bottom
  edges of the band. All three adjustable (GUI Printed fittings;
  CLI --support-round, --support-inner-round, --support-chamfer;
  .scad support_round, support_inner_round, support_chamfer).

## v0.6.3
- Corner support redesigned: a hollow three-sided shell. On the bed it is a
  3 mm band along the straight triangle between the three socket ends; its
  three walls rise from there into the joint at the same thickness and
  round into the joint at the top. Setting: support wall (default 3 mm;
  GUI Printed fittings, CLI --support, .scad support_w).
- The bed pad from v0.6.2 is now off by default (extra bed pad, 0 = none).

## v0.6.2
- Corner (outside-up): bed pad, a thin solid plate under the support that
  reaches a little past it, so small fittings stick without a brim.
  Trimmed flush at each socket opening. Settings: pad thickness (default
  1.2 mm, 0 = none) and how far it reaches past the support (default 2 mm).
  The support's hollow now starts above the pad. GUI: Printed fittings;
  CLI: --pad, --pad-margin; .scad: pad, pad_margin.

## v0.6.1
- Wood dowels (US): 1/8" to 1-1/2", listed with their mm size
  (e.g. 3/8" dowel = 9.53 mm); wood colour in the 3D view. Custom pipes
  can be wood too.
- Choosing a different pipe clears a measured OD left over from the old
  one; ticking "Use my measured OD" starts from the nominal size.
- Stock length quick buttons: 36", 48", 8 ft, 10 ft.
- Removed an unused colour constant (compiler warning).

## v0.6.0
- New name: **PyraJoint** (was Pyramid Pipe). Programs are now
  `pyrajoint` (the app) and `pyrajoint-cli` (command line); release
  downloads are PyraJoint.exe / PyraJoint.
- Program icon: a copper-and-blue pipe pyramid with teal fittings.
  Shown in the window title bar and taskbar, embedded in the Windows .exe
  (build.rs + winresource), and as the web page's tab icon.
  Source and sizes in assets/ (icon.svg, PNGs, icon.ico).

## v0.5.0
- Web version: the same app compiled to WebAssembly (Trunk, `index.html`).
  On the web, Save setup and Save OpenSCAD fittings download the files;
  Open setup, Open in OpenSCAD, Exit and Window size are desktop only.
- GitHub Actions: CI (tests), Web (build, optional GitHub Pages), Release
  (Windows, universal macOS and Linux downloads on a version tag).
- README rewritten; PUBLISHING.md with the GitHub steps.

## v0.4.1
- Fits a 1024 × 768 screen without scroll bars:
  - Dimensions: value boxes fixed width (no more clipped values), no blank
    rows, one-line "new length keeps angle / base" switch.
  - Room fit is one line inside Dimensions (largest base on the line below).
  - Print fit moved to Advanced > 3D-print fit, next to the clearance.
  - Cut list: repeated cut-length rows removed (they're in Dimensions);
    allowance on one line (details on hover); Copy button beside the total.
  - Tighter spacing and narrower side panels.
- View > Window size: Small (fits a 1024 × 768 screen), Medium, Large,
  Maximize. Default window 1180 × 760.

## v0.4.0
- Fixed: cut lengths used the old rev74 allowances until the Cutting
  section was opened. Allowances now follow the generated fittings always.
- Cut list groups identical sticks ("4 × edge 103 3/4" | 16 1/4" left"),
  in the app, the copied text and the command line.
- Dimensions table is editable: base, height, edge pipe, slant height,
  total pipe, edge angle, face angle, base cut and edge cut. Type a value
  (92 5/16, 7' 8 5/16", 2344 mm…) and press Enter. A new length keeps the
  angle (scales) or the base (changes the angle; shape becomes Custom).
  Typing an angle keeps the base. Typing a cut length works back from the
  pipe you have.
- Menu bar:
  - File: New, Open setup, Save setup, Save setup as, Save OpenSCAD
    fittings, Exit. Setups are plain text `.pyramid` files.
  - Edit: Undo, Redo (whole setup), Copy cut list, Copy dimensions.
  - View: Metric, labels, base pipe colour, Reset 3D view.
  - Help: edge vs face angle, cut lengths and allowances, printing the
    fittings, dragging and typing sizes, keyboard shortcuts, About.
- Shortcuts: Ctrl+O, Ctrl+S, Ctrl+Shift+S, Ctrl+Z, Ctrl+Y / Ctrl+Shift+Z.
- Status bar with the setup file name and last message.
- Shorter hint text in the 3D view.

## v0.3.0
- Drag to resize works for every shape. Presets: dragging the top or a
  corner scales the pyramid and keeps the angle. Custom: as before (top
  changes the angle, corner changes the base).
- Shape list grouped: Mathematical, Historical, Custom. New historical
  shapes (face angles): Teotihuacan 32.5°, Red Pyramid 43.36°, Khafre 53.13°
  (3-4-5), Bent lower 54.46°, Cestius 68°, Nubian 73°, Steep Nubian 81°.
  Teotihuacan and the Nubian ones are representative slopes.
- Left panel: basic settings always shown; 3D-print fit, Cutting, Printed
  fittings and Display are collapsible under Advanced.
- Results as coloured cards (Dimensions blue, Angles copper, Room fit teal,
  Cut list green, Print fit grey); base, height and total pipe in bold.
- Copy cut list button (tab-separated, pastes into a spreadsheet).
- Fittings drawn in teal in the 3D view.
- Code formatted with rustfmt.

## v0.2.3
- Corner (outside-up): socket ends just touch the bed; nothing is cut off them.
- Support now like rev74: a rounded-triangle wall joining the three socket
  ends on the bed, hollowed from below by a cone, rising into the joint.
  Kept clear of the sockets, the pipe paths and the area in front of the
  socket ends.

## v0.2.2
- Corner: all three arms the same length (deepest stop + socket depth).
- Corner tilted so every socket leans the same angle from vertical
  (45.4° at 51.85°, 47.4° at 64.09°): all three socket ends rest on the bed
  together and the support web reaches the bed with them. Fixes the
  overhang on the 64.09° edge socket.

## v0.2.1
- Corner prints like rev74 by default: outside of the corner up, sockets
  angled down to the bed, with a support web between the three sockets
  from the joint to the bed. "Sockets up" layout still available
  (GUI radio, `--corner up`, or corner_style = 1 in the .scad).

## v0.2.0
- OpenSCAD generator: parametric corner, top and fit-test rings from pipe
  size, clearance, $fn and pyramid angle. Based on the rev107/rev43 designs
  (stop ridges as pipe stops).
  - Pipe stops are calculated so pipes don't collide, plus a gap.
  - Corner prints tilted so all three sockets point up, on a small flat foot.
  - Top prints as it sits, standing on its horizontally cut socket mouths.
  - Settings at the top of each .scad (Customizer sections) for hand tweaks.
- Fitting allowance follows the generated fittings by default
  ("Generated fittings"); old rev74/rev107 sets still loadable.
- GUI: "Printed fittings" section, Save .scad files to folder, Open in OpenSCAD.
- CLI: `pyramid scad --out DIR`, `--wall --socket --ridge-arc --gap`;
  `--offsets gen` is now the default.
- New dependency: rfd (folder picker).

## v0.1.5
- Section titles bold, coloured and underlined.
- Fixed f32 float-literal warnings (future Rust hard error).

## v0.1.4
- Custom angle: "Reset angle to…" dropdown loads any preset's edge or face
  angle as a starting point.
- "Standard base sizes…" dropdown (2-12 ft, 1-3.5 m).
- Custom pipe diameter: enter OD in mm or inches and pick PVC / copper /
  steel for the colour. Starts from the pipe that was selected.

## v0.1.3
- Pipe list grouped by type, with larger sizes (1-1/4", 1-1/2", 2") and
  metric sizes: PVC 16-63 mm, copper 12-54 mm, steel conduit 16-32 mm.
- 3D view: edge pipes drawn in the pipe's colour (white PVC, copper,
  galvanised steel) with a dark outline; base pipes stay blue for contrast
  (option: base pipes in pipe colour too).
- Custom edge/face angle: drag the top to change the angle, drag a corner to
  change the base (height stays put). A readout box shows live values;
  results panel updates as you drag. Switching from a preset to Custom
  starts from that preset's angle.

## v0.1.2
- Fitting allowances are always-editable fields; buttons load the 3/4" PVC
  51.8° (rev74/rev34) or 64.1° (rev107/rev43) values, or zero them.
  A warning shows if the loaded set doesn't match the pyramid's edge angle.
- Auto $fn: round((d·π/4)/segment length)·4, default 0.7 mm segments, so
  vertices land on the quadrants. Manual $fn still available.
  CLI: `--fn auto|N`, `--seg-len`.
- Version shown in the window title and `pyramid --version`.

## v0.1.1
- Separate fitting allowances for the 51.8° and 64.1° fitting sets,
  derived from the OpenSCAD geometry.

## v0.1.0
- Desktop GUI (egui) with rotatable 3D frame view.
- Geometry core, presets, edge/face angles, print-fit clearance with
  $fn compensation, cut list from stock sticks. Command-line tool.
