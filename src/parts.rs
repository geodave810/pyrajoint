// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The printed parts as solids (mesh::Sdf), built the same way as the
//! .scad files (simple build), for STL files and the 3D fitting viewer.

use crate::mesh::{self, add, cross, dot, mul, norm, perp, sub, unit, Mesh, Sdf, V};
use crate::scad::{self, FittingParams, Stops};
use crate::viewer::{self, ViewMesh};
use crate::Shape;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// One part: a name for the file and the solid (or a ready mesh).
pub struct Part {
    pub name: String,
    pub solid: Option<Sdf>,
    pub mesh: Option<Mesh>,
}

impl Part {
    fn solid(name: String, s: Sdf) -> Part {
        Part {
            name,
            solid: Some(s),
            mesh: None,
        }
    }

    /// Mesh with cells of h mm (ready meshes are returned as they are).
    pub fn to_mesh(&self, h: f64) -> Mesh {
        if let Some(m) = &self.mesh {
            return m.clone();
        }
        match &self.solid {
            Some(s) => mesh::mesh(s, h),
            None => Mesh::default(),
        }
    }

    /// Mesh ready to print: fine cells, points on the true surface, then
    /// simplified to within 0.02 mm, which keeps the files small.
    pub fn print_mesh(&self) -> Mesh {
        if let Some(m) = &self.mesh {
            return m.clone();
        }
        match &self.solid {
            Some(s) => mesh::mesh_fine(s, self.print_cell(), 0.02),
            None => Mesh::default(),
        }
    }

    /// The print mesh as a job done a step at a time (for the web page).
    pub fn print_job(&self) -> mesh::Job {
        match (&self.mesh, &self.solid) {
            (Some(m), _) => mesh::Job::ready(m.clone()),
            (None, Some(s)) => mesh::Job::new(s.clone(), self.print_cell(), 0.02),
            _ => mesh::Job::ready(Mesh::default()),
        }
    }

    /// Mesh for the 3D view, 2^depth cells along the longest side: 6 is
    /// quick, 8 fine. Given up once `wanted` turns false.
    pub fn view_job(&self, depth: u32, wanted: Arc<AtomicBool>) -> ViewJob {
        match (&self.mesh, &self.solid) {
            (Some(m), _) => ViewJob::Ready(ViewMesh::flat(m)),
            (None, Some(s)) => ViewJob::Work(Box::new(viewer::Job::new(s, depth, wanted))),
            _ => ViewJob::Ready(ViewMesh::default()),
        }
    }

    /// A cell size that keeps the part smooth enough to print without
    /// making huge files: about 1/160 of its size, 0.3-0.8 mm.
    pub fn print_cell(&self) -> f64 {
        match &self.solid {
            Some(s) => {
                let (lo, hi) = s.bbox();
                let size = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]);
                (size / 160.0).clamp(0.3, 0.8)
            }
            None => 1.0,
        }
    }
}

/// A mesh for the 3D view, ready or still to be made.
pub enum ViewJob {
    Ready(ViewMesh),
    Work(Box<viewer::Job>),
}

impl ViewJob {
    /// All of it, on all the processor's cores; None if given up.
    pub fn run(self) -> Option<ViewMesh> {
        match self {
            ViewJob::Ready(m) => Some(m),
            ViewJob::Work(j) => j.run(),
        }
    }

    /// A small piece of it (for the web); the mesh once it is finished.
    pub fn step(&mut self) -> Option<ViewMesh> {
        match self {
            ViewJob::Ready(m) => Some(std::mem::take(m)),
            ViewJob::Work(j) => j.step(),
        }
    }

    /// Rough progress, 0 to 1.
    pub fn progress(&self) -> f32 {
        match self {
            ViewJob::Ready(_) => 1.0,
            ViewJob::Work(j) => j.progress(),
        }
    }
}

fn rot_to_z(up: V) -> [[f64; 3]; 3] {
    // rotation taking unit vector up onto +z
    let z = [0.0, 0.0, 1.0];
    let k = cross(up, z);
    let s = norm(k);
    let c = dot(up, z);
    if s < 1e-12 {
        return if c > 0.0 {
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        } else {
            [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]]
        };
    }
    let k = mul(k, 1.0 / s);
    let t = 1.0 - c;
    let (x, y, zz) = (k[0], k[1], k[2]);
    [
        [t * x * x + c, t * x * y - s * zz, t * x * zz + s * y],
        [t * x * y + s * zz, t * y * y + c, t * y * zz - s * x],
        [t * x * zz - s * y, t * y * zz + s * x, t * zz * zz + c],
    ]
}

fn apply(m: &[[f64; 3]; 3], v: V) -> V {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

// ------------------------------------------------------------ simple build

/// Lowest point of the ridge where two outer pipes meet (fin_low in the .scad).
fn fin_low(ai: V, aj: V, up: V, r_out: f64) -> V {
    let sphi = norm(sub(ai, aj)) / 2.0;
    let b = unit(add(ai, aj));
    let w = unit(sub(ai, aj));
    let c = cross(b, w);
    let a = r_out / sphi;
    let bb = r_out;
    let (bu, cu) = (dot(b, up), dot(c, up));
    let m = (a * a * bu * bu + bb * bb * cu * cu).sqrt();
    mul(add(mul(b, a * a * bu), mul(c, bb * bb * cu)), -1.0 / m)
}

fn outside_pipe(p: V, a: V, d: f64) -> bool {
    let t = dot(p, a);
    if t <= 0.0 {
        norm(p) >= d / 2.0 + 0.2
    } else {
        norm(sub(p, mul(a, t))) >= d / 2.0 + 0.2
    }
}

/// Point in the middle of the socket wall at height z0 above the bed,
/// nearest (across the bed) to p (wall_point in the .scad).
fn wall_point(a: V, up: V, hb: f64, z0: f64, p: V, p_: &FittingParams) -> V {
    let u = perp(a, up);
    let w = cross(a, u);
    let rho = p_.outer_d() / 2.0 - p_.wall / 2.0;
    let au = dot(a, up);
    let mut best = (f64::MAX, [0.0; 3]);
    for k in 0..72 {
        let ang = (k as f64 * 5.0).to_radians();
        let d = add(mul(u, ang.cos()), mul(w, ang.sin()));
        let t = (z0 - hb - rho * dot(d, up)) / au;
        let q = add(mul(a, t), mul(d, rho));
        let v = sub(q, p);
        let dist = norm(sub(v, mul(up, dot(v, up))));
        if dist < best.0 {
            best = (dist, q);
        }
    }
    best.1
}

/// Fins in joint coordinates (joint centre at the origin, up = print up).
fn fins(axes: &[V], up: V, hb: f64, p: &FittingParams) -> Vec<(V, V, V)> {
    let fin_d = p.support_w / 22.5f64.to_radians().cos();
    let r_out = p.outer_d() / 2.0;
    let z0 = fin_d / 4.0;
    let n = axes.len();
    let mut out = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            let (ai, aj) = (axes[i], axes[j]);
            if !(dot(ai, up) < -0.05 && dot(aj, up) < -0.05) {
                continue;
            }
            let pt = fin_low(ai, aj, up, r_out);
            let h = dot(pt, up) + hb;
            let clear = (0..n)
                .filter(|&k| k != i && k != j)
                .all(|k| outside_pipe(pt, axes[k], p.outer_d()));
            if !(clear && h > 1.5 * fin_d) {
                continue;
            }
            let ei = wall_point(ai, up, hb, z0, pt, p);
            let ej = wall_point(aj, up, hb, z0, pt, p);
            let nrm = cross(sub(ei, pt), sub(ej, pt));
            let lean = (dot(nrm, up).abs() / norm(nrm).max(1e-9))
                .min(1.0)
                .asin()
                .to_degrees();
            if lean <= p.relief_overhang {
                out.push((pt, ei, ej));
            }
        }
    }
    out
}

fn ridge(c: V, a: V, x: V, stop: f64, p: &FittingParams) -> Sdf {
    let reach = (p.ridge_len / 2.0) * (1.0 - (p.clearance / 2.0) / (p.ridge_h / 2.0));
    Sdf::Ridge {
        o: c,
        a,
        x,
        y: cross(a, x),
        rho0: p.bore() / 2.0,
        hw: p.ridge_h / 2.0,
        hl: p.ridge_len / 2.0,
        tc: stop - reach,
        half_arc: (p.ridge_arc / 2.0).to_radians(),
    }
}

/// Screw hole from the axis of a round socket along a (from c) out through
/// its wall on the side facing u, halfway along the pipe in it.
fn pipe_screw(c: V, a: V, u: V, stop: f64, p: &FittingParams) -> Option<Sdf> {
    (p.screw_d > 0.0).then(|| Sdf::Cyl {
        o: add(c, mul(a, stop + p.socket_depth / 2.0)),
        a: unit(u),
        r: p.screw_d / 2.0,
        t0: 0.0,
        t1: p.outer_d(),
    })
}

/// A joint printed with its centre hb above the bed, sockets along axes
/// (print coordinates, +z up), cut flush at the bed.
fn simple_joint(
    axes: &[V],
    stops: &[f64],
    lens: &[f64],
    hb: f64,
    p: &FittingParams,
    with_fins: bool,
) -> Sdf {
    let c = [0.0, 0.0, hb];
    let r_out = p.outer_d() / 2.0;
    let r_in = p.bore() / 2.0;
    let mut outer = vec![Sdf::Sphere { c, r: r_out }];
    for (a, l) in axes.iter().zip(lens) {
        outer.push(Sdf::Cyl {
            o: c,
            a: *a,
            r: r_out,
            t0: 0.0,
            t1: *l,
        });
    }
    if with_fins {
        for (pt, ei, ej) in fins(axes, [0.0, 0.0, 1.0], hb, p) {
            outer.push(Sdf::TriCapsule {
                a: add(pt, c),
                b: add(ei, c),
                c: add(ej, c),
                r: p.support_w / 2.0,
            });
        }
    }
    let bore = |i: usize| Sdf::Cyl {
        o: c,
        a: axes[i],
        r: r_in,
        t0: -0.01,
        t1: lens[i] + 1.0,
    };
    let mut inner = vec![Sdf::Sphere { c, r: r_in }];
    for i in 0..axes.len() {
        inner.push(bore(i));
    }
    for (a, stop) in axes.iter().zip(stops) {
        // on the side that is up when printed, across from the stop ridge
        let x = if a[2].abs() > 0.999 {
            perp(*a, [1.0, 0.0, 0.0])
        } else {
            perp(*a, [0.0, 0.0, -1.0])
        };
        inner.extend(pipe_screw(c, *a, mul(x, -1.0), *stop, p));
    }
    let mut parts = vec![Sdf::diff(Sdf::union(outer), Sdf::union(inner))];
    for i in 0..axes.len() {
        let a = axes[i];
        let x = if a[2].abs() > 0.999 {
            perp(a, [1.0, 0.0, 0.0])
        } else {
            perp(a, [0.0, 0.0, -1.0])
        };
        let others: Vec<Sdf> = (0..axes.len()).filter(|&j| j != i).map(bore).collect();
        parts.push(Sdf::diff(ridge(c, a, x, stops[i], p), Sdf::union(others)));
    }
    Sdf::Inter(vec![Sdf::union(parts), Sdf::Above { z: 0.0 }])
}

