// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later

use pyrajoint::scad;
use pyrajoint::units::{fmt_len, parse_length, Units, MM_PER_FT, MM_PER_IN};
use pyrajoint::*;
use std::collections::HashMap;
use std::process::exit;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP_TEMPLATE: &str = "\
pyrajoint-cli - PyraJoint pipe-frame pyramid calculator  v{VERSION}

USAGE
  pyrajoint-cli presets                             list shapes and what they mean
  pyrajoint-cli pipes                               list pipe sizes
  pyrajoint-cli calc  --base 6ft [shape] [pipe] [fit] [cuts]
  pyrajoint-cli table [shape] --from 1ft --to 10ft --step 6in
  pyrajoint-cli fit   [pipe] [fit]                 print-fit details and test-coupon sizes
  pyrajoint-cli scad  [shape] [pipe] [fit] [fitting] --out DIR
                                                    write corner, top and fit-ring .scad files

  pyrajoint-cli dome  --freq 1|2|3 --portion 3/4|1/2|5/8|3/8 --diameter 12ft [pipe] [fit] [cuts]
                      geodesic dome: struts, hubs, cut list; --out DIR writes hub .scad files
  pyrajoint-cli star  --edge 6ft [pipe] [fit] [cuts]
                      star tetrahedron (merkaba) from pipe: corners, crossings, cut list;
                      --out DIR writes the corner, crossing and fit-ring .scad files
  pyrajoint-cli templates [--star --edge 6ft | pyramid options --base 6ft] [pipe]
                      [--wall 1.2mm] [--paper 0.1mm] [--scale 100] [--a4] [--out FILE.pdf]
                      wrap-around cutting templates (PDF) for pipes joined without
                      fittings: mitred where pipes meet, saddle cut round a pipe that runs
                      through; --paper is the paper thickness, --wall makes saddle cuts
                      fit the inside of the pipe wall
  pyrajoint-cli model --kind solid|shell|frame|double|star|dome-solid|dome-shell|dome-frame
                      [--sides N] [angle] --size 150mm [--rod 1/8in] [--wall 2mm]
                      [--inner-angle 38.15] [--out FILE]
                      printed models: solid pyramid for vase mode (--size = base side),
                      shell (walls --wall thick, open bottom, printed normally),
                      rod frame or double pyramid (--size = base across the outside of
                      the rods; double's second pyramid defaults to 38.15 = atan(pi/4)),
                      star tetrahedron frame (--size = each tetrahedron's edge),
                      dome-solid / dome-shell / dome-frame (--freq 1|2|3 --portion,
                      --size = floor diameter; the frame's across the outside of the rods).
                      With --pipe set to square or rectangular wood, frames have bars of
                      its shape, --rod being the wide side

DOME
  --freq N            1, 2 or 3 (default 2); 1V = 3/4 icosahedron
  --portion P         1V: 3/4 ; 2V: 1/2 ; 3V: 5/8 (default) or 3/8
  --diameter LEN      floor diameter, centre lines of the base hubs (bare number = feet)
  --no-level          3V: leave the base uneven instead of lowering the higher base hubs
  --mixed-stops       each hub type its own pipe stop (default: all hubs the same,
                      so every strut letter has one cut length)
  --on-edge / --flat  rectangular wood (lum-*, mbat-*): by default base pieces lie
                      flat (wide side down) and sloping pieces stand on edge (narrow
                      side out, stiffer); --on-edge stands every piece on edge,
                      --flat lays every piece flat. Dome struts lie flat (wide
                      side out) unless --on-edge
  --round-sockets     dome hubs for round pipe: sockets round outside instead of
                      teardrop shaped (their pointed roof is then flattened)
  --screw D           screw hole through each socket's wall, for pyramids, domes and
                      stars (default 4mm for square and rectangular wood, none for
                      round pipe; 0 = none)

SHAPE (default: --preset egyptian-edge)
  --preset KEY        giza | kepler | equilateral | square | egyptian-edge | phi-edge |
                      teotihuacan | red | khafre | bent | cestius | nubian | steep-nubian
  --sides N           sides of the base, 3 to 8 (default 4: square)
  --edge-angle DEG    corner pipe to floor (default convention)
  --face-angle DEG    middle of face to floor

PIPE (default: --pipe pvc-3/4)
  --pipe KEY          see `pyrajoint-cli pipes`
  --pipe-od LEN       measured outside diameter, e.g. 26.7mm (overrides nominal)

FIT (3D-printed fittings)
  --clearance LEN     extra bore diameter, default 0.25mm (0.125mm per side)
  --fn N|auto         OpenSCAD $fn for the bore. auto (default) = segments about
                      --seg-len long (default 0.7mm), rounded to a multiple of 4

CUTS
  --offsets MODE      gen | none | pvc34-51 | pvc34-64 | CB,CE,TE  (mm from centre-line meet
                      to pipe end: corner-base, corner-edge, top-edge). Default: gen
                      (the fittings `pyrajoint-cli scad` makes for these settings)

FITTING (generated .scad)
  --wall LEN          wall thickness, default 3mm
  --socket LEN        pipe insertion depth, default 25mm
  --ridge-arc DEG     how much of the stop ridge ring to print, default 120
  --gap LEN           space left between pipe ends, default 0.5mm
  --simple on|off     on (default): each socket a pipe with a sphere on its joint
                      end, outers and inners joined, bottom cut flush; off: the
                      older hull + shell support design
  --fins on|off       simple build: thin fins under the low points between
                      sockets, --support thick (default on)
  --corner outside|up corner print layout: outside up with support web (like
                      rev74, default) or all sockets up
  --support LEN       corner support wall / bed band width, default 3mm
  --support-round LEN        outside corner rounding radius, default 1.25mm
  --support-inner-round LEN  inside corner rounding radius, default 0.5mm
  --support-chamfer LEN      bottom edge chamfer, default 0.75mm
  --top-support on|off       support under the top's joint, default on
  --top-relief on|off        pointed cut-out under the top's joint, default on
  --relief-overhang DEG      its faces' overhang from vertical, default 40
  --pad LEN           optional solid bed pad under the corner, default 0 (none)
  --pad-margin LEN    how far the pad reaches past the support, default 2mm
  --stock LEN         stick length, default 10ft
  --kerf LEN          blade width lost per cut, default 2mm
  --ceiling LEN       warn if too tall; shows largest base that fits

OUTPUT
  --metric            millimetres only (default shows inches + mm)

Bare numbers for --base/--from/--to/--stock/--ceiling are feet; for others mm.
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().cloned() else {
        print!("{}", help());
        return;
    };
    let opts = match parse_opts(&args[1..]) {
        Ok(o) => o,
        Err(e) => die(&e),
    };
    let r = match cmd.as_str() {
        "presets" => cmd_presets(),
        "pipes" => cmd_pipes(),
        "calc" => cmd_calc(&opts),
        "table" => cmd_table(&opts),
        "fit" => cmd_fit(&opts),
        "scad" => cmd_scad(&opts),
        "dome" => cmd_dome(&opts),
        "star" => cmd_star(&opts),
        "model" => cmd_model(&opts),
        "templates" => cmd_templates(&opts),
        "-V" | "--version" | "version" => {
            println!("pyrajoint-cli {VERSION}");
            Ok(())
        }
        "-h" | "--help" | "help" => {
            print!("{}", help());
            Ok(())
        }
        _ => Err(format!("unknown command '{cmd}'\n\n{}", help())),
    };
    if let Err(e) = r {
        die(&e);
    }
}

fn help() -> String {
    HELP_TEMPLATE.replace("{VERSION}", VERSION)
}

fn die(e: &str) -> ! {
    eprintln!("error: {e}");
    exit(2)
}

type Opts = HashMap<String, String>;

fn parse_opts(a: &[String]) -> Result<Opts, String> {
    let mut m = HashMap::new();
    let mut i = 0;
    while i < a.len() {
        let k = a[i]
            .strip_prefix("--")
            .ok_or(format!("unexpected '{}'", a[i]))?;
        if k == "metric"
            || k == "no-level"
            || k == "mixed-stops"
            || k == "star"
            || k == "a4"
            || k == "on-edge"
            || k == "flat"
            || k == "round-sockets"
        {
            m.insert(k.to_string(), String::new());
            i += 1;
            continue;
        }
        let v = a.get(i + 1).ok_or(format!("--{k} needs a value"))?;
        m.insert(k.to_string(), v.clone());
        i += 2;
    }
    Ok(m)
}

fn units(o: &Opts) -> Units {
    if o.contains_key("metric") {
        Units::Metric
    } else {
        Units::Imperial
    }
}

fn len_opt(o: &Opts, k: &str, default_unit: f64) -> Result<Option<f64>, String> {
    o.get(k).map(|v| parse_length(v, default_unit)).transpose()
}

fn angle(o: &Opts) -> Result<(String, AngleSpec), String> {
    let num = |k: &str| -> Result<Option<f64>, String> {
        o.get(k)
            .map(|v| {
                v.trim_end_matches(['d', '°'])
                    .parse::<f64>()
                    .map_err(|_| format!("bad --{k}"))
            })
            .transpose()
    };
    match (o.get("preset"), num("edge-angle")?, num("face-angle")?) {
        (Some(_), Some(_), _) | (Some(_), _, Some(_)) | (_, Some(_), Some(_)) => {
            Err("use only one of --preset, --edge-angle, --face-angle".into())
        }
        (_, Some(a), _) => Ok((format!("Custom, edge angle {a} deg"), AngleSpec::Edge(a))),
        (_, _, Some(a)) => Ok((format!("Custom, face angle {a} deg"), AngleSpec::Face(a))),
        (p, None, None) => {
            let key = p.map(String::as_str).unwrap_or("egyptian-edge");
            let p = Preset::from_key(key).ok_or(format!("unknown preset '{key}'"))?;
            Ok((p.name().to_string(), p.angle()))
        }
    }
}

fn fit(o: &Opts) -> Result<(String, Fit), String> {
    let pipe = pipe_by_key(o.get("pipe").map(String::as_str).unwrap_or("pvc-3/4"))
        .ok_or("unknown pipe; see `pyrajoint-cli pipes`")?;
    let od = if pipe.rect.is_some() {
        // square wood: fittings clear the diagonal
        Some(pipe.round_od())
    } else {
        len_opt(o, "pipe-od", 1.0)?
    };
    let name = match od {
        Some(_) if pipe.rect.is_some() => pipe.name.to_string(),
        Some(d) => format!("{} (measured OD {d:.2} mm)", pipe.name),
        None => format!("{} (nominal OD {:.2} mm)", pipe.name, pipe.od),
    };
    let clearance = len_opt(o, "clearance", 1.0)?.unwrap_or(0.25);
    let seg_len = len_opt(o, "seg-len", 1.0)?.unwrap_or(DEFAULT_SEGMENT_LEN);
    let segments = match o.get("fn").map(String::as_str).unwrap_or("auto") {
        "auto" => auto_segments(od.unwrap_or(pipe.od) + clearance, seg_len),
        v => v.parse::<u32>().map_err(|_| "bad --fn".to_string())?,
    };
    if segments < 3 {
        return Err("--fn must be at least 3".into());
    }
    Ok((
        name,
        Fit {
            pipe_od: od.unwrap_or(pipe.od),
            clearance,
            segments,
        },
    ))
}

fn sides(o: &Opts) -> Result<u32, String> {
    match o.get("sides") {
        None => Ok(4),
        Some(v) => match v.parse::<u32>() {
            Ok(n) if (3..=8).contains(&n) => Ok(n),
            _ => Err("--sides must be 3 to 8".into()),
        },
    }
}

fn fitting_params(o: &Opts) -> Result<(String, scad::FittingParams), String> {
    let (name, f) = fit(o)?;
    let mut p = scad::FittingParams::new(f.pipe_od, f.clearance);
    p.bore_fn = f.segments;
    if let Some(pipe) = pipe_by_key(o.get("pipe").map(String::as_str).unwrap_or("pvc-3/4")) {
        p.rect = pipe.rect;
    }
    // rectangular wood: base pieces flat and sloping pieces on edge unless
    // told otherwise
    p.rect_flat = !o.contains_key("on-edge");
    p.rect_slope_flat = o.contains_key("flat");
    p.td_full = !o.contains_key("round-sockets");
    if let Some(v) = len_opt(o, "screw", 1.0)? {
        p.screw_d = v;
    } else if p.rect.is_none() {
        p.screw_d = 0.0;
    }
    if let Some(v) = len_opt(o, "wall", 1.0)? {
        p.wall = v;
    }
    if let Some(v) = len_opt(o, "socket", 1.0)? {
        p.socket_depth = v;
    }
    if let Some(v) = len_opt(o, "gap", 1.0)? {
        p.gap = v;
    }
    match o.get("corner").map(String::as_str) {
        None | Some("outside") => p.corner_style = scad::CornerStyle::OutsideUp,
        Some("up") => p.corner_style = scad::CornerStyle::SocketsUp,
        Some(v) => return Err(format!("--corner must be outside or up, not '{v}'")),
    }
    if let Some(v) = len_opt(o, "support", 1.0)? {
        p.support_w = v;
    }
    if let Some(v) = len_opt(o, "support-round", 1.0)? {
        p.support_round = v;
    }
    if let Some(v) = len_opt(o, "support-inner-round", 1.0)? {
        p.support_inner_round = v;
    }
    if let Some(v) = len_opt(o, "support-chamfer", 1.0)? {
        p.support_chamfer = v;
    }
    match o.get("top-support").map(String::as_str) {
        None | Some("on") => p.top_support = true,
        Some("off") => p.top_support = false,
        Some(v) => return Err(format!("--top-support must be on or off, not '{v}'")),
    }
    match o.get("simple").map(String::as_str) {
        None | Some("on") => p.simple = true,
        Some("off") => p.simple = false,
        Some(v) => return Err(format!("--simple must be on or off, not '{v}'")),
    }
    match o.get("fins").map(String::as_str) {
        None | Some("on") => p.fins = true,
        Some("off") => p.fins = false,
        Some(v) => return Err(format!("--fins must be on or off, not '{v}'")),
    }
    match o.get("top-relief").map(String::as_str) {
        None | Some("on") => p.top_relief = true,
        Some("off") => p.top_relief = false,
        Some(v) => return Err(format!("--top-relief must be on or off, not '{v}'")),
    }
    if let Some(v) = o.get("relief-overhang") {
        p.relief_overhang = v
            .trim_end_matches(['d', '°'])
            .parse()
            .map_err(|_| "bad --relief-overhang")?;
    }
    if let Some(v) = len_opt(o, "pad", 1.0)? {
        p.pad = v;
    }
    if let Some(v) = len_opt(o, "pad-margin", 1.0)? {
        p.pad_margin = v;
    }
    if let Some(v) = o.get("ridge-arc") {
        p.ridge_arc = v.parse().map_err(|_| "bad --ridge-arc")?;
    }
    Ok((name, p))
}

fn offsets(o: &Opts) -> Result<(String, FittingOffsets), String> {
    match o.get("offsets").map(String::as_str).unwrap_or("gen") {
        "gen" => {
            let (_, a) = angle(o)?;
            let (_, p) = fitting_params(o)?;
            let st = scad::compute_stops(&Shape::with_sides(1000.0, a, sides(o)?), &p);
            Ok((
                format!("generated fittings: {:.1} / {:.1} / {:.1} mm", st.corner_base, st.corner_edge, st.top),
                st.as_offsets(),
            ))
        }
        "none" => Ok(("none - centre-to-centre lengths".into(), FittingOffsets::NONE)),
        "pvc34" | "pvc34-51" => Ok((
            "3/4\" PVC 51.8 deg fittings (rev74/rev34), from the .scad geometry - measure to confirm".into(),
            FittingOffsets::PVC34_EGYPTIAN,
        )),
        "pvc34-64" => Ok((
            "3/4\" PVC 64.1 deg fittings (rev107/rev43), from the .scad geometry - measure to confirm".into(),
            FittingOffsets::PVC34_PHI,
        )),
        s => {
            let v: Vec<f64> = s
                .split(',')
                .map(|x| parse_length(x, 1.0))
                .collect::<Result<_, _>>()?;
            if v.len() != 3 {
                return Err("--offsets needs three values: CB,CE,TE".into());
            }
            Ok((
                format!("custom {:.1} / {:.1} / {:.1} mm", v[0], v[1], v[2]),
                FittingOffsets { corner_base: v[0], corner_edge: v[1], top_edge: v[2] },
            ))
        }
    }
}

fn cmd_presets() -> Result<(), String> {
    println!(
        "{:<15} {:<30} {:>7} {:>7} {:>8} {:>8}",
        "KEY", "NAME", "FACE", "EDGE", "H/BASE", "EDGE/B"
    );
    let mut group = None;
    for p in Preset::ALL {
        if group != Some(p.group()) {
            group = Some(p.group());
            println!("-- {}", p.group().label());
        }
        let s = Shape::new(1.0, p.angle());
        println!(
            "{:<15} {:<30} {:>6.2}° {:>6.2}° {:>8.3} {:>8.3}",
            p.key(),
            p.name(),
            s.face_angle,
            s.edge_angle,
            s.height,
            s.edge_len
        );
    }
    println!();
    for p in Preset::ALL {
        println!("{}\n  {}\n", p.name(), p.description());
    }
    println!("Edge angle = corner pipe to floor. Face angle = middle of a face to floor.");
    Ok(())
}

fn cmd_pipes() -> Result<(), String> {
    let mut group = "";
    for p in PIPES {
        if p.group != group {
            group = p.group;
            println!("\n{group}");
        }
        println!(
            "  {:<13} {:<30} OD {:>6.2} mm  ({:.3}\")",
            p.key,
            p.name,
            p.od,
            p.od / MM_PER_IN
        );
    }
    println!("\nODs vary by maker. Measure yours and pass --pipe-od.");
    Ok(())
}

fn cmd_calc(o: &Opts) -> Result<(), String> {
    let u = units(o);
    let base = len_opt(o, "base", MM_PER_FT)?.ok_or("calc needs --base")?;
    let (shape_name, a) = angle(o)?;
    let (pipe_name, f) = fit(o)?;
    let (off_name, off) = offsets(o)?;
    let stock = len_opt(o, "stock", MM_PER_FT)?.unwrap_or(10.0 * MM_PER_FT);
    let kerf = len_opt(o, "kerf", 1.0)?.unwrap_or(2.0);
    let n = sides(o)?;
    if !a.is_possible(n) {
        return Err(format!(
            "that shape isn't possible with {n} sides (it would be flat)"
        ));
    }
    let s = Shape::with_sides(base, a, n);

    println!("SHAPE   {shape_name}");
    println!("PIPE    {pipe_name}\n");
    println!("Base (centre to centre)   {}", fmt_len(s.base, u));
    println!("Height                    {}", fmt_len(s.height, u));
    println!("Edge (centre to centre)   {}", fmt_len(s.edge_len, u));
    println!("Slant height (face)       {}", fmt_len(s.slant_height, u));
    println!("Edge angle                {:.3}°", s.edge_angle);
    println!("Face angle                {:.3}°", s.face_angle);
    println!(
        "Edge pipe to base pipe    {:.3}°   (at each corner; base pipes meet at {:.0}°)",
        s.corner_edge_to_base, s.base_corner
    );
    println!("Apex, neighbouring edges  {:.3}°", s.apex_adjacent);
    println!(
        "Apex, {}      {:.3}°",
        if s.sides % 2 == 0 {
            "opposite edges"
        } else {
            "widest pair   "
        },
        s.apex_opposite
    );
    println!("Between faces (dihedral)  {:.3}°", s.dihedral_faces);
    println!("Total pipe (c-c)          {}", fmt_len(s.total_pipe(), u));
    let outer = s.height + f.pipe_od / 2.0;
    println!("Top of pipe above floor   ~{} (centre-line height + half the pipe OD; fittings add a bit more)", fmt_len(outer, u));

    if let Some(c) = len_opt(o, "ceiling", MM_PER_FT)? {
        let max_b = max_base_for_height(a, s.sides, c - f.pipe_od / 2.0);
        let ok = if outer <= c { "fits" } else { "TOO TALL" };
        println!(
            "\nCeiling {}: {ok}. Largest base that fits: {}",
            fmt_len(c, u),
            fmt_len(max_b, u)
        );
    }

    let cuts = cut_lengths(&s, &off);
    println!("\nCUT LIST   (fitting offsets: {off_name})");
    println!("  {} x base  {}", cuts.count, fmt_len(cuts.base_cut, u));
    println!("  {} x edge  {}", cuts.count, fmt_len(cuts.edge_cut, u));
    if cuts.base_cut <= 0.0 || cuts.edge_cut <= 0.0 {
        return Err("fitting offsets are longer than the pipe - base too small".into());
    }

    let plan = plan_cuts(&cuts, stock, kerf);
    println!(
        "\nFROM {} STICKS ({} kerf): {} sticks",
        fmt_len(stock, u),
        fmt_len(kerf, Units::Metric),
        plan.sticks.len()
    );
    for (k, st) in plan.grouped() {
        let list: Vec<String> = st
            .pieces
            .iter()
            .map(|(n, l)| format!("{n} {}", short(*l, u)))
            .collect();
        println!(
            "  {k} x stick: {}   | left over {} each",
            list.join(" + "),
            short(st.waste, u)
        );
    }
    for (n, l) in &plan.too_long {
        println!(
            "  !! {n} piece {} is longer than stock - needs a coupling",
            short(*l, u)
        );
    }

    println!("\nPRINT FIT");
    print_fit(&f);
    Ok(())
}

fn short(mm: f64, u: Units) -> String {
    match u {
        Units::Metric => format!("{mm:.0} mm"),
        Units::Imperial => units::fmt_inches(mm),
    }
}
use pyrajoint::units;

fn print_fit(f: &Fit) {
    println!("  Pipe OD                 {:.2} mm", f.pipe_od);
    println!(
        "  Clearance               {:.3} mm on diameter ({:.3} mm per side)",
        f.clearance,
        f.radial_clearance()
    );
    println!("  Target bore             {:.3} mm", f.target_bore());
    println!(
        "  OpenSCAD cylinder d=    {:.3} mm  (compensated for $fn={})",
        f.scad_bore(),
        f.segments
    );
    println!(
        "  Uncompensated flats     {:.3} mm  (what d={:.3} really prints at $fn={})",
        f.uncompensated_flats(),
        f.target_bore(),
        f.segments
    );
}

fn cmd_fit(o: &Opts) -> Result<(), String> {
    let (name, f) = fit(o)?;
    println!("PIPE  {name}\n");
    print_fit(&f);
    println!("\nTEST COUPON - print short rings at these clearances, keep the one that slides on snugly:");
    for c in f.coupon_steps() {
        let g = Fit { clearance: c, ..f };
        println!(
            "  +{c:.2} mm  ->  cylinder(d={:.3}, $fn={})",
            g.scad_bore(),
            g.segments
        );
    }
    for n in [24u32, 52, 104] {
        let g = Fit { segments: n, ..f };
        println!(
            "  note: at $fn={n:<3} an uncompensated hole is {:.3} mm smaller across the flats",
            g.target_bore() - g.uncompensated_flats()
        );
    }
    Ok(())
}

fn cmd_scad(o: &Opts) -> Result<(), String> {
    let dir = std::path::PathBuf::from(o.get("out").map(String::as_str).unwrap_or("."));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (_, a) = angle(o)?;
    let base = len_opt(o, "base", MM_PER_FT)?.unwrap_or(6.0 * MM_PER_FT);
    let s = Shape::with_sides(base, a, sides(o)?);
    let (name, p) = fitting_params(o)?;
    let name = name.split(" (").next().unwrap_or(&name).to_string();
    let st = scad::compute_stops(&s, &p);
    let sided = if s.sides == 4 {
        String::new()
    } else {
        format!("_{}sided", s.sides)
    };
    let tag = format!("{}_{:.2}deg{sided}", scad::slug(&name), s.edge_angle);
    for (f, text) in [
        (
            format!("corner_{tag}.scad"),
            scad::corner_scad(&s, &name, &p, &st),
        ),
        (
            format!("top_{tag}.scad"),
            scad::top_scad(&s, &name, &p, &st),
        ),
        (
            format!(
                "{}_{tag}.scad",
                if p.rect.is_some() {
                    "fit_sockets"
                } else {
                    "fit_rings"
                }
            ),
            scad::coupon_scad(&name, &p, &s),
        ),
    ] {
        let path = dir.join(f);
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    println!(
        "pipe ends stop at {:.2} (corner base), {:.2} (corner edge), {:.2} mm (top)",
        st.corner_base, st.corner_edge, st.top
    );
    Ok(())
}

fn cmd_dome(o: &Opts) -> Result<(), String> {
    use pyrajoint::dome;
    let u = units(o);
    let freq = o
        .get("freq")
        .map(|v| {
            v.trim_end_matches(['v', 'V'])
                .parse::<u32>()
                .map_err(|_| "bad --freq".to_string())
        })
        .transpose()?
        .unwrap_or(2);
    let avail = dome::portions(freq);
    if avail.is_empty() {
        return Err("--freq must be 1, 2 or 3".into());
    }
    let portion = match o.get("portion") {
        None => avail[0].0,
        Some(k) => dome::Portion::from_key(k)
            .filter(|p| avail.iter().any(|a| a.0 == *p))
            .ok_or(format!(
                "{freq}V domes come as {}",
                avail
                    .iter()
                    .map(|a| a.0.label())
                    .collect::<Vec<_>>()
                    .join(" or ")
            ))?,
    };
    let dia = len_opt(o, "diameter", MM_PER_FT)?.ok_or("dome needs --diameter")?;
    let d = dome::build(freq, portion, !o.contains_key("no-level"), dia)
        .ok_or("can't build that dome")?;
    let (name, mut p) = fitting_params(o)?;
    // dome struts are short: rectangular wood lies flat (wide side out)
    // unless --on-edge
    p.rect_slope_flat = !o.contains_key("on-edge");
    let name = name.split(" (").next().unwrap_or(&name).to_string();
    let stops = scad::dome_stops(&d, &p, o.contains_key("mixed-stops"));

    println!(
        "GEODESIC DOME  {}V {}   PIPE {name}\n",
        d.freq,
        d.portion.label()
    );
    println!("Floor diameter            {}", fmt_len(d.floor_diameter, u));
    println!("Height                    {}", fmt_len(d.height, u));
    println!("Sphere radius             {}", fmt_len(d.radius, u));
    println!(
        "Hubs / struts             {} / {}",
        d.vertices.len(),
        d.edges.len()
    );
    if d.levelled {
        println!(
            "Base levelled: the higher base hubs were lowered up to {} so the base sits flat",
            fmt_len(d.level_drop, u)
        );
    }

    println!("\nSTRUTS (centre to centre)");
    for t in &d.strut_types {
        println!("  {}  {:>3} x  {}", t.letter, t.count, fmt_len(t.length, u));
    }
    println!("\nHUBS (print outside face down)");
    for (h, st) in d.hub_types.iter().zip(&stops) {
        let letters: String = h
            .sockets
            .iter()
            .map(|s| d.strut_types[s.1].letter)
            .collect();
        let mirror = if h.mirrored > 0 {
            format!(", {} of them mirrored", h.mirrored)
        } else {
            String::new()
        };
        println!(
            "  {:<3} {:>3} x  {} sockets ({letters}){}{mirror}; pipes stop {:.1} mm from centre",
            h.name,
            h.count,
            h.sockets.len(),
            if h.base { ", base" } else { "" },
            st
        );
    }

    let cuts = dome::strut_cuts(&d, &stops);
    println!("\nCUT LIST (allowing for the hubs)");
    for c in &cuts {
        println!("  {}  {:>3} x  {}", c.letter, c.count, fmt_len(c.cut, u));
    }
    let stock = len_opt(o, "stock", MM_PER_FT)?.unwrap_or(10.0 * MM_PER_FT);
    let kerf = len_opt(o, "kerf", 1.0)?.unwrap_or(2.0);
    let pieces: Vec<(String, f64)> = cuts
        .iter()
        .flat_map(|c| std::iter::repeat((c.letter.to_string(), c.cut)).take(c.count))
        .collect();
    let plan = plan_pieces(pieces, stock, kerf);
    println!(
        "\nFROM {} STICKS ({} kerf): {} sticks",
        fmt_len(stock, u),
        fmt_len(kerf, Units::Metric),
        plan.sticks.len()
    );
    for (k, st) in plan.grouped() {
        let list: Vec<String> = st
            .pieces
            .iter()
            .map(|(n, l)| format!("{n} {}", short(*l, u)))
            .collect();
        println!(
            "  {k} x stick: {}   | left over {} each",
            list.join(" + "),
            short(st.waste, u)
        );
    }

    if let Some(dir) = o.get("out") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let files = scad::dome_files(&d, &name, &p, &stops);
        println!();
        for (f, text) in files {
            let path = dir.join(f);
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("wrote {}", path.display());
        }
    }
    Ok(())
}

fn cmd_star(o: &Opts) -> Result<(), String> {
    use pyrajoint::models;
    let u = units(o);
    let edge =
        len_opt(o, "edge", MM_PER_FT)?.ok_or("star needs --edge (each tetrahedron's edge)")?;
    let (name, p) = fitting_params(o)?;
    let short_name = name.split(" (").next().unwrap_or(&name).to_string();
    let st = models::star(edge, &p);
    println!("STAR TETRAHEDRON   PIPE {short_name}\n");
    println!("Edge (each tetrahedron)   {}", fmt_len(st.edge, u));
    println!("Corner to crossing        {}", fmt_len(st.half_edge, u));
    println!(
        "Point to point            {}",
        fmt_len(st.point_to_point, u)
    );
    println!("Cube it fits in           {}", fmt_len(st.cube, u));
    println!(
        "\nFITTINGS\n  {} corners (3 sockets, 60 deg apart): pipes stop {:.1} mm from centre\n  {} crossings (4 sockets, 90 deg, in a plane): pipes stop {:.1} mm from centre",
        models::STAR_CORNERS,
        st.corner_stop,
        models::STAR_CROSSES,
        st.cross_stop
    );
    if st.cut <= 0.0 {
        return Err("the fittings take up more than a pipe's length".into());
    }
    println!(
        "\nCUT LIST\n  {} x  {}",
        models::STAR_PIPES,
        fmt_len(st.cut, u)
    );
    let stock = len_opt(o, "stock", MM_PER_FT)?.unwrap_or(10.0 * MM_PER_FT);
    let kerf = len_opt(o, "kerf", 1.0)?.unwrap_or(2.0);
    let pieces: Vec<(String, f64)> = (0..models::STAR_PIPES)
        .map(|_| ("P".to_string(), st.cut))
        .collect();
    let plan = plan_pieces(pieces, stock, kerf);
    println!(
        "\nFROM {} STICKS ({} kerf): {} sticks",
        fmt_len(stock, u),
        fmt_len(kerf, Units::Metric),
        plan.sticks.len()
    );
    for (k, s) in plan.grouped() {
        println!(
            "  {k} x stick: {} x {}   | left over {} each",
            s.pieces.len(),
            short(st.cut, u),
            short(s.waste, u)
        );
    }
    if let Some(dir) = o.get("out") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        println!();
        for (f, text) in models::star_files(&st, &name, &p) {
            let path = dir.join(f);
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("wrote {}", path.display());
        }
    }
    Ok(())
}

fn cmd_templates(o: &Opts) -> Result<(), String> {
    use pyrajoint::templates;
    let u = units(o);
    let (name, p) = fitting_params(o)?;
    let short_name = name.split(" (").next().unwrap_or(&name).to_string();
    let opts = templates::TemplateOpts {
        od: p.pipe_od,
        wall: len_opt(o, "wall", 1.0)?.unwrap_or(0.0),
        paper: len_opt(o, "paper", 1.0)?.unwrap_or(0.1),
        scale_pct: o
            .get("scale")
            .and_then(|v| v.trim_end_matches('%').parse().ok())
            .unwrap_or(100.0),
        letter: !o.contains_key("a4"),
        // square or rectangular wood: its two sides, turned as the
        // fittings would turn it
        rect: p.rect,
        base_flat: p.rect_flat,
        slope_flat: p.rect_slope_flat,
    };
    let (title, kinds) = if o.contains_key("star") {
        let edge = len_opt(o, "edge", MM_PER_FT)?.ok_or("--star needs --edge")?;
        (
            format!("Star tetrahedron, {} edges, {short_name}", fmt_len(edge, u)),
            templates::star(edge, p.pipe_od, opts.wood(true)),
        )
    } else {
        let n = sides(o)?;
        let (shape_name, a) = angle(o)?;
        let base = len_opt(o, "base", MM_PER_FT)?.unwrap_or(6.0 * MM_PER_FT);
        let shape = Shape::with_sides(base, a, n);
        (
            format!(
                "{shape_name} pyramid, {} base, {short_name}",
                fmt_len(base, u)
            ),
            templates::pyramid(&shape),
        )
    };
    for k in &kinds {
        println!(
            "{} x {}: cut to {} on its longest side (centre to centre {})",
            k.count,
            k.name,
            fmt_len(k.longest(&opts), u),
            fmt_len(k.centre, u)
        );
    }
    let bytes = templates::pdf(&title, &kinds, &opts, &|v| fmt_len(v, u));
    let path = o
        .get("out")
        .cloned()
        .unwrap_or_else(|| "cutting_templates.pdf".into());
    std::fs::write(&path, bytes).map_err(|e| format!("{path}: {e}"))?;
    println!("wrote {path}");
    Ok(())
}

fn cmd_model(o: &Opts) -> Result<(), String> {
    use pyrajoint::models;
    let kind = o.get("kind").map(String::as_str).unwrap_or("frame");
    let n = sides(o)?;
    let (shape_name, a) = angle(o)?;
    let e = Shape::with_sides(1000.0, a, n).edge_angle;
    let size = len_opt(o, "size", 1.0)?;
    let rod = len_opt(o, "rod", MM_PER_IN)?.unwrap_or(0.125 * MM_PER_IN);
    let wall = len_opt(o, "wall", 1.0)?.unwrap_or(2.0);
    // square or rectangular wood: bars in its proportions, --rod wide
    let wood = o
        .get("pipe")
        .and_then(|k| pipe_by_key(k))
        .and_then(|p| p.rect)
        .map(|(a, b)| models::Wood {
            wide: rod,
            narrow: rod * a.min(b) / a.max(b),
            base_flat: !o.contains_key("on-edge"),
            slope_flat: if kind == "dome-frame" {
                !o.contains_key("on-edge")
            } else {
                o.contains_key("flat")
            },
        });
    let (file, text) = match kind {
        "solid" => {
            let b = size.unwrap_or(150.0);
            (
                format!("pyramid_solid_{b:.0}mm_{e:.2}deg_{n}sided.scad"),
                models::solid_pyramid_scad(n, b, e),
            )
        }
        "shell" => {
            let b = size.unwrap_or(150.0);
            (
                format!("pyramid_shell_{b:.0}mm_{e:.2}deg_{n}sided_{wall:.1}wall.scad"),
                models::shell_pyramid_scad(n, b, e, wall),
            )
        }
        "frame" | "double" => {
            let b = size.unwrap_or(2.8 * MM_PER_IN);
            let inner = if kind == "double" {
                match o.get("inner-angle") {
                    Some(v) => v
                        .trim_end_matches(['d', '°'])
                        .parse::<f64>()
                        .map_err(|_| "bad --inner-angle")?,
                    // atan(pi/4) = 38.15, i.e. 90 - 51.854, as in the 2" double pyramid
                    None => (std::f64::consts::PI / 4.0).atan().to_degrees(),
                }
            } else {
                0.0
            };
            (
                format!("pyramid_{kind}_{b:.0}mm_{e:.2}deg_{n}sided.scad"),
                match &wood {
                    Some(w) => models::bars_scad(&models::bars_pyramid(n, b, w, e, inner), w),
                    None => models::frame_pyramid_scad(n, b, rod, e, inner),
                },
            )
        }
        "dome-solid" | "dome-shell" | "dome-frame" => {
            use pyrajoint::dome;
            let freq: u32 = o
                .get("freq")
                .map(|v| {
                    v.trim_end_matches(['v', 'V'])
                        .parse::<u32>()
                        .map_err(|_| "bad --freq")
                })
                .transpose()?
                .unwrap_or(2);
            let avail = dome::portions(freq);
            if avail.is_empty() {
                return Err("--freq must be 1, 2 or 3".into());
            }
            let portion = match o.get("portion") {
                None => avail[0].0,
                Some(k) => dome::Portion::from_key(k)
                    .filter(|p| avail.iter().any(|a| a.0 == *p))
                    .ok_or("that portion isn't offered for this frequency")?,
            };
            let d = dome::build(freq, portion, !o.contains_key("no-level"), 1000.0)
                .ok_or("can't build that dome")?;
            let b = size.unwrap_or(150.0);
            let tag = format!("{freq}V_{}", portion.key().replace('/', "-"));
            if kind == "dome-solid" {
                (
                    format!("dome_solid_{tag}_{b:.0}mm.scad"),
                    models::dome_solid_scad(&d, b),
                )
            } else if kind == "dome-shell" {
                (
                    format!("dome_shell_{tag}_{b:.0}mm_{wall:.1}wall.scad"),
                    models::dome_shell_scad(&d, b, wall),
                )
            } else {
                (
                    format!("dome_frame_{tag}_{b:.0}mm.scad"),
                    match &wood {
                        Some(w) => models::bars_scad(&models::bars_dome(&d, b, w), w),
                        None => models::dome_frame_scad(&d, b, rod),
                    },
                )
            }
        }
        "star" => {
            let b = size.unwrap_or(2.0 * MM_PER_IN);
            (
                format!("star_frame_{b:.0}mm.scad"),
                match &wood {
                    Some(w) => models::bars_scad(&models::bars_star(b, w), w),
                    None => models::frame_star_scad(b, rod),
                },
            )
        }
        _ => {
            return Err(
                "--kind must be solid, shell, frame, double, star, dome-solid, dome-shell or dome-frame".into(),
            )
        }
    };
    let path = o.get("out").cloned().unwrap_or(file);
    std::fs::write(&path, text).map_err(|e| format!("{path}: {e}"))?;
    if !["star", "dome-solid", "dome-shell", "dome-frame"].contains(&kind) {
        println!("{shape_name}, edge angle {e:.3} deg, {n}-sided base");
    }
    println!("wrote {path}");
    Ok(())
}

fn cmd_table(o: &Opts) -> Result<(), String> {
    let u = units(o);
    let (name, a) = angle(o)?;
    let from = len_opt(o, "from", MM_PER_FT)?.unwrap_or(MM_PER_FT);
    let to = len_opt(o, "to", MM_PER_FT)?.unwrap_or(10.0 * MM_PER_FT);
    let step = len_opt(o, "step", MM_PER_FT)?.unwrap_or(0.5 * MM_PER_FT);
    if step <= 0.0 {
        return Err("--step must be positive".into());
    }
    let (off_name, off) = offsets(o)?;
    println!("{name}   (offsets: {off_name})\n");
    println!(
        "{:>10} {:>10} {:>12} {:>12} {:>12}",
        "BASE ft", "HEIGHT ft", "EDGE c-c in", "BASE CUT", "EDGE CUT"
    );
    let mut b = from;
    while b <= to + 1e-6 {
        let s = Shape::with_sides(b, a, sides(o)?);
        let c = cut_lengths(&s, &off);
        println!(
            "{:>10.3} {:>10.3} {:>12.3} {:>12} {:>12}",
            b / MM_PER_FT,
            s.height / MM_PER_FT,
            s.edge_len / MM_PER_IN,
            short(c.base_cut, u),
            short(c.edge_cut, u)
        );
        b += step;
    }
    Ok(())
}
