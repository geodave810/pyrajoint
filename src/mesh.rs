// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Solid shapes as distance functions, turned into triangle meshes and STL
//! files without OpenSCAD (the web version makes STL files; the 3D viewer
//! shows these meshes).
//!
//! Each shape gives, for any point, a value that is negative inside and
//! positive outside, and never more than the true distance to the surface
//! (so whole blocks of space can be skipped). Marching tetrahedra turns that
//! into a closed, consistently wound triangle mesh.

use std::collections::HashMap;

pub type V = [f64; 3];

pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}
pub fn unit(a: V) -> V {
    let n = norm(a);
    if n < 1e-12 {
        [0.0, 0.0, 0.0]
    } else {
        mul(a, 1.0 / n)
    }
}
/// Direction perpendicular to a, as close as possible to w (OpenSCAD perp()).
pub fn perp(a: V, w: V) -> V {
    unit(sub(w, mul(a, dot(w, a))))
}

/// Distance from p to segment ab.
fn seg_dist(p: V, a: V, b: V) -> f64 {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let t = if l2 < 1e-18 {
        0.0
    } else {
        (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0)
    };
    norm(sub(p, add(a, mul(ab, t))))
}

/// Distance from p to the filled triangle abc.
fn tri_dist(p: V, a: V, b: V, c: V) -> f64 {
    let n = unit(cross(sub(b, a), sub(c, a)));
    let d = dot(sub(p, a), n);
    let q = sub(p, mul(n, d));
    let (v0, v1, v2) = (sub(b, a), sub(c, a), sub(q, a));
    let (d00, d01, d11) = (dot(v0, v0), dot(v0, v1), dot(v1, v1));
    let (d20, d21) = (dot(v2, v0), dot(v2, v1));
    let den = d00 * d11 - d01 * d01;
    if den.abs() > 1e-18 {
        let b1 = (d11 * d20 - d01 * d21) / den;
        let b2 = (d00 * d21 - d01 * d20) / den;
        if b1 >= 0.0 && b2 >= 0.0 && b1 + b2 <= 1.0 {
            return d.abs();
        }
    }
    seg_dist(p, a, b)
        .min(seg_dist(p, b, c))
        .min(seg_dist(p, a, c))
}

/// Signed distance to a convex polygon (counter-clockwise corners) in 2D.
fn poly2_sd(p: [f64; 2], pts: &[[f64; 2]]) -> f64 {
    let n = pts.len();
    let mut d = f64::MAX;
    let mut inside = true;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let e = [b[0] - a[0], b[1] - a[1]];
        let w = [p[0] - a[0], p[1] - a[1]];
        let l2 = e[0] * e[0] + e[1] * e[1];
        let t = if l2 < 1e-18 {
            0.0
        } else {
            ((w[0] * e[0] + w[1] * e[1]) / l2).clamp(0.0, 1.0)
        };
        let q = [w[0] - e[0] * t, w[1] - e[1] * t];
        d = d.min((q[0] * q[0] + q[1] * q[1]).sqrt());
        // left of every edge = inside for counter-clockwise
        if e[0] * w[1] - e[1] * w[0] < 0.0 {
            inside = false;
        }
    }
    if inside {
        -d
    } else {
        d
    }
}

/// Signed distance to a rhombus centred at 0 with half sizes b (2D).
fn rhombus_sd(p: [f64; 2], b: [f64; 2]) -> f64 {
    let q = [p[0].abs(), p[1].abs()];
    let ndot = |a: [f64; 2], c: [f64; 2]| a[0] * c[0] - a[1] * c[1];
    let bb = b[0] * b[0] + b[1] * b[1];
    let h = (ndot([b[0] - 2.0 * q[0], b[1] - 2.0 * q[1]], b) / bb).clamp(-1.0, 1.0);
    let r = [q[0] - 0.5 * b[0] * (1.0 - h), q[1] - 0.5 * b[1] * (1.0 + h)];
    let d = (r[0] * r[0] + r[1] * r[1]).sqrt();
    let s = q[0] * b[1] + q[1] * b[0] - b[0] * b[1];
    if s < 0.0 {
        -d
    } else {
        d
    }
}

/// Combine a 2D cross-section distance with a length range, like a
/// finite cylinder: exact where both are exact.
fn extrude(d2: f64, dt: f64) -> f64 {
    if d2 < 0.0 && dt < 0.0 {
        d2.max(dt)
    } else {
        let a = d2.max(0.0);
        let b = dt.max(0.0);
        (a * a + b * b).sqrt()
    }
}

/// Distance to the hull of a circle of radius r at the origin and one of
/// radius tip at (d, 0), and the way it grows.
pub fn drop_slope(u: f64, w: f64, r: f64, tip: f64, d: f64) -> (f64, [f64; 2]) {
    let side = if w < 0.0 { -1.0 } else { 1.0 };
    let w = w.abs();
    let b = (r - tip) / d;
    let a = (1.0 - b * b).sqrt();
    let k = a * u - b * w;
    let round = |u: f64, r: f64| {
        let l = (u * u + w * w).sqrt();
        (l - r, [u / l.max(1e-12), side * w / l.max(1e-12)])
    };
    if k < 0.0 {
        round(u, r)
    } else if k > a * d {
        round(u - d, tip)
    } else {
        (a * w + b * u - r, [b, side * a])
    }
}

