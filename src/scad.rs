// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parametric OpenSCAD generation for the printed corner and top fittings.
//!
//! Rust works out where each pipe has to stop so pipes don't collide (these
//! become the cut-length allowances), then writes a self-contained .scad file
//! with every setting at the top so it can still be tweaked in OpenSCAD.

use crate::{auto_segments, Shape, DEFAULT_SEGMENT_LEN};
use std::f64::consts::FRAC_1_SQRT_2;

/// Settings for the printed fittings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FittingParams {
    /// Actual pipe outside diameter, mm.
    pub pipe_od: f64,
    /// Added to the bore diameter, mm.
    pub clearance: f64,
    /// $fn for bores (and the ridge ring).
    pub bore_fn: u32,
    /// Fitting wall thickness, mm.
    pub wall: f64,
    /// How far each pipe goes into its socket, mm (measured on the axis).
    pub socket_depth: f64,
    /// Stop ridge: diamond size; it sticks ridge_h/2 into the bore.
    pub ridge_h: f64,
    /// Stop ridge length along the pipe.
    pub ridge_len: f64,
    /// How much of the ring is present, degrees (360 = full ring).
    pub ridge_arc: f64,
    /// Extra space left between pipe ends, mm.
    pub gap: f64,
    /// Flat cut under the corner so it stands on the bed, mm.
    pub foot: f64,
    /// How the corner is laid on the print bed.
    pub corner_style: CornerStyle,
    /// Corner support wall thickness, and its band width on the bed, mm.
    pub support_w: f64,
    /// Rounding of the support triangle's outside corners (radius), mm.
    pub support_round: f64,
    /// Rounding of the support triangle's inside cut-out corners (radius), mm.
    pub support_inner_round: f64,
    /// 45 deg chamfer on the support's bottom edges, mm.
    pub support_chamfer: f64,
    /// Simple build: each socket a pipe with a sphere on its joint end,
    /// outers joined, inners joined and cut out, bottom cut flush.
    pub simple: bool,
    /// Simple build: fins under the low points between sockets.
    pub fins: bool,
    /// Shell support under the top fitting's joint.
    pub top_support: bool,
    /// Four-sided pointed relief cut into the flat underside of the top's joint.
    pub top_relief: bool,
    /// Overhang of the relief's faces, degrees from vertical.
    pub relief_overhang: f64,
    /// Flat pad under the corner's support for bed adhesion, mm thick (0 = none).
    pub pad: f64,
    /// How far the pad reaches past the support outline, mm.
    pub pad_margin: f64,
    /// Square or rectangular wood (wide, narrow), mm: dome hubs get square
    /// sockets. pipe_od is then the diagonal, so the stops clear the corners.
    pub rect: Option<(f64, f64)>,
    /// Rectangular wood, base pieces (pyramid): wide side down (flat), else
    /// on edge.
    pub rect_flat: bool,
    /// Rectangular wood, sloping pieces (pyramid edges, dome struts, star):
    /// wide side out (flat), else on edge (narrow side out: stiffer).
    pub rect_slope_flat: bool,
    /// Screw hole through each socket's wall, halfway along the pipe or wood
    /// in it, mm (0 = none).
    pub screw_d: f64,
    /// Round pipe, dome hubs: sockets are teardrops inside and out, running
    /// to a full 45 deg point; else round outside, the point flattened.
    pub td_full: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerStyle {
    /// Like rev74: outside of the corner faces up, sockets angle down,
    /// with a support web between them down to the bed.
    OutsideUp,
    /// All three sockets point up; stands on a small flat under the joint.
    SocketsUp,
}

impl CornerStyle {
    pub fn label(self) -> &'static str {
        match self {
            CornerStyle::OutsideUp => "Outside up + support web (like rev74)",
            CornerStyle::SocketsUp => "Sockets up, on a small foot",
        }
    }
    fn scad_value(self) -> u8 {
        match self {
            CornerStyle::OutsideUp => 0,
            CornerStyle::SocketsUp => 1,
        }
    }
}

/// Radius of the rounded tip of a full teardrop bore, mm.
pub const TD_TIP: f64 = 1.0;

impl FittingParams {
    /// The .scad line for the screw holes in round sockets.
    pub(crate) fn screw_line(&self) -> String {
        format!(
            "screw_d = {:.2};        // screw hole through each socket's wall, halfway along the pipe in it (0 = none)",
            self.screw_d
        )
    }
    pub fn new(pipe_od: f64, clearance: f64) -> Self {
        FittingParams {
            pipe_od,
            clearance,
            bore_fn: auto_segments(pipe_od + clearance, DEFAULT_SEGMENT_LEN),
            wall: 3.0,
            socket_depth: 25.0,
            ridge_h: 3.0,
            ridge_len: 6.0,
            ridge_arc: 120.0,
            gap: 0.5,
            foot: 1.5,
            corner_style: CornerStyle::OutsideUp,
            support_w: 3.0,
            support_round: 1.25,
            support_inner_round: 0.5,
            support_chamfer: 0.75,
            top_support: true,
            top_relief: true,
            simple: true,
            fins: true,
            relief_overhang: 40.0,
            pad: 0.0,
            pad_margin: 2.0,
            rect: None,
            rect_flat: true,
            rect_slope_flat: false,
            screw_d: 4.0,
            td_full: true,
        }
    }
    pub fn bore(&self) -> f64 {
        self.pipe_od + self.clearance
    }
    pub fn outer_d(&self) -> f64 {
        self.bore() + 2.0 * self.wall
    }
    /// How far the middle of a full teardrop's rounded tip is from the axis.
    pub fn td_dist(&self) -> f64 {
        (self.bore() / 2.0 - TD_TIP) * std::f64::consts::SQRT_2
    }
}

/// Where each pipe end stops, measured from where the centre-lines meet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stops {
    pub corner_base: f64,
    pub corner_edge: f64,
    pub top: f64,
}

impl Stops {
    pub fn as_offsets(&self) -> crate::FittingOffsets {
        crate::FittingOffsets {
            corner_base: self.corner_base,
            corner_edge: self.corner_edge,
            top_edge: self.top,
        }
    }
}

