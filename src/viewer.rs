// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The 3D view of a printed part: a mesh with true sharp edges, and a
//! small renderer with a depth buffer, smooth shading and edge lines.
//!
//! The mesh is made by dual contouring: each grid cell the surface passes
//! through gets one point, put where the surface planes in that cell meet,
//! so edges and corners come out straight and sharp instead of saw-toothed.
//! The shading uses the true direction of the surface, not the triangles'.
//! It all runs on the CPU, so it looks the same on every computer and in
//! the web version.

use crate::mesh::{add, cross, dot, mul, sub, unit, Mesh, Sdf, V};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

/// A mesh ready to draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewMesh {
    pub verts: Vec<[f32; 3]>,
    pub tris: Vec<[u32; 3]>,
    /// Surface direction at each triangle's three corners.
    pub normals: Vec<[[f32; 3]; 3]>,
    /// How open each corner is to the light: 1 = fully, less in recesses.
    pub open: Vec<[f32; 3]>,
    /// Sharp edges, drawn as thin lines.
    pub edges: Vec<[u32; 2]>,
    /// Each triangle's own colour; empty = all in the scene's colour.
    pub colours: Vec<[u8; 3]>,
}

/// Building up a picture from simple coloured shapes (the frame views).
impl ViewMesh {
    fn point(&mut self, p: V) -> u32 {
        self.verts.push(f3(p));
        self.verts.len() as u32 - 1
    }

    fn tri(&mut self, t: [u32; 3], n: [V; 3], col: [u8; 3]) {
        self.tris.push(t);
        self.normals.push(n.map(f3));
        self.open.push([1.0; 3]);
        self.colours.push(col);
    }

    /// A flat convex face, its front facing `out`, with a line round it.
    pub fn face(&mut self, pts: &[V], out: V, col: [u8; 3]) {
        if pts.len() < 3 {
            return;
        }
        let mut n = unit(cross(sub(pts[1], pts[0]), sub(pts[2], pts[0])));
        if dot(n, out) < 0.0 {
            n = mul(n, -1.0);
        }
        let i: Vec<u32> = pts.iter().map(|p| self.point(*p)).collect();
        for k in 1..i.len() - 1 {
            self.tri([i[0], i[k], i[k + 1]], [n; 3], col);
        }
        for k in 0..i.len() {
            self.edges.push([i[k], i[(k + 1) % i.len()]]);
        }
    }

    /// A round pipe from a to b.
    pub fn pipe(&mut self, a: V, b: V, r: f64, col: [u8; 3]) {
        const N: usize = 24;
        let d = unit(sub(b, a));
        let x = across(d);
        let y = cross(d, x);
        let dir: [V; N] = std::array::from_fn(|k| {
            let t = std::f64::consts::TAU * k as f64 / N as f64;
            add(mul(x, t.cos()), mul(y, t.sin()))
        });
        let rings = [a, b].map(|c| dir.map(|n| self.point(add(c, mul(n, r)))));
        let ends = [(a, mul(d, -1.0)), (b, d)].map(|(c, n)| (self.point(c), n));
        for k in 0..N {
            let j = (k + 1) % N;
            let (p, q) = (dir[k], dir[j]);
            self.tri([rings[0][k], rings[0][j], rings[1][j]], [p, q, q], col);
            self.tri([rings[0][k], rings[1][j], rings[1][k]], [p, q, p], col);
            for (e, ring) in ends.iter().zip(&rings) {
                self.tri([e.0, ring[k], ring[j]], [e.1; 3], col);
                self.edges.push([ring[k], ring[j]]);
            }
        }
    }

    /// A ball.
    pub fn ball(&mut self, c: V, r: f64, col: [u8; 3]) {
        const N: usize = 24;
        const M: usize = 12;
        let dir = |i: usize, k: usize| {
            let t = std::f64::consts::PI * i as f64 / M as f64;
            let u = std::f64::consts::TAU * (k % N) as f64 / N as f64;
            [t.sin() * u.cos(), t.sin() * u.sin(), t.cos()]
        };
        let first = self.verts.len() as u32;
        for i in 0..=M {
            for k in 0..N {
                self.point(add(c, mul(dir(i, k), r)));
            }
        }
        let at = |i: usize, k: usize| first + (i * N + k % N) as u32;
        for i in 0..M {
            for k in 0..N {
                let n = [dir(i, k), dir(i + 1, k), dir(i + 1, k + 1), dir(i, k + 1)];
                let v = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
                if i + 1 < M {
                    self.tri([v[0], v[1], v[2]], [n[0], n[1], n[2]], col);
                }
                if i > 0 {
                    self.tri([v[0], v[2], v[3]], [n[0], n[2], n[3]], col);
                }
            }
        }
    }

    /// A board from a to b: sx across toward `toward` (square to the board),
    /// sy across the other way.
    pub fn board(&mut self, a: V, b: V, toward: V, sx: f64, sy: f64, col: [u8; 3]) {
        let d = unit(sub(b, a));
        let mut o = sub(toward, mul(d, dot(toward, d)));
        if dot(o, o) < 1e-12 {
            o = across(d);
        }
        let o = unit(o);
        let y = cross(d, o);
        let at = |c: V, i: f64, j: f64| add(c, add(mul(o, i * sx / 2.0), mul(y, j * sy / 2.0)));
        let ring = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
        for (c, n) in [(a, mul(d, -1.0)), (b, d)] {
            self.face(&ring.map(|(i, j)| at(c, i, j)), n, col);
        }
        for (k, n) in [y, mul(o, -1.0), mul(y, -1.0), o].into_iter().enumerate() {
            let ((i, j), (g, h)) = (ring[k], ring[(k + 1) % 4]);
            self.face(
                &[at(a, i, j), at(a, g, h), at(b, g, h), at(b, i, j)],
                n,
                col,
            );
        }
    }
}