#[derive(Clone, Debug)]
pub enum Sdf {
    Sphere {
        c: V,
        r: f64,
    },
    /// Cylinder along unit a from o, radius r, from t0 to t1 along a.
    Cyl {
        o: V,
        a: V,
        r: f64,
        t0: f64,
        t1: f64,
    },
    /// Frustum along unit a from o: radius r0 at t0 to r1 at t1.
    Cone {
        o: V,
        a: V,
        r0: f64,
        r1: f64,
        t0: f64,
        t1: f64,
    },
    Capsule {
        a: V,
        b: V,
        r: f64,
    },
    /// A triangle thickened by r (the hull of three spheres).
    TriCapsule {
        a: V,
        b: V,
        c: V,
        r: f64,
    },
    /// Convex solid: n·p - d <= 0 for every plane (unit n).
    Convex {
        planes: Vec<(V, f64)>,
        lo: V,
        hi: V,
    },
    /// Stop ridge: a diamond ring section around axis a from o, centred on
    /// direction x, at radius rho0, half thickness hw (radial) and half
    /// length hl (along a) around t = tc, half_arc radians either side.
    Ridge {
        o: V,
        a: V,
        x: V,
        y: V,
        rho0: f64,
        hw: f64,
        hl: f64,
        tc: f64,
        half_arc: f64,
    },
    /// Teardrop bore: round (radius r) with a 45 deg point toward x,
    /// flattened cap above the round part, along a from t0 to t1.
    Teardrop {
        o: V,
        a: V,
        x: V,
        y: V,
        r: f64,
        cap: f64,
        t0: f64,
        t1: f64,
    },
    /// Full teardrop: the hull of a circle of radius r and a smaller one of
    /// radius tip, d away toward x, both grown by g0 at t0 to g1 at t1 along a.
    Drop {
        o: V,
        a: V,
        x: V,
        y: V,
        r: f64,
        tip: f64,
        d: f64,
        g: [f64; 2],
        t0: f64,
        t1: f64,
    },
    /// Everything at or above z.
    Above {
        z: f64,
    },
    Union(Vec<Sdf>),
    Inter(Vec<Sdf>),
    Diff(Box<Sdf>, Box<Sdf>),
}

/// Axis-aligned box (lo, hi); infinite for Above.
type Bbox = (V, V);

fn bb_union(a: Bbox, b: Bbox) -> Bbox {
    (
        [a.0[0].min(b.0[0]), a.0[1].min(b.0[1]), a.0[2].min(b.0[2])],
        [a.1[0].max(b.1[0]), a.1[1].max(b.1[1]), a.1[2].max(b.1[2])],
    )
}
fn bb_inter(a: Bbox, b: Bbox) -> Bbox {
    (
        [a.0[0].max(b.0[0]), a.0[1].max(b.0[1]), a.0[2].max(b.0[2])],
        [a.1[0].min(b.1[0]), a.1[1].min(b.1[1]), a.1[2].min(b.1[2])],
    )
}
fn bb_points(pts: &[V], pad: f64) -> Bbox {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for p in pts {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k] - pad);
            hi[k] = hi[k].max(p[k] + pad);
        }
    }
    (lo, hi)
}

impl Sdf {
    pub fn union(v: Vec<Sdf>) -> Sdf {
        Sdf::Union(v)
    }
    pub fn diff(a: Sdf, b: Sdf) -> Sdf {
        Sdf::Diff(Box::new(a), Box::new(b))
    }

    pub fn eval(&self, p: V) -> f64 {
        match self {
            Sdf::Sphere { c, r } => norm(sub(p, *c)) - r,
            Sdf::Cyl { o, a, r, t0, t1 } => {
                let q = sub(p, *o);
                let t = dot(q, *a);
                let rad = norm(sub(q, mul(*a, t)));
                extrude(rad - r, (t0 - t).max(t - t1))
            }
            Sdf::Cone {
                o,
                a,
                r0,
                r1,
                t0,
                t1,
            } => {
                let q = sub(p, *o);
                let t = dot(q, *a);
                let rad = norm(sub(q, mul(*a, t)));
                poly2_sd([rad, t], &[[-r0, *t0], [*r0, *t0], [*r1, *t1], [-r1, *t1]])
            }
            Sdf::Capsule { a, b, r } => seg_dist(p, *a, *b) - r,
            Sdf::TriCapsule { a, b, c, r } => tri_dist(p, *a, *b, *c) - r,
            Sdf::Convex { planes, .. } => planes
                .iter()
                .map(|(n, d)| dot(*n, p) - d)
                .fold(f64::MIN, f64::max),
            Sdf::Ridge {
                o,
                a,
                x,
                y,
                rho0,
                hw,
                hl,
                tc,
                half_arc,
            } => {
                let q = sub(p, *o);
                let t = dot(q, *a);
                let (u, w) = (dot(q, *x), dot(q, *y));
                let rho = (u * u + w * w).sqrt();
                let d2 = rhombus_sd([rho - rho0, t - tc], [*hw, *hl]);
                let phi = w.atan2(u).abs();
                let beyond = phi - half_arc;
                let dw = if beyond > 0.0 {
                    rho * beyond.min(std::f64::consts::FRAC_PI_2).sin()
                } else {
                    -rho * (-beyond).min(std::f64::consts::FRAC_PI_2).sin()
                };
                d2.max(dw)
            }
            Sdf::Teardrop {
                o,
                a,
                x,
                y,
                r,
                cap,
                t0,
                t1,
            } => {
                let q = sub(p, *o);
                let t = dot(q, *a);
                let (u, w) = (dot(q, *x), dot(q, *y));
                let s = std::f64::consts::FRAC_1_SQRT_2;
                let circle = (u * u + w * w).sqrt() - r;
                let tri = poly2_sd(
                    [u, w],
                    &[
                        [r * s, -r * s],
                        [r * std::f64::consts::SQRT_2, 0.0],
                        [r * s, r * s],
                    ],
                );
                let d2 = circle.min(tri).max(u - (r + cap));
                extrude(d2, (t0 - t).max(t - t1))
            }
            Sdf::Drop {
                o,
                a,
                x,
                y,
                r,
                tip,
                d,
                g,
                t0,
                t1,
            } => {
                let q = sub(p, *o);
                let t = dot(q, *a);
                let (d2, _) = drop_slope(dot(q, *x), dot(q, *y), *r, *tip, *d);
                let k = (g[1] - g[0]) / (t1 - t0);
                let side = (d2 - g[0] - k * (t - t0)) / (1.0 + k * k).sqrt();
                if k == 0.0 {
                    extrude(side, (t0 - t).max(t - t1))
                } else {
                    side.max(t0 - t).max(t - t1)
                }
            }
            Sdf::Above { z } => z - p[2],
            Sdf::Union(v) => v.iter().map(|s| s.eval(p)).fold(f64::MAX, f64::min),
            Sdf::Inter(v) => v.iter().map(|s| s.eval(p)).fold(f64::MIN, f64::max),
            Sdf::Diff(a, b) => a.eval(p).max(-b.eval(p)),
        }
    }