/// Sockets: those pointing down reach the bed socket_depth past their stop
/// and run on past it to be cut flush; the others point up, stop + depth long.
fn generic_joint(axes: &[V], stop: f64, p: &FittingParams) -> Sdf {
    let r_out = p.outer_d() / 2.0;
    let hb = axes
        .iter()
        .filter(|a| a[2] < -0.05)
        .map(|a| (stop + p.socket_depth) * -a[2])
        .fold(0.0, f64::max);
    let lens: Vec<f64> = axes
        .iter()
        .map(|a| {
            if a[2] < -0.05 {
                (hb + r_out) / -a[2] + 2.0
            } else {
                stop + p.socket_depth
            }
        })
        .collect();
    let stops = vec![stop; axes.len()];
    simple_joint(axes, &stops, &lens, hb, p, p.fins)
}

/// Pyramid corner, printed outside up (simple build).
pub fn pyramid_corner(shape: &Shape, p: &FittingParams, st: &Stops) -> Sdf {
    let c_axes = scad::corner_axes(shape.edge_angle, shape.sides);
    let stops = [st.corner_base, st.corner_base, st.corner_edge];
    let arm = stops.iter().cloned().fold(0.0, f64::max) + p.socket_depth;
    let w0 = unit(cross(sub(c_axes[1], c_axes[0]), sub(c_axes[2], c_axes[0])));
    let w = if dot(w0, c_axes[0]) < 0.0 {
        mul(w0, -1.0)
    } else {
        w0
    };
    let up = mul(w, -1.0);
    let lean = dot(w, c_axes[0]).clamp(-1.0, 1.0).acos();
    let r = rot_to_z(up);
    let axes: Vec<V> = c_axes.iter().map(|a| apply(&r, *a)).collect();
    let hb = arm * lean.cos();
    let len = arm + p.outer_d() / 2.0 * lean.tan() + 2.0;
    simple_joint(&axes, &stops, &[len; 3], hb, p, p.fins)
}

/// Pyramid top, standing on its socket mouths (simple build).
pub fn pyramid_top(shape: &Shape, p: &FittingParams, st: &Stops) -> Sdf {
    let e = shape.edge_angle.to_radians();
    let axes = scad::top_axes(shape.edge_angle, shape.sides);
    let hb = (st.top + p.socket_depth) * e.sin();
    let len = (hb + p.outer_d() / 2.0 * e.cos()) / e.sin() + 1.0;
    let n = axes.len();
    simple_joint(&axes, &vec![st.top; n], &vec![len; n], hb, p, p.fins)
}

// ------------------------------------------------------------ fit rings

/// Stroke font: each character as line segments in a 0..1 x 0..1.6 cell.
fn glyph(ch: char) -> Vec<[[f64; 2]; 2]> {
    let (l, r, b, m, t) = (0.0, 1.0, 0.0, 0.8, 1.6);
    match ch {
        '0' => vec![
            [[l, b], [r, b]],
            [[r, b], [r, t]],
            [[r, t], [l, t]],
            [[l, t], [l, b]],
        ],
        '1' => vec![[[0.5, b], [0.5, t]], [[0.5, t], [0.2, 1.3]]],
        '2' => vec![
            [[l, t], [r, t]],
            [[r, t], [r, m]],
            [[r, m], [l, m]],
            [[l, m], [l, b]],
            [[l, b], [r, b]],
        ],
        '3' => vec![
            [[l, t], [r, t]],
            [[r, t], [r, b]],
            [[r, b], [l, b]],
            [[l, m], [r, m]],
        ],
        '4' => vec![[[l, t], [l, m]], [[l, m], [r, m]], [[r, t], [r, b]]],
        '5' => vec![
            [[r, t], [l, t]],
            [[l, t], [l, m]],
            [[l, m], [r, m]],
            [[r, m], [r, b]],
            [[r, b], [l, b]],
        ],
        '6' => vec![
            [[r, t], [l, t]],
            [[l, t], [l, b]],
            [[l, b], [r, b]],
            [[r, b], [r, m]],
            [[r, m], [l, m]],
        ],
        '7' => vec![[[l, t], [r, t]], [[r, t], [0.4, b]]],
        '8' => vec![
            [[l, b], [r, b]],
            [[r, b], [r, t]],
            [[r, t], [l, t]],
            [[l, t], [l, b]],
            [[l, m], [r, m]],
        ],
        '9' => vec![
            [[r, m], [l, m]],
            [[l, m], [l, t]],
            [[l, t], [r, t]],
            [[r, t], [r, b]],
            [[r, b], [l, b]],
        ],
        '+' => vec![[[0.1, m], [0.9, m]], [[0.5, 0.4], [0.5, 1.2]]],
        '.' => vec![[[0.5, b], [0.5, b + 0.01]]],
        _ => Vec::new(),
    }
}

/// Raised text, centred at (x, y), letters `size` tall, from z0 up by `h`.
fn text(s: &str, x: f64, y: f64, size: f64, z0: f64, h: f64) -> Vec<Sdf> {
    let k = size / 1.6;
    let stroke = 0.12 * size;
    let adv: Vec<f64> = s
        .chars()
        .map(|ch| if ch == '.' { 0.6 } else { 1.5 })
        .collect();
    let width: f64 = adv.iter().sum::<f64>() - 0.5;
    let mut cx = x - width * k / 2.0;
    let mut out = Vec::new();
    for (ch, a) in s.chars().zip(adv) {
        let off = if ch == '.' { -0.25 } else { 0.0 };
        for [p, q] in glyph(ch) {
            let pa = [cx + (p[0] + off) * k, y + (p[1] - 0.8) * k, z0 + h / 2.0];
            let pb = [cx + (q[0] + off) * k, y + (q[1] - 0.8) * k, z0 + h / 2.0];
            out.push(Sdf::Inter(vec![
                Sdf::Capsule {
                    a: pa,
                    b: pb,
                    r: stroke.max(h / 2.0),
                },
                Sdf::Above { z: z0 },
                Sdf::diff(Sdf::Above { z: -1e3 }, Sdf::Above { z: z0 + h }),
            ]));
        }
        cx += a * k;
    }
    out
}

/// Fit-test rings (fit_rings .scad), tilted `lean_deg` from vertical.
pub fn fit_rings(p: &FittingParams, lean_deg: f64) -> Sdf {
    let lean = lean_deg.to_radians();
    let outer_d = p.pipe_od + 0.5 + 2.0 * p.wall;
    let r_out = outer_d / 2.0;
    let drop = r_out * lean.sin();
    let ring_len = 10.0;
    let tube_h = ring_len + 2.0 * r_out * lean.tan();
    let foot_c = r_out * lean.sin() * lean.sin() / lean.cos();
    let foot_half = r_out / lean.cos();
    let tab_w = (outer_d * 0.6).max(15.0);
    let tab_d = 8.0;
    let tab_round = 3.0;
    let tab_y = foot_c - foot_half - tab_d + 3.5;
    let pitch = outer_d.max(tab_w) + 4.0;
    let a = [0.0, lean.sin(), lean.cos()];
    let clearances = [0.0, 0.1, 0.2, 0.25, 0.3, 0.4, 0.5];
    let mut all = Vec::new();
    for (i, c) in clearances.iter().enumerate() {
        let x = i as f64 * pitch;
        let o = [x, 0.0, -drop];
        let bore = Sdf::Cyl {
            o,
            a,
            r: (p.pipe_od + c) / 2.0,
            t0: -10.0,
            t1: tube_h + 10.0,
        };
        let tube = Sdf::Cyl {
            o,
            a,
            r: r_out,
            t0: 0.0,
            t1: tube_h,
        };
        // label plate: hull of a rounded rectangle and a point under the ring
        let mut pts = Vec::new();
        let (cx, cy) = (x, tab_y + tab_d / 2.0);
        let (hx, hy) = (tab_w / 2.0 - tab_round, tab_d / 2.0 - tab_round);
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            for k in 0..=8 {
                let ang = (k as f64 * 11.25).to_radians();
                let (dx, dy) = (ang.cos() * sx, ang.sin() * sy);
                for z in [0.0, 1.2] {
                    pts.push([
                        cx + sx * hx + tab_round * dx,
                        cy + sy * hy + tab_round * dy,
                        z,
                    ]);
                }
            }
        }
        for z in [0.0, 1.2] {
            pts.push([x - 0.25, foot_c, z]);
            pts.push([x + 0.25, foot_c, z]);
        }
        let plate = Sdf::hull(&pts);
        let label = format!(
            "+{}",
            if *c == 0.0 {
                "0".to_string()
            } else {
                let s = format!("{c}");
                s
            }
        );
        let mut ring = vec![Sdf::diff(Sdf::union(vec![tube, plate]), bore)];
        ring.extend(text(&label, cx, cy, 3.5, 1.2, 0.8));
        all.push(Sdf::union(ring));
    }
    Sdf::Inter(vec![Sdf::union(all), Sdf::Above { z: 0.0 }])
}

// ------------------------------------------------------------ dome hub