pub type V3 = [f64; 3];
pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(crate) fn mul(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(crate) fn unit(a: V3) -> V3 {
    mul(a, 1.0 / dot(a, a).sqrt())
}

/// Is point p inside a semi-infinite pipe along unit axis `b`, starting `s` from the origin?
fn inside(p: V3, b: V3, s: f64, r: f64) -> bool {
    let t = dot(p, b);
    if t < s {
        return false;
    }
    let q = add(p, mul(b, -t));
    dot(q, q) <= r * r
}

/// Does a pipe along `a` starting at `t` overlap any of `others`?
fn collides(a: V3, t: f64, r: f64, others: &[(V3, f64)]) -> bool {
    // basis perpendicular to a
    let helper = if a[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = unit(cross(a, helper));
    let w = cross(a, u);
    let span = 8.0 * r + 60.0;
    let steps_axial = 160;
    for k in 0..=steps_axial {
        let z = t + span * k as f64 / steps_axial as f64;
        for i in 1..=6 {
            let rr = r * i as f64 / 6.0;
            for j in 0..48 {
                let th = std::f64::consts::TAU * j as f64 / 48.0;
                let p = add(mul(a, z), add(mul(u, rr * th.cos()), mul(w, rr * th.sin())));
                if others.iter().any(|(b, s)| inside(p, *b, *s, r)) {
                    return true;
                }
            }
        }
    }
    false
}

/// Smallest start distance (binary search) for which `test(t)` is clear.
fn min_clear(test: impl Fn(f64) -> bool, hi: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, hi);
    if !test(lo) {
        return 0.0;
    }
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if test(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi
}

// ------------------------------------------------------- square wood sockets

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
/// Unit vector square to `a`, as near `w` as possible.
fn perp(a: V3, w: V3) -> V3 {
    unit(sub(w, mul(a, dot(w, a))))
}

/// The wood's section in a socket: (depth along the socket's x, width
/// along its y), and the bore (plus clearance).
pub fn sq_section(p: &FittingParams, flat: bool) -> (f64, f64, f64, f64) {
    let (w, n) = p.rect.unwrap_or((p.pipe_od, p.pipe_od));
    let (sr, st) = if flat { (n, w) } else { (w, n) };
    (sr, st, sr + p.clearance, st + p.clearance)
}

impl FittingParams {
    /// How a piece's wood lies: flat (wide side out or down) or on edge.
    pub fn flat_for(&self, sloping: bool) -> bool {
        if sloping {
            self.rect_slope_flat
        } else {
            self.rect_flat
        }
    }
}

/// Socket i's frame: x = the wood face toward `r` (square to the axis),
/// y = a x x. Must match h_o / h_y in SQ_HUB.
pub(crate) fn sq_frame(a: V3, r: V3) -> (V3, V3) {
    let o = perp(a, r);
    (o, cross(a, o))
}

/// The bore's outline across socket axis `a`, in its x/y, roof included:
/// the rectangle plus a point over the side that faces up when printed, far
/// enough out that the roof slopes at 45 deg or more. Convex, in order.
/// Must match roof_tip in SQ_HUB.
pub(crate) fn sq_outline(a: V3, o: V3, y: V3, bx: f64, by: f64) -> Vec<[f64; 2]> {
    let mut pts = vec![
        [-bx / 2.0, -by / 2.0],
        [bx / 2.0, -by / 2.0],
        [bx / 2.0, by / 2.0],
        [-bx / 2.0, by / 2.0],
    ];
    // a socket steeper than 45 deg has a steep enough ceiling without a roof
    if a[2].abs() < 0.7 {
        let u = perp(a, [0.0, 0.0, 1.0]);
        let (ux, uy) = (dot(u, o), dot(u, y));
        let s = pts
            .iter()
            .map(|c| c[0] * ux + c[1] * uy + (-c[0] * uy + c[1] * ux).abs())
            .fold(f64::MIN, f64::max);
        pts.push([ux * s, uy * s]);
    }
    hull2(pts)
}

/// Convex hull of 2D points, anticlockwise (monotone chain).
fn hull2(mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let turn = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut h: Vec<[f64; 2]> = Vec::new();
    for pass in 0..2 {
        let start = h.len();
        let it: Vec<[f64; 2]> = if pass == 0 {
            p.clone()
        } else {
            p.iter().rev().cloned().collect()
        };
        for q in it {
            while h.len() >= start + 2 && turn(h[h.len() - 2], h[h.len() - 1], q) <= 1e-12 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
    }
    h
}

/// A straight prism: a convex outline (in the x/y of frame o, y) swept
/// along unit axis `a` from `t0` to `t1`, as 3D corner points plus the
/// directions its faces and edges can separate along.
struct Prism {
    pts: Vec<V3>,
    dirs: Vec<V3>,
}

fn prism(a: V3, o: V3, y: V3, outline: &[[f64; 2]], t0: f64, t1: f64) -> Prism {
    let mut pts = Vec::with_capacity(outline.len() * 2);
    for t in [t0, t1] {
        for q in outline {
            pts.push(add(mul(a, t), add(mul(o, q[0]), mul(y, q[1]))));
        }
    }
    // axis plus the outline's edge directions
    let mut dirs = vec![a];
    for k in 0..outline.len() {
        let (p0, p1) = (outline[k], outline[(k + 1) % outline.len()]);
        dirs.push(unit(add(mul(o, p1[0] - p0[0]), mul(y, p1[1] - p0[1]))));
    }
    Prism { pts, dirs }
}

/// How far apart two convex prisms are along the best separating
/// direction tried (face normals and edge crosses); negative if they
/// overlap. Never more than the true distance, so it errs on the safe side.
fn prism_gap(p: &Prism, q: &Prism) -> f64 {
    let mut axes: Vec<V3> = Vec::new();
    // face normals: the end caps (axis) and the side faces (axis x edge)
    for pr in [p, q] {
        axes.push(pr.dirs[0]);
        for e in &pr.dirs[1..] {
            axes.push(cross(pr.dirs[0], *e));
        }
    }
    for e in &p.dirs {
        for f in &q.dirs {
            axes.push(cross(*e, *f));
        }
    }
    let span = |pts: &[V3], l: V3| {
        pts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| {
            let d = dot(*v, l);
            (lo.min(d), hi.max(d))
        })
    };
    let mut best = f64::MIN;
    for l in axes {
        let n2 = dot(l, l);
        if n2 < 1e-12 {
            continue;
        }
        let l = mul(l, 1.0 / n2.sqrt());
        let (a0, a1) = span(&p.pts, l);
        let (b0, b1) = span(&q.pts, l);
        best = best.max((b0 - a1).max(a0 - b1));
    }
    best
}

/// Stop distance for a hub of square sockets (common to all of them):
/// the wood, turned the way the sockets turn it, clears every other piece
/// by `gap`, and the bores (roofs included) keep a full wall between them.
/// Socket axes and wood-face directions `refs` as in SQ_HUB.
pub fn rect_hub_stop(axes: &[V3], refs: &[V3], flat: &[bool], p: &FittingParams) -> f64 {
    let secs: Vec<(f64, f64, f64, f64)> = flat.iter().map(|f| sq_section(p, *f)).collect();
    let frames: Vec<(V3, V3, V3)> = axes
        .iter()
        .zip(refs)
        .map(|(a, r)| {
            let (o, y) = sq_frame(*a, *r);
            (*a, o, y)
        })
        .collect();
    let woods: Vec<[[f64; 2]; 4]> = secs
        .iter()
        .map(|&(sr, st, _, _)| {
            [
                [-sr / 2.0, -st / 2.0],
                [sr / 2.0, -st / 2.0],
                [sr / 2.0, st / 2.0],
                [-sr / 2.0, st / 2.0],
            ]
        })
        .collect();
    let bores: Vec<Vec<[f64; 2]>> = frames
        .iter()
        .zip(&secs)
        .map(|((a, o, y), &(_, _, bx, by))| sq_outline(*a, *o, *y, bx, by))
        .collect();
    let biggest = secs.iter().map(|s| s.0.max(s.1)).fold(0.0, f64::max);
    let wood_len = p.socket_depth + 4.0 * biggest;
    let n = axes.len();
    let clash = |t: f64, wall: bool| {
        let shapes: Vec<Prism> = (0..n)
            .map(|i| {
                let (a, o, y) = frames[i];
                if wall {
                    prism(a, o, y, &bores[i], t, t + p.socket_depth)
                } else {
                    prism(a, o, y, &woods[i], t, t + wood_len)
                }
            })
            .collect();
        let need = if wall { p.wall } else { p.gap };
        (0..n).any(|i| (i + 1..n).any(|j| prism_gap(&shapes[i], &shapes[j]) < need))
    };
    let s_wood = min_clear(|t| clash(t, false), 600.0);
    let s_wall = min_clear(|t| clash(t, true), 600.0);
    s_wood.max(s_wall).max(p.gap + 1.0)
}

/// Square-wood pyramid joints as they stand in the pyramid, which is also
/// how they print: the corner on the floor (base sockets lying flat, the
/// edge socket rising), the top point up with its sockets angling down to
/// the bed. (corner axes, corner wood-face directions, top axes, top
/// wood-face directions). Base pieces lie with a face on the floor; edge
/// pieces with a face square to the vertical plane through the pyramid's
/// axis.
pub fn pyramid_sq_frames(shape: &Shape) -> (Vec<V3>, Vec<V3>, Vec<V3>, Vec<V3>) {
    let s = FRAC_1_SQRT_2;
    let c_axes = corner_axes(shape.edge_angle, shape.sides).to_vec();
    let c_refs = vec![[0.0, 0.0, -1.0], [0.0, 0.0, -1.0], [-s, -s, 0.0]];
    let t_axes = top_axes(shape.edge_angle, shape.sides);
    let t_refs = t_axes.iter().map(|a| unit([a[0], a[1], 0.0])).collect();
    (c_axes, c_refs, t_axes, t_refs)
}

/// A pyramid corner's sockets: two base pieces, then the sloping edge.
pub fn pyramid_corner_flat(p: &FittingParams) -> Vec<bool> {
    vec![p.flat_for(false), p.flat_for(false), p.flat_for(true)]
}

/// How a square-socket joint prints (see SQ_HUB).
#[derive(Clone, Copy, Debug, Default)]
pub struct SqPrint {
    /// Printed outside face down on slanted props (domes, stars).
    pub props: bool,
    /// Printed with its sockets going down to the bed, cut flush there.
    pub flush: bool,
    /// Round the outside corner between these two sockets (radius, mm).
    pub post: Option<(usize, usize, f64)>,
    /// A rounded point at the centre (a pyramid top).
    pub apex: bool,
    /// Hollow: each socket runs on to the centre as a smaller channel,
    /// with a 45 deg taper (or the end wall) as the wood's stop.
    pub hollow: bool,
}

impl SqPrint {
    pub fn hub() -> Self {
        SqPrint {
            props: true,
            hollow: true,
            ..Default::default()
        }
    }
    /// A star's corner: solid in the middle. Its three sockets rise so
    /// steeply that channels meeting there would leave a wedge between them
    /// that starts printing in mid-air.
    pub fn star_corner() -> Self {
        SqPrint {
            props: true,
            ..Default::default()
        }
    }
    pub fn pyramid_corner() -> Self {
        SqPrint {
            post: Some((0, 1, 2.0)),
            hollow: true,
            ..Default::default()
        }
    }
    pub fn pyramid_top() -> Self {
        SqPrint {
            flush: true,
            apex: true,
            hollow: true,
            ..Default::default()
        }
    }
}

/// Corner axes for a base with `sides` sides: the two base pipes either side
/// of the 45 deg line (along +x and +y for a square), the edge pipe rising
/// along it.
pub fn corner_axes(edge_angle_deg: f64, sides: u32) -> [V3; 3] {
    let e = edge_angle_deg.to_radians();
    let hi = 90.0 - 180.0 / sides as f64; // half the base corner angle
    let flat = |az: f64| {
        let a = az.to_radians();
        [a.cos(), a.sin(), 0.0]
    };
    [
        flat(45.0 - hi),
        flat(45.0 + hi),
        [e.cos() * FRAC_1_SQRT_2, e.cos() * FRAC_1_SQRT_2, e.sin()],
    ]
}

/// Top axes: one pipe down each edge from the apex.
pub fn top_axes(edge_angle_deg: f64, sides: u32) -> Vec<V3> {
    let e = edge_angle_deg.to_radians();
    (0..sides)
        .map(|k| {
            let az = (45.0 + 360.0 / sides as f64 * k as f64).to_radians();
            [e.cos() * az.cos(), e.cos() * az.sin(), -e.sin()]
        })
        .collect()
}

/// Where pipes have to stop so they don't hit each other (plus `gap`).
pub fn compute_stops(shape: &Shape, p: &FittingParams) -> Stops {
    if p.rect.is_some() {
        let (ca, cr, ta, tr) = pyramid_sq_frames(shape);
        let corner = rect_hub_stop(&ca, &cr, &pyramid_corner_flat(p), p);
        return Stops {
            corner_base: corner,
            corner_edge: corner,
            top: rect_hub_stop(&ta, &tr, &vec![p.flat_for(true); ta.len()], p),
        };
    }
    let r = p.pipe_od / 2.0;
    // Neighbouring sockets keep a full wall between them: each bore plus
    // half a wall must clear the other, not just pipes that miss each other.
    let rw = p.bore() / 2.0 + p.wall / 2.0;
    let [bx, by, edge] = corner_axes(shape.edge_angle, shape.sides);
    // Base pipes: clear of each other (matters below 90 deg, e.g. 3 sides),
    // and at least the bore radius so the ridge sits in solid wall.
    let base_clear = min_clear(|t| collides(bx, t, r, &[(by, t)]), 400.0) + p.gap;
    let base_wall = min_clear(|t| collides(bx, t, rw, &[(by, t)]), 400.0);
    let corner_base = base_clear.max(base_wall).max(p.bore() / 2.0 + p.gap);

    let base_pipes = [(bx, corner_base), (by, corner_base)];
    let corner_edge = (min_clear(|t| collides(edge, t, r, &base_pipes), 400.0) + p.gap)
        .max(min_clear(|t| collides(edge, t, rw, &base_pipes), 400.0));

    let t = top_axes(shape.edge_angle, shape.sides);
    // Top: same rule, every socket against all the others.
    let top = min_clear(
        |s| {
            let others: Vec<(V3, f64)> = t[1..].iter().map(|a| (*a, s)).collect();
            collides(t[0], s, rw, &others)
        },
        600.0,
    )
    .max(
        min_clear(
            |s| {
                let others: Vec<(V3, f64)> = t[1..].iter().map(|a| (*a, s)).collect();
                collides(t[0], s, r, &others)
            },
            600.0,
        ) + p.gap,
    );

    Stops {
        corner_base,
        corner_edge: corner_edge.max(corner_base),
        top,
    }
}

// --------------------------------------------------------------- .scad text

fn header(title: &str, shape: &Shape, pipe_name: &str, p: &FittingParams, s: &Stops) -> String {
    let lines = [
        format!("// {title}"),
        format!(
            "// This file is yours to use, change, share and sell as you like.\n// Generated by PyraJoint v{}. Re-generate from the app to change the",
            env!("CARGO_PKG_VERSION")
        ),
        "// pyramid angle or pipe size; the values marked 'from the app' depend on them.".into(),
        "//".into(),
        format!(
            "// Pyramid: edge angle {:.4} deg, face angle {:.4} deg",
            shape.edge_angle, shape.face_angle
        ),
        format!("// Pipe:    {pipe_name}"),
        format!(
            "// Pipe ends stop {:.2} mm (corner, base), {:.2} mm (corner, edge),",
            s.corner_base, s.corner_edge
        ),
        format!(
            "// {:.2} mm (top) from where the pipe centre-lines meet.",
            s.top
        ),
        String::new(),
        "/* [Pipe and fit] */".into(),
        format!(
            "pipe_od = {:.3};        // measured pipe outside diameter",
            p.pipe_od
        ),
        format!(
            "clearance = {:.3};      // added to bore diameter ({:.3} per side)",
            p.clearance,
            p.clearance / 2.0
        ),
        format!(
            "bore_fn = {};           // round((d*PI/4)/0.7)*4, a multiple of 4",
            p.bore_fn
        ),
        String::new(),
        "/* [Fitting] */".into(),
        format!("wall = {:.2};", p.wall),
        format!(
            "socket_depth = {:.2};   // pipe insertion depth, on the axis",
            p.socket_depth
        ),
        format!(
            "ridge_h = {:.2};        // stop ridge sticks ridge_h/2 into the bore",
            p.ridge_h
        ),
        format!(
            "ridge_len = {:.2};      // stop ridge length along the pipe",
            p.ridge_len
        ),
        format!(
            "ridge_arc = {:.1};      // degrees of ring present (360 = full ring)",
            p.ridge_arc
        ),
        p.screw_line(),
        format!(
            "foot = {:.2};           // sockets-up style only: flat cut under the joint",
            p.foot
        ),
        format!(
            "simple = {};         // pipes with spheres on the ends + fins (false = the older hull and shell design)",
            p.simple
        ),
        format!(
            "fins = {};           // simple build: thin fins under the low points between sockets (support_w thick)",
            p.fins
        ),
        format!(
            "corner_style = {};       // 0 = outside up + support web (like rev74), 1 = sockets up",
            p.corner_style.scad_value()
        ),
        format!(
            "support_w = {:.2};      // support wall / fin thickness, and the shell support's band width on the bed",
            p.support_w
        ),
        format!(
            "support_round = {:.2};  // rounding radius of the support triangle's outside corners",
            p.support_round
        ),
        format!(
            "support_inner_round = {:.2}; // rounding radius of the inside cut-out corners",
            p.support_inner_round
        ),
        format!(
            "support_chamfer = {:.2}; // 45 deg chamfer on the support's bottom edges (0 = none)",
            p.support_chamfer
        ),
        format!(
            "top_support = {};    // older design: support shell under the top's joint (same settings as the corner's)",
            p.top_support
        ),
        format!(
            "top_relief = {};     // older design: pointed cut-out under the top's joint, so it has no flat ceiling",
            p.top_relief
        ),
        format!(
            "relief_overhang = {:.1}; // older relief's faces, and the most a fin may lean, from vertical",
            p.relief_overhang
        ),
        "inner_sphere = true;    // top: round the inside where the sockets meet, to match the outside".into(),
        format!(
            "pad = {:.2};            // outside-up style: optional solid plate on the bed (0 = none)",
            p.pad
        ),
        format!(
            "pad_margin = {:.2};     // how far the plate reaches past the support",
            p.pad_margin
        ),
        String::new(),
        "/* [From the app - regenerate to change] */".into(),
        format!("sides = {};", shape.sides),
        format!("edge_angle = {:.6};", shape.edge_angle),
        format!("stop_base = {:.4};", s.corner_base),
        format!("stop_edge = {:.4};", s.corner_edge),
        format!("stop_top = {:.4};", s.top),
    ];
    lines.join("\n") + "\n"
}

/// Shared modules (plain OpenSCAD, no braces escaping needed).
const LIBRARY: &str = r#"
// ------------------------------------------------------------ derived
bore = pipe_od + clearance;
bore_d = bore / cos(180 / bore_fn);   // so the polygon flats, not just corners, clear the pipe
outer_d = bore + 2 * wall;
outer_fn = round(((outer_d * PI) / 4) / 0.7) * 4;

function unit(v) = v / norm(v);
// direction perpendicular to axis a, as close as possible to w
function perp(a, w) = unit(w - (w * a) * a);

// local +z -> a, local +x -> o
module frame(a, o) {
    y = cross(a, o);
    multmatrix([[o[0], y[0], a[0], 0],
                [o[1], y[1], a[1], 0],
                [o[2], y[2], a[2], 0],
                [0, 0, 0, 1]]) children();
}

module arm_outer(a, o, length, chamfer) {
    frame(a, o) {
        if (chamfer) {
            cylinder(d = outer_d, h = length - wall, $fn = outer_fn);
            translate([0, 0, length - wall - 0.001])
                cylinder(d1 = outer_d, d2 = bore + 2, h = wall, $fn = outer_fn);
        } else {
            cylinder(d = outer_d, h = length, $fn = outer_fn);
        }
    }
}

module arm_bore(a, o, length) {
    frame(a, o) translate([0, 0, -0.01]) cylinder(d = bore_d, h = length + 1, $fn = bore_fn);
}

// Stop ridge: a partial diamond ring centred on direction o. The pipe end
// (outer edge, clearance/2 in from the bore wall) touches it at 'stop'.
module arm_ridge(a, o, stop) {
    reach = (ridge_len / 2) * (1 - (clearance / 2) / (ridge_h / 2));
    frame(a, o)
        translate([0, 0, stop - reach])
        rotate([0, 0, -ridge_arc / 2])
        rotate_extrude(angle = ridge_arc, $fn = bore_fn)
        translate([bore / 2, 0])
        scale([1, ridge_len / ridge_h])
        circle(d = ridge_h, $fn = 4);
}

// Screw hole from the axis of a socket along a out through its wall on the
// side facing u, halfway along the pipe in it.
module pipe_screw(a, u, stop) if (screw_d > 0)
    translate(a * (stop + socket_depth / 2)) frame(unit(u), a)
        cylinder(d = screw_d, h = outer_d, $fn = 16);

// A joint of n sockets meeting at the origin.
module joint(axes, outs, stops, lengths, chamfer, inner = false) {
    n = len(axes);
    difference() {
        union() {
            sphere(d = outer_d, $fn = outer_fn);
            hull() for (i = [0:n-1]) arm_outer(axes[i], outs[i], stops[i], false);
            for (i = [0:n-1]) arm_outer(axes[i], outs[i], lengths[i], chamfer);
        }
        for (i = [0:n-1]) arm_bore(axes[i], outs[i], lengths[i]);
        // (on the side that is up when printed, across from the stop ridge)
        for (i = [0:n-1]) pipe_screw(axes[i], -outs[i], stops[i]);
        // round inside where the bores meet, matching the outside sphere,
        // so no flat bore ends hang down to a point there
        if (inner) sphere(d = bore_d, $fn = outer_fn);
    }
    for (i = [0:n-1])
        difference() {
            arm_ridge(axes[i], outs[i], stops[i]);
            for (j = [0:n-1]) if (j != i) arm_bore(axes[j], outs[j], lengths[j]);
        }
}


// ------------------------------------------------------------ simple build
// Every socket is a pipe with a sphere on its joint end. The outer pipes
// (and the fins) are joined, the inner pipes are joined, then the inner is
// cut out of the outer and the bottom cut flush with the bed.
module pipe_s(a, o, d, length, fn) {
    sphere(d = d, $fn = fn);
    frame(a, o) cylinder(d = d, h = length, $fn = fn);
}

// Fins: between each pair of sockets the outer pipes meet in a ridge whose
// lowest point hangs in the air. A thin fin, the hull of a small sphere at
// that point and a rod lying on the bed between the two sockets, holds it
// up. 'up' is the print's up direction and hb the joint centre's height
// above the bed, both in the joint's own coordinates.
function fin_low(ai, aj, up) = let(
    sphi = norm(ai - aj) / 2,
    b = unit(ai + aj), w = unit(ai - aj), c = cross(b, w),
    A = outer_d / 2 / sphi, B = outer_d / 2,
    bu = b * up, cu = c * up, m = sqrt(A * A * bu * bu + B * B * cu * cu))
    -(A * A * bu * b + B * B * cu * c) / m;
// clear of the pipe by a little: a point only just touching another pipe is
// where three or more meet, which is not a low point
function outside_pipe(p, a, d) = let(t = p * a)
    t <= 0 ? norm(p) >= d / 2 + 0.2 : norm(p - t * a) >= d / 2 + 0.2;
// The rod ends sit in the middle of each socket's wall, at height z0 above
// the bed: of the points around the wall at that height, the one nearest
// (across the bed) to the low point p.
function wall_point(a, up, hb, z0, p) = let(
    u = perp(a, up), w = cross(a, u), rho = outer_d / 2 - wall / 2, au = a * up,
    pts = [for (k = [0:71]) let(d = cos(k * 5) * u + sin(k * 5) * w,
               t = (z0 - hb - rho * (d * up)) / au) a * t + rho * d],
    dist = [for (q = pts) let(v = q - p) norm(v - (v * up) * up)],
    best = search(min(dist), dist)[0])
    pts[best];

module fins(axes, up, hb) {
    fin_d = support_w / cos(22.5);                         // octagon, support_w across the flats
    n = len(axes);
    z0 = fin_d / 4;                                        // rod centre height above the bed
    // only pairs of sockets that both point down (which also skips sockets
    // pointing straight at each other, where there is no low point)
    for (i = [0:n - 2]) for (j = [i + 1:n - 1]) if (axes[i] * up < -0.05 && axes[j] * up < -0.05) {
        ai = axes[i]; aj = axes[j];
        p = fin_low(ai, aj, up);
        h = p * up + hb;                                   // height of that point above the bed
        free = [for (k = [0:n - 1]) if (k != i && k != j && !outside_pipe(p, axes[k], outer_d)) k];
        if (len(free) == 0 && h > 1.5 * fin_d) {
            ei = wall_point(ai, up, hb, z0, p);
            ej = wall_point(aj, up, hb, z0, p);
            nrm = cross(ei - p, ej - p);
            lean = asin(min(1, abs(nrm * up) / max(norm(nrm), 1e-9)));   // fin's lean from vertical
            if (lean <= relief_overhang)
                hull() {
                    translate(p) sphere(d = fin_d, $fn = 8);
                    translate(ei) sphere(d = fin_d, $fn = 8);
                    translate(ej) sphere(d = fin_d, $fn = 8);
                }
        }
    }
}

module simple_joint(axes, outs, stops, lengths, up, hb, with_fins) {
    n = len(axes);
    difference() {
        union() {
            for (i = [0:n - 1]) pipe_s(axes[i], outs[i], outer_d, lengths[i], outer_fn);
            if (with_fins) fins(axes, up, hb);
        }
        for (i = [0:n - 1]) pipe_s(axes[i], outs[i], bore_d, lengths[i] + 1, bore_fn);
        // (on the side that is up when printed, across from the stop ridge)
        for (i = [0:n - 1]) pipe_screw(axes[i], -outs[i], stops[i]);
    }
    for (i = [0:n - 1])
        difference() {
            arm_ridge(axes[i], outs[i], stops[i]);
            for (j = [0:n - 1]) if (j != i) pipe_s(axes[j], outs[j], bore_d, lengths[j] + 1, bore_fn);
        }
}

// ------------------------------------------------------------ corner
e = edge_angle;
// Base pipes along +x and +y for a square base, edge pipe up the diagonal (as built).
// (for other base shapes the two base pipes sit either side of the 45 deg
// line, the base corner angle apart)
c_hi = 90 - 180 / sides;
c_axes = [[cos(45 - c_hi), sin(45 - c_hi), 0], [cos(45 + c_hi), sin(45 + c_hi), 0],
          [cos(e) / sqrt(2), cos(e) / sqrt(2), sin(e)]];
c_stops = [stop_base, stop_base, stop_edge];
// All three arms the same length, so the socket ends can all sit on the bed.
// The deepest-stopping pipe gets socket_depth; the others go in further.
c_arm = max(c_stops) + socket_depth;
c_lengths = [c_arm, c_arm, c_arm];

// Direction that makes the same angle with all three sockets: the normal of
// the plane through their tips.
c_w0 = unit(cross(c_axes[1] - c_axes[0], c_axes[2] - c_axes[0]));
c_w = c_w0 * c_axes[0] < 0 ? -c_w0 : c_w0;

// Which way (in as-built coordinates) points up on the print bed.
//  0: joint on top, all three sockets lean down by the same angle so their
//     ends rest on the bed together (like rev74)
//  1: joint on the bed, all three sockets point up
c_print_up = corner_style == 0 ? -c_w : c_w;
c_lean = acos(c_w * c_axes[0]);   // each socket's angle from vertical
c_outs = [for (a = c_axes) perp(a, -c_print_up)];   // ridges on the socket floors when printed

module corner_as_built() joint(c_axes, c_outs, c_stops, c_lengths, true);

// rotation that takes c_print_up to +z
p_k = unit(cross(c_print_up, [0, 0, 1]));
p_th = acos(c_print_up[2]);
function rot_axis(k, th) = let(c = cos(th), s = sin(th), t = 1 - c, x = k[0], y = k[1], z = k[2])
    [[t*x*x + c,   t*x*y - s*z, t*x*z + s*y],
     [t*x*y + s*z, t*y*y + c,   t*y*z - s*x],
     [t*x*z - s*y, t*y*z + s*x, t*z*z + c]];
p_R = rot_axis(p_k, p_th);
p_arms = [for (a = c_axes) p_R * a];

// lowest point of a socket that points along unit vector a (after rotation)
function tube_low(a, length) = let(side = sqrt(max(0, 1 - a[2] * a[2])))
    min((length - wall) * a[2] - outer_d / 2 * side,
        length * a[2] - (bore + 2) / 2 * side);
p_low = min(concat([-outer_d / 2], [for (i = [0:2]) tube_low(p_arms[i], c_lengths[i])]));
// Outside-up: socket ends just touch the bed (nothing cut off them).
// Sockets-up: the joint stands on a 'foot' mm flat.
p_lift = corner_style == 0 ? -p_low : -p_low - foot;   // joint centre height above the bed

// Where each socket end touches the bed (relative to the joint centre).
function rim_low(a, length) = let(d = perp(a, [0, 0, -1]),
    p1 = a * (length - wall) + d * outer_d / 2,
    p2 = a * length + d * (bore + 2) / 2)
    p1[2] < p2[2] ? p1 : p2;
p_rims = [for (i = [0:2]) rim_low(p_arms[i], c_lengths[i])];
// Triangle on the bed with a corner at each socket end.
p_tri = [for (r = p_rims) [r[0], r[1]]];

module corner_placed() rotate(a = p_th, v = p_k) children();

// Keeps the sockets, the pipe paths and the space in front of each socket
// end clear (in bed coordinates).
module corner_clearance() {
    translate([0, 0, p_lift]) corner_placed() for (i = [0:2]) {
        arm_bore(c_axes[i], c_outs[i], c_lengths[i] + 200);
        frame(c_axes[i], c_outs[i]) translate([-200, -200, c_lengths[i]]) cube([400, 400, 400]);
    }
}

// ------------------------------------------------------------ shell supports
// Used under the corner and under the top. On the bed: a rounded polygon
// whose corners touch the socket ends (support_round rounds each corner so
// the rounding still reaches its point). The walls stand on outline_wall,
// support_chamfer further out, so a 45 deg chamfer runs from the bed outline
// up to them. The hollow is support_w in from the walls, its corners rounded
// by support_inner_round.
function unit2(v) = v / norm(v);
function poly_dir(pts, i) = let(n = len(pts), p = pts[i],
    a = pts[(i + n - 1) % n], b = pts[(i + 1) % n])
    unit2(unit2(a - p) + unit2(b - p));
module outline_outer(pts) {
    r = max(support_round, 0.01);
    hull() for (i = [0:len(pts) - 1]) translate(pts[i] + poly_dir(pts, i) * r) circle(r = r, $fn = 24);
}
module outline_wall(pts) offset(delta = max(support_chamfer, 0)) outline_outer(pts);
module outline_inner(pts)
    offset(r = support_inner_round, $fn = 16) offset(delta = -support_inner_round)
        offset(delta = -support_w) outline_wall(pts);

// Hollow shell from the outline on the bed up into a joint whose centre is
// joint_h above the bed, keeping support_w thickness and rounding into the
// joint at the top. children(): what has to stay clear (sockets, pipe paths).
module shell_support(pts, joint_h) {
    difference() {
        intersection() {
            hull() {
                linear_extrude(0.01) outline_wall(pts);
                translate([0, 0, joint_h]) sphere(d = outer_d, $fn = outer_fn);
            }
            // outside bottom chamfer: a 45 deg cone widening upward from the
            // bed outline; where a wall leans outward it follows the wall
            if (support_chamfer > 0) {
                ch_h = joint_h + outer_d;
                hull() {
                    translate([0, 0, -0.01]) linear_extrude(0.01) outline_outer(pts);
                    translate([0, 0, ch_h]) linear_extrude(0.01) offset(delta = ch_h) outline_outer(pts);
                }
            }
        }
        // the hollow, with the inside bottom chamfer in the same convex shape
        hull() {
            translate([0, 0, -0.02]) linear_extrude(0.01)
                offset(delta = max(support_chamfer, 0)) outline_inner(pts);
            translate([0, 0, max(support_chamfer, 0.01)]) linear_extrude(0.01) outline_inner(pts);
            translate([0, 0, joint_h]) sphere(d = max(outer_d - 2 * support_w, 1), $fn = outer_fn);
        }
        children();
    }
}

module corner_support() shell_support(p_tri, p_lift) corner_clearance();

// Optional solid plate on the bed (pad > 0), reaching pad_margin past the
// bed outline. Off by default.
module corner_pad() {
    difference() {
        linear_extrude(height = pad) offset(r = pad_margin, $fn = 24) outline_outer(p_tri);
        corner_clearance();
    }
}

// Simple build: the joint on top, the three sockets leaning down equally;
// their axes reach the bed socket_depth past the deepest pipe end, and the
// mouths are cut flush with the bed.
s_lift = c_arm * cos(c_lean);                        // joint centre height above the bed
s_len = c_arm + outer_d / 2 * tan(c_lean) + 2;       // long enough to pass the bed

module corner_print_simple() {
    difference() {
        translate([0, 0, s_lift]) corner_placed()
            simple_joint(c_axes, c_outs, c_stops, [for (i = [0:2]) s_len], c_print_up, s_lift, fins);
        translate([-500, -500, -1000]) cube(1000);
    }
}

module corner_print() if (simple && corner_style == 0) corner_print_simple(); else corner_print_classic();

module corner_print_classic() {
    difference() {
        union() {
            translate([0, 0, p_lift]) corner_placed() corner_as_built();
            if (corner_style == 0) corner_support();
            if (corner_style == 0 && pad > 0) corner_pad();
        }
        translate([-500, -500, -1000]) cube(1000);
    }
}

// ------------------------------------------------------------ top
// Four sockets down the edges; printed as it sits, standing on the
// horizontally cut socket mouths.
t_axes = [for (k = [0:sides - 1]) let(az = 45 + 360 / sides * k) [cos(e) * cos(az), cos(e) * sin(az), -sin(e)]];
t_outs = [for (a = t_axes) perp(a, [0, 0, -1])];   // ridges on the socket floors
t_stops = [for (k = [0:sides - 1]) stop_top];
t_cut = (stop_top + socket_depth) * sin(e);         // mouth centres sit on the bed
t_len = (t_cut + outer_d / 2 * cos(e)) / sin(e) + 1;

module top_as_built() joint(t_axes, t_outs, t_stops, [for (k = [0:sides - 1]) t_len], false, inner_sphere);

// Support under the joint, between the four sockets: corners of its square
// footprint touch the inner edge of each socket end on the bed.
t_reach = t_cut / sin(e);                           // apex to socket-end centre, on the axis
t_in = cos(e) * t_reach - outer_d / 2 / sin(e);    // socket end's inner edge, from the centre
t_pts = [for (k = [0:sides - 1]) let(az = 45 + 360 / sides * k) [t_in * cos(az), t_in * sin(az)]];

module top_clearance()
    translate([0, 0, t_cut]) for (i = [0:sides - 1]) arm_bore(t_axes[i], t_outs[i], t_len + 200);

// Where the four sockets join there is a flat underside: a small square
// whose corners are the lowest points of the socket stubs. The relief cuts a
// four-sided point up into it so it prints without a flat overhang. Its
// faces overhang relief_overhang degrees from vertical.
t_depth = stop_top * sin(e) + outer_d / 2 * cos(e);   // flat underside, below the apex
t_flat = t_cut - t_depth;                              // its height above the bed
t_flat_c = stop_top * cos(e) - outer_d / 2 * sin(e);   // its corners (toward the sockets), from the centre
// the point has a corner between each pair of sockets (on the x and y axes for 4 sides)
t_relief_r = 1.15 * t_flat_c / cos(180 / sides);
t_relief_h = t_relief_r * cos(180 / sides) * tan(90 - relief_overhang);

// Cuts only between the sockets: never into a socket's own wall.
module top_relief()
    difference() {
        translate([0, 0, t_flat - 0.1]) rotate([0, 0, 45 + 180 / sides])
            cylinder(r1 = t_relief_r, r2 = 0, h = t_relief_h + 0.1, $fn = sides);
        translate([0, 0, t_cut]) for (i = [0:sides - 1]) arm_outer(t_axes[i], t_outs[i], t_len, false);
    }

module top_print() if (simple) top_print_simple(); else top_print_classic();

module top_print_simple() {
    difference() {
        translate([0, 0, t_cut])
            simple_joint(t_axes, t_outs, t_stops, [for (k = [0:sides - 1]) t_len], [0, 0, 1], t_cut, fins);
        translate([-500, -500, -1000]) cube(1000);
    }
}

module top_print_classic() {
    difference() {
        union() {
            translate([0, 0, t_cut]) top_as_built();
            // only when there is room between the socket ends
            if (top_support && t_in > support_w + 1) shell_support(t_pts, t_cut) top_clearance();
        }
        if (top_relief && t_flat > 0 && t_flat_c > 0) top_relief();
        translate([-500, -500, -1000]) cube(1000);
    }
}
"#;

/// Header lines for a square-wood pyramid joint.
fn sq_pyramid_head(
    what: &str,
    need: &str,
    shape: &Shape,
    pipe_name: &str,
    stop: f64,
) -> Vec<String> {
    vec![
        format!(
            "// Pyramid {what} for square or rectangular wood ({}-sided, edge angle {:.3} deg)",
            shape.sides, shape.edge_angle
        ),
        format!(
            "// This file is yours to use, change, share and sell as you like.\n// Generated by PyraJoint v{}. {need}",
            env!("CARGO_PKG_VERSION")
        ),
        format!("// Wood:    {pipe_name}"),
        format!("// Wood ends stop {stop:.2} mm from the joint centre."),
    ]
}

pub fn corner_scad(shape: &Shape, pipe_name: &str, p: &FittingParams, s: &Stops) -> String {
    if p.rect.is_some() {
        let (ca, cr, _, _) = pyramid_sq_frames(shape);
        let need = format!(
            "{} needed. Prints as it stands on the floor, base sockets flat on the bed.",
            shape.sides
        );
        let head = sq_pyramid_head("corner", &need, shape, pipe_name, s.corner_base);
        return sq_hub_scad(
            &head,
            p,
            s.corner_base,
            &ca,
            &cr,
            &pyramid_corner_flat(p),
            SqPrint::pyramid_corner(),
        );
    }
    format!(
        "{}{}\n// ------------------------------------------------------------ draw\n\
// print_ready = false shows it the way it sits in the pyramid.\n\
print_ready = true;\n\
echo(str(\"Each socket leans \", c_lean, \" deg from vertical; arms \", c_arm, \" mm\"));\n\
if (print_ready) corner_print();\n\
else if (simple) simple_joint(c_axes, c_outs, c_stops, c_lengths, c_print_up, 0, false);\n\
else corner_as_built();\n",
        header("Pyramid corner fitting", shape, pipe_name, p, s),
        LIBRARY
    )
}

pub fn top_scad(shape: &Shape, pipe_name: &str, p: &FittingParams, s: &Stops) -> String {
    if p.rect.is_some() {
        let (_, _, ta, tr) = pyramid_sq_frames(shape);
        let head = sq_pyramid_head(
            "top",
            "1 needed. Prints point up, as it sits on the pyramid, sockets cut flush at the bed.",
            shape,
            pipe_name,
            s.top,
        );
        let flat = vec![p.flat_for(true); ta.len()];
        return sq_hub_scad(&head, p, s.top, &ta, &tr, &flat, SqPrint::pyramid_top());
    }
    format!(
        "{}{}\n// ------------------------------------------------------------ draw\n\
// The top prints the way it sits, standing on its four socket mouths.\n\
print_ready = true;\n\
if (print_ready) top_print();\n\
else if (simple) simple_joint(t_axes, t_outs, t_stops, [for (k = [0:sides - 1]) t_len], [0, 0, 1], 0, false);\n\
else top_as_built();\n",
        header("Pyramid top fitting", shape, pipe_name, p, s),
        LIBRARY
    )
}

/// The part of LIBRARY every fitting uses (pipe, fit and socket modules).
pub(crate) fn common_library() -> &'static str {
    let cut = LIBRARY
        .find("// ------------------------------------------------------------ corner")
        .unwrap();
    &LIBRARY[..cut]
}

/// Common pipe-stop distance for a hub: every socket's pipe stops this far
/// from the hub centre without touching another (plus the gap).
pub fn hub_stop(sockets: &[V3], p: &FittingParams) -> f64 {
    if p.rect.is_some() {
        // dome and star hubs: every piece slopes
        let refs = vec![[0.0, 0.0, -1.0]; sockets.len()];
        return rect_hub_stop(sockets, &refs, &vec![p.flat_for(true); sockets.len()], p);
    }
    let r = p.pipe_od / 2.0;
    // full wall between neighbouring sockets, as on the corners and tops
    let rw = p.bore() / 2.0 + p.wall / 2.0;
    let mut stop: f64 = p.bore() / 2.0 + p.gap;
    for i in 0..sockets.len() {
        let s = min_clear(
            |t| {
                let others: Vec<(V3, f64)> = sockets
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, a)| (*a, t))
                    .collect();
                collides(sockets[i], t, r, &others)
            },
            600.0,
        ) + p.gap;
        let sw = min_clear(
            |t| {
                let others: Vec<(V3, f64)> = sockets
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, a)| (*a, t))
                    .collect();
                collides(sockets[i], t, rw, &others)
            },
            600.0,
        );
        stop = stop.max(s).max(sw);
    }
    stop
}