/// Some direction square to d.
fn across(d: V) -> V {
    let z = if d[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    unit(cross(z, d))
}

impl ViewMesh {
    /// Rough size in memory, bytes.
    pub fn bytes(&self) -> usize {
        self.verts.len() * 12 + self.tris.len() * 63 + self.edges.len() * 8
    }
}

impl ViewMesh {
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

    /// From a mesh made of flat faces (the solid models).
    pub fn flat(m: &Mesh) -> ViewMesh {
        let p = |i: u32| {
            let v = m.verts[i as usize];
            [v[0] as f64, v[1] as f64, v[2] as f64]
        };
        // the same point may be listed more than once: join them up, so
        // the edges between the faces are found
        let mut seen: HashMap<[i64; 3], u32> = HashMap::new();
        let mut verts = Vec::new();
        let map: Vec<u32> = m
            .verts
            .iter()
            .map(|v| {
                let key = [
                    (v[0] as f64 * 1e4).round() as i64,
                    (v[1] as f64 * 1e4).round() as i64,
                    (v[2] as f64 * 1e4).round() as i64,
                ];
                *seen.entry(key).or_insert_with(|| {
                    verts.push(*v);
                    verts.len() as u32 - 1
                })
            })
            .collect();
        let mut out = ViewMesh {
            verts,
            ..Default::default()
        };
        for t in &m.tris {
            let n = f3(unit(cross(sub(p(t[1]), p(t[0])), sub(p(t[2]), p(t[0])))));
            out.tris.push(t.map(|i| map[i as usize]));
            out.normals.push([n; 3]);
            out.open.push([1.0; 3]);
        }
        out.find_edges(12.0);
        out
    }

    /// From an STL file, binary or text (as made by OpenSCAD). Curved faces
    /// come as strips of flat ones: neighbours that meet at less than 28 deg
    /// are shaded as one smooth face, and sharper edges get a line.
    pub fn from_stl(bytes: &[u8]) -> Option<ViewMesh> {
        let mut pts: Vec<[f32; 3]> = Vec::new();
        let count = bytes
            .get(80..84)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
        if count.is_some_and(|n| n.checked_mul(50).map(|x| x + 84) == Some(bytes.len())) {
            for t in bytes[84..].chunks_exact(50) {
                for k in 0..3 {
                    pts.push(std::array::from_fn(|c| {
                        let i = 12 + 12 * k + 4 * c;
                        f32::from_le_bytes([t[i], t[i + 1], t[i + 2], t[i + 3]])
                    }));
                }
            }
        } else {
            for l in std::str::from_utf8(bytes).ok()?.lines() {
                if let Some(v) = l.trim_start().strip_prefix("vertex") {
                    let mut n = v.split_whitespace().map(|x| x.parse::<f32>());
                    let mut next = || n.next()?.ok();
                    pts.push([next()?, next()?, next()?]);
                }
            }
        }
        if pts.is_empty() || pts.len() % 3 != 0 || pts.iter().flatten().any(|x| !x.is_finite()) {
            return None;
        }
        // corners at the same place are one point
        let mut seen: HashMap<[i64; 3], u32> = HashMap::new();
        let mut out = ViewMesh::default();
        let idx: Vec<u32> = pts
            .iter()
            .map(|v| {
                *seen
                    .entry(v.map(|x| (x as f64 * 1e4).round() as i64))
                    .or_insert_with(|| {
                        out.verts.push(*v);
                        out.verts.len() as u32 - 1
                    })
            })
            .collect();
        let p = |i: u32| out.verts[i as usize].map(|x| x as f64);
        // each triangle's direction and height (hair-thin ones have no
        // direction worth using)
        let mut faces: Vec<(V, bool)> = Vec::new();
        let mut heights: Vec<f64> = Vec::new();
        let mut round: Vec<Vec<(u32, f64)>> = vec![Vec::new(); out.verts.len()];
        for t in idx.chunks_exact(3) {
            let t = [t[0], t[1], t[2]];
            if t[0] == t[1] || t[1] == t[2] || t[2] == t[0] {
                continue;
            }
            let q = t.map(p);
            let n = cross(sub(q[1], q[0]), sub(q[2], q[0]));
            let twice = dot(n, n).sqrt();
            let long = (0..3)
                .map(|k| {
                    let e = sub(q[(k + 1) % 3], q[k]);
                    dot(e, e).sqrt()
                })
                .fold(0.0, f64::max);
            let sound = twice > 0.005 * long;
            heights.push(twice / long.max(1e-9));
            let k = faces.len() as u32;
            faces.push((if sound { unit(n) } else { [0.0; 3] }, sound));
            for i in t {
                round[i as usize].push((k, twice));
            }
            out.tris.push(t);
            out.open.push([1.0; 3]);
        }
        let limit = 28f64.to_radians().cos();
        for (k, t) in out.tris.iter().enumerate() {
            let own = if faces[k].1 {
                faces[k].0
            } else {
                // take the direction of the largest face beside it
                t.iter()
                    .flat_map(|i| &round[*i as usize])
                    .filter(|x| faces[x.0 as usize].1)
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or([0.0, 0.0, 1.0], |x| faces[x.0 as usize].0)
            };
            out.normals.push(t.map(|i| {
                let mut sum = [0.0; 3];
                for (f, area) in &round[i as usize] {
                    let (n, sound) = faces[*f as usize];
                    if sound && dot(n, own) > limit {
                        sum = add(sum, mul(n, *area));
                    }
                }
                f3(if dot(sum, sum) > 0.0 { unit(sum) } else { own })
            }));
        }
        // lines between faces that meet at more than that. Slivers (such as
        // the 0.3 mm steps where a joint's pieces overlap) don't count.
        let (lo, hi) = out.bounds();
        let size = (0..3).map(|k| (hi[k] - lo[k]) as f64).fold(0.0, f64::max);
        let least = (0.004 * size).min(0.4);
        let mut half: HashMap<(u32, u32), usize> = HashMap::with_capacity(2 * out.tris.len());
        for (k, t) in out.tris.iter().enumerate() {
            for j in 0..3 {
                let (a, b) = (t[j], t[(j + 1) % 3]);
                let key = (a.min(b), a.max(b));
                if let Some(o) = half.remove(&key) {
                    let side = |k: usize| {
                        if faces[k].1 {
                            faces[k].0
                        } else {
                            out.normals[k][0].map(|x| x as f64)
                        }
                    };
                    if heights[o].min(heights[k]) > least && dot(side(o), side(k)) < limit {
                        out.edges.push([a, b]);
                    }
                } else {
                    half.insert(key, k);
                }
            }
        }
        Some(out)
    }

    /// Mesh edges where the surface turns by more than `deg`.
    fn find_edges(&mut self, deg: f32) {
        let limit = deg.to_radians().cos();
        // edge -> surface direction beside it, from the first triangle
        let mut half: HashMap<(u32, u32), [f32; 3]> = HashMap::with_capacity(self.tris.len() * 2);
        let mut edges = Vec::new();
        for (t, n) in self.tris.iter().zip(&self.normals) {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if a == b {
                    continue;
                }
                let (na, nb) = (n[k], n[(k + 1) % 3]);
                let m = [na[0] + nb[0], na[1] + nb[1], na[2] + nb[2]];
                let key = (a.min(b), a.max(b));
                if let Some(o) = half.remove(&key) {
                    let d = o[0] * m[0] + o[1] * m[1] + o[2] * m[2];
                    let l = (len2(o) * len2(m)).sqrt();
                    if d < limit * l {
                        edges.push([key.0, key.1]);
                    }
                } else {
                    half.insert(key, m);
                }
            }
        }
        self.edges = edges;
    }

    /// Close small gaps in the edge lines and drop stray specks (h = the
    /// size of the smallest cells).
    fn tidy_edges(&mut self, h: f32) {
        let v = &self.verts;
        let to = |a: u32, b: u32| {
            let (a, b) = (v[a as usize], v[b as usize]);
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
        };
        let mut ends: HashMap<u32, Vec<u32>> = HashMap::new();
        for e in &self.edges {
            ends.entry(e[0]).or_default().push(e[1]);
            ends.entry(e[1]).or_default().push(e[0]);
        }
        // loose ends, and the way each one points
        let mut loose: Vec<(u32, [f32; 3])> = ends
            .iter()
            .filter(|(_, n)| n.len() == 1)
            .map(|(a, n)| (*a, to(n[0], *a)))
            .collect();
        loose.sort_by_key(|x| x.0);
        let cell = |p: [f32; 3]| p.map(|x| (x / (4.0 * h)).floor() as i32);
        let mut grid: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
        for (i, l) in loose.iter().enumerate() {
            grid.entry(cell(v[l.0 as usize])).or_default().push(i);
        }
        let along = |a: [f32; 3], b: [f32; 3]| {
            (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (len2(a) * len2(b)).sqrt().max(1e-9)
        };
        let mut used = vec![false; loose.len()];
        let mut extra = Vec::new();
        for i in 0..loose.len() {
            if used[i] {
                continue;
            }
            let (a, da) = loose[i];
            let c = cell(v[a as usize]);
            let mut best: Option<(f32, usize)> = None;
            for k in 0..27 {
                let g = [c[0] + k % 3 - 1, c[1] + k / 3 % 3 - 1, c[2] + k / 9 - 1];
                for &j in grid.get(&g).into_iter().flatten() {
                    let (b, db) = loose[j];
                    let d = to(a, b);
                    let l = len2(d).sqrt();
                    let back = [-d[0], -d[1], -d[2]];
                    if j != i
                        && !used[j]
                        && l < 4.0 * h
                        && along(da, d) > 0.85
                        && along(db, back) > 0.85
                        && best.map_or(true, |x| l < x.0)
                    {
                        best = Some((l, j));
                    }
                }
            }
            if let Some((_, j)) = best {
                used[i] = true;
                used[j] = true;
                extra.push([a, loose[j].0]);
            }
        }
        for e in &extra {
            ends.entry(e[0]).or_default().push(e[1]);
            ends.entry(e[1]).or_default().push(e[0]);
        }
        self.edges.extend(extra);
        // total length of each joined-up line
        let mut group: HashMap<u32, usize> = HashMap::new();
        let mut long: Vec<f32> = Vec::new();
        for e in &self.edges {
            if group.contains_key(&e[0]) {
                continue;
            }
            let id = long.len();
            let mut sum = 0.0;
            let mut todo = vec![e[0]];
            group.insert(e[0], id);
            while let Some(a) = todo.pop() {
                for &b in &ends[&a] {
                    sum += 0.5 * len2(to(a, b)).sqrt();
                    if let std::collections::hash_map::Entry::Vacant(x) = group.entry(b) {
                        x.insert(id);
                        todo.push(b);
                    }
                }
            }
            long.push(sum);
        }
        self.edges.retain(|e| long[group[&e[0]]] > 16.0 * h);
    }
}

fn len2(a: [f32; 3]) -> f32 {
    a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}
fn f3(v: V) -> [f32; 3] {
    [v[0] as f32, v[1] as f32, v[2] as f32]
}

// ------------------------------------------------------------ meshing

/// Flat face `a` stays above `b` everywhere within r of the point where
/// their values are va and vb (they part no faster than their directions
/// differ).
fn above(a: V, va: f64, b: V, vb: f64, r: f64) -> bool {
    let d = sub(a, b);
    va - vb >= dot(d, d).sqrt() * r * 1.01 - 1e-9
}

/// The solid with everything left out that cannot matter within r of c
/// (no shape's value changes faster than the distance moved), and its value
/// at c. Makes the many evaluations in one small cube quick.
fn prune(s: &Sdf, c: V, r: f64) -> (Sdf, f64) {
    let r2 = 2.02 * r;
    let one = |mut k: Vec<Sdf>, all: fn(Vec<Sdf>) -> Sdf| {
        if k.len() == 1 {
            k.pop().unwrap()
        } else {
            all(k)
        }
    };
    match s {
        Sdf::Convex { planes, lo, hi } => {
            let mut top = (f64::MIN, [0.0; 3]);
            let v: Vec<f64> = planes
                .iter()
                .map(|(n, d)| {
                    let x = dot(*n, c) - d;
                    if x > top.0 {
                        top = (x, *n);
                    }
                    x
                })
                .collect();
            let mut keep = Vec::new();
            for ((n, d), x) in planes.iter().zip(&v) {
                if *x == top.0 && *n == top.1 {
                    if !keep.contains(&(*n, *d)) {
                        keep.push((*n, *d));
                    }
                } else if *x > top.0 - r2 && !above(top.1, top.0, *n, *x, r) {
                    keep.push((*n, *d));
                }
            }
            (
                Sdf::Convex {
                    planes: keep,
                    lo: *lo,
                    hi: *hi,
                },
                top.0,
            )
        }
        Sdf::Union(v) => {
            // (a piece is given up as soon as it is clearly too far away)
            let mut low = f64::MAX;
            let vals: Vec<f64> = v
                .iter()
                .map(|s| {
                    let x = slope(s, c, low + r2 + 1e-6).0;
                    low = low.min(x);
                    x
                })
                .collect();
            let mut k: Vec<Sdf> = v
                .iter()
                .zip(&vals)
                .filter(|x| *x.1 <= low + r2)
                .map(|x| prune(x.0, c, r).0)
                .collect();
            // a convex piece wholly inside another one here
            let mut i = 0;
            while i < k.len() {
                let inside = |a: &Sdf, b: &Sdf| match (a, b) {
                    // (not worth finding out for very round pieces)
                    (Sdf::Convex { planes: a, .. }, Sdf::Convex { planes: b, .. })
                        if a.len() * b.len() < 300 =>
                    {
                        a.iter().any(|(n, d)| {
                            let x = dot(*n, c) - d;
                            b.iter().all(|(m, e)| above(*n, x, *m, dot(*m, c) - e, r))
                        })
                    }
                    _ => false,
                };
                if (0..k.len()).any(|j| j != i && inside(&k[i], &k[j])) {
                    k.remove(i);
                } else {
                    i += 1;
                }
            }
            (one(k, Sdf::Union), low)
        }
        Sdf::Inter(v) => {
            let vals: Vec<f64> = v.iter().map(|s| value(s, c)).collect();
            let top = vals.iter().cloned().fold(f64::MIN, f64::max);
            let mut k: Vec<Sdf> = Vec::new();
            // convex pieces make one convex piece
            let mut faces: Vec<(V, f64)> = Vec::new();
            for (s, x) in v.iter().zip(&vals) {
                if *x < top - r2 {
                    continue;
                }
                match prune(s, c, r).0 {
                    Sdf::Convex { planes, .. } => faces.extend(planes),
                    Sdf::Above { z } => faces.push(([0.0, 0.0, -1.0], -z)),
                    s => k.push(s),
                }
            }
            if !faces.is_empty() {
                let all = Sdf::Convex {
                    planes: faces,
                    lo: [0.0; 3],
                    hi: [0.0; 3],
                };
                k.push(prune(&all, c, r).0);
            }
            (one(k, Sdf::Inter), top)
        }
        Sdf::Diff(a, b) => {
            let (va, vb) = (value(a, c), value(b, c));
            let top = va.max(-vb);
            let s = if -vb < top - r2 {
                prune(a, c, r).0
            } else if va < top - r2 {
                Sdf::diff(Sdf::Above { z: -1e9 }, prune(b, c, r).0)
            } else {
                Sdf::diff(prune(a, c, r).0, prune(b, c, r).0)
            };
            (s, top)
        }
        _ => (s.clone(), value(s, c)),
    }
}

/// Length and direction.
fn away(v: V) -> (f64, V) {
    let l = dot(v, v).sqrt();
    (l, mul(v, 1.0 / l.max(1e-12)))
}

/// A long shape's side cut off square at t0 and t1 along a.
fn capped(side: (f64, V), a: V, t: f64, t0: f64, t1: f64) -> (f64, V) {
    let end = if t0 - t > t - t1 {
        (t0 - t, mul(a, -1.0))
    } else {
        (t - t1, a)
    };
    if side.0 > 0.0 && end.0 > 0.0 {
        let (l, n) = away(add(mul(side.1, side.0), mul(end.1, end.0)));
        (l, n)
    } else if side.0 >= end.0 {
        side
    } else {
        end
    }
}

/// Distance to a convex polygon (anticlockwise) and the way it grows.
fn poly_slope(p: [f64; 2], pts: &[[f64; 2]]) -> (f64, [f64; 2]) {
    let mut best = (f64::MAX, [0.0; 2]);
    let mut inside = true;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let e = [b[0] - a[0], b[1] - a[1]];
        let w = [p[0] - a[0], p[1] - a[1]];
        let l2 = e[0] * e[0] + e[1] * e[1];
        let t = ((w[0] * e[0] + w[1] * e[1]) / l2.max(1e-18)).clamp(0.0, 1.0);
        let q = [w[0] - e[0] * t, w[1] - e[1] * t];
        let d = (q[0] * q[0] + q[1] * q[1]).sqrt();
        if e[0] * w[1] - e[1] * w[0] < 0.0 {
            inside = false;
        }
        if d < best.0 {
            let l = l2.sqrt().max(1e-9);
            // right on the line: straight out from it
            let n = if d < 1e-7 {
                [e[1] / l, -e[0] / l]
            } else {
                [q[0] / d, q[1] / d]
            };
            best = (d, n);
        }
    }
    if inside {
        let n = if best.0 < 1e-7 {
            best.1
        } else {
            [-best.1[0], -best.1[1]]
        };
        (-best.0, n)
    } else {
        best
    }
}

