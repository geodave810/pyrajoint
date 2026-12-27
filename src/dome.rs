// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Geodesic domes: icosahedron-based (Class I, method 1), 1V, 2V and 3V.
//!
//! The icosahedron stands on a vertex axis (a 5-way hub at the top). Each
//! face is split into freq x freq triangles and the points pushed out onto
//! the sphere. The dome is the part above a cut; hubs along the cut form the
//! base ring. 3V domes have no perfectly flat base, so the higher base hubs
//! can be lowered onto the lowest base level ("level the base").
//!
//! Hubs are grouped by their socket layout (strut types and angles), struts
//! by length. Hub socket directions are given in the hub's print frame:
//! outside face down on the bed, so +z points toward the dome's centre.

use std::collections::HashMap;

pub type V3 = [f64; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: V3) -> V3 {
    mul(a, 1.0 / norm(a))
}

/// How much of the sphere the dome is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Portion {
    ThreeQuarters,
    Half,
    FiveEighths,
    ThreeEighths,
}

impl Portion {
    pub fn label(self) -> &'static str {
        match self {
            Portion::ThreeQuarters => "3/4",
            Portion::Half => "1/2",
            Portion::FiveEighths => "5/8",
            Portion::ThreeEighths => "3/8",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Portion::ThreeQuarters => "3/4",
            Portion::Half => "1/2",
            Portion::FiveEighths => "5/8",
            Portion::ThreeEighths => "3/8",
        }
    }
    pub fn from_key(s: &str) -> Option<Portion> {
        [
            Portion::ThreeQuarters,
            Portion::Half,
            Portion::FiveEighths,
            Portion::ThreeEighths,
        ]
        .into_iter()
        .find(|p| p.key() == s)
    }
}

/// Portions offered for each frequency, with where the sphere is cut
/// (unit radius, keep z >= cut).
pub fn portions(freq: u32) -> Vec<(Portion, f64)> {
    match freq {
        // 1V: the icosahedron less its bottom 5-way hub (11 hubs, 25 equal
        // struts; sold as "Magidome"). Base ring is level.
        1 => vec![(Portion::ThreeQuarters, -0.45)],
        2 => vec![(Portion::Half, -1e-6)],
        3 => vec![(Portion::FiveEighths, -0.19), (Portion::ThreeEighths, 0.40)],
        _ => vec![],
    }
}

pub const FREQUENCIES: [u32; 3] = [1, 2, 3];

#[derive(Debug, Clone)]
pub struct StrutType {
    /// "A", "B", ...
    pub letter: char,
    /// Centre to centre, mm.
    pub length: f64,
    pub count: usize,
}

#[derive(Debug, Clone)]
pub struct HubType {
    /// "H1", "H2", ...
    pub name: String,
    /// Socket directions in the print frame (outside face down, +z toward
    /// the dome centre), with the strut type index each one takes.
    pub sockets: Vec<(V3, usize)>,
    pub count: usize,
    /// How many of `count` are mirror images of `sockets` (mirror in the
    /// slicer when printing those).
    pub mirrored: usize,
    /// True for hubs on the base ring.
    pub base: bool,
}

#[derive(Debug, Clone)]
pub struct Dome {
    pub freq: u32,
    pub portion: Portion,
    pub levelled: bool,
    /// Sphere radius, mm.
    pub radius: f64,
    /// Floor diameter (widest base hub, centre lines), mm.
    pub floor_diameter: f64,
    /// Floor to the top hub's centre, mm.
    pub height: f64,
    /// Hub centres, mm, floor at z = 0, dome centre over the origin.
    pub vertices: Vec<V3>,
    pub edges: Vec<(usize, usize)>,
    pub edge_type: Vec<usize>,
    pub strut_types: Vec<StrutType>,
    pub vertex_hub: Vec<usize>,
    pub hub_types: Vec<HubType>,
    /// How far the levelled base hubs moved down (largest), mm.
    pub level_drop: f64,
}