/// Pipe-stop distance for each hub type of a dome. Unless `mixed`, every
/// hub gets the largest, so each strut letter has one cut length.
pub fn dome_stops(d: &crate::dome::Dome, p: &FittingParams, mixed: bool) -> Vec<f64> {
    let mut stops: Vec<f64> = d
        .hub_types
        .iter()
        .map(|h| {
            let dirs: Vec<V3> = h.sockets.iter().map(|s| s.0).collect();
            hub_stop(&dirs, p)
        })
        .collect();
    if !mixed {
        let most = stops.iter().cloned().fold(0.0, f64::max);
        stops.iter_mut().for_each(|s| *s = most);
    }
    stops
}

/// The dome's .scad files: one per hub type plus the fit-test sockets.
/// (file name, text)
pub fn dome_files(
    d: &crate::dome::Dome,
    pipe_name: &str,
    p: &FittingParams,
    stops: &[f64],
) -> Vec<(String, String)> {
    let name = pipe_name
        .split(" (")
        .next()
        .unwrap_or(pipe_name)
        .to_string();
    let tag = format!(
        "{}_{}V_{}",
        slug(&name),
        d.freq,
        d.portion.key().replace('/', "-")
    );
    let mut files: Vec<(String, String)> = (0..d.hub_types.len())
        .map(|i| {
            (
                format!("hub_{}_{tag}.scad", d.hub_types[i].name),
                hub_scad(d, i, &name, p, stops[i]),
            )
        })
        .collect();
    let n: usize = d.hub_types.iter().map(|h| h.sockets.len()).sum();
    let tilt = d
        .hub_types
        .iter()
        .flat_map(|h| h.sockets.iter().map(|s| s.0[2].asin().to_degrees()))
        .sum::<f64>()
        / n.max(1) as f64;
    files.push((
        format!("fit_sockets_{tag}.scad"),
        dome_coupon_scad(&name, p, tilt),
    ));
    files
}