/// The solid's value at p.
fn value(s: &Sdf, p: V) -> f64 {
    slope(s, p, f64::MAX).0
}

/// The solid's value at p and the direction it grows in. Once that is known
/// to be over `enough`, any value over it will do.
fn slope(s: &Sdf, p: V, enough: f64) -> (f64, V) {
    match s {
        Sdf::Sphere { c, r } => {
            let q = sub(p, *c);
            let l = dot(q, q).sqrt();
            (l - r, mul(q, 1.0 / l.max(1e-12)))
        }
        Sdf::Convex { planes, .. } => {
            let mut best = (f64::MIN, [0.0; 3]);
            for (n, d) in planes {
                let v = dot(*n, p) - d;
                if v > best.0 {
                    best = (v, *n);
                    if v > enough {
                        break;
                    }
                }
            }
            best
        }
        Sdf::Above { z } => (z - p[2], [0.0, 0.0, -1.0]),
        Sdf::Union(v) => {
            let mut best = (f64::MAX, [0.0; 3]);
            for s in v {
                let x = slope(s, p, best.0.min(enough));
                if x.0 < best.0 {
                    best = x;
                }
            }
            best
        }
        Sdf::Inter(v) => {
            let mut best = (f64::MIN, [0.0; 3]);
            for s in v {
                let x = slope(s, p, enough);
                if x.0 > best.0 {
                    best = x;
                    if x.0 > enough {
                        break;
                    }
                }
            }
            best
        }
        Sdf::Diff(a, b) => {
            let x = slope(a, p, enough);
            if x.0 > enough {
                return x;
            }
            let y = slope(b, p, f64::MAX);
            if x.0 >= -y.0 {
                x
            } else {
                (-y.0, mul(y.1, -1.0))
            }
        }
        Sdf::Cyl { o, a, r, t0, t1 } => {
            let q = sub(p, *o);
            let t = dot(q, *a);
            let (rad, out) = away(sub(q, mul(*a, t)));
            capped((rad - r, out), *a, t, *t0, *t1)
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
            let (rad, out) = away(sub(q, mul(*a, t)));
            let (d, n) = poly_slope([rad, t], &[[-r0, *t0], [*r0, *t0], [*r1, *t1], [-r1, *t1]]);
            (d, add(mul(out, n[0]), mul(*a, n[1])))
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
            let (rad, out) = away(sub(q, mul(*a, t)));
            let mut side = (rad - r, out);
            let k = r * std::f64::consts::FRAC_1_SQRT_2;
            let (d, n) = poly_slope([u, w], &[[k, -k], [2.0 * k, 0.0], [k, k]]);
            if d < side.0 {
                side = (d, add(mul(*x, n[0]), mul(*y, n[1])));
            }
            if u - (r + cap) > side.0 {
                side = (u - (r + cap), *x);
            }
            capped(side, *a, t, *t0, *t1)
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
            let (d2, n) = crate::mesh::drop_slope(dot(q, *x), dot(q, *y), *r, *tip, *d);
            let out = add(mul(*x, n[0]), mul(*y, n[1]));
            let k = (g[1] - g[0]) / (t1 - t0);
            if k == 0.0 {
                return capped((d2 - g[0], out), *a, t, *t0, *t1);
            }
            let l = (1.0 + k * k).sqrt();
            let mut best = (
                (d2 - g[0] - k * (t - t0)) / l,
                mul(add(out, mul(*a, -k)), 1.0 / l),
            );
            for end in [(t0 - t, mul(*a, -1.0)), (t - t1, *a)] {
                if end.0 > best.0 {
                    best = end;
                }
            }
            best
        }
        Sdf::Capsule { a, b, r } => {
            let (ab, q) = (sub(*b, *a), sub(p, *a));
            let t = (dot(q, ab) / dot(ab, ab).max(1e-18)).clamp(0.0, 1.0);
            let (d, n) = away(sub(q, mul(ab, t)));
            (d - r, n)
        }
        _ => {
            let v = s.eval(p);
            if v > enough {
                return (v, [0.0; 3]);
            }
            let e = 1e-5;
            let f = |k: usize, d: f64| {
                let mut q = p;
                q[k] += d;
                s.eval(q)
            };
            (
                v,
                unit([f(0, e) - f(0, -e), f(1, e) - f(1, -e), f(2, e) - f(2, -e)]),
            )
        }
    }
}