fn icosahedron() -> (Vec<V3>, Vec<[usize; 3]>) {
    let s5 = 5f64.sqrt();
    let mut v = vec![[0.0, 0.0, 1.0]];
    for k in 0..5 {
        let a = (72.0 * k as f64).to_radians();
        v.push([2.0 / s5 * a.cos(), 2.0 / s5 * a.sin(), 1.0 / s5]);
    }
    for k in 0..5 {
        let a = (72.0 * k as f64 + 36.0).to_radians();
        v.push([2.0 / s5 * a.cos(), 2.0 / s5 * a.sin(), -1.0 / s5]);
    }
    v.push([0.0, 0.0, -1.0]);
    let mut f = Vec::new();
    for k in 0..5 {
        let (u, u1) = (1 + k, 1 + (k + 1) % 5);
        let (l, l1) = (6 + k, 6 + (k + 1) % 5);
        f.push([0, u, u1]);
        f.push([u, l, u1]);
        f.push([u1, l, l1]);
        f.push([11, l1, l]);
    }
    (v, f)
}

/// Unit-sphere geodesic: points and edges.
fn geodesic(freq: u32) -> (Vec<V3>, Vec<(usize, usize)>) {
    let (v, faces) = icosahedron();
    let n = freq as usize;
    let mut pts: Vec<V3> = Vec::new();
    let mut index: HashMap<[i64; 3], usize> = HashMap::new();
    let mut add_pt = |p: V3, pts: &mut Vec<V3>| -> usize {
        let p = unit(p);
        let key = [
            (p[0] * 1e8).round() as i64,
            (p[1] * 1e8).round() as i64,
            (p[2] * 1e8).round() as i64,
        ];
        *index.entry(key).or_insert_with(|| {
            pts.push(p);
            pts.len() - 1
        })
    };
    let mut edges: std::collections::BTreeSet<(usize, usize)> = Default::default();
    for f in faces {
        let (a, b, c) = (v[f[0]], v[f[1]], v[f[2]]);
        let mut grid: HashMap<(usize, usize), usize> = HashMap::new();
        for i in 0..=n {
            for j in 0..=(n - i) {
                let k = (n - i - j) as f64;
                let p = add(add(mul(a, k), mul(b, i as f64)), mul(c, j as f64));
                let id = add_pt(mul(p, 1.0 / n as f64), &mut pts);
                grid.insert((i, j), id);
            }
        }
        for i in 0..=n {
            for j in 0..=(n - i) {
                let here = grid[&(i, j)];
                for (di, dj) in [(1i64, 0i64), (0, 1), (-1, 1)] {
                    let (ni, nj) = (i as i64 + di, j as i64 + dj);
                    if ni < 0 || nj < 0 {
                        continue;
                    }
                    if let Some(&there) = grid.get(&(ni as usize, nj as usize)) {
                        edges.insert((here.min(there), here.max(there)));
                    }
                }
            }
        }
    }
    (pts, edges.into_iter().collect())
}

/// One hub's sockets as (azimuth, elevation, strut type) in its print
/// frame, sorted by azimuth, plus the frame-space directions.
fn hub_layout(dirs: &[(V3, usize)], outward: V3, mirror: bool) -> Vec<(f64, f64, usize, V3)> {
    let z = mul(outward, -1.0);
    // x: toward the first socket, flattened into the hub's plane
    let d0 = dirs[0].0;
    let x = unit(sub(d0, mul(z, dot(d0, z))));
    let y = cross(z, x);
    let mut out: Vec<(f64, f64, usize, V3)> = dirs
        .iter()
        .map(|&(d, t)| {
            let (dx, mut dy, dz) = (dot(d, x), dot(d, y), dot(d, z));
            if mirror {
                dy = -dy;
            }
            let az = dy.atan2(dx).to_degrees().rem_euclid(360.0);
            let el = dz.clamp(-1.0, 1.0).asin().to_degrees();
            (az, el, t, [dx, dy, dz])
        })
        .collect();
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    out
}