/// A dome hub printed outside face down, with skirts and teardrop bores
/// (the hub .scad).
pub fn dome_hub(sockets: &[V], stop: f64, p: &FittingParams) -> Sdf {
    let r_out = p.outer_d() / 2.0;
    let r_in = p.bore() / 2.0;
    let c = [0.0, 0.0, r_out];
    let len = stop + p.socket_depth;
    let tip_r = (p.bore() + 2.0) / 2.0;
    // n points round the lower half (or all round) of a circle about axis a
    let ring = |a: V, t: f64, r: f64, n: usize, turn: f64| -> Vec<V> {
        let u = perp(a, [0.0, 0.0, -1.0]);
        let w = cross(a, u);
        (0..=n)
            .map(|k| {
                let ang = turn * std::f64::consts::PI * (k as f64 / n as f64 - 0.5);
                add(
                    add(c, mul(a, t)),
                    add(mul(u, r * ang.cos()), mul(w, r * ang.sin())),
                )
            })
            .collect()
    };
    let bed = -0.5;
    let down = |pts: &[V]| -> Vec<V> { pts.iter().map(|q| [q[0], q[1], bed]).collect() };
    // slid down onto the bed at 45 degrees along (d, -1)
    let slid = |pts: &[V], d: [f64; 2]| -> Vec<V> {
        pts.iter()
            .map(|q| {
                let s = q[2] - bed;
                [q[0] + d[0] * s, q[1] + d[1] * s, bed]
            })
            .collect()
    };
    let both = |a: &[V], b: Vec<V>| Sdf::hull(&[a, &b[..]].concat());
    // socket a as a full teardrop, grown by g[0] at t0 to g[1] at t1
    let drop = |a: V, g: [f64; 2], t0: f64, t1: f64| {
        let x = perp(a, [0.0, 0.0, 1.0]);
        Sdf::Drop {
            o: c,
            a,
            x,
            y: cross(a, x),
            r: r_in,
            tip: scad::TD_TIP,
            d: p.td_dist(),
            g,
            t0,
            t1,
        }
    };
    let mut body = vec![Sdf::Sphere { c, r: r_out }];
    // the core: hull of the stubs out to the pipe stop, a little smaller
    // than the sockets so it shares no surface with them (as in the .scad)
    // (its support is less visible and drawn with fewer facets)
    let stubs = |n: usize| -> Vec<V> {
        let mut pts = Vec::new();
        for a in sockets {
            for t in [0.0, stop] {
                pts.extend(ring(*a, t, r_out - 0.3, n, 2.0));
                if p.td_full {
                    // and the teardrop's tip
                    let m = add(mul(perp(*a, [0.0, 0.0, 1.0]), p.td_dist()), mul(*a, t));
                    let tip = ring(*a, 0.0, scad::TD_TIP + p.wall - 0.3, n / 4, 2.0);
                    pts.extend(tip.iter().map(|q| add(*q, m)));
                }
            }
        }
        pts
    };
    body.push(Sdf::hull(&stubs(96)));
    let core = stubs(24);
    // and its slanted support, from 12 sides
    let core_down = both(&core, down(&core));
    for k in 0..12 {
        let ang = (k as f64 * 30.0).to_radians();
        body.push(Sdf::Inter(vec![
            core_down.clone(),
            both(&core, slid(&core, [-ang.cos(), -ang.sin()])),
        ]));
    }
    for a in sockets {
        if p.td_full {
            let m = len - p.wall;
            body.push(drop(*a, [p.wall; 2], 0.0, m));
            body.push(drop(*a, [p.wall, 1.0], m - 0.001, len));
            continue;
        }
        body.push(Sdf::Cyl {
            o: c,
            a: *a,
            r: r_out,
            t0: 0.0,
            t1: len - p.wall,
        });
        body.push(Sdf::Cone {
            o: c,
            a: *a,
            r0: r_out,
            r1: tip_r,
            t0: len - p.wall - 0.001,
            t1: len,
        });
    }
    // the hub's own support, straight down
    body.push(Sdf::Cyl {
        o: c,
        a: [0.0, 0.0, -1.0],
        r: r_out,
        t0: 0.0,
        t1: r_out + 1.0,
    });
    // each socket's slanted support: its lower half slid down and in, kept
    // over its own footprint. Cut off level with the socket's axis, where its
    // sides touch the socket, so that the two never lie on top of each other.
    for a in sockets {
        let u = perp(*a, [0.0, 0.0, -1.0]);
        let mut pts = ring(*a, 0.0, r_out, 36, 1.0);
        pts.extend(ring(*a, len - p.wall, r_out, 36, 1.0));
        pts.extend(ring(*a, len, tip_r, 36, 1.0));
        let h = (a[0] * a[0] + a[1] * a[1]).sqrt().max(1e-9);
        body.push(Sdf::Inter(vec![
            both(&pts, down(&pts)),
            both(&pts, slid(&pts, [-a[0] / h, -a[1] / h])),
            Sdf::Convex {
                planes: vec![(mul(u, -1.0), -dot(u, c))],
                lo: [-1e6; 3],
                hi: [1e6; 3],
            },
        ]));
    }
    let bore = |i: usize| {
        let a = sockets[i];
        if p.td_full {
            return drop(a, [0.0; 2], -0.01, len + 1.0);
        }
        let x = perp(a, [0.0, 0.0, 1.0]);
        // the pointed roof stops short of the mouth, so its lip is a full ring
        Sdf::union(vec![
            Sdf::Teardrop {
                o: c,
                a,
                x,
                y: cross(a, x),
                r: r_in,
                cap: 1.0,
                t0: -0.01,
                t1: len - p.wall,
            },
            Sdf::Cyl {
                o: c,
                a,
                r: r_in,
                t0: -0.01,
                t1: len + 1.0,
            },
        ])
    };
    let mut bores: Vec<Sdf> = (0..sockets.len()).map(bore).collect();
    // the middle: a ball the bores run into smoothly, so that no spike is
    // left between their starting faces, with the same 45 degree roof
    let r_mid = r_in + 0.1;
    let side = r_mid / 2f64.sqrt();
    let top = (r_mid + 1.0).min(2.0 * side);
    let ball = Sdf::Sphere { c, r: r_mid };
    let roof = |top: f64| Sdf::Cone {
        o: c,
        a: [0.0, 0.0, 1.0],
        r0: side,
        r1: 2.0 * side - top,
        t0: side,
        t1: top,
    };
    if p.td_full {
        // to a point, but no higher than the sockets' own tips there
        let high = p.td_dist() + scad::TD_TIP;
        let peak = sockets
            .iter()
            .map(|a| high * (a[0] * a[0] + a[1] * a[1]).sqrt())
            .fold(2.0 * side, f64::min);
        bores.push(Sdf::Inter(vec![
            Sdf::union(vec![ball, roof(2.0 * side)]),
            Sdf::Cone {
                o: c,
                a: [0.0, 0.0, 1.0],
                r0: peak + 1000.0,
                r1: 0.0,
                t0: -1000.0,
                t1: peak,
            },
        ]));
    } else {
        bores.push(ball);
        bores.push(roof(top));
    }
    for a in sockets {
        // 45 degrees to the side of straight up, where the wall is against
        // the pipe (under a teardrop's point there is a gap)
        let u = perp(*a, [0.0, 0.0, 1.0]);
        bores.extend(pipe_screw(c, *a, add(u, cross(*a, u)), stop, p));
    }
    let mut parts = vec![Sdf::diff(Sdf::union(body), Sdf::union(bores))];
    for i in 0..sockets.len() {
        let a = sockets[i];
        let others: Vec<Sdf> = (0..sockets.len()).filter(|&j| j != i).map(bore).collect();
        parts.push(Sdf::diff(
            ridge(c, a, perp(a, [0.0, 0.0, -1.0]), stop, p),
            Sdf::union(others),
        ));
    }
    Sdf::Inter(vec![Sdf::union(parts), Sdf::Above { z: 0.0 }])
}

/// A convex outline (anticlockwise) moved in by `d` on every side.
fn shrink(ol: &[[f64; 2]], d: f64) -> Vec<[f64; 2]> {
    let n = ol.len();
    // each edge's line moved in: a point on it and its direction
    let lines: Vec<([f64; 2], [f64; 2])> = (0..n)
        .map(|k| {
            let (p0, p1) = (ol[k], ol[(k + 1) % n]);
            let (dx, dy) = (p1[0] - p0[0], p1[1] - p0[1]);
            let l = (dx * dx + dy * dy).sqrt().max(1e-12);
            let (ex, ey) = (dx / l, dy / l);
            ([p0[0] - ey * d, p0[1] + ex * d], [ex, ey])
        })
        .collect();
    (0..n)
        .map(|k| {
            let (a, da) = lines[(k + n - 1) % n];
            let (b, db) = lines[k];
            let den = da[0] * db[1] - da[1] * db[0];
            if den.abs() < 1e-12 {
                return b;
            }
            let t = ((b[0] - a[0]) * db[1] - (b[1] - a[1]) * db[0]) / den;
            [a[0] + da[0] * t, a[1] + da[1] * t]
        })
        .collect()
}

/// A convex outline cut to n . p <= d.
fn clip(ol: &[[f64; 2]], n: [f64; 2], d: f64) -> Vec<[f64; 2]> {
    let over = |p: [f64; 2]| n[0] * p[0] + n[1] * p[1] - d;
    let mut out = Vec::new();
    for (i, &p) in ol.iter().enumerate() {
        let q = ol[(i + 1) % ol.len()];
        let (a, b) = (over(p), over(q));
        if a <= 0.0 {
            out.push(p);
        }
        if (a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0) {
            let t = a / (a - b);
            out.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
        }
    }
    out
}

/// How far a square hub's centre is above the bed.
fn hub_height(
    axes: &[V],
    refs: &[V],
    flat: &[bool],
    stop: f64,
    p: &FittingParams,
    how: scad::SqPrint,
) -> f64 {
    let len = stop + p.socket_depth;
    let secs: Vec<(f64, f64)> = flat
        .iter()
        .map(|fl| {
            let (_, _, bx, by) = scad::sq_section(p, *fl);
            (bx, by)
        })
        .collect();
    let frames: Vec<(V, V, V)> = axes
        .iter()
        .zip(refs)
        .map(|(a, r)| {
            let (o, y) = scad::sq_frame(*a, *r);
            (*a, o, y)
        })
        .collect();
    let corners_of = |i: usize| {
        let (x, y) = (secs[i].0 / 2.0, secs[i].1 / 2.0);
        [(-x, -y), (x, -y), (x, y), (-x, y)]
    };
    // the bed, under the lowest socket corner (sunk 0.3 like the .scad), or
    // for flush joints where every socket is socket_depth deep on its axis
    // and at least 60% of that on its inner side, the shortest
    let zb = if how.flush {
        frames
            .iter()
            .enumerate()
            .map(|(i, (a, o, y))| {
                let inner = corners_of(i)
                    .iter()
                    .map(|(cx, cy)| cx * o[2] + cy * y[2])
                    .fold(f64::MAX, f64::min);
                (a[2] * len).min(a[2] * (stop + 0.6 * p.socket_depth) + inner)
            })
            .fold(f64::MAX, f64::min)
    } else {
        // (a pyramid corner stands on its two flat sockets; the bed trims
        // the rising one's root, which can reach lower)
        frames
            .iter()
            .zip(&secs)
            .enumerate()
            .filter(|(i, _)| how.post.map_or(true, |(a, b, _)| *i == a || *i == b))
            .map(|(_, ((_, o, y), &(bx, by)))| {
                -((bx / 2.0 + p.wall) * o[2].abs() + (by / 2.0 + p.wall) * y[2].abs())
            })
            .fold(0.0, f64::min)
    };
    if how.flush {
        -zb
    } else {
        -zb - 0.3
    }
}