const HUB: &str = r#"
// ------------------------------------------------------------ hub
// Printed outside face down: the sockets angle up slightly toward the dome's
// centre. A slanted round prop under every socket (skirt_overhang from
// vertical) holds it up so nothing overhangs; teardrop bores print without
// a sagging ceiling.
h_n = len(h_axes);
h_len = h_stop + socket_depth;
h_down = [for (a = h_axes) perp(a, [0, 0, -1])];   // stop ridges on the socket floors
h_up = [for (a = h_axes) perp(a, [0, 0, 1])];       // teardrop points up

// teardrop bore cross-section: round, with a 45 deg roof flattened
// td_cap above the round part so it stays inside the wall
module teardrop2d(d) intersection() {
    hull() {
        circle(d = d, $fn = bore_fn);
        translate([d / 2 * sqrt(2), 0]) square(0.02, center = true);
    }
    translate([-d, -d]) square([d * 1.5 + td_cap, 2 * d]);
}

// a full teardrop: the bore's outline moved out by 'grow' (0 = the bore, wall
// = the socket's outside), so the wall is equally thick all round
module drop2d(grow) hull() {
    if (grow == 0) circle(d = bore_d, $fn = bore_fn);
    else circle(r = bore / 2 + grow, $fn = outer_fn);
    translate([(bore / 2 - td_tip) * sqrt(2), 0]) circle(r = td_tip + grow, $fn = 48);
}