    /// A box the solid fits in.
    pub fn bbox(&self) -> Bbox {
        const BIG: f64 = 1e6;
        match self {
            Sdf::Sphere { c, r } => bb_points(&[*c], *r),
            Sdf::Cyl { o, a, r, t0, t1 } => {
                bb_points(&[add(*o, mul(*a, *t0)), add(*o, mul(*a, *t1))], *r)
            }
            Sdf::Cone {
                o,
                a,
                r0,
                r1,
                t0,
                t1,
            } => bb_points(&[add(*o, mul(*a, *t0)), add(*o, mul(*a, *t1))], r0.max(*r1)),
            Sdf::Capsule { a, b, r } => bb_points(&[*a, *b], *r),
            Sdf::TriCapsule { a, b, c, r } => bb_points(&[*a, *b, *c], *r),
            Sdf::Convex { lo, hi, .. } => (*lo, *hi),
            Sdf::Ridge {
                o,
                a,
                rho0,
                hw,
                hl,
                tc,
                ..
            } => bb_points(&[add(*o, mul(*a, *tc))], rho0 + hw + hl),
            Sdf::Teardrop {
                o,
                a,
                r,
                cap,
                t0,
                t1,
                ..
            } => bb_points(
                &[add(*o, mul(*a, *t0)), add(*o, mul(*a, *t1))],
                (r * std::f64::consts::SQRT_2).max(r + cap),
            ),
            Sdf::Drop {
                o,
                a,
                r,
                tip,
                d,
                g,
                t0,
                t1,
                ..
            } => bb_points(
                &[add(*o, mul(*a, *t0)), add(*o, mul(*a, *t1))],
                r.max(d + tip) + g[0].max(g[1]),
            ),
            Sdf::Above { z } => ([-BIG, -BIG, *z], [BIG, BIG, BIG]),
            Sdf::Union(v) => v
                .iter()
                .map(|s| s.bbox())
                .reduce(bb_union)
                .unwrap_or(([0.0; 3], [0.0; 3])),
            Sdf::Inter(v) => v
                .iter()
                .map(|s| s.bbox())
                .reduce(bb_inter)
                .unwrap_or(([0.0; 3], [0.0; 3])),
            Sdf::Diff(a, _) => a.bbox(),
        }
    }

    /// Convex hull of points, as a solid.
    pub fn hull(points: &[V]) -> Sdf {
        let planes = hull_planes(points);
        let (lo, hi) = bb_points(points, 0.0);
        Sdf::Convex { planes, lo, hi }
    }
}

// ------------------------------------------------------------ convex hull

/// The face planes (outward unit normal, offset) of the convex hull of
/// points: incremental hull, fine for a few thousand points.
pub fn hull_planes(pts: &[V]) -> Vec<(V, f64)> {
    let n = pts.len();
    if n < 4 {
        return Vec::new();
    }
    let scale = {
        let (lo, hi) = bb_points(pts, 0.0);
        norm(sub(hi, lo)).max(1e-9)
    };
    let eps = scale * 1e-9;
    // starting tetrahedron
    let i0 = 0;
    let i1 = (0..n)
        .max_by(|&a, &b| {
            norm(sub(pts[a], pts[i0]))
                .partial_cmp(&norm(sub(pts[b], pts[i0])))
                .unwrap()
        })
        .unwrap();
    let i2 = (0..n)
        .max_by(|&a, &b| {
            let da = seg_line(pts[a], pts[i0], pts[i1]);
            let db = seg_line(pts[b], pts[i0], pts[i1]);
            da.partial_cmp(&db).unwrap()
        })
        .unwrap();
    let nrm = cross(sub(pts[i1], pts[i0]), sub(pts[i2], pts[i0]));
    let i3 = (0..n)
        .max_by(|&a, &b| {
            dot(sub(pts[a], pts[i0]), nrm)
                .abs()
                .partial_cmp(&dot(sub(pts[b], pts[i0]), nrm).abs())
                .unwrap()
        })
        .unwrap();
    if dot(sub(pts[i3], pts[i0]), nrm).abs() < eps * scale {
        return Vec::new(); // flat
    }
    let mut faces: Vec<[usize; 3]> = vec![[i0, i1, i2], [i0, i1, i3], [i0, i2, i3], [i1, i2, i3]];
    let centre = mul(add(add(pts[i0], pts[i1]), add(pts[i2], pts[i3])), 0.25);
    let orient = |f: [usize; 3]| -> [usize; 3] {
        let nn = cross(sub(pts[f[1]], pts[f[0]]), sub(pts[f[2]], pts[f[0]]));
        if dot(nn, sub(pts[f[0]], centre)) < 0.0 {
            [f[0], f[2], f[1]]
        } else {
            f
        }
    };
    for f in faces.iter_mut() {
        *f = orient(*f);
    }
    let above = |f: &[usize; 3], p: V| -> f64 {
        let nn = unit(cross(sub(pts[f[1]], pts[f[0]]), sub(pts[f[2]], pts[f[0]])));
        dot(nn, sub(p, pts[f[0]]))
    };
    for (i, &p) in pts.iter().enumerate() {
        if [i0, i1, i2, i3].contains(&i) {
            continue;
        }
        let visible: Vec<bool> = faces.iter().map(|f| above(f, p) > eps).collect();
        if !visible.iter().any(|v| *v) {
            continue;
        }
        // horizon: edges of visible faces whose twin is on a hidden face
        let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
        for (fi, f) in faces.iter().enumerate() {
            if visible[fi] {
                for k in 0..3 {
                    edges.insert((f[k], f[(k + 1) % 3]), fi);
                }
            }
        }
        let mut new_faces: Vec<[usize; 3]> = faces
            .iter()
            .zip(&visible)
            .filter(|(_, v)| !**v)
            .map(|(f, _)| *f)
            .collect();
        for (&(a, b), _) in edges.iter() {
            if !edges.contains_key(&(b, a)) {
                new_faces.push([a, b, i]);
            }
        }
        faces = new_faces;
    }
    // planes, merging near-duplicates
    let mut planes: Vec<(V, f64)> = Vec::new();
    for f in &faces {
        let nn = unit(cross(sub(pts[f[1]], pts[f[0]]), sub(pts[f[2]], pts[f[0]])));
        if norm(nn) < 0.5 {
            continue;
        }
        let d = dot(nn, pts[f[0]]);
        if !planes
            .iter()
            .any(|(m, e)| dot(*m, nn) > 1.0 - 1e-9 && (e - d).abs() < 1e-7 * scale)
        {
            planes.push((nn, d));
        }
    }
    planes
}