/// Comparable key for a layout: smallest rotation of the (type, elevation,
/// gap to the next socket) sequence, rounded to 0.01 deg.
fn layout_key(l: &[(f64, f64, usize, V3)]) -> (Vec<(usize, i64, i64)>, usize) {
    let n = l.len();
    let seq: Vec<(usize, i64, i64)> = (0..n)
        .map(|i| {
            let gap = (l[(i + 1) % n].0 - l[i].0).rem_euclid(360.0);
            let gap = if n == 1 { 360.0 } else { gap };
            (
                l[i].2,
                (l[i].1 * 100.0).round() as i64,
                (gap * 100.0).round() as i64,
            )
        })
        .collect();
    (0..n)
        .map(|r| {
            let rot: Vec<_> = (0..n).map(|i| seq[(i + r) % n]).collect();
            (rot, r)
        })
        .min()
        .unwrap()
}

/// Build a dome with the given floor diameter (mm).
pub fn build(freq: u32, portion: Portion, level_base: bool, floor_diameter: f64) -> Option<Dome> {
    let cut = portions(freq).into_iter().find(|p| p.0 == portion)?.1;
    let (pts, edges) = geodesic(freq);
    let keep: Vec<bool> = pts.iter().map(|p| p[2] >= cut - 1e-9).collect();
    let mut map = vec![usize::MAX; pts.len()];
    let mut verts: Vec<V3> = Vec::new();
    for (i, p) in pts.iter().enumerate() {
        if keep[i] {
            map[i] = verts.len();
            verts.push(*p);
        }
    }
    let mut is_base = vec![false; verts.len()];
    for &(a, b) in &edges {
        if keep[a] != keep[b] {
            let k = if keep[a] { a } else { b };
            is_base[map[k]] = true;
        }
    }
    let edges: Vec<(usize, usize)> = edges
        .into_iter()
        .filter(|&(a, b)| keep[a] && keep[b])
        .map(|(a, b)| (map[a], map[b]))
        .collect();

    // level the base: lower every base hub onto the lowest base level
    let base_z = (0..verts.len())
        .filter(|&i| is_base[i])
        .map(|i| verts[i][2])
        .fold(f64::INFINITY, f64::min);
    // outward directions from the sphere centre, before any hub is moved
    let outward: Vec<V3> = verts.iter().map(|p| unit(*p)).collect();
    let mut drop: f64 = 0.0;
    if level_base {
        for i in 0..verts.len() {
            if is_base[i] && verts[i][2] > base_z + 1e-9 {
                drop = drop.max(verts[i][2] - base_z);
                verts[i][2] = base_z;
            }
        }
    }

    let floor_r_unit = (0..verts.len())
        .filter(|&i| is_base[i])
        .map(|i| (verts[i][0].powi(2) + verts[i][1].powi(2)).sqrt())
        .fold(0.0, f64::max);
    let radius = floor_diameter / 2.0 / floor_r_unit;
    let height = radius * (1.0 - base_z);
    let verts_mm: Vec<V3> = verts
        .iter()
        .map(|p| [p[0] * radius, p[1] * radius, (p[2] - base_z) * radius])
        .collect();

    // strut types by length: lengths within 1 mm of each other share a type
    // (levelling a 3V base makes some differ by a fraction of a millimetre)
    let lens: Vec<f64> = edges
        .iter()
        .map(|&(a, b)| norm(sub(verts_mm[a], verts_mm[b])))
        .collect();
    let mut sorted: Vec<f64> = lens.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut groups: Vec<Vec<f64>> = Vec::new();
    for l in sorted {
        match groups.last_mut() {
            Some(g) if l - g[0] <= 1.0 => g.push(l),
            _ => groups.push(vec![l]),
        }
    }
    let letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().collect::<Vec<_>>();
    let mut strut_types: Vec<StrutType> = groups
        .iter()
        .enumerate()
        .map(|(i, g)| StrutType {
            letter: letters[i.min(25)],
            length: g.iter().sum::<f64>() / g.len() as f64,
            count: 0,
        })
        .collect();
    let edge_type: Vec<usize> = lens
        .iter()
        .map(|&l| {
            groups
                .iter()
                .position(|g| l >= g[0] - 1e-9 && l <= g[g.len() - 1] + 1e-9)
                .unwrap()
        })
        .collect();
    for &t in &edge_type {
        strut_types[t].count += 1;
    }

    // hubs
    let mut incident: Vec<Vec<(V3, usize)>> = vec![Vec::new(); verts.len()];
    for (e, &(a, b)) in edges.iter().enumerate() {
        let d = unit(sub(verts_mm[b], verts_mm[a]));
        incident[a].push((d, edge_type[e]));
        incident[b].push((mul(d, -1.0), edge_type[e]));
    }
    let mut hub_types: Vec<HubType> = Vec::new();
    let mut keys: Vec<Vec<(usize, i64, i64)>> = Vec::new();
    let mut vertex_hub = vec![0; verts.len()];
    for v in 0..verts.len() {
        let plain = hub_layout(&incident[v], outward[v], false);
        let mirror = hub_layout(&incident[v], outward[v], true);
        let (kp, rp) = layout_key(&plain);
        let (km, _) = layout_key(&mirror);
        let symmetric = km == kp;
        let (key, is_mirror) = if km < kp { (km, true) } else { (kp, false) };
        match keys.iter().position(|k| *k == key) {
            Some(t) => {
                hub_types[t].count += 1;
                // this hub is the mirror image of the stored layout
                if !symmetric && is_mirror {
                    hub_types[t].mirrored += 1;
                }
                vertex_hub[v] = t;
            }
            None => {
                // representative sockets: start at the canonical rotation
                let src = if is_mirror { &mirror } else { &plain };
                let n = src.len();
                let r = if is_mirror { layout_key(&mirror).1 } else { rp };
                let sockets = (0..n)
                    .map(|i| (src[(i + r) % n].3, src[(i + r) % n].2))
                    .collect();
                vertex_hub[v] = hub_types.len();
                keys.push(key);
                hub_types.push(HubType {
                    name: String::new(),
                    sockets,
                    count: 1,
                    mirrored: if !symmetric && is_mirror { 1 } else { 0 },
                    base: is_base[v],
                });
            }
        }
    }
    // name: fewest sockets / base hubs last, H1.. in that order
    let mut order: Vec<usize> = (0..hub_types.len()).collect();
    order.sort_by_key(|&t| {
        (
            hub_types[t].base,
            std::cmp::Reverse(hub_types[t].sockets.len()),
            t,
        )
    });
    let mut rank = vec![0; hub_types.len()];
    for (i, &t) in order.iter().enumerate() {
        rank[t] = i;
    }
    let mut sorted = vec![None; hub_types.len()];
    for (t, h) in hub_types.into_iter().enumerate() {
        sorted[rank[t]] = Some(h);
    }
    let mut hub_types: Vec<HubType> = sorted.into_iter().map(|h| h.unwrap()).collect();
    for (i, h) in hub_types.iter_mut().enumerate() {
        h.name = format!("H{}", i + 1);
    }
    for v in vertex_hub.iter_mut() {
        *v = rank[*v];
    }

    Some(Dome {
        freq,
        portion,
        levelled: level_base && drop > 1e-9,
        radius,
        floor_diameter,
        height,
        vertices: verts_mm,
        edges,
        edge_type,
        strut_types,
        vertex_hub,
        hub_types,
        level_drop: drop * radius,
    })
}