// socket i's outside
module hub_arm(i, length) {
    if (teardrop && td_full)
        frame(h_axes[i], h_up[i]) hull() {
            linear_extrude(length - wall) drop2d(wall);
            translate([0, 0, length - 0.01]) linear_extrude(0.01) drop2d(1);
        }
    else
        arm_outer(h_axes[i], h_down[i], length, true);
}

module hub_bore(i, length) {
    if (teardrop && td_full)
        frame(h_axes[i], h_up[i])
            translate([0, 0, -0.01]) linear_extrude(length + 1) drop2d(0);
    else if (teardrop)
        frame(h_axes[i], h_up[i]) {
            translate([0, 0, -0.01]) linear_extrude(length - wall) teardrop2d(bore_d);
            // plain round through the chamfered mouth, so its thin lip is a full ring
            translate([0, 0, length - wall - 0.02]) linear_extrude(wall + 1) circle(d = bore_d, $fn = bore_fn);
        }
    else
        arm_bore(h_axes[i], h_down[i], length);
}

// The middle, where the bores meet: a ball as wide as the bores (a hair more,
// so it shares no surface with them) that they run into smoothly. Without it
// a spike is left standing between the starting faces of the rising bores.
// With the same 45 deg roof as theirs, turned all round.
module hub_middle() {
    d = bore_d + 0.2;
    // td_full: the roof's point is no higher than the sockets' own tips here
    peak = min([for (a = h_axes) ((bore / 2 - td_tip) * sqrt(2) + td_tip) * norm([a[0], a[1]])]);
    if (teardrop && td_full)
        rotate_extrude($fn = bore_fn) intersection() {
            hull() {
                circle(d = d, $fn = bore_fn);
                translate([0, d / 2 * sqrt(2)]) square(0.02, center = true);
            }
            polygon([[0, peak], [peak + d, -d], [0, -d]]);
        }
    else if (teardrop)
        rotate_extrude($fn = bore_fn) intersection() {
            rotate(90) teardrop2d(d);
            translate([0, -d]) square([d, 3 * d]);
        }
    else
        sphere(d = d, $fn = bore_fn);
}

// squash children flat onto the plane z = dz
module flat(dz) translate([0, 0, dz]) scale([1, 1, 0.001]) children();

module hub_body() {
    sphere(d = outer_d, $fn = outer_fn);
    // core a little smaller than the sockets so it shares no surface with them
    hull() for (i = [0:h_n - 1])
        if (teardrop && td_full)
            frame(h_axes[i], h_up[i]) linear_extrude(h_stop) drop2d(wall - 0.3);
        else
            frame(h_axes[i], h_down[i]) cylinder(d = outer_d - 0.6, h = h_stop, $fn = outer_fn);
    for (i = [0:h_n - 1]) hub_arm(i, h_len);
}

// Skirts. Under each socket the support is the socket slid down onto the
// bed along a slope skirt_overhang from vertical (leaning in toward the
// hub centre), joined to the socket with a hull: a slanted round prop with
// the socket's own curve, so its underside prints at skirt_overhang and the
// square corners of a straight-down skirt are gone. It is kept inside the
// socket's footprint so it can't poke out past the hub centre.
// skirt_overhang = 0 gives the old straight-down skirts.
function out_dir(a) = let(h = [a[0], a[1], 0]) norm(h) < 1e-6 ? [1, 0, 0] : h / norm(h);

// A copy of the children moved straight down, or slid along (w, -1), until
// it is wholly below the bed. Hulled with the original and cut at the bed,
// this gives a clean flat bottom (no squashed slivers).
DROP = 250;           // more than any hub is tall
module down() translate([0, 0, -DROP]) children();
module slide(w) translate([w[0] * DROP, w[1] * DROP, -DROP]) children();

// the socket's outside, 0.2 smaller all round, for building the props
module arm_prop(a, o) frame(a, o) {
    cylinder(d = outer_d - 0.4, h = h_len - wall, $fn = outer_fn);
    translate([0, 0, h_len - wall - 0.001])
        cylinder(d1 = outer_d - 0.4, d2 = bore + 1.6, h = wall - 0.2, $fn = outer_fn);
}

module core_prop() hull() for (i = [0:h_n - 1])
    frame(h_axes[i], h_down[i]) cylinder(d = outer_d - 1, h = h_stop - 0.5, $fn = outer_fn);

module hub_skirts() {
    zb = -outer_d / 2;
    hull() {
        sphere(d = outer_d, $fn = outer_fn);
        down() sphere(d = outer_d, $fn = outer_fn);
    }
    // the core between the sockets: a slightly smaller copy slid down and in
    // at skirt_overhang from 12 directions, each kept inside the core's
    // footprint, so its underside slopes like the socket props
    for (k = [0:11]) let(d = [cos(k * 30), sin(k * 30), 0]) intersection() {
        hull() {
            core_prop();
            down() core_prop();
        }
        hull() {
            core_prop();
            slide(-tan(skirt_overhang) * d) core_prop();
        }
    }
    for (i = [0:h_n - 1]) intersection() {
        hull() {
            arm_prop(h_axes[i], h_down[i]);
            down() arm_prop(h_axes[i], h_down[i]);
        }
        hull() {
            arm_prop(h_axes[i], h_down[i]);
            slide(-tan(skirt_overhang) * out_dir(h_axes[i]))
                arm_prop(h_axes[i], h_down[i]);
        }
    }
}

module hub() {
    difference() {
        union() {
            hub_body();
            if (skirts) hub_skirts();
        }
        for (i = [0:h_n - 1]) hub_bore(i, h_len);
        hub_middle();
        // 45 deg to the side of straight up, where the wall is against the
        // pipe (under a teardrop's point there is a gap)
        for (i = [0:h_n - 1])
            pipe_screw(h_axes[i], h_up[i] + cross(h_axes[i], h_up[i]), h_stop);
    }
    for (i = [0:h_n - 1])
        difference() {
            arm_ridge(h_axes[i], h_down[i], h_stop);
            for (j = [0:h_n - 1]) if (j != i) hub_bore(j, h_len);
        }
}

module hub_print() {
    difference() {
        translate([0, 0, outer_d / 2 - 0.3]) hub();   // sunk 0.3 so the bed cut goes through solid
        translate([-2000, -2000, -4000]) cube(4000);
    }
}

hub_print();
"#;

/// .scad for one dome hub type.
pub fn hub_scad(
    dome: &crate::dome::Dome,
    hub: usize,
    pipe_name: &str,
    p: &FittingParams,
    stop: f64,
) -> String {
    let h = &dome.hub_types[hub];
    let letters: String = h
        .sockets
        .iter()
        .map(|s| dome.strut_types[s.1].letter)
        .collect();
    let axes: Vec<String> = h
        .sockets
        .iter()
        .map(|(d, _)| format!("[{:.6}, {:.6}, {:.6}]", d[0], d[1], d[2]))
        .collect();
    let mirror_note = if h.mirrored > 0 {
        format!(
            "\n// Print {} as is and {} mirrored (mirror in the slicer).",
            h.count - h.mirrored,
            h.mirrored
        )
    } else {
        String::new()
    };
    let lines = [
        format!(
            "// Dome hub {} ({}V {} dome): {} sockets for struts {}",
            h.name,
            dome.freq,
            dome.portion.label(),
            h.sockets.len(),
            letters
        ),
        format!(
            "// This file is yours to use, change, share and sell as you like.\n// Generated by PyraJoint v{}. {} needed for the whole dome.{}",
            env!("CARGO_PKG_VERSION"),
            h.count,
            mirror_note
        ),
        format!("// Pipe:    {pipe_name}"),
        format!("// Pipe ends stop {stop:.2} mm from the hub centre."),
        String::new(),
        "/* [Pipe and fit] */".into(),
        format!(
            "pipe_od = {:.3};        // measured pipe outside diameter",
            p.pipe_od
        ),
        format!(
            "clearance = {:.3};      // added to bore diameter ({:.3} per side)",
            p.clearance,
            p.clearance / 2.0
        ),
        format!(
            "bore_fn = {};           // round((d*PI/4)/0.7)*4, a multiple of 4",
            p.bore_fn
        ),
        String::new(),
        "/* [Fitting] */".into(),
        format!("wall = {:.2};", p.wall),
        format!(
            "socket_depth = {:.2};   // pipe insertion depth, on the axis",
            p.socket_depth
        ),
        format!(
            "ridge_h = {:.2};        // stop ridge sticks ridge_h/2 into the bore",
            p.ridge_h
        ),
        format!(
            "ridge_len = {:.2};      // stop ridge length along the pipe",
            p.ridge_len
        ),
        format!(
            "ridge_arc = {:.1};      // degrees of ring present (360 = full ring)",
            p.ridge_arc
        ),
        p.screw_line(),
        "teardrop = true;        // pointed top on each bore, up to its mouth, so it prints without sagging".into(),
        format!(
            "td_full = {};         // sockets are teardrops inside and out, to a full 45 deg point (false: round outside, point flattened)",
            p.td_full
        ),
        format!("td_tip = {TD_TIP:.1};           // td_full: radius of the point's rounded tip inside"),
        "td_cap = 1.0;           // not td_full: the point is flattened this far above the round bore".into(),
        "skirts = true;          // fill down to the bed under the sockets".into(),
        "skirt_overhang = 45;    // skirts are round props sloping this far from vertical (0 = straight-down skirts)".into(),
        String::new(),
        "/* [From the app - regenerate to change] */".into(),
        format!("h_stop = {stop:.4};"),
        "// socket directions, printed outside face down (+z = toward the dome centre)".into(),
        format!("h_axes = [{}];", axes.join(",\n          ")),
        String::new(),
    ];
    if p.rect.is_some() {
        let refs = vec![[0.0, 0.0, -1.0]; h.sockets.len()];
        let dirs: Vec<V3> = h.sockets.iter().map(|s| s.0).collect();
        let flat = vec![p.flat_for(true); dirs.len()];
        return sq_hub_scad(&lines[..4], p, stop, &dirs, &refs, &flat, SqPrint::hub());
    }
    lines.join("\n") + common_library() + HUB
}

/// A hub of square sockets: header lines, then the wood and fitting
/// settings, socket axes (print frame, +z toward the inside) and the
/// direction of the wood face each socket lines up with.
pub fn sq_hub_scad(
    head: &[String],
    p: &FittingParams,
    stop: f64,
    axes: &[V3],
    refs: &[V3],
    flat: &[bool],
    how: SqPrint,
) -> String {
    let (w, n) = p.rect.unwrap_or((p.pipe_od, p.pipe_od));
    let v3 = |d: &V3| format!("[{:.6}, {:.6}, {:.6}]", d[0], d[1], d[2]);
    let ax: Vec<String> = axes.iter().map(v3).collect();
    let rf: Vec<String> = refs.iter().map(v3).collect();
    let sq = [
        String::new(),
        "/* [Wood and fit] */".into(),
        format!("strut_w = {w:.3};       // wide side of the wood, mm (measure yours)"),
        format!("strut_h = {n:.3};       // narrow side, mm (= strut_w for square)"),
        "// each socket's wood, [across its x (toward the outside or floor), across".into(),
        "// its y]: [strut_h, strut_w] lies flat, [strut_w, strut_h] stands on edge".into(),
        format!(
            "h_sec = [{}];",
            flat.iter()
                .map(|f| if *f { "[strut_h, strut_w]" } else { "[strut_w, strut_h]" })
                .collect::<Vec<_>>()
                .join(", ")
        ),
        format!(
            "clearance = {:.3};      // added to each side of the section ({:.3} each face)",
            p.clearance,
            p.clearance / 2.0
        ),
        format!(
            "pipe_od = {:.3};        // diagonal of the wood (not used for square sockets)",
            p.pipe_od
        ),
        format!("bore_fn = {};", p.bore_fn),
        String::new(),
        "/* [Fitting] */".into(),
        format!("wall = {:.2};", p.wall),
        format!(
            "socket_depth = {:.2};   // wood insertion depth, on the axis",
            p.socket_depth
        ),
        "roof = true;            // 45 deg roof over each socket so the ceiling needs no bridging".into(),
        format!(
            "screw_d = {:.2};        // screw hole through each socket's top side as printed (0 = none)",
            p.screw_d
        ),
        format!(
            "skirts = {};          // slanted props under the sockets (hubs printed outside face down)",
            how.props
        ),
        "skirt_overhang = 45;    // props slope this far from vertical (0 = straight down)".into(),
        String::new(),
        "/* [From the app - regenerate to change] */".into(),
        format!(
            "flush_bed = {};      // sockets run down to the bed and are cut flush there",
            how.flush
        ),
        format!(
            "apex_round = {};     // rounded point at the centre, touching the sockets' outer faces",
            how.apex
        ),
        format!(
            "hollow = {};         // each socket runs on to the centre as a smaller channel (less plastic)",
            how.hollow
        ),
        "lip = 2.0;              // hollow: the channel is this much smaller all round; the 45 deg step is the stop".into(),
        match how.post {
            Some((i, j, r)) => format!(
                "corner_post = [{i}, {j}, {r:.2}];   // round the outside corner where sockets {i} and {j} meet (radius)"
            ),
            None => "corner_post = [];      // [i, j, r]: round the outside corner between two sockets".into(),
        },
        format!("h_stop = {stop:.4};      // where the wood stops, from the centre"),
        "// socket directions, printed outside face down (+z = toward the inside)".into(),
        format!("h_axes = [{}];", ax.join(",\n          ")),
        "// the wood face each socket lines up with (toward the outside or the floor)".into(),
        format!("h_refs = [{}];", rf.join(",\n          ")),
        String::new(),
    ];
    let text: Vec<String> = head.iter().cloned().chain(sq).collect();
    text.join("\n") + common_library() + SQ_HUB
}