fn seg_line(p: V, a: V, b: V) -> f64 {
    norm(cross(sub(p, a), unit(sub(b, a))))
}

// ------------------------------------------------------------ mesher

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub verts: Vec<[f32; 3]>,
    pub tris: Vec<[u32; 3]>,
}

impl Mesh {
    /// Binary STL.
    pub fn stl(&self, name: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(84 + self.tris.len() * 50);
        let mut header = format!("PyraJoint {name}").into_bytes();
        header.resize(80, b' ');
        out.extend_from_slice(&header);
        out.extend_from_slice(&(self.tris.len() as u32).to_le_bytes());
        for t in &self.tris {
            let p: Vec<V> = t
                .iter()
                .map(|&i| {
                    let v = self.verts[i as usize];
                    [v[0] as f64, v[1] as f64, v[2] as f64]
                })
                .collect();
            let n = unit(cross(sub(p[1], p[0]), sub(p[2], p[0])));
            for k in 0..3 {
                out.extend_from_slice(&(n[k] as f32).to_le_bytes());
            }
            for q in &p {
                for k in 0..3 {
                    out.extend_from_slice(&(q[k] as f32).to_le_bytes());
                }
            }
            out.extend_from_slice(&0u16.to_le_bytes());
        }
        out
    }

    /// Every edge used exactly twice, once each way: a closed surface.
    pub fn is_closed(&self) -> bool {
        let mut e: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &self.tris {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *e.entry((a, b)).or_insert(0) += 1;
            }
        }
        e.iter()
            .all(|(&(a, b), &c)| c == 1 && e.get(&(b, a)) == Some(&1))
    }

    /// Enclosed volume (positive when the triangles face outward).
    pub fn volume(&self) -> f64 {
        self.tris
            .iter()
            .map(|t| {
                let p: Vec<V> = t
                    .iter()
                    .map(|&i| {
                        let v = self.verts[i as usize];
                        [v[0] as f64, v[1] as f64, v[2] as f64]
                    })
                    .collect();
                dot(p[0], cross(p[1], p[2])) / 6.0
            })
            .sum()
    }

    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for v in &self.verts {
            for k in 0..3 {
                lo[k] = lo[k].min(v[k]);
                hi[k] = hi[k].max(v[k]);
            }
        }
        (lo, hi)
    }
}

const TETS: [[usize; 4]; 6] = [
    [0, 1, 3, 7],
    [0, 3, 2, 7],
    [0, 2, 6, 7],
    [0, 6, 4, 7],
    [0, 4, 5, 7],
    [0, 5, 1, 7],
];

/// Mesh the solid with cells of size h (mm). Smaller is smoother and
/// bigger: 0.3-0.5 mm for printing, about 1 mm for viewing.
pub fn mesh(s: &Sdf, h: f64) -> Mesh {
    let mut m = Mesher::new(s, h);
    while !m.step(s, usize::MAX) {}
    m.finish()
}

/// Marching tetrahedra over a grid, a few blocks of cells at a time (so a
/// web page can keep drawing between steps).
pub struct Mesher {
    lo: V,
    h: f64,
    n: [usize; 3],
    np: [usize; 3],
    nb: [usize; 3],
    next: usize,
    val: Vec<f32>,
    verts: Vec<[f32; 3]>,
    tris: Vec<[u32; 3]>,
    vmap: HashMap<(usize, usize), u32>,
}

const B: usize = 8;

impl Mesher {
    pub fn new(s: &Sdf, h: f64) -> Mesher {
        let (lo0, hi0) = s.bbox();
        let pad = 2.0 * h;
        let lo = [lo0[0] - pad, lo0[1] - pad, lo0[2] - pad];
        let hi = [hi0[0] + pad, hi0[1] + pad, hi0[2] + pad];
        let n = [
            ((hi[0] - lo[0]) / h).ceil() as usize,
            ((hi[1] - lo[1]) / h).ceil() as usize,
            ((hi[2] - lo[2]) / h).ceil() as usize,
        ];
        let np = [n[0] + 1, n[1] + 1, n[2] + 1];
        let nb = [n[0].div_ceil(B), n[1].div_ceil(B), n[2].div_ceil(B)];
        Mesher {
            lo,
            h,
            n,
            np,
            nb,
            next: 0,
            val: vec![f32::NAN; np[0] * np[1] * np[2]],
            verts: Vec::new(),
            tris: Vec::new(),
            vmap: HashMap::new(),
        }
    }