/// A hub of square wood sockets, built like SQ_HUB in the .scad files:
/// socket axes in the print frame (+z toward the inside), the wood face
/// each lines up with, blind sockets from `stop`, roofs, slanted props.
pub fn square_hub(
    axes: &[V],
    refs: &[V],
    flat: &[bool],
    stop: f64,
    p: &FittingParams,
    how: scad::SqPrint,
) -> Sdf {
    // each socket's bore across its x and its y (wood flat or on edge)
    let secs: Vec<(f64, f64)> = flat
        .iter()
        .map(|fl| {
            let (_, _, bx, by) = scad::sq_section(p, *fl);
            (bx, by)
        })
        .collect();
    let corners_of = |i: usize| {
        let (bx, by) = secs[i];
        [
            (-bx / 2.0, -by / 2.0),
            (bx / 2.0, -by / 2.0),
            (bx / 2.0, by / 2.0),
            (-bx / 2.0, by / 2.0),
        ]
    };
    let len = stop + p.socket_depth;
    let min_drop = axes.iter().map(|a| a[2].abs()).fold(1.0, f64::min).max(0.2);
    let arm_len = if how.flush {
        len + (secs.iter().map(|s| s.0 + s.1).fold(0.0, f64::max) + 2.0 * p.wall + 10.0) / min_drop
    } else {
        len
    };
    let frames: Vec<(V, V, V)> = axes
        .iter()
        .zip(refs)
        .map(|(a, r)| {
            let (o, y) = scad::sq_frame(*a, *r);
            (*a, o, y)
        })
        .collect();
    let outlines: Vec<Vec<[f64; 2]>> = frames
        .iter()
        .zip(&secs)
        .map(|((a, o, y), &(bx, by))| scad::sq_outline(*a, *o, *y, bx, by))
        .collect();
    let c = [0.0, 0.0, hub_height(axes, refs, flat, stop, p, how)];
    // outline i grown by r (round corners), at distance t along the axis
    let ring = |i: usize, r: f64, t: f64| -> Vec<V> {
        let (a, o, y) = frames[i];
        let mut pts = Vec::new();
        for q in &outlines[i] {
            for k in 0..24 {
                let ang = (k as f64 * 15.0).to_radians();
                let (x, yy) = (q[0] + r * ang.cos(), q[1] + r * ang.sin());
                pts.push(add(add(c, mul(a, t)), add(mul(o, x), mul(y, yy))));
            }
        }
        pts
    };
    // socket i's outside (inset shrinks it and stops it short of the mouth)
    let arm = |i: usize, length: f64, chamfer: bool, inset: f64| -> Vec<V> {
        let l = length - inset;
        let mut pts = ring(i, p.wall - inset, 0.0);
        if chamfer {
            pts.extend(ring(i, p.wall - inset, l - p.wall));
            pts.extend(ring(i, 1.0 - inset, l));
        } else {
            pts.extend(ring(i, p.wall - inset, l));
        }
        pts
    };
    let n = axes.len();
    // points round a ball (for the rounded point and corner post)
    let ball = |m: V, r: f64| -> Vec<V> {
        let mut pts = Vec::new();
        for i in 0..=12 {
            let th = std::f64::consts::PI * i as f64 / 12.0;
            for k in 0..24 {
                let ph = (k as f64 * 15.0).to_radians();
                pts.push([
                    m[0] + r * th.sin() * ph.cos(),
                    m[1] + r * th.sin() * ph.sin(),
                    m[2] + r * th.cos(),
                ]);
            }
        }
        pts
    };
    // a top printed point up: the fill runs only as far along the sockets
    // as their inner edges stay above the point where the sockets' inner
    // faces meet below the centre; with that point in the hull, the space
    // between the sockets comes to a point there at the sockets' own slope
    let d_in = secs[0].0 / 2.0 + p.wall - 0.5; // a top: its sockets are all alike
    let fill_to = if how.apex {
        let (se, ce) = (axes[0][2].abs(), frames[0].1[2].max(0.2));
        (d_in * se / ce - 0.5).clamp(0.5, stop)
    } else {
        stop
    };
    let core = |inset: f64| -> Vec<V> {
        let mut pts: Vec<V> = (0..n).flat_map(|i| arm(i, fill_to, false, inset)).collect();
        if how.apex {
            // a ball at the centre just touching the sockets' outer faces
            pts.extend(ball(c, secs[0].0 / 2.0 + p.wall - inset));
            pts.push([c[0], c[1], c[2] - d_in / frames[0].1[2].max(0.2)]);
        }
        if let Some((i, j, r)) = how.post {
            let w = {
                let s = add(axes[i], axes[j]);
                let h = (s[0] * s[0] + s[1] * s[1]).sqrt().max(1e-9);
                [-s[0] / h, -s[1] / h, 0.0]
            };
            let yi = frames[i].2;
            let nrm = if dot(yi, w) > 0.0 { yi } else { mul(yi, -1.0) };
            let k = (secs[i].1 / 2.0 + p.wall - r) / dot(w, nrm);
            let m = add(c, mul(w, k));
            for q in ball([m[0], m[1], c[2] + secs[i].0 / 2.0 + p.wall - r], r) {
                pts.push(q);
                pts.push([q[0], q[1], -1.0]);
            }
        }
        pts
    };
    // slanted prop: the points, and the same slid down onto the bed along
    // (w, -1), hulled; kept inside the points' own footprint
    let prop = |pts: &[V], w: [f64; 2]| -> Sdf {
        let bed = -0.5;
        let down: Vec<V> = pts.iter().map(|q| [q[0], q[1], bed]).collect();
        let slid: Vec<V> = pts
            .iter()
            .map(|q| {
                let s = q[2] - bed;
                [q[0] + w[0] * s, q[1] + w[1] * s, bed]
            })
            .collect();
        let a: Vec<V> = pts.iter().cloned().chain(down).collect();
        let b: Vec<V> = pts.iter().cloned().chain(slid).collect();
        Sdf::Inter(vec![Sdf::hull(&a), Sdf::hull(&b)])
    };
    let k = 45f64.to_radians().tan();
    // (the .scad insets these inner copies by 0.2 to 0.5 mm so that its STLs
    // have no slivers; here they line up exactly and need none)
    let core_sdf = Sdf::hull(&core(0.0));
    let mut body = vec![core_sdf];
    for i in 0..n {
        body.push(Sdf::hull(&arm(i, arm_len, !how.flush, 0.0)));
    }
    if how.props {
        let cp = core(0.0);
        for j in 0..12 {
            let ang = (j as f64 * 30.0).to_radians();
            body.push(prop(&cp, [-k * ang.cos(), -k * ang.sin()]));
        }
        for i in 0..n {
            let a = axes[i];
            let h = (a[0] * a[0] + a[1] * a[1]).sqrt();
            let d = if h < 1e-6 {
                [1.0, 0.0]
            } else {
                [a[0] / h, a[1] / h]
            };
            body.push(prop(&arm(i, len, true, 0.0), [-k * d[0], -k * d[1]]));
        }
    }
    // a corner: the flat sockets' channels cross under the rising one, and
    // their ridges have to open into it, or a little wedge between the three
    // is left hanging, starting in mid-air (see roof_drop in SQ_HUB)
    let rising = |i: usize| how.post.is_some_and(|(a, b, _)| i != a && i != b);
    let up2 = |i: usize| -> [f64; 2] {
        let (a, o, y) = frames[i];
        if a[2].abs() > 0.999 {
            return [0.0, 0.0];
        }
        let u = perp(a, [0.0, 0.0, 1.0]);
        [dot(u, o), dot(u, y)]
    };
    let roof_drop = if how.post.is_some() {
        let mut ridge = f64::MIN;
        let mut lift = 1000f64;
        for i in 0..n {
            let (a, u) = (axes[i], up2(i));
            if rising(i) {
                let half = u[0].abs() * secs[i].0 / 2.0 + u[1].abs() * secs[i].1 / 2.0;
                lift = lift.min(half / (a[0] * a[0] + a[1] * a[1]).sqrt().max(0.01));
            } else {
                let ol = shrink(&outlines[i], 2.0);
                ridge = ol
                    .iter()
                    .map(|q| q[0] * u[0] + q[1] * u[1])
                    .fold(ridge, f64::max);
            }
        }
        (ridge + 0.3 - lift).max(0.0)
    } else {
        0.0
    };
    let mut holes = Vec::new();
    // the bores and channels (kept under the peak for a top)
    let mut voids: Vec<Sdf> = Vec::new();
    let mut chans: Vec<Sdf> = Vec::new();
    let mut bore_hull: Vec<V> = Vec::new();
    for i in 0..n {
        let (a, o, y) = frames[i];
        // steeply down and solid: the bore runs on toward the centre and ends
        // in a vertical wall at the wood's innermost edge (see bore_sq)
        let steep = a[2] < -0.7 && !how.hollow;
        let mut pts = Vec::new();
        for t in [if steep { -1.0 } else { stop }, arm_len + 1.0] {
            for q in &outlines[i] {
                pts.push(add(add(c, mul(a, t)), add(mul(o, q[0]), mul(y, q[1]))));
            }
        }
        if steep {
            let h = (a[0] * a[0] + a[1] * a[1]).sqrt().max(1e-9);
            let u = [a[0] / h, a[1] / h, 0.0];
            let hc = corners_of(i)
                .iter()
                .map(|(cx, cy)| dot(add(mul(a, stop), add(mul(o, *cx), mul(y, *cy))), u))
                .fold(f64::MAX, f64::min);
            let side = [-u[1], u[0], 0.0];
            let mut slab = Vec::new();
            for d in [hc, hc + 2000.0] {
                for s2 in [-1000.0, 1000.0] {
                    for z in [-1000.0, 1000.0] {
                        slab.push(add(add(c, mul(u, d)), add(mul(side, s2), [0.0, 0.0, z])));
                    }
                }
            }
            voids.push(Sdf::Inter(vec![Sdf::hull(&pts), Sdf::hull(&slab)]));
        } else {
            voids.push(Sdf::hull(&pts));
        }
        if how.hollow {
            // the socket runs on to the centre as a channel `lip` smaller all
            // round (a top's: not on its outer side, which is a ceiling); the
            // 45 deg taper is the stop
            let lip = 2.0;
            let small = if how.apex {
                let (bx, by) = secs[i];
                let k = by / 2.0 - lip;
                clip(
                    &clip(&clip(&outlines[i], [0.0, 1.0], k), [0.0, -1.0], k),
                    [-1.0, 0.0],
                    bx / 2.0 - lip,
                )
            } else if rising(i) {
                // a corner's rising socket: flush on its ceiling side too
                let ol = shrink(&outlines[i], lip);
                let u = up2(i);
                let up = ol.iter().map(|q| [q[0] + u[0] * lip, q[1] + u[1] * lip]);
                ol.iter().cloned().chain(up).collect()
            } else {
                // the roof lowered by roof_drop
                let ol = shrink(&outlines[i], lip);
                if roof_drop > 0.0 {
                    let (u, s) = (up2(i), std::f64::consts::FRAC_1_SQRT_2);
                    let top = ol
                        .iter()
                        .map(|q| q[0] * u[0] + q[1] * u[1])
                        .fold(0.0, f64::max);
                    let d = (top - roof_drop) * s;
                    clip(
                        &clip(&ol, [(u[0] - u[1]) * s, (u[1] + u[0]) * s], d),
                        [(u[0] + u[1]) * s, (u[1] - u[0]) * s],
                        d,
                    )
                } else {
                    ol
                }
            };
            let at = |t: f64, ol: &[[f64; 2]]| -> Vec<V> {
                ol.iter()
                    .map(|q| add(add(c, mul(a, t)), add(mul(o, q[0]), mul(y, q[1]))))
                    .collect()
            };
            let back = match how.post {
                Some((pi, pj, _)) if i == pi || i == pj => -(secs[i].1 / 2.0),
                // a top: from a little past the centre, so the peak is the ceiling
                None if how.apex => -(secs[i].0 / 2.0),
                _ => 0.0,
            };
            let mut ch = at(back, &small);
            ch.extend(at(stop + 0.01, &small));
            chans.push(Sdf::hull(&ch));
            let mut tp = at(stop + 0.01, &outlines[i]);
            tp.extend(at(stop - lip, &small));
            chans.push(Sdf::hull(&tp));
            // the bores' hull, which the channels stay inside
            // (from the centre out, like the core, so it stays inside it)
            bore_hull.extend(at(0.0, &outlines[i]));
            bore_hull.extend(at(stop + 0.01, &outlines[i]));
        }
        if p.screw_d > 0.0 && a[2].abs() < 0.999 {
            let up = perp(a, [0.0, 0.0, 1.0]);
            holes.push(Sdf::Cyl {
                o: add(c, mul(a, stop + p.socket_depth / 2.0)),
                a: up,
                r: p.screw_d / 2.0,
                t0: 0.0,
                t1: secs[i].0 / 2.0 + secs[i].1 / 2.0 + p.wall + 2.0,
            });
        }
    }
    // a corner: everything inside the two sockets' outer sides, which meet
    // at the rounded post; moved in by `off`
    let corner_keep = |off: f64| -> Option<Sdf> {
        let (i, j, r) = how.post?;
        let flat = |a: V| {
            let h = (a[0] * a[0] + a[1] * a[1]).sqrt().max(1e-9);
            [a[0] / h, a[1] / h, 0.0]
        };
        let (di, dj) = (flat(axes[i]), flat(axes[j]));
        let w = mul(flat(add(axes[i], axes[j])), -1.0);
        let yi = frames[i].2;
        let nrm = if dot(yi, w) > 0.0 { yi } else { mul(yi, -1.0) };
        let m = add(
            c,
            mul(w, (secs[i].1 / 2.0 + p.wall - off - r) / dot(w, nrm)),
        );
        let mut pts = Vec::new();
        for q in [
            m,
            add(m, mul(di, 1000.0)),
            add(m, mul(dj, 1000.0)),
            add(m, mul(add(di, dj), 1000.0)),
        ] {
            for k in 0..24 {
                let ang = (k as f64 * 15.0).to_radians();
                for z in [-1.0, 1000.0] {
                    pts.push([q[0] + r * ang.cos(), q[1] + r * ang.sin(), z]);
                }
            }
        }
        Some(Sdf::hull(&pts))
    };
    if !chans.is_empty() {
        // the channels stay a wall's thickness inside the joint's outside
        if how.apex {
            // up to the peak, so the peak and not a flat is the ceiling
            bore_hull.push(add(c, [0.0, 0.0, secs[0].0 / 2.0 - 0.3]));
        }
        if !how.apex && how.post.is_none() {
            // a hub's rising channels leave a spike between their starting
            // faces, and wide ones leave ridges out to half their width: a
            // round pocket down to the lowest channel floor
            let lip = 2.0;
            let (mut lo, mut r, mut half) = (0f64, 0f64, 0f64);
            for i in 0..n {
                let (a, o, y) = frames[i];
                let z =
                    -((secs[i].0 / 2.0 - lip) * o[2].abs() + (secs[i].1 / 2.0 - lip) * y[2].abs());
                let rise = (a[2].abs() / (a[0] * a[0] + a[1] * a[1]).sqrt().max(0.01)).min(3.0);
                lo = lo.min(z);
                r = r.max(-z * rise * 1.25);
                let h = (a[0] * a[0] + a[1] * a[1]).sqrt().max(1e-9);
                let s = [-a[1] / h, a[0] / h, 0.0];
                half = half.max(
                    (secs[i].0 / 2.0 - lip) * dot(o, s).abs()
                        + (secs[i].1 / 2.0 - lip) * dot(y, s).abs(),
                );
            }
            if r > 0.5 {
                chans.push(Sdf::Cyl {
                    o: c,
                    a: [0.0, 0.0, 1.0],
                    r: r.max(half),
                    t0: lo,
                    t1: 0.01,
                });
            }
        }
        let mut keep = vec![Sdf::union(chans), Sdf::hull(&bore_hull)];
        if let Some(k) = corner_keep(p.wall) {
            keep.push(k);
            // and a floor as thick as the flat sockets' (sunk 0.3)
            keep.push(Sdf::Above { z: p.wall - 0.31 });
        }
        if how.apex {
            // the hollow (not the sockets) ends in a 45 deg peak a wall's thickness under the point
            // (where that would cut into the sockets' outer corners at the
            // stop, its sides are a little flatter, down to 35 degrees)
            let peak = secs[0].0 / 2.0 - 0.3;
            let mut outer = Vec::new();
            for (i, (a, o, y)) in frames.iter().enumerate() {
                for sy in [-0.5, 0.5] {
                    let q = add(
                        mul(*a, stop),
                        add(mul(*o, secs[i].0 / 2.0), mul(*y, sy * secs[i].1)),
                    );
                    outer.push(((q[0] * q[0] + q[1] * q[1]).sqrt(), q[2]));
                }
            }
            let k = outer
                .iter()
                .map(|(h, z)| (peak - 0.1 - z) / h)
                .fold(1.0, f64::min)
                .max(35f64.to_radians().tan());
            let top = outer
                .iter()
                .map(|(h, z)| z + k * h + 0.1)
                .fold(peak, f64::max);
            keep.push(Sdf::Cone {
                o: [c[0], c[1], c[2] + top],
                a: [0.0, 0.0, -1.0],
                r0: 0.0,
                r1: 1000.0 / k,
                t0: 0.0,
                t1: 1000.0,
            });
            keep.push(Sdf::Convex {
                planes: vec![([0.0, 0.0, 1.0], c[2] + peak)],
                lo: [-1e6; 3],
                hi: [1e6; 3],
            });
        }
        voids.push(Sdf::Inter(keep));
    }
    holes.push(Sdf::union(voids));
    let mut solid = Sdf::union(body);
    if let Some(k) = corner_keep(0.0) {
        // trim to the two sockets' outer sides, meeting at the rounded post
        solid = Sdf::Inter(vec![solid, k]);
    }
    Sdf::Inter(vec![
        Sdf::diff(solid, Sdf::union(holes)),
        Sdf::Above { z: 0.0 },
    ])
}