const SQ_HUB: &str = r#"
// ------------------------------------------------------------ square-socket hub
// Each socket is turned so the wood face given in h_refs (on the dome or
// pyramid surface, or the floor) lies the right way. A socket that rises or
// falls less than 45 deg gets a roof on the side that faces up when printed;
// hubs printed outside face down stand on slanted props. The sockets are
// blind: the wood stops at h_stop against the socket's end (in a solid joint,
// a vertical end wall where the socket points steeply down, so that nothing
// overhangs).
h_n = len(h_axes);
h_len = h_stop + socket_depth;
// each socket's x: toward the wood face named in h_refs; y = axis x x
h_o = [for (i = [0:h_n - 1]) perp(h_axes[i], h_refs[i])];
h_y = [for (i = [0:h_n - 1]) cross(h_axes[i], h_o[i])];

// socket i's bore across its x and its y (h_sec: flat or on edge)
function bx(i) = h_sec[i][0] + clearance;
function by(i) = h_sec[i][1] + clearance;

// the direction that is up when printed, across socket i, in its x/y
function up2(i) = let(a = h_axes[i]) abs(a[2]) > 0.999 ? [0, 0]
    : let(u = perp(a, [0, 0, 1])) [u * h_o[i], u * h_y[i]];
// roof point: over the up side, far enough out that the roof slopes 45 deg.
// A socket steeper than 45 deg has a steep enough ceiling without one.
function roof_tip(i) = let(u = up2(i)) (norm(u) < 1e-6 || abs(h_axes[i][2]) >= 0.7) ? [0, 0]
    : let(n = [-u[1], u[0]],
          s = max([for (cx = [-bx(i) / 2, bx(i) / 2], cy = [-by(i) / 2, by(i) / 2])
                   [cx, cy] * u + abs([cx, cy] * n)]))
      u * s;

module bore2d(i) hull() {
    square([bx(i), by(i)], center = true);
    if (roof) translate(roof_tip(i)) square(0.02, center = true);
}
module outer2d(i, inset = 0) offset(r = wall - inset, $fn = 24) bore2d(i);
module mouth2d(i, inset = 0) offset(r = 1 - inset, $fn = 16) bore2d(i);

// socket i's outside; 'inset' shrinks it a little (and stops it short of
// the mouth) so the core and props built from it never share a surface
// with the socket itself, which would leave slivers in the STL
module arm_sq(i, length, chamfer, inset = 0) frame(h_axes[i], h_o[i]) {
    l = length - inset;
    if (chamfer)
        hull() {
            linear_extrude(l - wall) outer2d(i, inset);
            translate([0, 0, l - 0.01]) linear_extrude(0.01) mouth2d(i, inset);
        }
    else
        linear_extrude(l) outer2d(i, inset);
}

// how far each arm runs: to the mouth, or on past the bed to be cut flush
min_drop = max(0.2, min([for (a = h_axes) abs(a[2])]));
arm_len = flush_bed
    ? h_len + (max([for (i = [0:h_n - 1]) bx(i) + by(i)]) + 2 * wall + 10) / min_drop
    : h_len;

// blind socket: the wood goes in to h_stop and rests on the socket's end.
// Pointing steeply down, a flat end would overhang: the bore runs on toward
// the centre and ends in a vertical wall where the wood's innermost edge is
// at h_stop, which stops it at the same place and prints without support.
module bore_sq(i) {
    a = h_axes[i];
    if (a[2] < -0.7 && !hollow) {
        u = out_dir(a);
        hc = min([for (cx = [-bx(i) / 2, bx(i) / 2], cy = [-by(i) / 2, by(i) / 2])
                  (a * h_stop + cx * h_o[i] + cy * h_y[i]) * u]);
        intersection() {
            frame(a, h_o[i]) translate([0, 0, -1]) linear_extrude(arm_len + 2) bore2d(i);
            rotate([0, 0, atan2(u[1], u[0])]) translate([hc, -1000, -1000]) cube(2000);
        }
    } else
        frame(a, h_o[i]) translate([0, 0, h_stop]) linear_extrude(arm_len - h_stop + 1) bore2d(i);
}

// screw hole out through the side that is up when printed, halfway along
module screw_hole(i) if (screw_d > 0)
    let(u = up2(i), ang = norm(u) < 1e-6 ? 180 : atan2(u[1], u[0]))
    frame(h_axes[i], h_o[i]) translate([0, 0, h_stop + socket_depth / 2])
        rotate([0, 0, ang]) rotate([0, 90, 0])
        cylinder(d = screw_d, h = bx(i) / 2 + by(i) / 2 + wall + 2, $fn = 16);

// the bed, in the hub's own frame: under the lowest socket corner, or for
// a joint printed sockets down (flush_bed) where every socket is
// socket_depth deep on its axis and at least 60% of that on its inner side,
// which the slanting cut leaves shortest
function low(i) = -((bx(i) / 2 + wall) * abs(h_o[i][2]) + (by(i) / 2 + wall) * abs(h_y[i][2]));
function inner_side(i) = min([for (cx = [-bx(i) / 2, bx(i) / 2], cy = [-by(i) / 2, by(i) / 2])
                              cx * h_o[i][2] + cy * h_y[i][2]]);
function flush_z(i) = min(h_axes[i][2] * h_len,
                          h_axes[i][2] * (h_stop + 0.6 * socket_depth) + inner_side(i));
// (a pyramid corner stands on its two flat sockets; the bed trims the rising
// one's root, which can reach lower)
zb = flush_bed ? min([for (i = [0:h_n - 1]) flush_z(i)])
    : len(corner_post) == 3 ? min(low(corner_post[0]), low(corner_post[1]))
    : min([for (i = [0:h_n - 1]) low(i)]);

function out_dir(a) = let(h = [a[0], a[1], 0]) norm(h) < 1e-6 ? [1, 0, 0] : h / norm(h);

// A copy of the children moved straight down, or slid along (w, -1), until
// it is wholly below the bed. Hulled with the original and cut at the bed,
// this gives a clean flat bottom (no squashed slivers).
DROP = 250;           // more than any hub is tall
module down() translate([0, 0, -DROP]) children();
module slide(w) translate([w[0] * DROP, w[1] * DROP, -DROP]) children();

// rounded outside corner where sockets corner_post[0] and [1] meet (a
// pyramid corner standing on the floor): a post of radius corner_post[2]
// set against both sockets' outer sides, from the bed to their tops
function post_c() = let(
    i = corner_post[0], j = corner_post[1], r = corner_post[2],
    w = -out_dir(h_axes[i] + h_axes[j]),        // out across the corner
    n = h_y[i] * w > 0 ? h_y[i] : -h_y[i])      // socket i's outer side
    w * ((by(i) / 2 + wall - r) / (w * n));
module round_post() if (len(corner_post) == 3) {
    r = corner_post[2];
    c = post_c();
    hull() {
        translate([c[0], c[1], zb - 1]) cylinder(r = r, h = 0.01, $fn = 24);
        translate([c[0], c[1], bx(corner_post[0]) / 2 + wall - r]) sphere(r = r, $fn = 24);
    }
}
// everything inside the two sockets' outer sides, which meet at the
// rounded post: trims anything (the rising socket's root) poking out
module corner_keep(off = 0) {
    r = corner_post[2];
    // moved in by off (the hollow keeps a wall's thickness inside the sides)
    d = by(corner_post[0]) / 2 + wall - r;      // the post's distance in from the sides' corner
    c = post_c() * ((d - off) / d);
    di = out_dir(h_axes[corner_post[0]]);
    dj = out_dir(h_axes[corner_post[1]]);
    hull() for (q = [c, c + di * 1000, c + dj * 1000, c + (di + dj) * 1000])
        translate([q[0], q[1], zb - 2]) cylinder(r = r, h = 2000, $fn = 24);
}

// A top printed point up: the fill runs only as far along the sockets as
// their inner edges stay above the point where the sockets' inner faces
// meet below the centre; with that point in the hull, the space between the
// sockets comes to a point there, sloping like the sockets, instead of
// ending in a flat ceiling.
d_in = bx(0) / 2 + wall - 0.5;   // a top: its sockets are all alike
fill_to = apex_round
    ? max(0.5, min(h_stop, d_in * abs(h_axes[0][2]) / max(0.2, h_o[0][2]) - 0.5))
    : h_stop;

module core() hull() {
    for (i = [0:h_n - 1]) arm_sq(i, fill_to, false, 0.3);
    if (apex_round) {
        // rounded point: a ball at the centre just touching the sockets'
        // outer faces, like the round tops
        sphere(r = bx(0) / 2 + wall - 0.3, $fn = 48);
        translate([0, 0, -d_in / max(0.2, h_o[0][2])]) cube(0.02, center = true);
    }
    round_post();
}
module core_prop() hull() for (i = [0:h_n - 1]) arm_sq(i, h_stop, false, 0.5);

module hub_body() {
    core();
    for (i = [0:h_n - 1]) arm_sq(i, arm_len, !flush_bed);
}

// props: each socket, and the core, slid down onto the bed at
// skirt_overhang, hulled to itself and kept inside its own footprint
module hub_skirts() {
    for (k = [0:11]) let(d = [cos(k * 30), sin(k * 30), 0]) intersection() {
        hull() {
            core_prop();
            down() core_prop();
        }
        hull() {
            core_prop();
            slide(-tan(skirt_overhang) * d) core_prop();
        }
    }
    for (i = [0:h_n - 1]) intersection() {
        hull() {
            arm_sq(i, h_len, true, 0.2);
            down() arm_sq(i, h_len, true, 0.2);
        }
        hull() {
            arm_sq(i, h_len, true, 0.2);
            slide(-tan(skirt_overhang) * out_dir(h_axes[i])) arm_sq(i, h_len, true, 0.2);
        }
    }
}

module body_all() union() {
    hub_body();
    if (skirts) hub_skirts();
}

// Hollow joints: each socket runs on toward the centre as a channel lip
// smaller all round, so the middle is hollow and the walls round the wood
// do the work. The step from socket to channel is the wood's stop: a 45 deg
// taper. A top's sockets point down, so their outer side is a ceiling, where
// any step would hang nearly flat: there the channel is smaller on the other
// three sides only.
module chan2d(i) {
    if (apex_round)
        intersection() {
            bore2d(i);
            translate([-bx(i) / 2 + lip, -by(i) / 2 + lip]) square([1000, by(i) - 2 * lip]);
        }
    else if (is_rising(i))
        // flush with the socket on its ceiling side, for the same reason
        hull() for (s = [0, lip]) translate(up2(i) * s) offset(delta = -lip) bore2d(i);
    else if (roof_drop > 0)
        // the roof lowered by roof_drop
        intersection_for (s = [0, roof_drop]) translate(-up2(i) * s) offset(delta = -lip) bore2d(i);
    else
        offset(delta = -lip) bore2d(i);
}
// A pyramid corner: the flat sockets' channels cross under the rising one.
// Where their roofs' ridges meet has to open into the rising channel, or a
// little wedge between the three is left hanging, starting in mid-air. If the
// ridges are higher than that channel's ceiling there, the roofs come down.
function is_rising(i) = len(corner_post) == 3 && i != corner_post[0] && i != corner_post[1];
function half_up(i) = abs(up2(i)[0]) * bx(i) / 2 + abs(up2(i)[1]) * by(i) / 2;
function ridge_z(i) = roof && norm(roof_tip(i)) > 0 ? norm(roof_tip(i)) - lip * sqrt(2) : half_up(i) - lip;
roof_drop = len(corner_post) != 3 ? 0 : max(0,
    max([for (i = [0:h_n - 1]) if (!is_rising(i)) ridge_z(i)]) + 0.3
    - min(concat([1000], [for (i = [0:h_n - 1]) if (is_rising(i))
        half_up(i) / max(0.01, norm([h_axes[i][0], h_axes[i][1]]))])));