    /// How far along, 0 to 1.
    pub fn progress(&self) -> f32 {
        self.next as f32 / (self.nb[0] * self.nb[1] * self.nb[2]).max(1) as f32
    }

    /// Work through up to `blocks` blocks; true when finished.
    pub fn step(&mut self, s: &Sdf, blocks: usize) -> bool {
        let total = self.nb[0] * self.nb[1] * self.nb[2];
        let (lo, h, n, np) = (self.lo, self.h, self.n, self.np);
        let idx = |i: usize, j: usize, k: usize| (k * np[1] + j) * np[0] + i;
        let pos = |i: usize, j: usize, k: usize| -> V {
            [
                lo[0] + i as f64 * h,
                lo[1] + j as f64 * h,
                lo[2] + k as f64 * h,
            ]
        };
        let half_diag = (B as f64) * h * 3f64.sqrt() / 2.0;
        let mut done = 0;
        while self.next < total && done < blocks {
            let b = self.next;
            self.next += 1;
            done += 1;
            let bi = b % self.nb[0];
            let bj = (b / self.nb[0]) % self.nb[1];
            let bk = b / (self.nb[0] * self.nb[1]);
            let (i0, j0, k0) = (bi * B, bj * B, bk * B);
            let (i1, j1, k1) = ((i0 + B).min(n[0]), (j0 + B).min(n[1]), (k0 + B).min(n[2]));
            let c = [
                lo[0] + (i0 + i1) as f64 * h / 2.0,
                lo[1] + (j0 + j1) as f64 * h / 2.0,
                lo[2] + (k0 + k1) as f64 * h / 2.0,
            ];
            if s.eval(c).abs() > half_diag + h {
                continue;
            }
            for k in k0..=k1 {
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let id = idx(i, j, k);
                        if self.val[id].is_nan() {
                            let mut f = s.eval(pos(i, j, k)) as f32;
                            if f == 0.0 {
                                f = 1e-7;
                            }
                            self.val[id] = f;
                        }
                    }
                }
            }
            for k in k0..k1 {
                for j in j0..j1 {
                    for i in i0..i1 {
                        let corner =
                            |c: usize| (i + (c & 1), j + ((c >> 1) & 1), k + ((c >> 2) & 1));
                        let mut ids = [0usize; 8];
                        let mut fs = [0f32; 8];
                        for c in 0..8 {
                            let (a, bb, d) = corner(c);
                            ids[c] = idx(a, bb, d);
                            fs[c] = self.val[ids[c]];
                        }
                        let any_in = fs.iter().any(|f| *f < 0.0);
                        let any_out = fs.iter().any(|f| *f >= 0.0);
                        if !(any_in && any_out) {
                            continue;
                        }
                        for t in TETS {
                            let ti: [usize; 4] = [ids[t[0]], ids[t[1]], ids[t[2]], ids[t[3]]];
                            let tc: [(usize, usize, usize); 4] =
                                [corner(t[0]), corner(t[1]), corner(t[2]), corner(t[3])];
                            let tf: [f32; 4] = [fs[t[0]], fs[t[1]], fs[t[2]], fs[t[3]]];
                            tet(
                                &ti,
                                &tc,
                                &tf,
                                lo,
                                h,
                                &mut self.verts,
                                &mut self.tris,
                                &mut self.vmap,
                            );
                        }
                    }
                }
            }
        }
        self.next >= total
    }

    pub fn finish(self) -> Mesh {
        Mesh {
            verts: self.verts,
            tris: self.tris,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn tet(
    ti: &[usize; 4],
    tc: &[(usize, usize, usize); 4],
    tf: &[f32; 4],
    lo: V,
    h: f64,
    verts: &mut Vec<[f32; 3]>,
    tris: &mut Vec<[u32; 3]>,
    vmap: &mut HashMap<(usize, usize), u32>,
) {
    let inside: Vec<usize> = (0..4).filter(|&q| tf[q] < 0.0).collect();
    let outside: Vec<usize> = (0..4).filter(|&q| tf[q] >= 0.0).collect();
    if inside.is_empty() || outside.is_empty() {
        return;
    }
    let p = |q: usize| -> V {
        let (i, j, k) = tc[q];
        [
            lo[0] + i as f64 * h,
            lo[1] + j as f64 * h,
            lo[2] + k as f64 * h,
        ]
    };
    let mut vert = |a: usize, b: usize| -> u32 {
        let key = (ti[a].min(ti[b]), ti[a].max(ti[b]));
        if let Some(&v) = vmap.get(&key) {
            return v;
        }
        let (fa, fb) = (tf[a] as f64, tf[b] as f64);
        let t = (fa / (fa - fb)).clamp(0.001, 0.999);
        let q = add(p(a), mul(sub(p(b), p(a)), t));
        let id = verts.len() as u32;
        verts.push([q[0] as f32, q[1] as f32, q[2] as f32]);
        vmap.insert(key, id);
        id
    };
    // Orient each triangle so its normal points from inside to outside.
    // Decided on the edge midpoints (never degenerate), not on the
    // interpolated points, which can be nearly on top of each other.
    let dir = sub(p(outside[0]), p(inside[0]));
    let mid = |a: usize, b: usize| mul(add(p(a), p(b)), 0.5);
    let mut emit = |e: [(usize, usize); 3], tris: &mut Vec<[u32; 3]>| {
        let (m0, m1, m2) = (
            mid(e[0].0, e[0].1),
            mid(e[1].0, e[1].1),
            mid(e[2].0, e[2].1),
        );
        let nn = cross(sub(m1, m0), sub(m2, m0));
        let v = [
            vert(e[0].0, e[0].1),
            vert(e[1].0, e[1].1),
            vert(e[2].0, e[2].1),
        ];
        if dot(nn, dir) < 0.0 {
            tris.push([v[0], v[2], v[1]]);
        } else {
            tris.push(v);
        }
    };
    match inside.len() {
        1 | 3 => {
            let (solo, rest): (usize, Vec<usize>) = if inside.len() == 1 {
                (inside[0], outside.clone())
            } else {
                (outside[0], inside.clone())
            };
            emit([(solo, rest[0]), (solo, rest[1]), (solo, rest[2])], tris);
        }
        _ => {
            let (i0, i1) = (inside[0], inside[1]);
            let (o0, o1) = (outside[0], outside[1]);
            emit([(i0, o0), (i0, o1), (i1, o1)], tris);
            emit([(i0, o0), (i1, o1), (i1, o0)], tris);
        }
    }
}

// ------------------------------------------------------------ smoothing up

/// Move each vertex onto the true surface (a few Newton steps along the
/// distance function's gradient), at most `limit` mm.
pub fn project(m: &mut Mesh, s: &Sdf, limit: f64) {
    let e = 1e-3;
    for v in m.verts.iter_mut() {
        let p0 = [v[0] as f64, v[1] as f64, v[2] as f64];
        let mut p = p0;
        for _ in 0..3 {
            let f = s.eval(p);
            if f.abs() < 1e-5 {
                break;
            }
            let g = [
                (s.eval([p[0] + e, p[1], p[2]]) - s.eval([p[0] - e, p[1], p[2]])) / (2.0 * e),
                (s.eval([p[0], p[1] + e, p[2]]) - s.eval([p[0], p[1] - e, p[2]])) / (2.0 * e),
                (s.eval([p[0], p[1], p[2] + e]) - s.eval([p[0], p[1], p[2] - e])) / (2.0 * e),
            ];
            let g2 = dot(g, g);
            if g2 < 1e-6 {
                break;
            }
            p = sub(p, mul(g, f / g2));
        }
        let d = sub(p, p0);
        let l = norm(d);
        if l > limit {
            p = add(p0, mul(d, limit / l));
        }
        *v = [p[0] as f32, p[1] as f32, p[2] as f32];
    }
}

/// Plane quadric (area weighted) and the total area in the last slot, so
/// the error can be read as a mean squared distance.
type Quadric = [f64; 11];

fn quadric(n: V, d: f64, w: f64) -> Quadric {
    // plane n.p - d = 0
    let (a, b, c, e) = (n[0], n[1], n[2], -d);
    [
        w * a * a,
        w * a * b,
        w * a * c,
        w * a * e,
        w * b * b,
        w * b * c,
        w * b * e,
        w * c * c,
        w * c * e,
        w * e * e,
        w,
    ]
}
fn q_add(a: &Quadric, b: &Quadric) -> Quadric {
    let mut r = [0.0; 11];
    for i in 0..11 {
        r[i] = a[i] + b[i];
    }
    r
}
fn q_err(q: &Quadric, p: V) -> f64 {
    let (x, y, z) = (p[0], p[1], p[2]);
    (q[0] * x * x
        + 2.0 * q[1] * x * y
        + 2.0 * q[2] * x * z
        + 2.0 * q[3] * x
        + q[4] * y * y
        + 2.0 * q[5] * y * z
        + 2.0 * q[6] * y
        + q[7] * z * z
        + 2.0 * q[8] * z
        + q[9])
        / q[10].max(1e-12)
}
fn q_best(q: &Quadric) -> Option<V> {
    // solve A x = -b
    let a = [[q[0], q[1], q[2]], [q[1], q[4], q[5]], [q[2], q[5], q[7]]];
    let b = [-q[3], -q[6], -q[8]];
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    if det.abs() < 1e-9 {
        return None;
    }
    let col = |k: usize| {
        let mut m = a;
        for r in 0..3 {
            m[r][k] = b[r];
        }
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    Some([col(0) / det, col(1) / det, col(2) / det])
}

#[derive(PartialEq)]
struct Cand(f64, u32, u32, u32, u32);
impl Eq for Cand {}
impl PartialOrd for Cand {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Cand {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        // smallest cost first
        o.0.partial_cmp(&self.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    }
}

fn tri_normal(pos: &[V], t: &[u32; 3]) -> V {
    cross(
        sub(pos[t[1] as usize], pos[t[0] as usize]),
        sub(pos[t[2] as usize], pos[t[0] as usize]),
    )
}

/// Where to put the vertex an edge collapses to, and the error there.
fn place(q: &Quadric, a: V, b: V) -> (V, f64) {
    let mut best = (a, q_err(q, a));
    for c in [b, mul(add(a, b), 0.5)] {
        let e = q_err(q, c);
        if e < best.1 {
            best = (c, e);
        }
    }
    if let Some(x) = q_best(q) {
        // only if it stays near the edge
        let len = norm(sub(a, b));
        let mid = mul(add(a, b), 0.5);
        if norm(sub(x, mid)) < len {
            let e = q_err(q, x);
            if e < best.1 {
                best = (x, e);
            }
        }
    }
    (best.0, best.1.max(0.0))
}

fn neighbours(vtris: &[Vec<u32>], tris: &[[u32; 3]], alive: &[bool], v: u32, out: &mut Vec<u32>) {
    out.clear();
    for &t in &vtris[v as usize] {
        if alive[t as usize] {
            for &w in &tris[t as usize] {
                if w != v && !out.contains(&w) {
                    out.push(w);
                }
            }
        }
    }
}

/// Fewer triangles: collapse edges while the faces move less than
/// `max_err` mm (mean quadric error), keeping the surface closed and
/// unfolded.
pub fn simplify(m: &Mesh, max_err: f64) -> Mesh {
    let mut s = Simplifier::new(m, max_err);
    while !s.step(usize::MAX) {}
    s.finish()
}

/// Edge-collapse simplification, a number of steps at a time.
pub struct Simplifier {
    pos: Vec<V>,
    tris: Vec<[u32; 3]>,
    alive: Vec<bool>,
    vtris: Vec<Vec<u32>>,
    q: Vec<Quadric>,
    stamp: Vec<u32>,
    dead_v: Vec<bool>,
    limit: f64,
    heap: std::collections::BinaryHeap<Cand>,
    start: usize,
    na: Vec<u32>,
    nb: Vec<u32>,
    shared: Vec<u32>,
    moved: Vec<u32>,
}

impl Simplifier {
    pub fn new(m: &Mesh, max_err: f64) -> Simplifier {
        let nv = m.verts.len();
        let pos: Vec<V> = m
            .verts
            .iter()
            .map(|v| [v[0] as f64, v[1] as f64, v[2] as f64])
            .collect();
        let tris: Vec<[u32; 3]> = m.tris.clone();
        let mut vtris: Vec<Vec<u32>> = vec![Vec::new(); nv];
        for (i, t) in tris.iter().enumerate() {
            for &v in t {
                vtris[v as usize].push(i as u32);
            }
        }
        let mut q: Vec<Quadric> = vec![[0.0; 11]; nv];
        for t in &tris {
            let nn = tri_normal(&pos, t);
            let area = norm(nn) / 2.0;
            let n = unit(nn);
            if norm(n) < 0.5 {
                continue;
            }
            let qq = quadric(n, dot(n, pos[t[0] as usize]), area);
            for &v in t {
                q[v as usize] = q_add(&q[v as usize], &qq);
            }
        }
        let limit = max_err * max_err;
        let mut heap = std::collections::BinaryHeap::new();
        for t in &tris {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if a < b {
                    let qq = q_add(&q[a as usize], &q[b as usize]);
                    let (_, e) = place(&qq, pos[a as usize], pos[b as usize]);
                    if e <= limit {
                        heap.push(Cand(e, a, b, 0, 0));
                    }
                }
            }
        }
        let start = heap.len().max(1);
        Simplifier {
            alive: vec![true; tris.len()],
            stamp: vec![0; nv],
            dead_v: vec![false; nv],
            pos,
            tris,
            vtris,
            q,
            limit,
            heap,
            start,
            na: Vec::new(),
            nb: Vec::new(),
            shared: Vec::new(),
            moved: Vec::new(),
        }
    }

    /// Rough progress, 0 to 1.
    pub fn progress(&self) -> f32 {
        1.0 - (self.heap.len() as f32 / self.start as f32).min(1.0)
    }

    /// Look at up to `budget` candidate edges; true when finished.
    pub fn step(&mut self, budget: usize) -> bool {
        let mut n = 0;
        while n < budget {
            let Some(Cand(_, a, b, sa, sb)) = self.heap.pop() else {
                return true;
            };
            n += 1;
            self.try_collapse(a, b, sa, sb);
        }
        self.heap.is_empty()
    }

    fn try_collapse(&mut self, a: u32, b: u32, sa: u32, sb: u32) {
        let (ua, ub) = (a as usize, b as usize);
        if self.dead_v[ua] || self.dead_v[ub] || self.stamp[ua] != sa || self.stamp[ub] != sb {
            return;
        }
        let qq = q_add(&self.q[ua], &self.q[ub]);
        let (x, e) = place(&qq, self.pos[ua], self.pos[ub]);
        if e > self.limit {
            return;
        }
        // the triangles on the edge, and the link condition
        self.shared.clear();
        for &t in &self.vtris[ua] {
            if self.alive[t as usize] && self.tris[t as usize].contains(&b) {
                self.shared.push(t);
            }
        }
        if self.shared.len() != 2 {
            return;
        }
        neighbours(&self.vtris, &self.tris, &self.alive, a, &mut self.na);
        neighbours(&self.vtris, &self.tris, &self.alive, b, &mut self.nb);
        let common = self.na.iter().filter(|w| self.nb.contains(w)).count();
        if common != 2 || self.na.len() <= 3 || self.nb.len() <= 3 {
            return;
        }
        // no folded or squashed triangles after the move
        for &v in [a, b].iter() {
            for &t in &self.vtris[v as usize] {
                if !self.alive[t as usize] || self.shared.contains(&t) {
                    continue;
                }
                let old = self.tris[t as usize];
                let mut new = old;
                for w in new.iter_mut() {
                    if *w == a || *w == b {
                        *w = a;
                    }
                }
                let n0 = tri_normal(&self.pos, &old);
                let pt = |k: usize| {
                    if new[k] == a {
                        x
                    } else {
                        self.pos[new[k] as usize]
                    }
                };
                let (p0, p1, p2) = (pt(0), pt(1), pt(2));
                let n1 = cross(sub(p1, p0), sub(p2, p0));
                let (l0, l1) = (norm(n0), norm(n1));
                if l1 < 1e-12 || dot(n0, n1) < 0.3 * l0 * l1 {
                    return;
                }
                // keep triangles from getting needle thin
                let longest = norm(sub(p1, p0))
                    .max(norm(sub(p2, p1)))
                    .max(norm(sub(p0, p2)));
                if l1 / (longest * longest) < 0.002 {
                    return;
                }
            }
        }
        // collapse b into a
        for &t in &self.shared {
            self.alive[t as usize] = false;
        }
        self.moved.clear();
        self.moved.extend_from_slice(&self.vtris[ub]);
        for k in 0..self.moved.len() {
            let t = self.moved[k];
            if !self.alive[t as usize] {
                continue;
            }
            for w in self.tris[t as usize].iter_mut() {
                if *w == b {
                    *w = a;
                }
            }
            self.vtris[ua].push(t);
        }
        let alive = &self.alive;
        self.vtris[ua].retain(|&t| alive[t as usize]);
        self.vtris[ub].clear();
        self.dead_v[ub] = true;
        self.pos[ua] = x;
        self.q[ua] = qq;
        self.stamp[ua] += 1;
        neighbours(&self.vtris, &self.tris, &self.alive, a, &mut self.na);
        for k in 0..self.na.len() {
            let w = self.na[k];
            let (lo_, hi_) = if a < w { (a, w) } else { (w, a) };
            let q2 = q_add(&self.q[lo_ as usize], &self.q[hi_ as usize]);
            let (_, e2) = place(&q2, self.pos[lo_ as usize], self.pos[hi_ as usize]);
            if e2 <= self.limit {
                self.heap.push(Cand(
                    e2,
                    lo_,
                    hi_,
                    self.stamp[lo_ as usize],
                    self.stamp[hi_ as usize],
                ));
            }
        }
    }

    pub fn finish(self) -> Mesh {
        let nv = self.pos.len();
        let mut remap = vec![u32::MAX; nv];
        let mut verts = Vec::new();
        let mut out = Vec::new();
        for (i, t) in self.tris.iter().enumerate() {
            if !self.alive[i] {
                continue;
            }
            let mut nt = [0u32; 3];
            for k in 0..3 {
                let v = t[k] as usize;
                if remap[v] == u32::MAX {
                    remap[v] = verts.len() as u32;
                    let p = self.pos[v];
                    verts.push([p[0] as f32, p[1] as f32, p[2] as f32]);
                }
                nt[k] = remap[v];
            }
            out.push(nt);
        }
        Mesh { verts, tris: out }
    }
}

/// A print mesh made a little at a time: meshing, then simplifying.
pub struct Job {
    solid: Sdf,
    max_err: f64,
    mesher: Option<Mesher>,
    simp: Option<Simplifier>,
    done: Option<Mesh>,
}

impl Job {
    pub fn new(solid: Sdf, h: f64, max_err: f64) -> Job {
        let mesher = Mesher::new(&solid, h);
        Job {
            solid,
            max_err,
            mesher: Some(mesher),
            simp: None,
            done: None,
        }
    }

    /// A job that is already finished (a mesh made directly).
    pub fn ready(m: Mesh) -> Job {
        Job {
            solid: Sdf::Union(Vec::new()),
            max_err: 0.0,
            mesher: None,
            simp: None,
            done: Some(m),
        }
    }

    /// Do some work (roughly the same amount each call); the mesh when done.
    pub fn step(&mut self) -> Option<Mesh> {
        if let Some(m) = self.mesher.as_mut() {
            if m.step(&self.solid, 150) {
                let mesh = self.mesher.take().unwrap().finish();
                self.simp = Some(Simplifier::new(&mesh, self.max_err));
            }
            return None;
        }
        if let Some(s) = self.simp.as_mut() {
            if s.step(40_000) {
                self.done = Some(self.simp.take().unwrap().finish());
            } else {
                return None;
            }
        }
        self.done.take()
    }

    /// Rough progress, 0 to 1.
    pub fn progress(&self) -> f32 {
        if let Some(m) = &self.mesher {
            return 0.3 * m.progress();
        }
        if let Some(s) = &self.simp {
            return 0.3 + 0.7 * s.progress();
        }
        1.0
    }
}

/// Mesh a solid ready to print: cells of h mm, then simplified to within
/// max_err mm. (Pulling the points onto the surface first only adds noise
/// that stops the simplifying, so it is left out.)
pub fn mesh_fine(s: &Sdf, h: f64, max_err: f64) -> Mesh {
    simplify(&mesh(s, h), max_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sphere_mesh_is_closed_and_right_size() {
        let s = Sdf::Sphere {
            c: [0.0; 3],
            r: 10.0,
        };
        let m = mesh(&s, 0.5);
        assert!(m.is_closed());
        let v = m.volume();
        let exact = 4.0 / 3.0 * std::f64::consts::PI * 1000.0;
        assert!((v - exact).abs() / exact < 0.01, "{v} vs {exact}");
    }

    #[test]
    fn tube_with_hull_and_cut() {
        // a tube with a convex lump, cut flat
        let tube = Sdf::diff(
            Sdf::union(vec![
                Sdf::Cyl {
                    o: [0.0; 3],
                    a: [0.0, 0.0, 1.0],
                    r: 10.0,
                    t0: -5.0,
                    t1: 20.0,
                },
                Sdf::hull(&[
                    [0.0, 0.0, 0.0],
                    [15.0, 0.0, 0.0],
                    [0.0, 15.0, 0.0],
                    [0.0, 0.0, 15.0],
                ]),
            ]),
            Sdf::Cyl {
                o: [0.0; 3],
                a: [0.0, 0.0, 1.0],
                r: 7.0,
                t0: -10.0,
                t1: 30.0,
            },
        );
        let s = Sdf::Inter(vec![tube, Sdf::Above { z: 0.0 }]);
        let m = mesh(&s, 0.5);
        assert!(m.is_closed());
        let f = mesh_fine(&s, 0.5, 0.02);
        assert!(f.is_closed(), "simplified mesh not closed");
        assert!(
            f.tris.len() * 3 < m.tris.len(),
            "{} vs {}",
            f.tris.len(),
            m.tris.len()
        );
        assert!((f.volume() - m.volume()).abs() / m.volume() < 0.02);
        assert!(m.volume() > 0.0);
        let (lo, _) = m.bounds();
        assert!(lo[2] > -0.6);
    }

    #[test]
    fn hull_of_cube_points() {
        let mut pts = Vec::new();
        for x in [0.0, 1.0] {
            for y in [0.0, 1.0] {
                for z in [0.0, 1.0] {
                    pts.push([x, y, z]);
                }
            }
        }
        pts.push([0.5, 0.5, 0.5]);
        let pl = hull_planes(&pts);
        assert_eq!(pl.len(), 6);
    }
}