// ------------------------------------------------------------ printed models

fn rods(points: &[V], edges: &[(usize, usize)], rod_d: f64) -> Sdf {
    let lift = [0.0, 0.0, rod_d / 2.0];
    Sdf::union(
        edges
            .iter()
            .map(|&(a, b)| Sdf::Capsule {
                a: add(points[a], lift),
                b: add(points[b], lift),
                r: rod_d / 2.0,
            })
            .collect(),
    )
}

fn base_corners(sides: u32, rc: f64) -> Vec<V> {
    (0..sides)
        .map(|k| {
            let a = (-90.0 + 180.0 / sides as f64 + 360.0 / sides as f64 * k as f64).to_radians();
            [rc * a.cos(), rc * a.sin(), 0.0]
        })
        .collect()
}

/// Rod-frame pyramid (and double pyramid when inner_angle > 0).
pub fn frame_pyramid(
    sides: u32,
    outside: f64,
    rod_d: f64,
    edge_angle: f64,
    inner_angle: f64,
) -> Sdf {
    let n = sides.max(3);
    let side_c = outside - rod_d * (std::f64::consts::PI / n as f64).tan();
    let rc = side_c / (2.0 * (std::f64::consts::PI / n as f64).sin());
    let mut pts = base_corners(n, rc);
    let nn = n as usize;
    pts.push([0.0, 0.0, rc * edge_angle.to_radians().tan()]);
    let mut edges: Vec<(usize, usize)> = (0..nn).map(|k| (k, (k + 1) % nn)).collect();
    edges.extend((0..nn).map(|k| (k, nn)));
    if inner_angle > 0.0 {
        pts.push([0.0, 0.0, rc * inner_angle.to_radians().tan()]);
        edges.extend((0..nn).map(|k| (k, nn + 1)));
    }
    rods(&pts, &edges, rod_d)
}