// a pyramid corner's two flat sockets run on through the corner, to just
// inside the other one's outer wall, so the corner is hollow too
// A top's start a little past the centre, so that the 45 deg peak, not
// their flat starting faces, is the ceiling there.
function chan_back(i) = len(corner_post) == 3
    ? ((i == corner_post[0] || i == corner_post[1]) ? -(by(i) / 2) : 0)
    : apex_round ? -(bx(i) / 2) : 0;
// A hub's rising channels leave a spike standing between their starting
// faces, and wide ones leave ridges out to half their width: a round pocket
// down to the lowest channel floor takes them away.
function chan_low(i) = -((bx(i) / 2 - lip) * abs(h_o[i][2]) + (by(i) / 2 - lip) * abs(h_y[i][2]));
function chan_rise(i) = min(3, abs(h_axes[i][2]) / max(0.01, norm([h_axes[i][0], h_axes[i][1]])));
pocket_z = min([for (i = [0:h_n - 1]) chan_low(i)]);
function chan_half(i) = let(a = out_dir(h_axes[i]), s = [-a[1], a[0], 0])
    (bx(i) / 2 - lip) * abs(h_o[i] * s) + (by(i) / 2 - lip) * abs(h_y[i] * s);
spike_r = 1.25 * max([for (i = [0:h_n - 1]) -chan_low(i) * chan_rise(i)]);
pocket_r = max(spike_r, max([for (i = [0:h_n - 1]) chan_half(i)]));
module pocket() if (!apex_round && len(corner_post) != 3 && spike_r > 0.5)
    translate([0, 0, pocket_z]) cylinder(r = pocket_r, h = -pocket_z + 0.01, $fn = 48);
module channel(i) {
    a = h_axes[i];
    frame(a, h_o[i]) {
        translate([0, 0, chan_back(i)]) linear_extrude(h_stop - chan_back(i) + 0.01) chan2d(i);
        hull() {
            translate([0, 0, h_stop - 0.01]) linear_extrude(0.02) bore2d(i);
            translate([0, 0, h_stop - lip]) linear_extrude(0.02) chan2d(i);
        }
    }
}
// a top printed point up: the hollow (not the sockets, which the wood has to
// fill) ends in a 45 deg peak a wall's thickness below the rounded point
// Where a 45 deg peak would cut into the sockets' outer corners at the stop,
// its sides are a little flatter, down to 35 deg, to pass just over them.
peak_z = bx(0) / 2 - 0.3;
peak_c = [for (i = [0:h_n - 1], sy = [-1, 1])
          h_axes[i] * h_stop + h_o[i] * bx(i) / 2 + h_y[i] * sy * by(i) / 2];
peak_k = max(tan(35), min([for (q = concat([[0, 0, peak_z - 2000]], peak_c))
    q[2] < peak_z - 1000 ? 1 : (peak_z - 0.1 - q[2]) / norm([q[0], q[1]])]));
peak_a = max(peak_z, max([for (q = peak_c) q[2] + peak_k * norm([q[0], q[1]])]) + 0.1);
module under_peak() intersection() {
    translate([0, 0, peak_a - 1000])
        cylinder(h = 1000, r1 = 1000 / peak_k / cos(180 / 96), r2 = 0, $fn = 96);
    translate([-1000, -1000, peak_z - 2000]) cube(2000);
}
// the channels stay inside the hull of the bores (a wall's thickness inside
// the joint's outside) and, on a corner, a wall inside its trimmed sides
// (from the centre out, like the core, so it stays inside the core)
module bore_hull() hull() {
    for (i = [0:h_n - 1])
        frame(h_axes[i], h_o[i]) linear_extrude(h_stop + 0.01) bore2d(i);
    // a top's reaches up to the peak, so the peak and not a flat is the ceiling
    if (apex_round) translate([0, 0, peak_z]) cube(0.02, center = true);
}
module channels() {
    if (len(corner_post) == 3)
        intersection() {
            for (i = [0:h_n - 1]) channel(i);
            bore_hull();
            corner_keep(wall);
            // and a floor as thick as the flat sockets'
            translate([-1000, -1000, zb + wall - 0.01]) cube(2000);
        }
    else
        intersection() {
            union() {
                for (i = [0:h_n - 1]) channel(i);
                pocket();
            }
            bore_hull();
        }
}
module voids() {
    for (i = [0:h_n - 1]) bore_sq(i);
    if (hollow && apex_round)
        intersection() {
            channels();
            under_peak();
        }
    else if (hollow)
        channels();
}

module hub() {
    difference() {
        if (len(corner_post) == 3)
            intersection() {
                body_all();
                corner_keep();
            }
        else
            body_all();
        voids();
        for (i = [0:h_n - 1]) screw_hole(i);
    }
}

module hub_print() {
    difference() {
        // sunk 0.3 so the bed cut goes through solid (flush: the bed is the cut)
        translate([0, 0, flush_bed ? -zb : -zb - 0.3]) hub();
        translate([-2000, -2000, -4000]) cube(4000);
    }
}

hub_print();
"#;

const DOME_COUPON: &str = r#"// Fit test sockets for @NAME@
// This file is yours to use, change, share and sell as you like.
// Generated by PyraJoint v@VER@. Each is a short socket printed like the dome
// hubs' sockets: angled @TILT@ deg up, teardrop bore, on a slanted round prop.
// Slide each onto the pipe and use the clearance of the one that fits best.

pipe_od = @OD@;
bore_fn = @FN@;
wall = @WALL@;
tilt = @TILT@;          // socket angle above horizontal, as on the hubs
skirt_overhang = 45;  // the prop under each socket slopes this far from vertical, as on the hubs (0 = straight down)
stub_len = 18;
clearances = [0, 0.1, 0.2, 0.25, 0.3, 0.4, 0.5];

outer_d = pipe_od + 0.5 + 2 * wall;
outer_fn = round(((outer_d * PI) / 4) / 0.7) * 4;
R = outer_d / 2;
tab_w = max(outer_d * 0.6, 15);
tab_d = 8;
pitch = max(outer_d, tab_w) + 4;
@STROKE@

module along() translate([0, 0, R - 0.3]) rotate([-(90 - tilt), 0, 0]) children();

// A copy of the children moved straight down, or slid along (w, -1), until
// it is wholly below the bed. Hulled with the original and cut at the bed,
// this gives a clean flat bottom (no squashed slivers).
DROP = 250;           // more than any hub is tall
module down() translate([0, 0, -DROP]) children();
module slide(w) translate([w[0] * DROP, w[1] * DROP, -DROP]) children();

module prop_cyl() translate([0, 0, 0.2]) cylinder(d = outer_d - 0.4, h = stub_len - 0.4, $fn = outer_fn);

module stub(c) {
    b = (pipe_od + c) / cos(180 / bore_fn);
    difference() {
        // the socket on a slanted round prop, as on the hubs
        union() {
            along() cylinder(d = outer_d, h = stub_len, $fn = outer_fn);
            // the prop, from a copy 0.2 smaller so it shares no surface with the socket
            intersection() {
                hull() {
                    along() prop_cyl();
                    down() along() prop_cyl();
                }
                hull() {
                    along() prop_cyl();
                    slide([0, -tan(skirt_overhang)]) along() prop_cyl();
                }
            }
        }
        translate([-2000, -2000, -4000]) cube(4000);   // cut at the bed
        along() translate([0, 0, -1]) linear_extrude(stub_len + 2)
            intersection() {
                hull() {
                    circle(d = b, $fn = bore_fn);
                    translate([0, -b / 2 * sqrt(2)]) square(0.02, center = true);
                }
                // flatten the point 1 mm above the round bore, inside the wall
                translate([-b, -b / 2 - 1]) square([2 * b, 2 * b]);
            }
    }
}

for (i = [0:len(clearances) - 1]) {
    c = clearances[i];
    // label tab just in front of the socket's footprint (1 mm overlap), clear of the prop
    ty = -R * sin(tilt) - tab_d / 2 + 1;
    translate([i * pitch, 0, 0]) {
        stub(c);
        translate([0, ty, 0]) linear_extrude(1.2)
            offset(r = 3, $fn = 32) square([tab_w - 6, tab_d - 6], center = true);
        translate([0, ty, 1.2]) linear_extrude(0.8)
            if (use_font) text(str("+", c), size = 3.5, halign = "center", valign = "center");
            else stroke_text(str("+", c), 3.5);
    }
}
"#;

/// Fit test sockets angled like the dome hubs' sockets.
pub fn dome_coupon_scad(pipe_name: &str, p: &FittingParams, tilt_deg: f64) -> String {
    if let Some((w, n)) = p.rect {
        return SQ_COUPON
            .replace("@STROKE@", STROKE_FONT)
            .replace("@NAME@", pipe_name)
            .replace("@VER@", env!("CARGO_PKG_VERSION"))
            .replace("@W@", &format!("{w:.3}"))
            .replace("@H@", &format!("{n:.3}"))
            .replace("@FLAT@", if p.rect_slope_flat { "true" } else { "false" })
            .replace("@WALL@", &format!("{:.2}", p.wall))
            .replace("@TILT@", &format!("{:.1}", tilt_deg));
    }
    DOME_COUPON
        .replace("@STROKE@", STROKE_FONT)
        .replace("@NAME@", pipe_name)
        .replace("@VER@", env!("CARGO_PKG_VERSION"))
        .replace("@OD@", &format!("{:.3}", p.pipe_od))
        .replace("@FN@", &p.bore_fn.to_string())
        .replace("@WALL@", &format!("{:.2}", p.wall))
        .replace("@TILT@", &format!("{:.1}", tilt_deg))
}

const STROKE_FONT: &str = r#"use_font = true;        // false: plain stroke numbers that need no font (as on the web)

// stroke numbers: segments in a 1 x 1.6 cell
glyphs = [
    ["0", [[[0,0],[1,0]], [[1,0],[1,1.6]], [[1,1.6],[0,1.6]], [[0,1.6],[0,0]]]],
    ["1", [[[0.5,0],[0.5,1.6]], [[0.5,1.6],[0.2,1.3]]]],
    ["2", [[[0,1.6],[1,1.6]], [[1,1.6],[1,0.8]], [[1,0.8],[0,0.8]], [[0,0.8],[0,0]], [[0,0],[1,0]]]],
    ["3", [[[0,1.6],[1,1.6]], [[1,1.6],[1,0]], [[1,0],[0,0]], [[0,0.8],[1,0.8]]]],
    ["4", [[[0,1.6],[0,0.8]], [[0,0.8],[1,0.8]], [[1,1.6],[1,0]]]],
    ["5", [[[1,1.6],[0,1.6]], [[0,1.6],[0,0.8]], [[0,0.8],[1,0.8]], [[1,0.8],[1,0]], [[1,0],[0,0]]]],
    ["+", [[[0.1,0.8],[0.9,0.8]], [[0.5,0.4],[0.5,1.2]]]],
    [".", [[[0.25,0],[0.25,0.01]]]]
];
function glyph_segs(c) = [for (g = glyphs) if (g[0] == c) g[1]][0];
function glyph_adv(c) = c == "." ? 0.6 : 1.5;
function text_x(s, i) = i == 0 ? 0 : text_x(s, i - 1) + glyph_adv(s[i - 1]);
module stroke_text(s, size) {
    k = size / 1.6;
    w = 0.18 * size;
    total = text_x(s, len(s)) - 0.5;
    translate([-total * k / 2, -0.8 * k])
        for (i = [0:len(s) - 1]) translate([text_x(s, i) * k, 0])
            for (seg = glyph_segs(s[i])) hull() {
                translate(seg[0] * k) circle(d = w, $fn = 8);
                translate(seg[1] * k) circle(d = w, $fn = 8);
            }
}
"#;

const COUPON: &str = r#"// Fit test rings for @NAME@
// This file is yours to use, change, share and sell as you like.
// Generated by PyraJoint v@VER@. Each ring is a short socket tilted to the
// same lean as the corner's sockets (@LEAN@ deg from vertical), because a
// socket printed on a slope comes out a little tighter than a vertical one.
// Print, slide each onto the pipe and use the clearance of the one that fits
// best. Set lean = 0 for plain vertical rings.

pipe_od = @OD@;
bore_fn = @FN@;
wall = @WALL@;
lean = @LEAN@;          // socket angle from vertical, as in the corner
ring_len = 10;          // fit length kept on the shorter side of the socket
clearances = [0, 0.1, 0.2, 0.25, 0.3, 0.4, 0.5];

outer_d = pipe_od + 0.5 + 2 * wall;
outer_fn = round(((outer_d * PI) / 4) / 0.7) * 4;
R = outer_d / 2;
drop = R * sin(lean);                        // sink the tube so the bed cuts all the way across it
tube_h = ring_len + 2 * R * tan(lean);
foot_c = R * sin(lean) * sin(lean) / cos(lean);  // centre of the oval base, along y
foot_half = R / cos(lean);                   // half length of the oval base
tab_w = max(outer_d * 0.6, 15);              // wide enough for "+0.25"
tab_d = 8;
tab_round = 3;                               // corner radius of the label plate
tab_y = foot_c - foot_half - tab_d + 3.5;   // plate's front edge; it tucks 3.5 mm under the base
text_size = 3.5;
@STROKE@