/// Direction the surface faces at p.
fn grad(s: &Sdf, p: V) -> V {
    slope(s, p, f64::MAX).1
}

/// Eigenvalues and vectors (columns) of a symmetric 3x3 matrix (Jacobi).
fn eigen(mut a: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..12 {
        let mut off = 0.0;
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            off += a[p][q] * a[p][q];
            if a[p][q].abs() < 1e-14 {
                continue;
            }
            let th = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = th.signum() / (th.abs() + (th * th + 1.0).sqrt());
            let t = if th == 0.0 { 1.0 } else { t };
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for k in 0..3 {
                let (x, y) = (a[k][p], a[k][q]);
                a[k][p] = c * x - s * y;
                a[k][q] = s * x + c * y;
            }
            for k in 0..3 {
                let (x, y) = (a[p][k], a[q][k]);
                a[p][k] = c * x - s * y;
                a[q][k] = s * x + c * y;
            }
            for row in v.iter_mut() {
                let (x, y) = (row[p], row[q]);
                row[p] = c * x - s * y;
                row[q] = s * x + c * y;
            }
        }
        if off < 1e-20 {
            break;
        }
    }
    ([a[0][0], a[1][1], a[2][2]], v)
}

/// The point nearest the middle of `hits` that lies on all their planes,
/// using only the directions well fixed by them (eigenvalue over `cut`).
fn meet(hits: &[(V, V)], mid: V, cut: f64) -> V {
    let mut a = [[0.0; 3]; 3];
    let mut b = [0.0; 3];
    for (p, n) in hits {
        let d = dot(*n, sub(*p, mid));
        for i in 0..3 {
            for j in 0..3 {
                a[i][j] += n[i] * n[j];
            }
            b[i] += n[i] * d;
        }
    }
    let (val, vec) = eigen(a);
    let top = val.iter().cloned().fold(0.0, f64::max);
    let mut x = mid;
    for k in 0..3 {
        if val[k] > cut * top {
            let e = [vec[0][k], vec[1][k], vec[2][k]];
            x = add(x, mul(e, dot(e, b) / val[k]));
        }
    }
    x
}

/// Every flat face the solid can still have is one and the same plane.
fn one_plane(s: &Sdf) -> bool {
    fn go(s: &Sdf, sign: f64, found: &mut Option<(V, f64)>) -> bool {
        let mut same = |n: V, d: f64| {
            let (n, d) = (mul(n, sign), d * sign);
            match found {
                None => {
                    *found = Some((n, d));
                    true
                }
                Some((m, e)) => dot(*m, n) > 1.0 - 1e-10 && (*e - d).abs() < 1e-5,
            }
        };
        match s {
            Sdf::Convex { planes, .. } => planes.iter().all(|(n, d)| same(*n, *d)),
            Sdf::Above { z } => *z < -1e8 || same([0.0, 0.0, -1.0], -z),
            Sdf::Union(v) | Sdf::Inter(v) => v.iter().all(|s| go(s, sign, found)),
            Sdf::Diff(a, b) => go(a, sign, found) && go(b, -sign, found),
            _ => false,
        }
    }
    go(s, 1.0, &mut None)
}

/// If the solid within r of c is one smoothly curved face, its radius.
fn one_curve(s: &Sdf, c: V, r: f64) -> Option<f64> {
    match s {
        Sdf::Sphere { r, .. } | Sdf::Capsule { r, .. } => Some(*r),
        Sdf::Cyl {
            o,
            a,
            r: rad,
            t0,
            t1,
        } => {
            let t = dot(sub(c, *o), *a);
            (t - r > *t0 && t + r < *t1).then_some(*rad)
        }
        Sdf::Diff(a, b) => match **a {
            Sdf::Above { z } if z < -1e8 => one_curve(b, c, r),
            _ => None,
        },
        _ => None,
    }
}

/// A cube of space: split in eight, or a cell with one point of the
/// surface, or away from the surface altogether.
enum Node {
    Away,
    Split([u32; 8]),
    Cell(u32),
}

struct Cell {
    /// corner and size, in the smallest cells
    at: [i32; 3],
    size: i32,
    /// which of its 8 corners are inside the solid
    ins: [bool; 8],
    /// the solid near this cell, and further round it
    near: Sdf,
    wide: Arc<Sdf>,
    vert: Option<u32>,
}

struct Tree {
    /// A normal cell, in the smallest cells: along knife edges and thin lips
    /// they are split this much finer.
    fine: i32,
    wanted: Arc<AtomicBool>,
    lo: V,
    h: f64,
    root: i32,
    nodes: Vec<Node>,
    cells: Vec<Cell>,
    /// largest flat cell (smallest cells) and how far the shading looks
    flat_max: i32,
    reach: f64,
}

impl Tree {
    fn pos(&self, at: [i32; 3]) -> V {
        [
            self.lo[0] + at[0] as f64 * self.h,
            self.lo[1] + at[1] as f64 * self.h,
            self.lo[2] + at[2] as f64 * self.h,
        ]
    }

    fn build(&mut self, s: &Sdf, wide: Option<Arc<Sdf>>, at: [i32; 3], size: i32) -> u32 {
        let side = size as f64 * self.h;
        let c = add(self.pos(at), mul([1.0; 3], side / 2.0));
        let r = side * 3f64.sqrt() / 2.0;
        let id = self.nodes.len() as u32;
        self.nodes.push(Node::Away);
        if size >= 8 && !self.wanted.load(Ordering::Relaxed) {
            return id;
        }
        // everything that can matter to this cube and to the points it
        // shares with its neighbours (at first, to the shading too)
        // (normal cells are self.fine of the smallest ones across)
        let cell = size.min(self.fine) as f64 * self.h;
        let mut room = 2.6 * cell;
        if wide.is_none() {
            room += self.reach;
        }
        let (mut near, v) = prune(s, c, r + room);
        if v.abs() > r + 0.01 * self.h {
            return id;
        }
        let wide = match wide {
            Some(w) => w,
            None if size <= self.flat_max => {
                let w = Arc::new(near);
                near = prune(&w, c, r + 2.6 * cell).0;
                w
            }
            None => return self.split(&near, None, at, size, id),
        };
        let done = size == 1
            || one_plane(&near)
            || one_curve(&near, c, r + 2.6 * cell).is_some_and(|rad| side < 0.13 * rad)
            || (size <= 4 * self.fine && self.simple(&near, at, size));
        if !done {
            return self.split(&near, Some(wide), at, size, id);
        }
        let ins = std::array::from_fn(|k| value(&near, self.pos(corner(at, size, k))) < 0.0);
        self.nodes[id as usize] = Node::Cell(self.cells.len() as u32);
        self.cells.push(Cell {
            at,
            size,
            ins,
            near,
            wide,
            vert: None,
        });
        id
    }

    /// One of the PARTS cubes that the whole is built from.
    fn part(&self, s: &Sdf, k: usize) -> (Vec<Node>, Vec<Cell>) {
        let q = self.root / 8;
        let at = corner([0; 3], 4 * q, k / 64);
        let at = corner(at, 2 * q, k / 8 % 8);
        let mut t = Tree {
            wanted: self.wanted.clone(),
            nodes: Vec::new(),
            cells: Vec::new(),
            ..*self
        };
        t.build(s, None, corner(at, q, k % 8), q);
        (t.nodes, t.cells)
    }

    /// Put the parts together.
    fn join(&mut self, parts: Vec<(Vec<Node>, Vec<Cell>)>) {
        // node 0 the whole, then its eighths and theirs, then the parts
        self.nodes = Vec::new();
        for i in 0..9 {
            self.nodes
                .push(Node::Split(std::array::from_fn(|k| (8 * i + k + 1) as u32)));
        }
        let mut n = 73;
        let mut starts = Vec::new();
        for p in &parts {
            starts.push(n);
            n += p.0.len() as u32;
        }
        for i in 0..64 {
            self.nodes
                .push(Node::Split(std::array::from_fn(|k| starts[8 * i + k])));
        }
        for (start, (nodes, cells)) in starts.into_iter().zip(parts) {
            let first = self.cells.len() as u32;
            self.nodes.extend(nodes.into_iter().map(|n| match n {
                Node::Away => Node::Away,
                Node::Cell(c) => Node::Cell(c + first),
                Node::Split(k) => Node::Split(k.map(|x| x + start)),
            }));
            self.cells.extend(cells);
        }
    }