/// Star tetrahedron frame, a face of its cube on the bed.
pub fn frame_star(edge: f64, rod_d: f64) -> Sdf {
    let a = edge / 2f64.sqrt();
    let signs = [
        [1.0, 1.0, 1.0],
        [1.0, -1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
    ];
    let mut pts = Vec::new();
    for k in [1.0, -1.0] {
        for s in signs {
            pts.push([
                s[0] * k * a / 2.0,
                s[1] * k * a / 2.0,
                s[2] * k * a / 2.0 + a / 2.0,
            ]);
        }
    }
    let mut edges = Vec::new();
    for t in [0, 4] {
        for i in 0..4 {
            for j in i + 1..4 {
                edges.push((t + i, t + j));
            }
        }
    }
    rods(&pts, &edges, rod_d)
}

/// A closed mesh from triangles, each turned to face away from `inside`.
fn mesh_from(points: &[V], tris: &[[usize; 3]], inside: V) -> Mesh {
    let verts = points
        .iter()
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
        .collect();
    let tris = tris
        .iter()
        .map(|t| {
            let (a, b, c) = (points[t[0]], points[t[1]], points[t[2]]);
            let nrm = cross(sub(b, a), sub(c, a));
            let mid = mul(add(add(a, b), c), 1.0 / 3.0);
            if dot(nrm, sub(mid, inside)) < 0.0 {
                [t[0] as u32, t[2] as u32, t[1] as u32]
            } else {
                [t[0] as u32, t[1] as u32, t[2] as u32]
            }
        })
        .collect();
    Mesh { verts, tris }
}

/// Solid pyramid for vase mode, as an exact mesh.
pub fn solid_pyramid(sides: u32, base: f64, edge_angle: f64) -> Mesh {
    let n = sides.max(3) as usize;
    let rc = base / (2.0 * (std::f64::consts::PI / n as f64).sin());
    let h = rc * edge_angle.to_radians().tan();
    let mut pts = base_corners(n as u32, rc);
    pts.push([0.0, 0.0, h]);
    pts.push([0.0, 0.0, 0.0]);
    let mut tris = Vec::new();
    for k in 0..n {
        tris.push([k, (k + 1) % n, n]);
        tris.push([k, (k + 1) % n, n + 1]);
    }
    let mut m = mesh_from(&pts, &tris, [0.0, 0.0, h / 4.0]);
    // the base centre point is only there to fan the base: keep it
    m.verts.truncate(n + 2);
    m
}

/// The inside of a shell model as a solid: each face plane (outward unit
/// normal, distance) moved in by `wall`, open below, under a peak at
/// INSIDE_SLOPE on the axis (see SHELL_LIB in models.rs).
const INSIDE_SLOPE: f64 = 30.0;

fn shell_inside(planes: &[(V, f64)], wall: f64, size: f64) -> Sdf {
    let big = 10.0 * size + 100.0;
    let mut parts = Vec::new();
    for (n, d) in planes {
        let e1 = perp(
            *n,
            if n[2].abs() < 0.9 {
                [0.0, 0.0, 1.0]
            } else {
                [1.0, 0.0, 0.0]
            },
        );
        let e2 = [
            n[1] * e1[2] - n[2] * e1[1],
            n[2] * e1[0] - n[0] * e1[2],
            n[0] * e1[1] - n[1] * e1[0],
        ];
        let mut box_pts = Vec::new();
        for h in [d - wall, d - wall - 2.0 * big] {
            for s1 in [-big, big] {
                for s2 in [-big, big] {
                    box_pts.push(add(mul(*n, h), add(mul(e1, s1), mul(e2, s2))));
                }
            }
        }
        parts.push(Sdf::hull(&box_pts));
    }
    let zt = planes
        .iter()
        .filter(|(n, _)| n[2] > 0.1)
        .map(|(n, d)| (d - wall) / n[2])
        .fold(f64::MAX, f64::min);
    // inside ceilings no flatter than INSIDE_SLOPE
    let drop = big * INSIDE_SLOPE.to_radians().tan();
    let mut cone = vec![[0.0, 0.0, zt]];
    for k in 0..48 {
        let a = (k as f64 * 7.5).to_radians();
        cone.push([big * a.cos(), big * a.sin(), zt - drop]);
    }
    parts.push(Sdf::hull(&cone));
    Sdf::Inter(parts)
}

/// Shell pyramid (walls `wall` thick, open bottom), as a solid.
pub fn shell_pyramid(sides: u32, base: f64, edge_angle: f64, wall: f64) -> Sdf {
    let n = sides.max(3) as usize;
    let rc = base / (2.0 * (std::f64::consts::PI / n as f64).sin());
    let h = rc * edge_angle.to_radians().tan();
    let corners = base_corners(n as u32, rc);
    let apex = [0.0, 0.0, h];
    let planes: Vec<(V, f64)> = (0..n)
        .map(|k| {
            let (p, q) = (corners[k], corners[(k + 1) % n]);
            let mut nrm = crate::scad::unit(crate::scad::cross(
                [q[0] - p[0], q[1] - p[1], 0.0],
                [apex[0] - p[0], apex[1] - p[1], h],
            ));
            if nrm[0] * p[0] + nrm[1] * p[1] < 0.0 {
                nrm = mul(nrm, -1.0);
            }
            (nrm, dot(nrm, p))
        })
        .collect();
    let mut pts = corners.clone();
    pts.push(apex);
    Sdf::Inter(vec![
        Sdf::diff(Sdf::hull(&pts), shell_inside(&planes, wall, base)),
        Sdf::Above { z: 0.0 },
    ])
}

/// Shell geodesic dome (walls `wall` thick, open bottom), as a solid.
pub fn shell_dome(d: &crate::dome::Dome, diameter: f64, wall: f64) -> Sdf {
    let k = diameter / d.floor_diameter;
    let pts: Vec<V> = d.vertices.iter().map(|p| mul(*p, k)).collect();
    let planes: Vec<(V, f64)> = crate::models::dome_planes(d)
        .iter()
        .map(|(n, dd)| (*n, dd * diameter))
        .collect();
    Sdf::Inter(vec![
        Sdf::diff(Sdf::hull(&pts), shell_inside(&planes, wall, diameter)),
        Sdf::Above { z: 0.0 },
    ])
}

/// Solid geodesic dome for vase mode: its triangles and a fanned base.
pub fn solid_dome(d: &crate::dome::Dome, diameter: f64) -> Mesh {
    let k = diameter / d.floor_diameter;
    let mut pts: Vec<V> = d.vertices.iter().map(|p| mul(*p, k)).collect();
    let mut tris = crate::models::dome_triangles(d);
    // base ring: edges used by only one triangle
    let mut count: std::collections::HashMap<(usize, usize), usize> =
        std::collections::HashMap::new();
    for t in &tris {
        for e in [(t[0], t[1]), (t[1], t[2]), (t[0], t[2])] {
            *count.entry((e.0.min(e.1), e.0.max(e.1))).or_insert(0) += 1;
        }
    }
    let rim: Vec<(usize, usize)> = count
        .iter()
        .filter(|(_, c)| **c == 1)
        .map(|(e, _)| *e)
        .collect();
    let n = pts.len();
    let zc = rim.iter().map(|e| pts[e.0][2]).sum::<f64>() / rim.len().max(1) as f64;
    pts.push([0.0, 0.0, zc]);
    for (a, b) in rim {
        tris.push([a, b, n]);
    }
    let h = pts.iter().map(|p| p[2]).fold(0.0, f64::max);
    mesh_from(&pts, &tris, [0.0, 0.0, h * 0.3])
}

/// Rod-frame geodesic dome, `outside` across the outside of the base rods.
pub fn frame_dome(d: &crate::dome::Dome, outside: f64, rod_d: f64) -> Sdf {
    let k = (outside - rod_d) / d.floor_diameter;
    let pts: Vec<V> = d.vertices.iter().map(|p| mul(*p, k)).collect();
    rods(&pts, &d.edges, rod_d)
}

/// A frame of square or rectangular bars, as in models::bars_scad.
pub fn frame_bars(b: &crate::models::Bars) -> Sdf {
    let lift = [0.0, 0.0, b.lift];
    let points: Vec<V> = b.points.iter().map(|p| add(*p, lift)).collect();
    // the four corners of bar i's section at p
    let ends = |i: usize, p: V| -> Vec<V> {
        let (j, k) = b.edges[i];
        let d = unit(sub(points[k], points[j]));
        let u = perp(d, b.out[i]);
        let v = cross(d, u);
        let (x, y) = (b.section[i].0 / 2.0, b.section[i].1 / 2.0);
        [(x, y), (-x, y), (-x, -y), (x, -y)]
            .iter()
            .map(|(x, y)| add(p, add(mul(u, *x), mul(v, *y))))
            .collect()
    };
    let mut all = Vec::new();
    let mut meet: Vec<Vec<V>> = vec![Vec::new(); points.len()];
    for (i, &(j, k)) in b.edges.iter().enumerate() {
        let (p, q) = (ends(i, points[j]), ends(i, points[k]));
        meet[j].extend(&p);
        meet[k].extend(&q);
        all.push(Sdf::hull(&[p, q].concat()));
    }
    all.extend(meet.iter().map(|m| Sdf::hull(m)));
    Sdf::Inter(vec![Sdf::union(all), Sdf::Above { z: 0.0 }])
}

// ------------------------------------------------------------ part lists

fn file_tag(pipe_name: &str) -> String {
    let name = pipe_name.split(" (").next().unwrap_or(pipe_name);
    scad::slug(name)
}

/// The pyramid's printed fittings: corner, top and fit rings.
pub fn pyramid_parts(shape: &Shape, pipe_name: &str, p: &FittingParams) -> Vec<Part> {
    let st = scad::compute_stops(shape, p);
    if p.rect.is_some() {
        let (ca, cr, ta, tr) = scad::pyramid_sq_frames(shape);
        let tag = format!("{}_{:.2}deg", file_tag(pipe_name), shape.edge_angle);
        return vec![
            Part::solid(
                format!("corner_{tag}"),
                square_hub(
                    &ca,
                    &cr,
                    &scad::pyramid_corner_flat(p),
                    st.corner_base,
                    p,
                    scad::SqPrint::pyramid_corner(),
                ),
            ),
            Part::solid(
                format!("top_{tag}"),
                square_hub(
                    &ta,
                    &tr,
                    &vec![p.flat_for(true); ta.len()],
                    st.top,
                    p,
                    scad::SqPrint::pyramid_top(),
                ),
            ),
        ];
    }
    let tag = format!(
        "{}_{:.2}deg{}",
        file_tag(pipe_name),
        shape.edge_angle,
        if shape.sides == 4 {
            String::new()
        } else {
            format!("_{}sided", shape.sides)
        }
    );
    vec![
        Part::solid(format!("corner_{tag}"), pyramid_corner(shape, p, &st)),
        Part::solid(format!("top_{tag}"), pyramid_top(shape, p, &st)),
        Part::solid(
            format!("fit_rings_{}", file_tag(pipe_name)),
            fit_rings(p, scad::corner_lean(shape.edge_angle, shape.sides)),
        ),
    ]
}

/// The star tetrahedron's fittings: corner, crossing and fit rings.
pub fn star_parts(st: &crate::models::Star, pipe_name: &str, p: &FittingParams) -> Vec<Part> {
    let tag = file_tag(pipe_name);
    if p.rect.is_some() {
        let (c, x) = crate::models::star_sq_axes();
        return vec![
            Part::solid(
                format!("star_corner_{tag}"),
                square_hub(
                    &c,
                    &vec![[0.0, 0.0, -1.0]; 3],
                    &vec![p.flat_for(true); 3],
                    st.corner_stop,
                    p,
                    scad::SqPrint::star_corner(),
                ),
            ),
            Part::solid(
                format!("star_cross_{tag}"),
                square_hub(
                    &x,
                    &vec![[0.0, 0.0, -1.0]; 4],
                    &vec![p.flat_for(true); 4],
                    st.cross_stop,
                    p,
                    scad::SqPrint::hub(),
                ),
            ),
        ];
    }
    vec![
        Part::solid(
            format!("star_corner_{tag}"),
            generic_joint(&crate::models::star_corner_axes(), st.corner_stop, p),
        ),
        Part::solid(
            format!("star_cross_{tag}"),
            generic_joint(&crate::models::star_cross_axes(), st.cross_stop, p),
        ),
        Part::solid(
            format!("fit_rings_{tag}_star"),
            fit_rings(p, (2.0f64 / 3.0).sqrt().acos().to_degrees()),
        ),
    ]
}

/// One part per hub type of the dome.
pub fn dome_parts(
    d: &crate::dome::Dome,
    pipe_name: &str,
    p: &FittingParams,
    stops: &[f64],
) -> Vec<Part> {
    let tag = format!(
        "{}_{}V_{}",
        file_tag(pipe_name),
        d.freq,
        d.portion.key().replace('/', "-")
    );
    d.hub_types
        .iter()
        .zip(stops)
        .map(|(h, st)| {
            let dirs: Vec<V> = h.sockets.iter().map(|s| s.0).collect();
            let solid = if p.rect.is_some() {
                square_hub(
                    &dirs,
                    &vec![[0.0, 0.0, -1.0]; dirs.len()],
                    &vec![p.flat_for(true); dirs.len()],
                    *st,
                    p,
                    scad::SqPrint::hub(),
                )
            } else {
                dome_hub(&dirs, *st, p)
            };
            Part::solid(format!("hub_{}_{tag}", h.name), solid)
        })
        .collect()
}

pub fn mesh_part(name: String, m: Mesh) -> Part {
    Part {
        name,
        solid: None,
        mesh: Some(m),
    }
}

pub fn solid_part(name: String, s: Sdf) -> Part {
    Part::solid(name, s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AngleSpec, Shape};

    fn pvc() -> FittingParams {
        FittingParams::new(26.67, 0.25)
    }

    #[test]
    fn hollow_pyramid_joints_use_less_plastic() {
        let mut p = FittingParams::new(26.94, 0.25);
        p.rect = Some((19.05, 19.05));
        let shape = Shape::with_sides(1828.8, AngleSpec::Edge(51.854), 4);
        let st = scad::compute_stops(&shape, &p);
        let (ca, cr, ta, tr) = scad::pyramid_sq_frames(&shape);
        for (ax, rf, stop, how) in [
            (&ca, &cr, st.corner_base, scad::SqPrint::pyramid_corner()),
            (&ta, &tr, st.top, scad::SqPrint::pyramid_top()),
        ] {
            let fl = vec![false; ax.len()];
            let hollow = Part::solid("h".into(), square_hub(ax, rf, &fl, stop, &p, how))
                .to_mesh(1.5)
                .volume();
            let solid = Part::solid(
                "s".into(),
                square_hub(
                    ax,
                    rf,
                    &fl,
                    stop,
                    &p,
                    scad::SqPrint {
                        hollow: false,
                        ..how
                    },
                ),
            )
            .to_mesh(1.5)
            .volume();
            assert!(hollow < 0.95 * solid, "hollow {hollow} solid {solid}");
        }
    }

    /// Push the real piece of wood into every socket of a joint: it must go
    /// in to the stop without touching plastic and be stopped there. With
    /// `held`, every side must have a wall over about half the depth (halfway through the
    /// wall, which the slanting cut ends sooner than its inside).
    fn wood_fits(
        what: &str,
        solid: &Sdf,
        c: V,
        (axes, refs, flat): (&[V], &[V], &[bool]),
        stop: f64,
        p: &FittingParams,
        held: bool,
    ) {
        for i in 0..axes.len() {
            let (o, y) = scad::sq_frame(axes[i], refs[i]);
            let (sx, sy, bx, by) = scad::sq_section(p, flat[i]);
            let at =
                |x: f64, z: f64, t: f64| add(c, add(mul(axes[i], t), add(mul(o, x), mul(y, z))));
            let grid = |t: f64| -> Vec<V> {
                (0..=8)
                    .flat_map(|j| {
                        (0..=8).map(move |k| (j as f64 / 8.0 - 0.5, k as f64 / 8.0 - 0.5))
                    })
                    .map(|(j, k)| at(j * sx, k * sy, t))
                    .collect()
            };
            for k in 0..=24 {
                let t = stop + 0.05 + k as f64 * 3.0;
                for q in grid(t) {
                    assert!(
                        solid.eval(q) > 0.0,
                        "{what}: socket {i} blocked {:.1} mm in from its stop",
                        t - stop
                    );
                }
            }
            assert!(
                grid(stop - 0.8).iter().any(|q| solid.eval(*q) < 0.0),
                "{what}: nothing stops the wood in socket {i}"
            );
            if held {
                let w = p.wall / 2.0;
                for t in [stop + 1.0, stop + 0.45 * p.socket_depth] {
                    for (x, z) in [
                        (bx / 2.0 + w, 0.35 * by),
                        (-bx / 2.0 - w, 0.35 * by),
                        (0.35 * bx, by / 2.0 + w),
                        (0.35 * bx, -by / 2.0 - w),
                    ] {
                        // (a shallow socket has a peaked roof on its outer side)
                        if x > bx / 2.0 && axes[i][2] > -0.7 {
                            continue;
                        }
                        assert!(
                            solid.eval(at(x, z, t)) < 0.0,
                            "{what}: socket {i} has no wall at {x:.1}, {z:.1}, {:.1} mm in",
                            t - stop
                        );
                    }
                }
            }
        }
    }

    /// Area (mm2) of the surfaces that hang flatter than `deg` from the
    /// horizontal, off the bed.
    fn overhang(solid: &Sdf, deg: f64) -> f64 {
        // on the 3D view's mesh, whose corners lie on the part's true edges
        let m = crate::viewer::contour(solid, 8);
        let limit = -deg.to_radians().cos();
        let mut sum = 0.0;
        for t in &m.tris {
            let p = t.map(|i| m.verts[i as usize].map(|x| x as f64));
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let l = dot(n, n).sqrt();
            if l > 1e-9 && (p[0][2] + p[1][2] + p[2][2]) / 3.0 > 0.5 && n[2] / l < limit {
                sum += l / 2.0;
            }
        }
        sum
    }

    #[test]
    fn dome_hubs_have_no_spike_in_the_middle() {
        use crate::dome::{build, Portion};
        for (freq, portion) in [
            (1, Portion::ThreeQuarters),
            (2, Portion::Half),
            (3, Portion::FiveEighths),
        ] {
            let d = build(freq, portion, true, 3658.0).unwrap();
            for wood in [None, Some((38.1, 19.05)), Some((25.4, 25.4))] {
                let mut p = FittingParams::new(wood.map_or(26.67, |w| w.0), 0.25);
                p.rect = wood;
                p.rect_slope_flat = true;
                for h in dome_parts(&d, "x", &p, &scad::dome_stops(&d, &p, false)) {
                    // straight up the middle: solid floor, hollow, solid
                    // ceiling, and nothing standing in between
                    let s = h.solid.as_ref().unwrap();
                    let inside: Vec<bool> = (1..800)
                        .map(|k| s.eval([0.013, 0.017, k as f64 * 0.1]) < 0.0)
                        .collect();
                    let changes = inside.windows(2).filter(|w| w[0] != w[1]).count();
                    assert!(inside[0], "{}: no floor", h.name);
                    assert_eq!(changes, 3, "{} {wood:?}", h.name);
                }
            }
        }
    }

    /// Cut the solid into 0.35 mm layers and count the pieces that start in
    /// mid-air: over nothing, and over 0.7 mm from anything below.
    fn mid_air(s: &Sdf) -> usize {
        let (lo, hi) = s.bbox();
        let g = 0.35;
        let n = |k: usize| ((hi[k] - lo[k]) / g) as usize + 3;
        let (nx, ny, nz) = (n(0), n(1), (hi[2] / g) as usize + 1);
        let layer = |k: usize| {
            let mut m = vec![false; nx * ny];
            for j in 0..ny {
                let mut i = 0;
                while i < nx {
                    let v = s.eval([
                        lo[0] + i as f64 * g - 0.1,
                        lo[1] + j as f64 * g - 0.1,
                        (k as f64 + 0.5) * g,
                    ]);
                    // nothing changes within |v|
                    let skip = ((v.abs() * 0.95 / g) as usize).clamp(1, nx - i);
                    m[j * nx + i..j * nx + i + skip].fill(v < 0.0);
                    i += skip;
                }
            }
            m
        };
        let mut below = layer(0);
        let mut found = 0;
        for k in 1..nz {
            let now = layer(k);
            let mut seen = vec![false; nx * ny];
            for start in 0..nx * ny {
                if !now[start] || seen[start] {
                    continue;
                }
                let (mut todo, mut size, mut held) = (vec![start], 0, false);
                seen[start] = true;
                while let Some(q) = todo.pop() {
                    size += 1;
                    let (x, y) = (q % nx, q / nx);
                    for yy in y.saturating_sub(2)..(y + 3).min(ny) {
                        for xx in x.saturating_sub(2)..(x + 3).min(nx) {
                            let w = yy * nx + xx;
                            held |= below[w];
                            if now[w] && !seen[w] && xx.abs_diff(x) < 2 && yy.abs_diff(y) < 2 {
                                seen[w] = true;
                                todo.push(w);
                            }
                        }
                    }
                }
                // (a single cell is the tip of a sharp edge between cells)
                found += (!held && size > 1) as usize;
            }
            below = now;
        }
        found
    }

    #[test]
    fn wood_joints_have_nothing_starting_in_mid_air() {
        for wood in [(38.1, 19.05), (25.4, 25.4)] {
            let mut p = FittingParams::new(wood.0, 0.25);
            p.rect = Some(wood);
            for (base, slope) in [(true, false), (true, true), (false, false)] {
                if wood.0 == wood.1 && (!base || slope) {
                    continue;
                }
                p.rect_flat = base;
                p.rect_slope_flat = slope;
                let shape = Shape::with_sides(1828.8, AngleSpec::Edge(51.854), 4);
                let mut made = pyramid_parts(&shape, "x", &p);
                made.truncate(2);
                if !slope {
                    let star = crate::models::star(1828.8, &p);
                    made.extend(star_parts(&star, "x", &p).into_iter().take(2));
                }
                for part in made {
                    let s = part.solid.as_ref().unwrap();
                    let what = format!("{} {wood:?} {base} {slope}", part.name);
                    assert_eq!(mid_air(s), 0, "{what}");
                    // and it stands on the bed on all of its lowest face, not
                    // on one socket that reaches lower than the others
                    let on = |z: f64| {
                        let mut n = 0;
                        for i in -160..320 {
                            for j in -160..320 {
                                n += (s.eval([i as f64 * 0.5, j as f64 * 0.5, z]) < 0.0) as usize;
                            }
                        }
                        n as f64
                    };
                    assert!(
                        on(0.05) > 0.75 * on(1.2),
                        "{what}: {} {}",
                        on(0.05),
                        on(1.2)
                    );
                }
            }
        }
    }

    #[test]
    fn round_sockets_get_screw_holes() {
        use crate::dome::{build, Portion};
        let d = build(2, Portion::Half, true, 3658.0).unwrap();
        let star = crate::models::star(1828.8, &pvc());
        let make = |screw: f64, sides: u32| {
            let mut p = pvc();
            p.screw_d = screw;
            let shape = Shape::with_sides(1828.8, AngleSpec::Edge(51.854), sides);
            let mut v = pyramid_parts(&shape, "x", &p);
            v.truncate(2);
            v.extend(star_parts(&star, "x", &p).into_iter().take(2));
            v.extend(
                dome_parts(&d, "x", &p, &scad::dome_stops(&d, &p, false))
                    .into_iter()
                    .take(3),
            );
            v
        };
        for sides in [4, 8] {
            for (with, without) in make(4.0, sides).iter().zip(make(0.0, sides)) {
                if sides == 8 && !with.name.contains("top") {
                    continue;
                }
                // each hole takes out a 4 mm plug of the 3 mm wall, and no
                // more than that: nothing else is in its way
                let plug = std::f64::consts::PI * 4.0 * 3.0;
                let sockets = if with.name.contains("top") {
                    sides as f64
                } else if with.name.contains("corner") {
                    3.0
                } else if with.name.contains("cross") {
                    4.0
                } else {
                    let k = d.hub_types.iter().position(|h| with.name.contains(&h.name));
                    d.hub_types[k.unwrap()].sockets.len() as f64
                };
                let (a, b) = (
                    with.solid.as_ref().unwrap(),
                    without.solid.as_ref().unwrap(),
                );
                let (lo, hi) = b.bbox();
                let (g, mut cut) = (0.5, 0usize);
                let n = |k: usize| ((hi[k] - lo[k]) / g) as usize + 1;
                for i in 0..n(0) {
                    for j in 0..n(1) {
                        let mut k = 0;
                        while k < n(2) {
                            let q = [
                                lo[0] + i as f64 * g,
                                lo[1] + j as f64 * g,
                                lo[2] + k as f64 * g,
                            ];
                            let was = b.eval(q);
                            // solid stays solid, and air air, within these
                            let mut free = was;
                            if was < 0.0 {
                                let now = a.eval(q);
                                cut += (now >= 0.0) as usize;
                                free = -now;
                            }
                            k += ((free * 0.95 / g) as usize).max(1);
                        }
                    }
                }
                let each = cut as f64 * g * g * g / sockets;
                assert!(
                    (each / plug - 1.0).abs() < 0.12,
                    "{} {sides}: {each} {plug}",
                    with.name
                );
            }
        }
    }

    #[test]
    fn tops_print_without_flat_ledges() {
        for (w, n) in [(38.1, 19.05), (25.4, 25.4), (19.05, 19.05)] {
            for angle in [51.854, 41.99, 60.0] {
                let mut p = FittingParams::new(w, 0.25);
                p.rect = Some((w, n));
                p.screw_d = 0.0;
                let shape = Shape::with_sides(1828.8, AngleSpec::Edge(angle), 4);
                let st = scad::compute_stops(&shape, &p);
                let (_, _, ta, tr) = scad::pyramid_sq_frames(&shape);
                let how = scad::SqPrint::pyramid_top();
                let top = square_hub(&ta, &tr, &[false; 4], st.top, &p, how);
                let a = overhang(&top, 32.0);
                assert!(
                    a < 12.0,
                    "{w} x {n}, {angle} deg: {a:.0} mm2 hangs too flat"
                );
            }
        }
    }

    #[test]
    fn real_wood_fits_every_pyramid_joint() {
        for (w, n) in [
            (38.1, 19.05),
            (25.4, 25.4),
            (19.05, 19.05),
            (63.5, 38.1),
            (12.7, 12.7),
        ] {
            for (angle, sides) in [
                (51.854, 4),
                (41.99, 4),
                (45.5, 4),
                (60.0, 4),
                (51.854, 3),
                (51.854, 6),
                (51.854, 8),
            ] {
                for slope_flat in [false, true] {
                    let mut p = FittingParams::new(w, 0.25);
                    p.rect = Some((w, n));
                    p.rect_slope_flat = slope_flat;
                    let shape = Shape::with_sides(1828.8, crate::AngleSpec::Edge(angle), sides);
                    let st = scad::compute_stops(&shape, &p);
                    let (ca, cr, ta, tr) = scad::pyramid_sq_frames(&shape);
                    let what = format!("{w} x {n}, {angle} deg, {sides} sides, flat {slope_flat}");
                    let fl = vec![slope_flat; ta.len()];
                    let top = square_hub(&ta, &tr, &fl, st.top, &p, scad::SqPrint::pyramid_top());
                    let c = [
                        0.0,
                        0.0,
                        hub_height(&ta, &tr, &fl, st.top, &p, scad::SqPrint::pyramid_top()),
                    ];
                    wood_fits(
                        &format!("top {what}"),
                        &top,
                        c,
                        (&ta, &tr, &fl),
                        st.top,
                        &p,
                        true,
                    );
                    let fl = scad::pyramid_corner_flat(&p);
                    let how = scad::SqPrint::pyramid_corner();
                    let corner = square_hub(&ca, &cr, &fl, st.corner_base, &p, how);
                    let c = [
                        0.0,
                        0.0,
                        hub_height(
                            &ca,
                            &cr,
                            &fl,
                            st.corner_base,
                            &p,
                            scad::SqPrint::pyramid_corner(),
                        ),
                    ];
                    wood_fits(
                        &format!("corner {what}"),
                        &corner,
                        c,
                        (&ca, &cr, &fl),
                        st.corner_base,
                        &p,
                        false,
                    );
                }
            }
        }
    }

    #[test]
    fn real_wood_fits_dome_and_star_joints() {
        use crate::dome;
        for (w, n) in [(38.1, 19.05), (25.4, 25.4)] {
            for flat in [false, true] {
                let mut p = FittingParams::new(w, 0.25);
                p.rect = Some((w, n));
                p.rect_slope_flat = flat;
                let (c3, x4) = crate::models::star_sq_axes();
                let mut all: Vec<(String, Vec<V>, f64)> = vec![
                    ("star corner".into(), c3.clone(), scad::hub_stop(&c3, &p)),
                    ("star crossing".into(), x4.clone(), scad::hub_stop(&x4, &p)),
                ];
                for f in [1, 2, 3] {
                    let d = dome::build(f, dome::portions(f)[0].0, true, 3658.0).unwrap();
                    for (h, s) in d.hub_types.iter().zip(scad::dome_stops(&d, &p, false)) {
                        all.push((
                            format!("{f}V {}", h.name),
                            h.sockets.iter().map(|x| x.0).collect(),
                            s,
                        ));
                    }
                }
                for (name, axes, stop) in all {
                    let refs = vec![[0.0, 0.0, -1.0]; axes.len()];
                    let fl = vec![flat; axes.len()];
                    let hub = square_hub(&axes, &refs, &fl, stop, &p, scad::SqPrint::hub());
                    let c = [
                        0.0,
                        0.0,
                        hub_height(&axes, &refs, &fl, stop, &p, scad::SqPrint::hub()),
                    ];
                    let what = format!("{name} {w} x {n} flat {flat}");
                    wood_fits(&what, &hub, c, (&axes, &refs, &fl), stop, &p, false);
                }
            }
        }
    }

    #[test]
    fn wood_frames_stand_on_the_bed() {
        use crate::models::{self, Wood};
        let w = Wood {
            wide: 6.0,
            narrow: 3.0,
            base_flat: true,
            slope_flat: false,
        };
        let d = crate::dome::build(2, crate::dome::Portion::Half, true, 1000.0).unwrap();
        let flat = Wood {
            slope_flat: true,
            ..w
        };
        for (b, wide) in [
            (models::bars_pyramid(4, 100.0, &w, 51.85, 0.0), Some(100.0)),
            (models::bars_star(80.0, &w), None),
            (models::bars_dome(&d, 150.0, &flat), None),
        ] {
            let m = Part::solid("x".into(), frame_bars(&b)).to_mesh(1.0);
            assert!(m.is_closed());
            let (lo, hi) = m.bounds();
            assert!(lo[2].abs() < 0.6, "bottom at {}", lo[2]);
            if let Some(x) = wide {
                assert!((hi[0] - lo[0] - x).abs() < 1.2, "{} wide", hi[0] - lo[0]);
            }
        }
    }

    #[test]
    fn square_hub_meshes() {
        let d = crate::dome::build(1, crate::dome::Portion::ThreeQuarters, true, 2743.2).unwrap();
        let mut p = FittingParams::new(26.94, 0.25);
        p.rect = Some((19.05, 19.05));
        let stops = scad::dome_stops(&d, &p, false);
        let parts = dome_parts(&d, "3/4\" square", &p, &stops);
        let m = parts[0].to_mesh(1.5);
        assert!(m.volume() > 1000.0, "{}", m.volume());
    }

    #[test]
    fn corner_and_top_mesh_closed() {
        let shape = Shape::with_sides(2438.4, AngleSpec::Edge(51.854), 4);
        let p = pvc();
        for part in pyramid_parts(&shape, "3/4\" PVC (26.67 mm)", &p)
            .iter()
            .take(2)
        {
            let m = part.to_mesh(0.8);
            assert!(m.is_closed(), "{} not closed", part.name);
            assert!(m.volume() > 1000.0, "{} volume {}", part.name, m.volume());
            let (lo, _) = m.bounds();
            assert!(lo[2] > -0.9, "{} below the bed", part.name);
        }
    }

    #[test]
    fn exact_meshes_closed() {
        assert!(solid_pyramid(4, 150.0, 51.854).is_closed());
        let d = crate::dome::build(2, crate::dome::Portion::Half, true, 1000.0).unwrap();
        let m = solid_dome(&d, 150.0);
        assert!(m.is_closed());
        assert!(m.volume() > 0.0);
    }
}