module tab2d() hull() {
    translate([0, tab_y + tab_d / 2])
        offset(r = tab_round, $fn = 32)
            square([tab_w - 2 * tab_round, tab_d - 2 * tab_round], center = true);
    translate([0, foot_c]) circle(d = 0.5, $fn = 8);
}
pitch = max(outer_d, tab_w) + 4;

for (i = [0:len(clearances) - 1]) {
    c = clearances[i];
    translate([i * pitch, 0, 0]) {
        difference() {
            translate([0, 0, -drop]) rotate([-lean, 0, 0])
                cylinder(d = outer_d, h = tube_h, $fn = outer_fn);
            translate([0, 0, -drop]) rotate([-lean, 0, 0]) translate([0, 0, -10])
                cylinder(d = (pipe_od + c) / cos(180 / bore_fn), h = tube_h + 20, $fn = bore_fn);
            translate([-50, -50, -100]) cube([100, 200, 100]);   // flat oval base on the bed
        }
        // label tab: a plate with rounded corners, joined to the ring by a
        // wedge from the centre of its base (kept out of the bore)
        difference() {
            linear_extrude(1.2) tab2d();
            translate([0, 0, -drop]) rotate([-lean, 0, 0]) translate([0, 0, -10])
                cylinder(d = (pipe_od + c) / cos(180 / bore_fn), h = tube_h + 20, $fn = bore_fn);
        }
        translate([0, tab_y + tab_d / 2, 1.2])
            linear_extrude(0.8)
                if (use_font) text(str("+", c), size = text_size, halign = "center", valign = "center");
                else stroke_text(str("+", c), text_size);
    }
}
"#;

/// Angle of each corner socket from vertical when printed (the same for all
/// three; see c_lean in the corner .scad).
pub fn corner_lean(edge_angle_deg: f64, sides: u32) -> f64 {
    let a = corner_axes(edge_angle_deg, sides);
    let d1 = [a[1][0] - a[0][0], a[1][1] - a[0][1], a[1][2] - a[0][2]];
    let d2 = [a[2][0] - a[0][0], a[2][1] - a[0][1], a[2][2] - a[0][2]];
    let w = unit(cross(d1, d2));
    dot(w, a[0]).abs().acos().to_degrees()
}

pub fn coupon_scad(pipe_name: &str, p: &FittingParams, shape: &Shape) -> String {
    if p.rect.is_some() {
        // square test sockets lying flat, like the corners' base sockets
        let _ = shape;
        return dome_coupon_scad(pipe_name, p, 0.0);
    }
    COUPON
        .replace("@STROKE@", STROKE_FONT)
        .replace("@NAME@", pipe_name)
        .replace("@VER@", env!("CARGO_PKG_VERSION"))
        .replace("@OD@", &format!("{:.3}", p.pipe_od))
        .replace("@FN@", &p.bore_fn.to_string())
        .replace("@WALL@", &format!("{:.2}", p.wall))
        .replace(
            "@LEAN@",
            &format!("{:.1}", corner_lean(shape.edge_angle, shape.sides)),
        )
}

/// File-name friendly text: "3/4\" PVC" -> "3-4in-PVC".
pub fn slug(s: &str) -> String {
    let s = s.replace('"', "in").replace('/', "-");
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
            out.push(c);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Preset, Shape};

    #[test]
    fn stops_are_sane() {
        let p = FittingParams::new(26.67, 0.25);
        for preset in [Preset::EgyptianEdge, Preset::PhiEdge, Preset::GreatPyramid] {
            let sh = Shape::new(1828.8, preset.angle());
            let s = compute_stops(&sh, &p);
            // base pipes must clear each other
            assert!(s.corner_base > p.pipe_od / 2.0);
            // steeper pyramids push the top stop further out
            assert!(s.top > s.corner_base);
            eprintln!("{:?}: {:?}", preset, s);
        }
        let egy = compute_stops(&Shape::new(1000.0, Preset::EgyptianEdge.angle()), &p);
        let phi = compute_stops(&Shape::new(1000.0, Preset::PhiEdge.angle()), &p);
        assert!(phi.top > egy.top);
        // 2D bound: r / tan(half apex angle) is an upper limit for the top stop
        let sh = Shape::new(1000.0, Preset::EgyptianEdge.angle());
        let bound =
            (p.bore() / 2.0 + p.wall / 2.0) / (sh.apex_adjacent.to_radians() / 2.0).tan() + p.gap;
        assert!(egy.top <= bound + 0.1, "{} > {}", egy.top, bound);
    }

    #[test]
    fn corner_lean_matches_design() {
        // values reported in the corner .scad for the two original designs
        assert!((corner_lean(51.854, 4) - 45.4).abs() < 0.1);
        assert!((corner_lean(64.0864, 4) - 47.4).abs() < 0.1);
    }

    #[test]
    fn other_sides_stops() {
        let p = FittingParams::new(26.67, 0.25);
        // regular tetrahedron: every joint is three pipes 60 deg apart, so the
        // corner's base, corner's edge and the top all stop at the same place
        let t = Shape::with_sides(1000.0, Preset::Equilateral.angle(), 3);
        let s = compute_stops(&t, &p);
        assert!((s.corner_base - s.top).abs() < 0.1, "{s:?}");
        assert!((s.corner_edge - s.top).abs() < 0.1, "{s:?}");
        // 60 deg pipes need to stop much further out than 90 deg ones
        assert!(s.corner_base > 20.0);
        // more sockets at the top push them further out
        let five = compute_stops(
            &Shape::with_sides(1000.0, Preset::GreatPyramid.angle(), 5),
            &p,
        );
        let four = compute_stops(
            &Shape::with_sides(1000.0, Preset::GreatPyramid.angle(), 4),
            &p,
        );
        assert!(five.top > four.top);
    }

    #[test]
    fn slug_names() {
        assert_eq!(slug("3/4\" PVC"), "3-4in_PVC");
    }
}

const SQ_COUPON: &str = r#"// Fit test sockets for @NAME@
// This file is yours to use, change, share and sell as you like.
// Generated by PyraJoint v@VER@. Each is a short square socket printed like
// the dome hubs' sockets: angled @TILT@ deg up, gable roof, on a slanted prop.
// Slide each onto the wood and use the clearance of the one that fits best.
// Wood varies: measure yours and set strut_w / strut_h.

strut_w = @W@;      // wide side, mm
strut_h = @H@;      // narrow side, mm (= strut_w for square)
wide_out = @FLAT@;   // rectangular: wide side facing out of the dome (false = on edge)
wall = @WALL@;
tilt = @TILT@;          // socket angle above horizontal, as on the hubs
skirt_overhang = 45;  // the prop under each socket slopes this far from vertical (0 = straight down)
roof = true;
clearances = [0.1, 0.2, 0.3, 0.4, 0.5, 1.0];

sec_r = wide_out ? strut_h : strut_w;
sec_t = wide_out ? strut_w : strut_h;
stub_len = max(18, sec_r);
tab_w = 15;
tab_d = 8;
pitch = max(sec_t + 2 * wall + 2, tab_w) + 4;
@STROKE@

module prof(c, grow) offset(r = grow, $fn = 24) hull() {
    square([sec_r + c, sec_t + c], center = true);
    if (roof) translate([-(sec_r + c) / 2 - (sec_t + c) / 2, 0]) square(0.02, center = true);
}

// socket axis along +y, rising at tilt; its x (toward the dome's outside)
// points down on the bed
module along(c) translate([0, 0, ((sec_r + c) / 2 + wall) * cos(tilt) - 0.3])
    rotate([-(90 - tilt), 0, 0]) rotate([0, 0, 90]) children();

// A copy of the children moved straight down, or slid along (w, -1), until
// it is wholly below the bed. Hulled with the original and cut at the bed,
// this gives a clean flat bottom (no squashed slivers).
DROP = 250;           // more than any hub is tall
module down() translate([0, 0, -DROP]) children();
module slide(w) translate([w[0] * DROP, w[1] * DROP, -DROP]) children();

module prop_sq(c) translate([0, 0, 0.2]) linear_extrude(stub_len - 0.4) prof(c, wall - 0.2);

module stub(c) {
    difference() {
        union() {
            along(c) linear_extrude(stub_len) prof(c, wall);
            // the prop, from a copy 0.2 smaller so it shares no surface with the socket
            intersection() {
                hull() {
                    along(c) prop_sq(c);
                    down() along(c) prop_sq(c);
                }
                hull() {
                    along(c) prop_sq(c);
                    slide([0, -tan(skirt_overhang)]) along(c) prop_sq(c);
                }
            }
        }
        translate([-2000, -2000, -4000]) cube(4000);   // cut at the bed
        along(c) translate([0, 0, -1]) linear_extrude(stub_len + 2) prof(c, 0);
    }
}

for (i = [0:len(clearances) - 1]) {
    c = clearances[i];
    // label tab just in front of the socket's footprint (1 mm overlap), clear of the prop
    ty = -(((sec_r + c) / 2 + (roof ? (sec_t + c) / 2 : 0) + wall) * sin(tilt)) - tab_d / 2 + 1;
    translate([i * pitch, 0, 0]) {
        stub(c);
        translate([0, ty, 0]) linear_extrude(1.2)
            offset(r = 3, $fn = 32) square([tab_w - 6, tab_d - 6], center = true);
        translate([0, ty, 1.2]) linear_extrude(0.8)
            if (use_font) text(str("+", c), size = 3.5, halign = "center", valign = "center");
            else stroke_text(str("+", c), 3.5);
    }
}
"#;

#[cfg(test)]
mod square_wood_tests {
    use super::*;

    #[test]
    fn square_stops_beat_round_diagonal() {
        // 3/4" square in a 1V hub: tighter than treating it as round
        let d = crate::dome::build(1, crate::dome::Portion::ThreeQuarters, true, 2743.2).unwrap();
        let ax: Vec<V3> = d.hub_types[0].sockets.iter().map(|s| s.0).collect();
        let diag = (2.0f64).sqrt() * 19.05;
        let round = hub_stop(&ax, &FittingParams::new(diag, 0.25));
        let mut p = FittingParams::new(diag, 0.25);
        p.rect = Some((19.05, 19.05));
        let sq = hub_stop(&ax, &p);
        assert!(sq > 10.0 && sq < round, "square {sq} round {round}");
    }

    #[test]
    fn rectangular_on_edge_is_tighter_than_flat() {
        let d = crate::dome::build(1, crate::dome::Portion::ThreeQuarters, true, 2743.2).unwrap();
        let ax: Vec<V3> = d.hub_types[0].sockets.iter().map(|s| s.0).collect();
        let mut p = FittingParams::new(42.6, 0.25);
        p.rect = Some((38.1, 19.05));
        p.rect_slope_flat = true;
        let flat = hub_stop(&ax, &p);
        p.rect_slope_flat = false;
        let edge = hub_stop(&ax, &p);
        assert!(edge < flat, "edge {edge} flat {flat}");
    }

    #[test]
    fn prisms_apart_and_touching() {
        let sq = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        let x = [1.0, 0.0, 0.0];
        let y = [0.0, 1.0, 0.0];
        let z = [0.0, 0.0, 1.0];
        let a = prism(z, x, y, &sq, 0.0, 10.0);
        let mut b = prism(z, x, y, &sq, 0.0, 10.0);
        for p in b.pts.iter_mut() {
            p[0] += 5.0;
        }
        assert!((prism_gap(&a, &b) - 3.0).abs() < 1e-9);
        let c = prism(z, x, y, &sq, 5.0, 15.0);
        assert!(prism_gap(&a, &c) < 0.0);
    }

    #[test]
    fn pyramid_joints_rise_when_printed() {
        let shape = Shape::with_sides(1000.0, crate::AngleSpec::Edge(51.854), 4);
        let (ca, cr, ta, tr) = pyramid_sq_frames(&shape);
        // corner as it stands: base sockets flat, the edge socket rising;
        // top point up, sockets going down
        assert!(ca[0][2].abs() < 1e-9 && ca[1][2].abs() < 1e-9, "{ca:?}");
        assert!(ca[2][2] > 0.5, "{ca:?}");
        assert!(ta.iter().all(|a| a[2] < -0.5), "{ta:?}");
        // base pieces lie with a face on the floor: their face direction
        // is square to the axis, and the same at both base sockets
        for i in 0..2 {
            assert!(dot(perp(ca[i], cr[i]), ca[i]).abs() < 1e-9);
        }
        assert_eq!(cr.len(), 3);
        assert_eq!(tr.len(), 4);
    }
}