    /// No need to split a cube further: the surface has nearly the same
    /// direction all through it or, for a cube of normal size, it has no
    /// knife edge or thin lip in it (two faces turned well away from each
    /// other).
    fn simple(&self, s: &Sdf, at: [i32; 3], size: i32) -> bool {
        // from a little outside it, so no edge clips a corner unseen
        let over = 0.4 * self.h * size.min(self.fine) as f64;
        let n = if size > self.fine { 4 } else { 3 };
        let step = (size as f64 * self.h + 2.0 * over) / (n - 1) as f64;
        let lo = sub(self.pos(at), [over; 3]);
        let mut seen: Vec<V> = Vec::with_capacity(8);
        for k in 0..n * n * n {
            let g = [k % n, k / n % n, k / n / n].map(|x| x as f64 * step);
            let (f, n) = slope(s, add(lo, g), f64::MAX);
            if size > self.fine {
                if seen.is_empty() {
                    seen.push(n);
                } else if dot(seen[0], n) < 0.985 {
                    return false;
                }
                continue;
            }
            if f.abs() > step {
                continue; // of a face further off
            }
            let mut new = true;
            for m in &seen {
                let d = dot(*m, n);
                if d < -0.2 {
                    return false;
                }
                new &= d < 0.95;
            }
            if new && seen.len() < 8 {
                seen.push(n);
            }
        }
        true
    }

    fn split(&mut self, s: &Sdf, wide: Option<Arc<Sdf>>, at: [i32; 3], size: i32, id: u32) -> u32 {
        let half = size / 2;
        let mut kids = [0; 8];
        for (k, kid) in kids.iter_mut().enumerate() {
            *kid = self.build(s, wide.clone(), corner(at, half, k), half);
        }
        self.nodes[id as usize] = Node::Split(kids);
        id
    }

    /// The cell holding a point given in half smallest cells (odd = the
    /// middle of one).
    fn find(&self, p: [i32; 3]) -> Option<usize> {
        if p.iter().any(|x| *x < 0 || *x >= 2 * self.root) {
            return None;
        }
        let (mut n, mut at, mut size) = (0usize, [0; 3], self.root);
        loop {
            match &self.nodes[n] {
                Node::Away => return None,
                Node::Cell(c) => return Some(*c as usize),
                Node::Split(k) => {
                    size /= 2;
                    let mut w = 0;
                    for ax in 0..3 {
                        if p[ax] >= 2 * (at[ax] + size) {
                            at[ax] += size;
                            w |= 1 << ax;
                        }
                    }
                    n = k[w] as usize;
                }
            }
        }
    }

    fn find_at(&self, x: V) -> Option<usize> {
        self.find(std::array::from_fn(|k| {
            ((x[k] - self.lo[k]) / self.h * 2.0).floor() as i32
        }))
    }

    /// The cell's point on the surface.
    fn point(&self, c: &Cell, hits: &mut Vec<(V, V)>) -> Option<V> {
        let (ps, h) = (&c.near, c.size as f64 * self.h);
        hits.clear();
        for a in 0..8usize {
            for ax in 0..3 {
                let b = a | (1 << ax);
                if b == a || c.ins[a] == c.ins[b] {
                    continue;
                }
                let (a, b) = if c.ins[a] { (a, b) } else { (b, a) };
                let p = cross_at(
                    ps,
                    self.pos(corner(c.at, c.size, a)),
                    self.pos(corner(c.at, c.size, b)),
                );
                hits.push((p, grad(ps, p)));
            }
        }
        if hits.is_empty() {
            return None;
        }
        let mut mid = [0.0; 3];
        for (p, _) in hits.iter() {
            mid = add(mid, *p);
        }
        mid = mul(mid, 1.0 / hits.len() as f64);
        let cc = add(self.pos(c.at), mul([1.0; 3], h / 2.0));
        let near = |x: V| {
            let d = sub(x, cc);
            d[0].abs().max(d[1].abs()).max(d[2].abs())
                < if c.size <= self.fine {
                    3.0 * h
                } else {
                    0.5 * h
                }
        };
        // a corner or edge of the shape, if it really is one (on the
        // surface); otherwise just a point on the surface
        for cut in [0.004, 0.12] {
            let x = meet(hits, mid, cut);
            if near(x) && value(ps, x).abs() < 0.01 * h {
                return Some(x);
            }
        }
        let mut x = mid;
        for _ in 0..4 {
            x = sub(x, mul(grad(ps, x), value(ps, x)));
        }
        Some(if near(x) { x } else { mid })
    }
}

/// Do jobs 0 to n - 1 on all the processor's cores (one after another on
/// the web); the results in order.
fn share<T: Send>(n: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    #[cfg(not(target_arch = "wasm32"))]
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    #[cfg(target_arch = "wasm32")]
    let cores = 1;
    if cores < 2 {
        return (0..n).map(job).collect();
    }
    let next = AtomicUsize::new(0);
    let mut all: Vec<(usize, T)> = std::thread::scope(|s| {
        let work: Vec<_> = (0..cores.min(n))
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= n {
                            return mine;
                        }
                        mine.push((i, job(i)));
                    }
                })
            })
            .collect();
        work.into_iter()
            .flat_map(|w| w.join().unwrap_or_default())
            .collect()
    });
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}

fn corner(at: [i32; 3], size: i32, k: usize) -> [i32; 3] {
    [
        at[0] + size * (k & 1) as i32,
        at[1] + size * ((k >> 1) & 1) as i32,
        at[2] + size * ((k >> 2) & 1) as i32,
    ]
}

/// Where the surface crosses from a (inside) to b (outside).
fn cross_at(s: &Sdf, mut a: V, mut b: V) -> V {
    let (mut fa, mut fb) = (value(s, a), value(s, b));
    let mut last = 0;
    for _ in 0..40 {
        // straight-line guess, not letting either end stay put for long
        let t = if fb > fa { fa / (fa - fb) } else { 0.5 };
        let m = add(a, mul(sub(b, a), t.clamp(0.0, 1.0)));
        let f = value(s, m);
        if f.abs() < 1e-7 {
            return m;
        }
        if f < 0.0 {
            (a, fa) = (m, f);
            if last == 1 {
                fb /= 2.0;
            }
            last = 1;
        } else {
            (b, fb) = (m, f);
            if last == 2 {
                fa /= 2.0;
            }
            last = 2;
        }
    }
    mul(add(a, b), 0.5)
}

/// Mesh a solid for viewing: 2^depth of the usual cells along its longest
/// side, larger ones where it is flat or gently curved and smaller ones along
/// knife edges and thin lips.
pub fn contour(s: &Sdf, depth: u32) -> ViewMesh {
    Job::new(s, depth, Arc::new(AtomicBool::new(true)))
        .run()
        .unwrap_or_default()
}

/// The tree is built in this many parts.
const PARTS: usize = 512;
/// Cells joined up, and patches shaded, at a time.
const SLICE: usize = 4096;

/// Making a mesh, on all the processor's cores (run) or a little at a time
/// (step), so that a web page can go on with other things meanwhile.
pub struct Job {
    s: Sdf,
    t: Tree,
    /// How far along: parts built, cells joined, patches shaded.
    stage: u8,
    next: usize,
    parts: Vec<(Vec<Node>, Vec<Cell>)>,
    out: ViewMesh,
    done: HashSet<([i32; 3], u8, i32)>,
    quads: Vec<([u32; 4], usize)>,
}