/// One line of the dome cut list.
#[derive(Debug, Clone)]
pub struct StrutCut {
    pub letter: char,
    /// Centre to centre.
    pub length: f64,
    /// What to saw.
    pub cut: f64,
    pub count: usize,
}

/// Cut lengths: each strut loses its two hubs' pipe-stop distances.
pub fn strut_cuts(d: &Dome, hub_stop: &[f64]) -> Vec<StrutCut> {
    let mut out: Vec<StrutCut> = Vec::new();
    for (e, &(a, b)) in d.edges.iter().enumerate() {
        let t = &d.strut_types[d.edge_type[e]];
        let cut = t.length - hub_stop[d.vertex_hub[a]] - hub_stop[d.vertex_hub[b]];
        match out
            .iter_mut()
            .find(|c| c.letter == t.letter && (c.cut - cut).abs() < 0.05)
        {
            Some(c) => c.count += 1,
            None => out.push(StrutCut {
                letter: t.letter,
                length: t.length,
                cut,
                count: 1,
            }),
        }
    }
    out.sort_by(|a, b| {
        a.letter
            .cmp(&b.letter)
            .then(a.cut.partial_cmp(&b.cut).unwrap())
    });
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_v_is_three_quarter_icosahedron() {
        let d = build(1, Portion::ThreeQuarters, true, 1000.0).unwrap();
        assert_eq!(d.vertices.len(), 11);
        assert_eq!(d.edges.len(), 25);
        assert_eq!(d.strut_types.len(), 1);
        // icosahedron edge / circumradius
        let k = d.strut_types[0].length / d.radius;
        assert!((k - 1.0515).abs() < 1e-3, "{k}");
        // flat base, five base hubs
        let base: Vec<_> = d.vertices.iter().filter(|v| v[2].abs() < 1e-6).collect();
        assert_eq!(base.len(), 5);
        assert_eq!(d.level_drop, 0.0);
    }

    use super::*;

    fn factors(d: &Dome) -> Vec<f64> {
        d.strut_types.iter().map(|t| t.length / d.radius).collect()
    }

    #[test]
    fn chord_factors_match_tables() {
        let d = build(2, Portion::Half, true, 2000.0).unwrap();
        let f = factors(&d);
        assert_eq!(f.len(), 2);
        assert!(
            (f[0] - 0.54653).abs() < 1e-5 && (f[1] - 0.61803).abs() < 1e-5,
            "{f:?}"
        );
        assert_eq!(d.vertices.len(), 26);
        assert_eq!(d.edges.len(), 65);
        assert!(!d.levelled);
        assert!((d.height - d.radius).abs() < 1e-6);
        assert!((d.floor_diameter - 2.0 * d.radius).abs() < 1e-6);
        let counts: Vec<usize> = d.strut_types.iter().map(|t| t.count).collect();
        assert_eq!(counts, vec![30, 35]); // 6 pentagon hubs x 5 A struts
    }

    #[test]
    fn three_v() {
        let d = build(3, Portion::FiveEighths, false, 2000.0).unwrap();
        let f = factors(&d);
        assert_eq!(f.len(), 3);
        for (a, b) in f.iter().zip([0.34862, 0.40355, 0.41241]) {
            assert!((a - b).abs() < 1e-5, "{f:?}");
        }
        assert_eq!(d.vertices.len(), 61);
        // levelled: more strut lengths, flat base
        let l = build(3, Portion::FiveEighths, true, 2000.0).unwrap();
        assert!(l.levelled && l.strut_types.len() > 3);
        // no two strut types within 1 mm
        for w in l.strut_types.windows(2) {
            assert!(w[1].length - w[0].length > 1.0);
        }
        assert!((l.level_drop / l.radius - 0.016).abs() < 0.001);
        let base_z: Vec<f64> = l
            .vertices
            .iter()
            .map(|v| v[2])
            .filter(|z| *z < 1.0)
            .collect();
        assert!(base_z.iter().all(|z| z.abs() < 1e-6));
        assert_eq!(l.edges.len(), d.edges.len());
    }

    #[test]
    fn hubs_grouped() {
        let d = build(2, Portion::Half, true, 2000.0).unwrap();
        let total: usize = d.hub_types.iter().map(|h| h.count).sum();
        assert_eq!(total, 26);
        // the top 5-way hub
        assert!(d
            .hub_types
            .iter()
            .any(|h| h.sockets.len() == 5 && h.count >= 1));
        assert!(d.hub_types.iter().any(|h| h.sockets.len() == 6));
        // sockets point slightly up (toward the centre) when printed outside face down
        for h in d.hub_types.iter().filter(|h| !h.base) {
            for (s, _) in &h.sockets {
                assert!(s[2] > 0.0 && s[2] < 0.5, "{s:?}");
            }
        }
    }
}