impl Job {
    /// Given up as soon as `wanted` turns false.
    pub fn new(s: &Sdf, depth: u32, wanted: Arc<AtomicBool>) -> Job {
        let (lo, hi) = s.bbox();
        let long = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max);
        let sound = long > 0.0 && long < 1e5;
        let long = if sound { long } else { 1.0 };
        let fine = 2;
        let root = fine << depth.max(5);
        let h = long * 1.05 / root as f64;
        let cell = h * fine as f64;
        // centred, but with flat faces kept off the grid
        let off = [0.237 * h, 0.371 * h, 0.293 * h];
        let mut t = Tree {
            wanted,
            fine,
            lo: std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0 - root as f64 * h / 2.0 + off[k]),
            h,
            root,
            nodes: Vec::new(),
            cells: Vec::new(),
            flat_max: (root / 32).max(fine),
            reach: long * 0.05,
        };
        // The bed (z = 0) lies just under a layer of grid points, so the
        // thin edges where a slanted socket meets it are not missed.
        let layer = -t.lo[2] / cell;
        if layer > 0.0 {
            t.lo[2] += (layer - layer.floor() - 0.85) * cell;
        }
        Job {
            s: s.clone(),
            t,
            stage: if sound { 0 } else { 3 },
            next: 0,
            parts: Vec::new(),
            out: ViewMesh::default(),
            done: HashSet::new(),
            quads: Vec::new(),
        }
    }

    fn wanted(&self) -> bool {
        self.t.wanted.load(Ordering::Relaxed)
    }

    /// The whole job; None if it was given up.
    pub fn run(mut self) -> Option<ViewMesh> {
        while self.stage < 3 {
            match self.stage {
                0 => self.parts = share(PARTS, |k| self.t.part(&self.s, k)),
                1 => self.join_cells(0, self.t.cells.len()),
                _ => {
                    let n = self.quads.len().div_ceil(SLICE);
                    for p in share(n, |k| self.shade(k)) {
                        self.add(p);
                    }
                }
            }
            if !self.wanted() {
                return None;
            }
            self.advance();
        }
        Some(self.finish())
    }

    /// A small piece of the job; the mesh once it is finished.
    pub fn step(&mut self) -> Option<ViewMesh> {
        let k = self.next;
        self.next += 1;
        let all = match self.stage {
            0 => {
                self.parts.push(self.t.part(&self.s, k));
                PARTS
            }
            1 => {
                let n = self.t.cells.len();
                self.join_cells(k * SLICE, ((k + 1) * SLICE).min(n));
                n.div_ceil(SLICE)
            }
            2 => {
                let p = self.shade(k);
                self.add(p);
                self.quads.len().div_ceil(SLICE)
            }
            _ => return Some(self.finish()),
        };
        if self.next >= all {
            self.advance();
        }
        None
    }

    /// Rough progress, 0 to 1.
    pub fn progress(&self) -> f32 {
        let part = |all: usize| self.next as f32 / all.max(1) as f32;
        match self.stage {
            0 => 0.6 * part(PARTS),
            1 => 0.6 + 0.15 * part(self.t.cells.len().div_ceil(SLICE)),
            2 => 0.75 + 0.25 * part(self.quads.len().div_ceil(SLICE)),
            _ => 1.0,
        }
    }

    /// On to the next stage.
    fn advance(&mut self) {
        if self.stage == 0 {
            self.t.join(std::mem::take(&mut self.parts));
            let mut hits = Vec::with_capacity(12);
            for i in 0..self.t.cells.len() {
                if let Some(p) = self.t.point(&self.t.cells[i], &mut hits) {
                    self.t.cells[i].vert = Some(self.out.verts.len() as u32);
                    self.out.verts.push(f3(p));
                }
            }
        }
        self.stage += 1;
        self.next = 0;
    }

    fn finish(&mut self) -> ViewMesh {
        let mut out = std::mem::take(&mut self.out);
        out.find_edges(32.0);
        out.tidy_edges((self.t.h * self.t.fine as f64) as f32);
        out
    }

    fn add(&mut self, p: ViewMesh) {
        self.out.tris.extend(p.tris);
        self.out.normals.extend(p.normals);
        self.out.open.extend(p.open);
    }

    /// Patches from number k * SLICE on, with their shading.
    fn shade(&self, k: usize) -> ViewMesh {
        let mut part = ViewMesh::default();
        let mut opens: Opens = HashMap::new();
        for (q, home) in self.quads.iter().skip(k * SLICE).take(SLICE) {
            if !self.wanted() {
                break;
            }
            patch(&self.t, *home, *q, &self.out.verts, &mut opens, &mut part);
        }
        part
    }

    /// Make a patch round every cell edge the surface crosses, joining the
    /// points of the cells round it: for cells `from` up to `to`. Done from
    /// the smallest of the cells round the edge.
    fn join_cells(&mut self, from: usize, to: usize) {
        for i in from..to {
            if i % 1024 == 0 && !self.wanted() {
                return;
            }
            for ax in 0..3 {
                let (u, w) = ((ax + 1) % 3, (ax + 2) % 3);
                for k in 0..4usize {
                    let c = &self.t.cells[i];
                    let a = ((k & 1) << u) | ((k >> 1) << w);
                    let b = a | (1 << ax);
                    if c.ins[a] == c.ins[b] {
                        continue;
                    }
                    let (size, in0) = (c.size, c.ins[a]);
                    let e = corner(c.at, size, a);
                    let end = corner(c.at, size, b);
                    if self.done.contains(&(e, ax as u8, size)) {
                        continue;
                    }
                    // the four cells round the middle of the edge
                    let mut mid = e.map(|x| 2 * x);
                    mid[ax] += size;
                    let round = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(du, dw)| {
                        let mut p = mid;
                        p[u] += du;
                        p[w] += dw;
                        self.t.find(p)
                    });
                    if round.iter().flatten().any(|j| self.t.cells[*j].size < size) {
                        continue; // left to the smaller cell
                    }
                    self.done.insert((e, ax as u8, size));
                    let mut q = [0u32; 4];
                    for n in 0..4 {
                        // a large cell the surface only grazes gets a point here
                        let v = round[n]
                            .and_then(|j| self.t.cells[j].vert)
                            .unwrap_or_else(|| {
                                let (pa, pb) = (self.t.pos(e), self.t.pos(end));
                                let (pa, pb) = if in0 { (pa, pb) } else { (pb, pa) };
                                self.out
                                    .verts
                                    .push(f3(cross_at(&self.t.cells[i].near, pa, pb)));
                                let v = self.out.verts.len() as u32 - 1;
                                if let Some(j) = round[n] {
                                    self.t.cells[j].vert = Some(v);
                                }
                                v
                            });
                        q[n] = v;
                    }
                    if !in0 {
                        q.reverse();
                    }
                    self.quads.push((q, i));
                }
            }
        }
    }
}

/// How open a point is, by point and rough direction of its face.
type Opens = HashMap<(u32, [i8; 3]), f32>;

/// Two triangles across four points, with their shading.
fn patch(
    t: &Tree,
    home: usize,
    q: [u32; 4],
    verts: &[[f32; 3]],
    opens: &mut Opens,
    out: &mut ViewMesh,
) {
    let p = q.map(|v| {
        let v = verts[v as usize];
        [v[0] as f64, v[1] as f64, v[2] as f64]
    });
    let near = |x: V| &t.cells[t.find_at(x).unwrap_or(home)];
    // split along the diagonal that lies on the surface
    let off = |a: usize, b: usize| {
        let m = mul(add(p[a], p[b]), 0.5);
        value(&near(m).near, m).abs()
    };
    let two = if off(0, 2) <= off(1, 3) + 1e-9 {
        [[0, 1, 2], [0, 2, 3]]
    } else {
        [[1, 2, 3], [1, 3, 0]]
    };
    for k in two {
        let i = k.map(|j| q[j]);
        if i[0] == i[1] || i[1] == i[2] || i[2] == i[0] {
            continue; // two of the four are the same large cell
        }
        let mid = mul(add(add(p[k[0]], p[k[1]]), p[k[2]]), 1.0 / 3.0);
        let mut nn = [[0f32; 3]; 3];
        let mut open = [1f32; 3];
        for m in 0..3 {
            // just inside the triangle, so the direction is this face's
            // and not its neighbour's
            let x = add(p[k[m]], mul(sub(mid, p[k[m]]), 0.35));
            let c = near(x);
            let d = grad(&c.near, x);
            nn[m] = f3(d);
            let key = (i[m], d.map(|x| (x * 3.0).round() as i8));
            open[m] = *opens.entry(key).or_insert_with(|| {
                let mut shut = 0.0;
                for r in [0.4 * t.reach, t.reach] {
                    let f = value(&c.wide, add(x, mul(d, r)));
                    shut += (1.0 - f / r).clamp(0.0, 1.0) * 0.5;
                }
                (1.0 - 0.55 * shut) as f32
            });
        }
        out.tris.push(i);
        out.normals.push(nn);
        out.open.push(open);
    }
}

// ------------------------------------------------------------ drawing

/// What to draw and from where. Lengths are in picture pixels.
#[derive(Clone, Debug)]
pub struct Scene {
    pub width: usize,
    pub height: usize,
    /// Samples across each pixel (1 = quick, 2 or 3 = smooth edges).
    pub samples: usize,
    /// Where the turning centre is in the picture.
    pub centre: [f32; 2],
    /// Pixels per mm.
    pub scale: f32,
    pub yaw: f32,
    pub pitch: f32,
    /// The point turned about.
    pub target: [f32; 3],
    /// Pixels per screen point, for the width of the lines.
    pub line: f32,
    pub background: [u8; 3],
    pub colour: [u8; 3],
    /// Print bed or floor grid.
    pub bed: Option<Grid>,
    /// Lines in space, with their colours.
    pub lines: Vec<([f32; 3], [f32; 3], [u8; 3])>,
}

/// Squares on the floor (z = 0).
#[derive(Clone, Debug)]
pub struct Grid {
    /// The middle.
    pub at: [f32; 2],
    /// From the middle to its edge, at least, and the size of its squares.
    pub half: f32,
    pub square: f32,
    pub colour: [u8; 3],
}

struct Prepared {
    v: Vec<[f32; 3]>,
    shade: Vec<[f32; 3]>,
    /// (ends, colour, half width) in sample pixels
    lines: Vec<([f32; 3], [f32; 3], [f32; 3], f32)>,
    bed: Vec<([f32; 3], [f32; 3], [f32; 3], f32)>,
    colour: [f32; 3],
}

/// Draw the part: rows of red, green, blue, 255.
pub fn render(m: &ViewMesh, sc: &Scene) -> Vec<u8> {
    let (w, h, ss) = (sc.width, sc.height, sc.samples.max(1));
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let k = ss as f32;
    let (cy, sy) = (sc.yaw.cos(), sc.yaw.sin());
    let (cp, sp) = (sc.pitch.cos(), sc.pitch.sin());
    // right, up, away from the viewer
    let turn = |p: [f32; 3]| {
        let x = p[0] * cy - p[1] * sy;
        let y = p[0] * sy + p[1] * cy;
        [x, p[2] * cp + y * sp, y * cp - p[2] * sp]
    };
    let place = |p: [f32; 3]| {
        let q = turn([
            p[0] - sc.target[0],
            p[1] - sc.target[1],
            p[2] - sc.target[2],
        ]);
        [
            (sc.centre[0] + q[0] * sc.scale) * k,
            (sc.centre[1] - q[1] * sc.scale) * k,
            q[2],
        ]
    };
    let dirn = |v: [f32; 3]| {
        let l = len2(v).sqrt();
        [v[0] / l, v[1] / l, v[2] / l]
    };
    let d3 = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    // main light over the viewer's left shoulder, a weak one from the right
    let main = dirn([-0.45, 0.75, -0.65]);
    let fill = dirn([0.8, 0.05, -0.5]);
    let shade: Vec<[f32; 3]> = m
        .normals
        .iter()
        .zip(&m.open)
        .map(|(ns, os)| {
            let mut r = [0.0; 3];
            for c in 0..3 {
                let mut n = turn(ns[c]);
                // (the inside of an open model is lit from the inside)
                if n[2] > 0.3 && !m.colours.is_empty() {
                    n = n.map(|x| -x);
                }
                let sky = 0.5 + 0.5 * n[1];
                r[c] = (0.34 + 0.10 * sky) * os[c]
                    + (0.52 * d3(n, main).max(0.0) + 0.16 * d3(n, fill).max(0.0))
                        * (0.4 + 0.6 * os[c]);
            }
            r
        })
        .collect();
    let v: Vec<[f32; 3]> = m.verts.iter().map(|p| place(*p)).collect();
    let (lo, hi) = m.bounds();
    let size = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]);
    let colour = sc.colour.map(|c| c as f32);
    let dark = colour.map(|c| c * 0.30);
    let half = (0.5 * sc.line * k).max(0.5);
    // lines are drawn this much nearer than the faces they lie on (less in a
    // frame, where boards are thin for its size)
    let nudge = if m.colours.is_empty() {
        size * 0.006
    } else {
        2.0 / sc.scale
    };
    let lines = m
        .edges
        .iter()
        .map(|e| {
            let (mut a, mut b) = (v[e[0] as usize], v[e[1] as usize]);
            a[2] -= nudge;
            b[2] -= nudge;
            (a, b, dark, half)
        })
        .collect();
    let mut bed = Vec::new();
    if let Some(g) = &sc.bed {
        let n = (g.half / g.square).ceil() as i32;
        let col = g.colour.map(|c| c as f32);
        let (cx, cy) = (g.at[0], g.at[1]);
        let e = n as f32 * g.square;
        for i in -n..=n {
            let t = i as f32 * g.square;
            for (a, b) in [
                ([cx + t, cy - e, 0.0], [cx + t, cy + e, 0.0]),
                ([cx - e, cy + t, 0.0], [cx + e, cy + t, 0.0]),
            ] {
                let (mut a, mut b) = (place(a), place(b));
                // the part stands on the bed: its underside wins
                // (and from below the whole grid stays behind it)
                let back = if sc.pitch < 0.0 { 4.0 * size } else { nudge };
                a[2] += back;
                b[2] += back;
                bed.push((a, b, col, half));
            }
        }
    }
    for (a, b, c) in &sc.lines {
        bed.push((place(*a), place(*b), c.map(|c| c as f32), 1.5 * half));
    }
    let pre = Prepared {
        v,
        shade,
        lines,
        bed,
        colour,
    };
    let mut out = vec![0u8; w * h * 4];
    #[cfg(not(target_arch = "wasm32"))]
    {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let rows = h.div_ceil(cores.clamp(1, 16) * 2).max(16);
        let next = std::sync::Mutex::new(out.chunks_mut(rows * w * 4).enumerate());
        std::thread::scope(|s| {
            for _ in 0..cores.clamp(1, 16) {
                s.spawn(|| loop {
                    let Some((i, part)) = next.lock().unwrap().next() else {
                        break;
                    };
                    band(m, &pre, sc, ss, i * rows, part);
                });
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    band(m, &pre, sc, ss, 0, &mut out);
    out
}

/// Draw some rows of the picture, from row y0 on.
fn band(m: &ViewMesh, pre: &Prepared, sc: &Scene, ss: usize, y0: usize, out: &mut [u8]) {
    let w = sc.width * ss;
    let rows = out.len() / 4 / sc.width;
    let h = rows * ss;
    let top = (y0 * ss) as f32;
    let mut col = vec![sc.background.map(|c| c as f32); w * h];
    let mut dep = vec![f32::MAX; w * h];
    for l in &pre.bed {
        line(l, top, w, h, &mut col, &mut dep);
    }
    for (k, (t, s)) in m.tris.iter().zip(&pre.shade).enumerate() {
        let own = m.colours.get(k).map_or(pre.colour, |c| c.map(|c| c as f32));
        let [a, b, c] = t.map(|i| {
            let p = pre.v[i as usize];
            [p[0] - 0.5, p[1] - 0.5 - top, p[2]]
        });
        let ylo = a[1].min(b[1]).min(c[1]).ceil().max(0.0);
        let yhi = a[1].max(b[1]).max(c[1]).floor().min(h as f32 - 1.0);
        let xlo = a[0].min(b[0]).min(c[0]).ceil().max(0.0);
        let xhi = a[0].max(b[0]).max(c[0]).floor().min(w as f32 - 1.0);
        if ylo > yhi || xlo > xhi {
            continue;
        }
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-6 {
            continue;
        }
        let inv = 1.0 / area;
        // share of each corner at (x, y), and its change along a row
        let du = (b[1] - c[1]) * inv;
        let dv = (c[1] - a[1]) * inv;
        for y in ylo as usize..=yhi as usize {
            let (fx, fy) = (xlo, y as f32);
            let mut u = ((b[0] - fx) * (c[1] - fy) - (b[1] - fy) * (c[0] - fx)) * inv;
            let mut v = ((c[0] - fx) * (a[1] - fy) - (c[1] - fy) * (a[0] - fx)) * inv;
            let row = y * w;
            for x in xlo as usize..=xhi as usize {
                let q = 1.0 - u - v;
                if u >= -1e-4 && v >= -1e-4 && q >= -1e-4 {
                    let z = u * a[2] + v * b[2] + q * c[2];
                    if z < dep[row + x] {
                        dep[row + x] = z;
                        let i = u * s[0] + v * s[1] + q * s[2];
                        col[row + x] = own.map(|c| (c * i).min(255.0));
                    }
                }
                u += du;
                v += dv;
            }
        }
    }
    for l in &pre.lines {
        line(l, top, w, h, &mut col, &mut dep);
    }
    // average the samples
    let k = 1.0 / (ss * ss) as f32;
    for y in 0..rows {
        for x in 0..sc.width {
            let mut c = [0f32; 3];
            for j in 0..ss {
                for i in 0..ss {
                    let p = col[(y * ss + j) * w + x * ss + i];
                    for n in 0..3 {
                        c[n] += p[n];
                    }
                }
            }
            let o = (y * sc.width + x) * 4;
            for n in 0..3 {
                out[o + n] = (c[n] * k + 0.5) as u8;
            }
            out[o + 3] = 255;
        }
    }
}

/// A straight line of even width, hidden where the part is in front.
fn line(
    l: &([f32; 3], [f32; 3], [f32; 3], f32),
    top: f32,
    w: usize,
    h: usize,
    col: &mut [[f32; 3]],
    dep: &mut [f32],
) {
    let (a, b, c, r) = l;
    let a = [a[0] - 0.5, a[1] - 0.5 - top, a[2]];
    let b = [b[0] - 0.5, b[1] - 0.5 - top, b[2]];
    if a[1].max(b[1]) < -r || a[1].min(b[1]) > h as f32 + r {
        return;
    }
    let d = [b[0] - a[0], b[1] - a[1]];
    let l2 = (d[0] * d[0] + d[1] * d[1]).max(1e-9);
    let ylo = (a[1].min(b[1]) - r).ceil().max(0.0) as usize;
    let yhi = (a[1].max(b[1]) + r).floor().min(h as f32 - 1.0);
    if yhi < 0.0 {
        return;
    }
    for y in ylo..=yhi as usize {
        let fy = y as f32 - a[1];
        // the part of the row the line can touch
        let (mut x0, mut x1) = (a[0].min(b[0]) - r, a[0].max(b[0]) + r);
        if d[1].abs() > 1e-3 {
            let xm = a[0] + d[0] * fy / d[1];
            let reach = r * l2.sqrt() / d[1].abs() + 1.0;
            x0 = x0.max(xm - reach);
            x1 = x1.min(xm + reach);
        }
        let (x0, x1) = (x0.ceil().max(0.0), x1.floor().min(w as f32 - 1.0));
        if x0 > x1 {
            continue;
        }
        for x in x0 as usize..=x1 as usize {
            let fx = x as f32 - a[0];
            let t = ((fx * d[0] + fy * d[1]) / l2).clamp(0.0, 1.0);
            let (ex, ey) = (fx - t * d[0], fy - t * d[1]);
            if ex * ex + ey * ey > r * r {
                continue;
            }
            let z = a[2] + t * (b[2] - a[2]);
            let i = y * w + x;
            if z < dep[i] {
                dep[i] = z;
                col[i] = *c;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> Sdf {
        let mut p = Vec::new();
        for x in [-10.0, 10.0] {
            for y in [-10.0, 10.0] {
                for z in [0.0, 20.0] {
                    // turned, so nothing lines up with the grid
                    let (c, s) = (0.8, 0.6);
                    p.push([x * c - y * s, x * s + y * c, z]);
                }
            }
        }
        Sdf::hull(&p)
    }

    #[test]
    fn cube_edges_are_sharp_and_straight() {
        let s = cube();
        let m = contour(&s, 5);
        assert!(!m.edges.is_empty());
        // every edge line lies on one of the 12 true edges: two faces meet
        let Sdf::Convex { planes, .. } = &s else {
            panic!()
        };
        let mut total = 0.0;
        for e in &m.edges {
            let p = e.map(|i| m.verts[i as usize]);
            for q in p {
                let q = [q[0] as f64, q[1] as f64, q[2] as f64];
                let on = planes
                    .iter()
                    .filter(|(n, d)| (dot(*n, q) - d).abs() < 0.01)
                    .count();
                assert!(on >= 2, "edge point off the true edge");
            }
            total += len2([p[0][0] - p[1][0], p[0][1] - p[1][1], p[0][2] - p[1][2]]).sqrt();
        }
        // (they may overlap a little at the corners)
        assert!((239.0..255.0).contains(&total), "edge length {total}");
    }

    #[test]
    fn stl_files_are_read() {
        // a 10 mm cube, as text and as a binary file
        let c = |i: usize| [(i & 1) * 10, (i >> 1 & 1) * 10, (i >> 2 & 1) * 10].map(|x| x as f32);
        let quads = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let tris: Vec<[[f32; 3]; 3]> = quads
            .iter()
            .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
            .map(|t| t.map(c))
            .collect();
        let mut text = "solid x\n".to_string();
        let mut bin = vec![b' '; 80];
        bin.extend((tris.len() as u32).to_le_bytes());
        for t in &tris {
            text += "facet normal 0 0 0\nouter loop\n";
            bin.extend([0u8; 12]);
            for v in t {
                text += &format!("  vertex {} {} {}\n", v[0], v[1], v[2]);
                v.iter().for_each(|x| bin.extend(x.to_le_bytes()));
            }
            text += "endloop\nendfacet\n";
            bin.extend([0u8; 2]);
        }
        for file in [text.as_bytes(), &bin] {
            let m = ViewMesh::from_stl(file).unwrap();
            assert_eq!((m.verts.len(), m.tris.len(), m.edges.len()), (8, 12, 12));
            assert_eq!(m.bounds(), ([0.0; 3], [10.0; 3]));
            // flat faces: straight out, not rounded over the edges
            assert!(m.normals.iter().flatten().all(|n| n
                .iter()
                .filter(|x| x.abs() > 0.99)
                .count()
                == 1));
        }
        assert!(ViewMesh::from_stl(b"not an STL").is_none());
        assert!(ViewMesh::from_stl(&bin[..200]).is_none());
    }

    #[test]
    fn slices_give_the_same_mesh() {
        let s = cube();
        let a = contour(&s, 5);
        let mut job = Job::new(&s, 5, Arc::new(AtomicBool::new(true)));
        let b = loop {
            if let Some(m) = job.step() {
                break m;
            }
        };
        assert_eq!(a.tris, b.tris);
        assert_eq!(a.verts, b.verts);
    }

    #[test]
    fn near_face_hides_far_face() {
        // from the front only the front face shows: one even colour
        let m = contour(&cube(), 5);
        let sc = Scene {
            width: 60,
            height: 60,
            samples: 1,
            centre: [30.0, 30.0],
            scale: 1.0,
            yaw: -(0.6f32.atan2(0.8)),
            pitch: 0.0,
            target: [0.0, 0.0, 10.0],
            line: 0.1,
            background: [0, 0, 255],
            colour: [200, 200, 200],
            bed: None,
            lines: Vec::new(),
        };
        let img = render(&m, &sc);
        let at = |x: usize, y: usize| img[(y * 60 + x) * 4];
        assert_eq!(at(2, 2), 0);
        for y in 24..36 {
            for x in 24..36 {
                assert!(at(x, y).abs_diff(at(30, 30)) <= 1);
            }
        }
    }

    #[test]
    fn directions_match_the_values() {
        let a = unit([0.3, 0.5, 0.8]);
        let x = crate::mesh::perp(a, [0.0, 0.0, 1.0]);
        let (o, y) = ([0.0; 3], cross(a, x));
        let shapes = [
            Sdf::Cyl {
                o,
                a,
                r: 5.0,
                t0: -1.0,
                t1: 9.0,
            },
            Sdf::Cone {
                o,
                a,
                r0: 5.0,
                r1: 3.0,
                t0: 2.0,
                t1: 4.0,
            },
            Sdf::Teardrop {
                o,
                a,
                x,
                y,
                r: 5.0,
                cap: 1.0,
                t0: -1.0,
                t1: 9.0,
            },
            Sdf::Drop {
                o,
                a,
                x,
                y,
                r: 5.0,
                tip: 1.0,
                d: 5.6,
                g: [2.0, 2.0],
                t0: -1.0,
                t1: 7.0,
            },
            Sdf::Drop {
                o,
                a,
                x,
                y,
                r: 5.0,
                tip: 1.0,
                d: 5.6,
                g: [2.0, 0.5],
                t0: 2.0,
                t1: 5.0,
            },
        ];
        for s in shapes {
            let mut bad = 0;
            let mut z = 1u64;
            for _ in 0..2000 {
                let mut any = || {
                    z = z
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    (z >> 40) as f64 / 16777216.0 * 24.0 - 12.0
                };
                let p = [any(), any(), any()];
                let (v, n) = slope(&s, p, f64::MAX);
                assert!((v - s.eval(p)).abs() < 1e-9);
                let e = 1e-5;
                let g = std::array::from_fn(|k| {
                    let (mut q, mut r) = (p, p);
                    q[k] += e;
                    r[k] -= e;
                    (s.eval(q) - s.eval(r)) / (2.0 * e)
                });
                bad += (dot(n, g) < 0.999) as usize;
            }
            // (only right on a crease may they differ)
            assert!(bad < 5, "{bad} of 2000 wrong for {s:?}");
        }
    }

    #[test]
    fn nearer_pipe_hides_the_other() {
        let mut m = ViewMesh::default();
        let (red, blue) = ([200, 0, 0], [0, 0, 200]);
        m.pipe([-20.0, 0.0, 10.0], [20.0, 0.0, 10.0], 3.0, red);
        m.pipe([0.0, -10.0, 0.0], [0.0, -10.0, 20.0], 3.0, blue);
        let sc = Scene {
            width: 60,
            height: 60,
            samples: 1,
            centre: [30.0, 30.0],
            scale: 1.0,
            yaw: 0.0,
            pitch: 0.0,
            target: [0.0, 0.0, 10.0],
            line: 0.1,
            background: [255; 3],
            colour: [0; 3],
            bed: None,
            lines: Vec::new(),
        };
        // the blue one stands nearer the viewer, who looks along +y
        let blue_shows = |img: &[u8]| {
            let p = (30 * 60 + 30) * 4;
            img[p + 2] > img[p]
        };
        assert!(blue_shows(&render(&m, &sc)));
        let back = Scene {
            yaw: std::f32::consts::PI,
            ..sc
        };
        assert!(!blue_shows(&render(&m, &back)));
    }
}
