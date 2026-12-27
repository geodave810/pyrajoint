// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wrap-around cutting templates (PDF) for pipe joints cut and soldered or
//! welded without fittings: print at 100 %, wrap round the pipe end, mark
//! along the curve, cut.
//!
//! Where pipes meet with their centre lines crossing at one point, each pipe
//! end is cut by the plane halfway between it and every other pipe there (a
//! mitre). For pipes of the same size those faces mate exactly, however many
//! pipes meet. Where a pipe runs straight through a joint (the star
//! tetrahedron's crossings), the ends that meet it are cut in a saddle that
//! fits round it.
//!
//! Square and rectangular wood: the template is the wood's four faces laid
//! out side by side (fold at the corners), each with its straight cut line,
//! and the cut list gives mitre-saw settings for every cut.

use crate::mesh::{cross, dot, norm, perp, sub, unit, V};

/// What one pipe end has to fit against.
#[derive(Clone, Debug)]
pub enum Meets {
    /// Another pipe ending at the same point, direction b (away from it).
    Mitre(V),
    /// A pipe running through the joint along b, outside radius r.
    Through(V, f64),
    /// A flat face: the end is cut on the plane n . x = d (n pointing from
    /// the joint toward this piece), e.g. square wood butting against the
    /// side of a piece running through.
    Face(V, f64),
}

/// One end of a pipe: its direction from the joint into the pipe, which side
/// is "top" (for lining the template up), and what it meets.
#[derive(Clone, Debug)]
pub struct End {
    pub a: V,
    pub top: V,
    pub meets: Vec<Meets>,
    /// Square or rectangular wood: the face (square to a) that lies on the
    /// floor or faces out; the wood's width `sx` is across this way.
    pub face: V,
    /// Names of the wood's faces: toward `face`, toward face x a, opposite
    /// `face`, opposite face x a.
    pub face_names: [String; 4],
}

impl End {
    fn new(a: V, meets: Vec<Meets>) -> End {
        let a = unit(a);
        let top = if a[2].abs() > 0.999 {
            perp(a, [1.0, 0.0, 0.0])
        } else {
            perp(a, [0.0, 0.0, 1.0])
        };
        End {
            a,
            top,
            meets,
            face: top,
            face_names: Default::default(),
        }
    }

    /// An end of square or rectangular wood whose `face_ref` face (made
    /// square to the wood) lies on the floor or faces out.
    fn wood(a: V, meets: Vec<Meets>, face_ref: V, names: [&str; 4]) -> End {
        let mut e = End::new(a, meets);
        e.face = perp(e.a, face_ref);
        e.face_names = names.map(String::from);
        e
    }

    /// Where the cut is, along the piece from the joint centre, at offset q
    /// (square to the piece) from its centre line.
    fn cut_q(&self, q: V) -> f64 {
        let mut cut = f64::MIN;
        for m in &self.meets {
            let c = match m {
                Meets::Mitre(b) => {
                    let b = unit(*b);
                    let k = 1.0 - dot(self.a, b);
                    if k < 1e-9 {
                        continue;
                    }
                    dot(q, b) / k
                }
                Meets::Face(n, d) => {
                    let na = dot(*n, self.a);
                    if na.abs() < 1e-9 {
                        continue;
                    }
                    (d - dot(*n, q)) / na
                }
                Meets::Through(..) => continue,
            };
            cut = cut.max(c);
        }
        if cut == f64::MIN {
            0.0
        } else {
            cut
        }
    }

    /// The wood's side direction: face x a (with `face`, counter-clockwise
    /// seen looking at the end, like the pipe templates).
    fn side(&self) -> V {
        cross(self.face, self.a)
    }

    /// Point on the wood's outline at distance s round it from the seam
    /// corner, in the order of `face_names`; sx across `face`, sy across
    /// the side. Returns the offset q and which face it is on.
    fn wood_point(&self, s: f64, sx: f64, sy: f64) -> (V, usize) {
        let (hx, hy) = (sx / 2.0, sy / 2.0);
        let per = 2.0 * (sx + sy);
        let s = s.rem_euclid(per);
        // faces in turn: +face (y from -hy to hy), +side (x from hx to -hx),
        // -face (y from hy to -hy), -side (x from -hx to hx)
        let (x, y, f) = if s < sy {
            (hx, -hy + s, 0)
        } else if s < sy + sx {
            (hx - (s - sy), hy, 1)
        } else if s < 2.0 * sy + sx {
            (-hx, hy - (s - sy - sx), 2)
        } else {
            (-hx + (s - 2.0 * sy - sx), -hy, 3)
        };
        let sd = self.side();
        (
            [
                self.face[0] * x + sd[0] * y,
                self.face[1] * x + sd[1] * y,
                self.face[2] * x + sd[2] * y,
            ],
            f,
        )
    }

    /// The cut planes that actually shape this end (normals, pointing into
    /// the piece), for saw settings.
    fn wood_planes(&self, sx: f64, sy: f64) -> Vec<V> {
        let per = 2.0 * (sx + sy);
        let mut used: Vec<V> = Vec::new();
        let planes: Vec<V> = self
            .meets
            .iter()
            .filter_map(|m| match m {
                Meets::Mitre(b) => {
                    let n = sub(self.a, unit(*b));
                    (norm(n) > 1e-9).then(|| unit(n))
                }
                Meets::Face(n, _) => Some(unit(*n)),
                Meets::Through(..) => None,
            })
            .collect();
        for i in 0..400 {
            let (q, _) = self.wood_point(per * i as f64 / 400.0, sx, sy);
            let t = self.cut_q(q);
            // which plane gives this point's cut
            for (m, n) in self.meets.iter().zip(planes.iter()) {
                let c = match m {
                    Meets::Mitre(b) => {
                        let b = unit(*b);
                        dot(q, b) / (1.0 - dot(self.a, b)).max(1e-9)
                    }
                    Meets::Face(nn, d) => (d - dot(*nn, q)) / dot(*nn, self.a),
                    Meets::Through(..) => continue,
                };
                if (c - t).abs() < 1e-6 && !used.iter().any(|u| norm(sub(*u, *n)) < 1e-6) {
                    used.push(*n);
                }
            }
        }
        used
    }

    /// Mitre-saw settings for a cut plane with normal n: (mitre, bevel) in
    /// degrees, with `face` on the saw table and the side against the fence.
    fn saw(&self, n: V) -> (f64, f64) {
        let n = if dot(n, self.a) < 0.0 {
            [-n[0], -n[1], -n[2]]
        } else {
            n
        };
        let bevel = dot(n, self.face).clamp(-1.0, 1.0).asin().to_degrees();
        let mitre = dot(n, self.side()).atan2(dot(n, self.a)).to_degrees();
        (mitre, bevel)
    }

    /// Where the cut is, along the pipe from the joint centre, at angle th
    /// (degrees) round the pipe from the top line: counter-clockwise seen
    /// looking at the pipe end. `r` is the radius the cut fits at.
    pub fn cut_at(&self, th: f64, r: f64) -> f64 {
        let t = th.to_radians();
        let side = cross(self.top, self.a);
        let d = [
            self.top[0] * t.cos() + side[0] * t.sin(),
            self.top[1] * t.cos() + side[1] * t.sin(),
            self.top[2] * t.cos() + side[2] * t.sin(),
        ];
        let mut cut = f64::MIN;
        for m in &self.meets {
            let c = match m {
                Meets::Mitre(b) => {
                    let b = unit(*b);
                    let k = 1.0 - dot(self.a, b);
                    if k < 1e-9 {
                        continue;
                    }
                    r * dot(d, b) / k
                }
                Meets::Through(b, rr) => {
                    let b = unit(*b);
                    let (ab, db) = (dot(self.a, b), dot(d, b));
                    let qa = 1.0 - ab * ab;
                    if qa < 1e-9 {
                        continue;
                    }
                    let qb = -2.0 * r * ab * db;
                    let qc = r * r * (1.0 - db * db) - rr * rr;
                    let disc = qb * qb - 4.0 * qa * qc;
                    if disc < 0.0 {
                        continue;
                    }
                    (-qb + disc.sqrt()) / (2.0 * qa)
                }
                Meets::Face(n, dd) => {
                    let na = dot(*n, self.a);
                    if na.abs() < 1e-9 {
                        continue;
                    }
                    (dd - r * dot(*n, d)) / na
                }
            };
            cut = cut.max(c);
        }
        if cut == f64::MIN {
            0.0
        } else {
            cut
        }
    }
}

/// A kind of pipe: how many, centre-to-centre length, and its two ends.
#[derive(Clone, Debug)]
pub struct PipeKind {
    pub name: String,
    pub count: usize,
    pub centre: f64,
    /// A sloping piece (pyramid edge, star): its wood lies as
    /// `slope_flat` says; base pieces as `base_flat`.
    pub sloping: bool,
    pub ends: [(String, End); 2],
}

/// Settings for drawing the templates.
#[derive(Clone, Copy, Debug)]
pub struct TemplateOpts {
    /// Pipe outside diameter, mm.
    pub od: f64,
    /// Pipe wall, mm: saddle cuts fit the inside of the wall (0 = outside).
    pub wall: f64,
    /// Paper thickness, mm: the pattern is drawn round the middle of the
    /// paper as it lies on the pipe.
    pub paper: f64,
    /// Printer correction: 100 = as is; 101 if the check bar prints 99 mm.
    pub scale_pct: f64,
    /// Letter (true) or A4.
    pub letter: bool,
    /// Square or rectangular wood: (wide side, narrow side), mm.
    pub rect: Option<(f64, f64)>,
    /// Rectangular wood: base pieces lie flat (wide side down), else on edge.
    pub base_flat: bool,
    /// Rectangular wood: sloping pieces lie flat (wide side out), else on
    /// edge (narrow side out).
    pub slope_flat: bool,
}

impl TemplateOpts {
    /// The wood as a piece holds it: (across its `face`, across its side).
    pub fn wood(&self, sloping: bool) -> Option<(f64, f64)> {
        let flat = if sloping {
            self.slope_flat
        } else {
            self.base_flat
        };
        self.rect.map(|(w, n)| if flat { (n, w) } else { (w, n) })
    }
}

impl PipeKind {
    /// The cut curve of end k: (angle, distance in from the pipe end) and
    /// how much shorter than centre-to-centre the pipe's longest side is.
    fn curve(&self, k: usize, o: &TemplateOpts) -> (Vec<(f64, f64)>, f64) {
        let end = &self.ends[k].1;
        if let Some((sx, sy)) = o.wood(self.sloping) {
            // round the wood's outline (s along it), with every corner
            let per = 2.0 * (sx + sy);
            let mut ss: Vec<f64> = (0..=800).map(|i| per * i as f64 / 800.0).collect();
            ss.extend([sy, sy + sx, 2.0 * sy + sx]);
            ss.sort_by(|a, b| a.total_cmp(b));
            let pts: Vec<(f64, f64)> = ss
                .iter()
                .map(|&s| (s, end.cut_q(end.wood_point(s.min(per - 1e-9), sx, sy).0)))
                .collect();
            let tmin = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min);
            return (pts.iter().map(|(s, c)| (*s, c - tmin)).collect(), tmin);
        }
        let r_out = o.od / 2.0;
        let r_fit = |m: &End| {
            if m.meets.iter().any(|x| matches!(x, Meets::Through(..))) && o.wall > 0.0 {
                (r_out - o.wall).max(0.1)
            } else {
                r_out
            }
        };
        let r = r_fit(end);
        let pts: Vec<(f64, f64)> = (0..=720)
            .map(|i| {
                let th = 180.0 + i as f64 * 0.5; // seam at the bottom
                (th, end.cut_at(th, r))
            })
            .collect();
        let tmin = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        (pts.iter().map(|(t, c)| (*t, c - tmin)).collect(), tmin)
    }

    /// Length to cut the pipe to, measured along its longest side.
    pub fn longest(&self, o: &TemplateOpts) -> f64 {
        self.centre - self.curve(0, o).1 - self.curve(1, o).1
    }
}

// ------------------------------------------------------------ joints

/// Pyramid pipes: base pipes and edge pipes, mitred at the corners and top.
pub fn pyramid(shape: &crate::Shape) -> Vec<PipeKind> {
    let n = shape.sides as usize;
    let rc = shape.circumradius;
    let h = shape.height;
    let corner = |k: usize| -> V {
        let a = (-90.0 + 180.0 / n as f64 + 360.0 / n as f64 * k as f64).to_radians();
        [rc * a.cos(), rc * a.sin(), 0.0]
    };
    let apex = [0.0, 0.0, h];
    let (c0, c1) = (corner(0), corner(1));
    // corner 0: base pipes to corner 1 and corner n-1, edge pipe to the apex
    let at0 = [
        unit(sub(c1, c0)),
        unit(sub(corner(n - 1), c0)),
        unit(sub(apex, c0)),
    ];
    let at1 = [
        unit(sub(c0, c1)),
        unit(sub(corner(2 % n), c1)),
        unit(sub(apex, c1)),
    ];
    let others = |list: &[V], i: usize| -> Vec<Meets> {
        list.iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, b)| Meets::Mitre(*b))
            .collect()
    };
    let top: Vec<V> = (0..n).map(|k| unit(sub(corner(k), apex))).collect();
    // wood: base pieces lie with a face on the floor, edge pieces with a
    // face square to the vertical plane through the axis, facing out
    let mid01 = [(c0[0] + c1[0]) / 2.0, (c0[1] + c1[1]) / 2.0, 0.0];
    let base_end = |a: V, meets: Vec<Meets>| {
        let side = cross([0.0, 0.0, -1.0], unit(a));
        let (s1, s2) = if dot(side, mid01) > 0.0 {
            ("OUTSIDE", "INSIDE")
        } else {
            ("INSIDE", "OUTSIDE")
        };
        End::wood(a, meets, [0.0, 0.0, -1.0], ["BOTTOM", s1, "TOP", s2])
    };
    let edge_end = |a: V, meets: Vec<Meets>| {
        let a = unit(a);
        // out, away from the axis: the horizontal part of a points in at the
        // corner and out at the top
        let h = [a[0], a[1], 0.0];
        let out = if a[2] > 0.0 { mul_v(h, -1.0) } else { h };
        End::wood(a, meets, out, ["OUTSIDE", "SIDE", "INSIDE", "SIDE"])
    };
    vec![
        PipeKind {
            name: "Base".into(),
            count: n,
            centre: norm(sub(c1, c0)),
            sloping: false,
            ends: [
                ("corner".into(), base_end(at0[0], others(&at0, 0))),
                ("other corner".into(), base_end(at1[0], others(&at1, 0))),
            ],
        },
        PipeKind {
            name: "Edge".into(),
            count: n,
            centre: norm(sub(apex, c0)),
            sloping: true,
            ends: [
                ("corner (bottom)".into(), edge_end(at0[2], others(&at0, 2))),
                ("top".into(), edge_end(top[0], others(&top, 0))),
            ],
        },
    ]
}

/// Star tetrahedron: one tetrahedron's pipes run through the crossings, the
/// other's are cut in halves that fit round them.
/// `rect`: square or rectangular wood (across the outer face, across the
/// side): every piece faces out from the star's centre, and the half pieces
/// butt square against the side of the piece running through.
pub fn star(edge: f64, od: f64, rect: Option<(f64, f64)>) -> Vec<PipeKind> {
    let (a, b) = crate::models::star_points(edge);
    // corner 0 of tetrahedron A: its three pipes
    let at_a: Vec<V> = (1..4).map(|j| unit(sub(a[j], a[0]))).collect();
    let mitres = |list: &[V], i: usize| -> Vec<Meets> {
        list.iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, d)| Meets::Mitre(*d))
            .collect()
    };
    // a B pipe from b0 to b1 crosses the A pipe whose middle is its middle
    let mid = [
        (b[0][0] + b[1][0]) / 2.0,
        (b[0][1] + b[1][1]) / 2.0,
        (b[0][2] + b[1][2]) / 2.0,
    ];
    let mut through = [1.0, 0.0, 0.0];
    for i in 0..4 {
        for j in i + 1..4 {
            let m = [
                (a[i][0] + a[j][0]) / 2.0,
                (a[i][1] + a[j][1]) / 2.0,
                (a[i][2] + a[j][2]) / 2.0,
            ];
            if norm(sub(m, mid)) < 1e-6 * edge {
                through = unit(sub(a[j], a[i]));
            }
        }
    }
    let at_b: Vec<V> = (1..4).map(|j| unit(sub(b[j], b[0]))).collect();
    let b_dir = unit(sub(b[1], b[0]));
    let half_from_mid = mul_v(b_dir, -1.0); // from the crossing toward b0
    let a_end2: Vec<V> = (0..4)
        .filter(|&j| j != 1)
        .map(|j| unit(sub(a[j], a[1])))
        .collect();
    // every piece faces out from the star's centre: at an end that is the
    // direction from the centre to the piece's middle
    let centre = [
        (a[0][0] + a[1][0] + a[2][0] + a[3][0]) / 4.0,
        (a[0][1] + a[1][1] + a[2][1] + a[3][1]) / 4.0,
        (a[0][2] + a[1][2] + a[2][2] + a[3][2]) / 4.0,
    ];
    let star_end = |from: V, a: V, len: f64, meets: Vec<Meets>| {
        let m = [
            from[0] + a[0] * len / 2.0 - centre[0],
            from[1] + a[1] * len / 2.0 - centre[1],
            from[2] + a[2] * len / 2.0 - centre[2],
        ];
        End::wood(a, meets, m, ["OUTSIDE", "SIDE", "INSIDE", "SIDE"])
    };
    let crossing_meets = match rect {
        // butt against the through piece's side, half its width out
        Some((_, sy)) => vec![Meets::Face(half_from_mid, sy / 2.0)],
        None => vec![Meets::Through(through, od / 2.0)],
    };
    vec![
        PipeKind {
            name: if rect.is_some() {
                "Through piece (runs through 2 crossings)".into()
            } else {
                "Through pipe (runs through 2 crossings)".into()
            },
            count: 6,
            centre: edge,
            sloping: true,
            ends: [
                (
                    "corner".into(),
                    star_end(a[0], at_a[0], edge, mitres(&at_a, 0)),
                ),
                (
                    "other corner".into(),
                    star_end(a[1], a_end2[0], edge, mitres(&a_end2, 0)),
                ),
            ],
        },
        PipeKind {
            name: if rect.is_some() {
                "Half piece (corner to crossing)".into()
            } else {
                "Half pipe (corner to crossing)".into()
            },
            count: 12,
            centre: edge / 2.0,
            sloping: true,
            ends: [
                (
                    "corner".into(),
                    star_end(b[0], at_b[0], edge / 2.0, mitres(&at_b, 0)),
                ),
                (
                    if rect.is_some() {
                        "crossing (butts against the through piece)".into()
                    } else {
                        "crossing (fits round the through pipe)".into()
                    },
                    star_end(mid, half_from_mid, edge / 2.0, crossing_meets),
                ),
            ],
        },
    ]
}

fn mul_v(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}

// ------------------------------------------------------------ PDF

const MM: f64 = 72.0 / 25.4;

struct Page {
    ops: String,
}

impl Page {
    fn new() -> Page {
        Page { ops: String::new() }
    }
    fn line(&mut self, pts: &[(f64, f64)], width: f64, dash: bool) {
        if pts.len() < 2 {
            return;
        }
        self.ops += &format!(
            "{:.2} w {} d ",
            width,
            if dash { "[4 3] 0" } else { "[] 0" }
        );
        self.ops += &format!("{:.2} {:.2} m ", pts[0].0 * MM, pts[0].1 * MM);
        for p in &pts[1..] {
            self.ops += &format!("{:.2} {:.2} l ", p.0 * MM, p.1 * MM);
        }
        self.ops += "S\n";
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, width: f64, dash: bool) {
        self.line(
            &[(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)],
            width,
            dash,
        );
    }
    fn text(&mut self, x: f64, y: f64, size: f64, s: &str) {
        let mut esc = String::new();
        for ch in s.chars() {
            match ch {
                '(' | ')' | '\\' => {
                    esc.push('\\');
                    esc.push(ch);
                }
                '°' => esc += "\\260",
                '×' => esc += "\\327",
                c if c.is_ascii() => esc.push(c),
                _ => esc.push('?'),
            }
        }
        self.ops += &format!(
            "BT /F1 {:.1} Tf {:.2} {:.2} Td ({}) Tj ET\n",
            size,
            x * MM,
            y * MM,
            esc
        );
    }
    /// Text turned to run up the page.
    fn text_up(&mut self, x: f64, y: f64, size: f64, s: &str) {
        self.ops += &format!(
            "BT /F1 {:.1} Tf 0 1 -1 0 {:.2} {:.2} Tm ({}) Tj ET\n",
            size,
            x * MM,
            y * MM,
            s.replace('(', "\\(").replace(')', "\\)")
        );
    }
}

fn pdf_bytes(pages: &[Page], w_mm: f64, h_mm: f64) -> Vec<u8> {
    let mut objs: Vec<Vec<u8>> = Vec::new();
    // 1 catalog, 2 pages, 3 font, then (page, content) pairs
    let n = pages.len();
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n).into_bytes());
    objs.push(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );
    for (i, p) in pages.iter().enumerate() {
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                w_mm * MM,
                h_mm * MM,
                5 + 2 * i
            )
            .into_bytes(),
        );
        let body = p.ops.as_bytes();
        let mut o = format!("<< /Length {} >>\nstream\n", body.len()).into_bytes();
        o.extend_from_slice(body);
        o.extend_from_slice(b"\nendstream");
        objs.push(o);
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objs.len() + 1,
            xref
        )
        .as_bytes(),
    );
    out
}

fn same_curve(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p.1 - q.1).abs() < 0.05)
}

/// The templates as a PDF: a cut list page, then one page (or more, side by
/// side, for big pipes) per different pipe end.
pub fn pdf(
    title: &str,
    kinds: &[PipeKind],
    o: &TemplateOpts,
    fmt_len: &dyn Fn(f64) -> String,
) -> Vec<u8> {
    let (pw, ph) = if o.letter {
        (215.9, 279.4)
    } else {
        (210.0, 297.0)
    };
    let k = o.scale_pct / 100.0;
    let margin = 12.0;
    let wood = o.rect;
    // distinct ends
    struct Tpl {
        label: String,
        curve: Vec<(f64, f64)>,
        uses: Vec<String>,
        faces: [String; 4],
        /// wood: (across the face, across the side) of this end's piece
        sec: Option<(f64, f64)>,
    }
    let mut tpls: Vec<Tpl> = Vec::new();
    let mut ends_of: Vec<[usize; 2]> = Vec::new();
    for kind in kinds {
        let mut ids = [0usize; 2];
        for e in 0..2 {
            let (c, _) = kind.curve(e, o);
            let use_ = format!("{}: {} end", kind.name, kind.ends[e].0);
            let faces = kind.ends[e].1.face_names.clone();
            let sec = o.wood(kind.sloping);
            match tpls.iter().position(|t| {
                same_curve(&t.curve, &c) && (wood.is_none() || (t.faces == faces && t.sec == sec))
            }) {
                Some(i) => {
                    tpls[i].uses.push(use_);
                    ids[e] = i;
                }
                None => {
                    tpls.push(Tpl {
                        label: format!("Template {}", (b'A' + tpls.len() as u8) as char),
                        curve: c,
                        uses: vec![use_],
                        faces,
                        sec,
                    });
                    ids[e] = tpls.len() - 1;
                }
            }
        }
        ends_of.push(ids);
    }

    let mut pages = Vec::new();
    // ---- cut list page
    let mut p = Page::new();
    let mut y = ph - margin - 6.0;
    let heading = format!(
        "{title}: {} cutting templates",
        if wood.is_some() { "wood" } else { "pipe" }
    );
    // long headings in smaller type so they fit across the page
    let hsize = (16.0f64).min((pw - 2.0 * margin) / (heading.chars().count() as f64 * 0.19));
    p.text(margin, y, hsize.max(9.0), &heading);
    y -= 8.0;
    if let Some((w, n)) = wood {
        let lie = |flat: bool| if flat { "flat" } else { "on edge" };
        let how = if (w - n).abs() < 0.01 {
            String::new()
        } else {
            format!(
                " (base pieces {}, sloping pieces {})",
                lie(o.base_flat),
                lie(o.slope_flat)
            )
        };
        p.text(
            margin,
            y,
            9.0,
            &format!(
                "Wood {w:.2} x {n:.2} mm{how}, paper {:.2} mm thick, printer scale {:.1} %",
                o.paper, o.scale_pct
            ),
        );
    } else {
        p.text(
            margin,
            y,
            9.0,
            &format!(
                "Pipe OD {:.2} mm, paper {:.2} mm thick, printer scale {:.1} %{}",
                o.od,
                o.paper,
                o.scale_pct,
                if o.wall > 0.0 {
                    format!(", saddle cuts fit the inside of a {:.2} mm wall", o.wall)
                } else {
                    String::new()
                }
            ),
        );
    }
    y -= 12.0;
    for (kind, ids) in kinds.iter().zip(&ends_of) {
        p.text(margin, y, 12.0, &format!("{} × {}", kind.count, kind.name));
        y -= 6.0;
        p.text(
            margin + 4.0,
            y,
            10.0,
            &format!(
                "Cut to {} on its longest side  (centre to centre {})",
                fmt_len(kind.longest(o)),
                fmt_len(kind.centre)
            ),
        );
        y -= 5.5;
        for e in 0..2 {
            p.text(
                margin + 4.0,
                y,
                10.0,
                &format!("{} end: {}", kind.ends[e].0, tpls[ids[e]].label),
            );
            y -= 5.5;
            if let Some((sx, sy)) = o.wood(kind.sloping) {
                // mitre-saw settings, one per cut that shapes this end
                let end = &kind.ends[e].1;
                let planes = end.wood_planes(sx, sy);
                // mirror-image cuts (same angles, other side) listed once
                let mut cuts: Vec<(String, usize)> = Vec::new();
                for n in &planes {
                    let (m, b) = end.saw(*n);
                    let c = format!("mitre {:.1}°, bevel {:.1}°", m.abs(), b.abs());
                    match cuts.iter_mut().find(|x| x.0 == c) {
                        Some(x) => x.1 += 1,
                        None => cuts.push((c, 1)),
                    }
                }
                let n_cuts = planes.len();
                let cuts: Vec<String> = cuts
                    .into_iter()
                    .map(|(c, k)| {
                        if k > 1 {
                            format!("{c} (x{k}, mirrored)")
                        } else {
                            c
                        }
                    })
                    .collect();
                p.text(
                    margin + 8.0,
                    y,
                    8.5,
                    &format!(
                        "Saw ({} face on the table): {}",
                        end.face_names[0],
                        if cuts.is_empty() {
                            "square cut".to_string()
                        } else if n_cuts == 1 {
                            cuts[0].clone()
                        } else {
                            format!("{n_cuts} cuts: {}", cuts.join("; "))
                        }
                    ),
                );
                y -= 5.0;
            }
        }
        y -= 5.0;
    }
    y -= 4.0;
    let pipe_help = [
        "How to use",
        "1. Print at 100 % (no fit to page). Check the 100 mm bar on each page; if it is off,",
        "   set the printer scale in the program (e.g. 101 % if it prints 99 mm) and print again.",
        "2. Draw a straight line along each pipe: this is the TOP line. Cut the pipe to the",
        "   length above (its longest side).",
        "3. Cut out the template, wrap it round the pipe printed side out, the PIPE END edge on",
        "   the pipe's end and the TOP line on your line, the seam underneath. Tape it.",
        "4. Mark along the curve, then cut and file to the line. Do the other end the same way,",
        "   with its own template, on the same TOP line.",
        "Each cut is a mitre: the pipes meet on the plane halfway between them, so pipes of the",
        "same size fit face to face. A saddle cut fits round a pipe that runs straight through.",
    ];
    let wood_help = [
        "How to use",
        "1. Print at 100 % (no fit to page). Check the 100 mm bar on each page; if it is off,",
        "   set the printer scale in the program (e.g. 101 % if it prints 99 mm) and print again.",
        "2. Cut the wood to the length above (its longest side). Mark the face named first on",
        "   each template (BOTTOM or OUTSIDE) along the piece so both ends agree.",
        "3. Cut out the template, fold it on the dashed corner lines and wrap it round the wood,",
        "   printed side out, the WOOD END edge on the end and each face name on its face. Tape it.",
        "4. Mark along the heavy line on every face and saw to it. Or set a mitre saw as listed:",
        "   lay the named face on the saw table; where an end has 2 cuts, make both.",
        "Each cut is flat: pieces meet on the plane halfway between them.",
    ];
    let help: &[&str] = if wood.is_some() {
        &wood_help
    } else {
        &pipe_help
    };
    for &line in help {
        p.text(
            margin,
            y,
            if line == "How to use" { 12.0 } else { 9.5 },
            line,
        );
        y -= if line == "How to use" { 6.5 } else { 5.0 };
    }
    scale_bar(&mut p, margin, margin + 6.0, k);
    pages.push(p);

    // ---- template pages
    let r_paper = (o.od + o.paper) / 2.0;
    let overlap = 12.0;
    let usable = pw - 2.0 * margin - overlap - 2.0;
    for t in &tpls {
        // this end's piece of wood (base and sloping pieces can lie
        // differently): its outline plus a quarter turn of half the paper
        // at each corner
        let wood = t.sec;
        let per = wood.map(|(sx, sy)| 2.0 * (sx + sy)).unwrap_or(1.0);
        let wrap = match wood {
            Some(_) => (per + std::f64::consts::PI * o.paper / 2.0) * k,
            None => 2.0 * std::f64::consts::PI * r_paper * k,
        };
        let pieces = (wrap / usable).ceil().max(1.0) as usize;
        let piece_w = wrap / pieces as f64;
        let depth = t.curve.iter().map(|c| c.1).fold(0.0, f64::max) * k;
        let box_h = depth + 30.0;
        for piece in 0..pieces {
            let mut p = Page::new();
            let mut y = ph - margin - 6.0;
            p.text(
                margin,
                y,
                14.0,
                &format!(
                    "{}{}",
                    t.label,
                    if pieces > 1 {
                        format!(
                            "  (part {} of {}: tape the parts together at the matching edges)",
                            piece + 1,
                            pieces
                        )
                    } else {
                        String::new()
                    }
                ),
            );
            for u in &t.uses {
                y -= 5.5;
                p.text(margin, y, 9.5, &format!("For: {u}"));
            }
            let top = y - 14.0; // the pipe end edge
            let x0 = margin;
            // pipe: angle from 180 to 540 deg; wood: distance round, 0..per
            let x_of = |th: f64| {
                if wood.is_some() {
                    th / per * wrap - piece as f64 * piece_w
                } else {
                    (th - 180.0) / 360.0 * wrap - piece as f64 * piece_w
                }
            };
            // paper outline: pipe-end edge at the top, tape overlap on the right
            p.rect(x0, top - box_h, piece_w, box_h, 0.6, false);
            if piece + 1 == pieces {
                p.rect(x0 + piece_w, top - box_h, overlap, box_h, 0.4, true);
                p.text_up(
                    x0 + piece_w + overlap / 2.0 + 1.5,
                    top - box_h + 3.0,
                    7.0,
                    "overlap: tape here",
                );
            }
            p.text(
                x0,
                top + 2.0,
                8.0,
                if wood.is_some() {
                    "WOOD END  (this edge on the end of the wood)"
                } else {
                    "PIPE END  (this edge on the end of the pipe)"
                },
            );
            // the cut line
            let pts: Vec<(f64, f64)> = t
                .curve
                .iter()
                .map(|(th, c)| (x0 + x_of(*th), top - c * k))
                .filter(|(x, _)| *x >= x0 - 0.01 && *x <= x0 + piece_w + 0.01)
                .collect();
            p.line(&pts, 1.4, false);
            if let Some((sx, sy)) = wood {
                // fold lines at the corners, each face named in its band
                let names = &t.faces;
                let edges = [0.0, sy, sy + sx, 2.0 * sy + sx, per];
                for (i, s0) in edges.iter().enumerate() {
                    let x = x0 + x_of(*s0);
                    if x >= x0 - 0.01 && x <= x0 + piece_w + 0.01 {
                        p.line(&[(x, top), (x, top - box_h)], 0.3, true);
                        if i == 0 {
                            p.text_up(x + 2.5, top - box_h + 12.0, 6.5, "seam");
                        }
                    }
                    if i < 4 {
                        let xm = x0 + x_of((edges[i] + edges[i + 1]) / 2.0);
                        if xm > x0 && xm < x0 + piece_w {
                            p.text(xm - 8.0, top - box_h + 3.0, 7.5, &names[i]);
                        }
                    }
                }
            } else {
                // reference lines every 90 deg
                for (th, name) in [
                    (180.0, "BOTTOM (seam)"),
                    (270.0, "90°"),
                    (360.0, "TOP line"),
                    (450.0, "270°"),
                    (540.0, "BOTTOM"),
                ] {
                    let x = x0 + x_of(th);
                    if x < x0 - 0.01 || x > x0 + piece_w + 0.01 {
                        continue;
                    }
                    p.line(&[(x, top), (x, top - box_h)], 0.3, true);
                    p.text_up(x - 1.0, top - box_h + 3.0, 7.0, name);
                }
            }
            p.text(
                x0,
                top - box_h - 6.0,
                8.5,
                if wood.is_some() {
                    "Saw along the heavy line; keep the side away from the WOOD END edge."
                } else {
                    "Cut along the heavy line; keep the side away from the PIPE END edge."
                },
            );
            p.text(
                x0,
                top - box_h - 11.0,
                8.5,
                &match wood {
                    Some((sx, sy)) => format!(
                        "Wraps {:.1} mm round (wood {sx:.2} x {sy:.2} mm, paper {:.2} mm), deepest cut {:.1} mm from the end.",
                        wrap, o.paper, depth
                    ),
                    None => format!(
                        "Wrap {:.1} mm round (pipe OD {:.2} + paper {:.2} mm), deepest cut {:.1} mm from the end.",
                        wrap, o.od, o.paper, depth
                    ),
                },
            );
            scale_bar(&mut p, margin, margin + 6.0, k);
            pages.push(p);
        }
    }
    pdf_bytes(&pages, pw, ph)
}

fn scale_bar(p: &mut Page, x: f64, y: f64, k: f64) {
    let l = 100.0 * k;
    p.line(&[(x, y), (x + l, y)], 0.8, false);
    for i in 0..=10 {
        let xx = x + l * i as f64 / 10.0;
        let h = if i % 5 == 0 { 3.0 } else { 1.5 };
        p.line(&[(xx, y), (xx, y + h)], 0.4, false);
    }
    p.text(
        x + l + 3.0,
        y - 1.0,
        8.0,
        "Check: this bar should measure 100 mm",
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AngleSpec, Shape};

    #[test]
    fn mitre_of_two_square_pipes() {
        // two pipes at 90 deg: a 45 deg mitre, cut from 0 to the diameter
        let e = End::new([1.0, 0.0, 0.0], vec![Meets::Mitre([0.0, 1.0, 0.0])]);
        let cuts: Vec<f64> = (0..360).map(|t| e.cut_at(t as f64, 10.0)).collect();
        let lo = cuts.iter().cloned().fold(f64::MAX, f64::min);
        let hi = cuts.iter().cloned().fold(f64::MIN, f64::max);
        assert!(
            (lo + 10.0).abs() < 1e-6 && (hi - 10.0).abs() < 1e-6,
            "{lo} {hi}"
        );
    }

    #[test]
    fn saddle_round_equal_pipe() {
        // equal pipes at 90 deg, the through pipe along y: the cut reaches the
        // through pipe's axis line at the top and bottom, and is r back at the sides
        let e = End::new([1.0, 0.0, 0.0], vec![Meets::Through([0.0, 1.0, 0.0], 10.0)]);
        let top = e.cut_at(0.0, 10.0);
        let side = e.cut_at(90.0, 10.0);
        assert!(
            top.abs() < 1e-6 && (side - 10.0).abs() < 1e-6,
            "{top} {side}"
        );
    }

    #[test]
    fn pdf_is_made() {
        let s = Shape::with_sides(1828.8, AngleSpec::Edge(51.854), 4);
        let o = TemplateOpts {
            od: 22.225,
            wall: 0.0,
            paper: 0.1,
            scale_pct: 100.0,
            letter: true,
            rect: None,
            base_flat: true,
            slope_flat: false,
        };
        let k = pyramid(&s);
        // a mitred pipe's outer side is longer than centre to centre
        let l = k[0].longest(&o);
        assert!(l > k[0].centre && l < k[0].centre + 2.0 * 22.225, "{l}");
        let b = pdf("Test", &k, &o, &|v| format!("{v:.1} mm"));
        assert!(b.starts_with(b"%PDF") && b.len() > 2000);
        let st = star(1828.8, 22.225, None);
        assert_eq!(st.len(), 2);
    }

    #[test]
    fn square_wood_base_mitre_and_saw() {
        // a 4-sided pyramid's base pieces meet at 90 deg on the floor: their
        // end toward the other base piece is a 45 deg mitre
        let s = Shape::with_sides(1828.8, AngleSpec::Edge(51.854), 4);
        let k = pyramid(&s);
        let end = &k[0].ends[0].1;
        let planes = end.wood_planes(19.05, 19.05);
        assert!(!planes.is_empty());
        // the base-to-base plane is vertical: no bevel with the floor face
        // on the table, a 45 deg mitre
        let found = planes.iter().any(|n| {
            let (m, b) = end.saw(*n);
            (m.abs() - 45.0).abs() < 0.01 && b.abs() < 0.01
        });
        assert!(
            found,
            "{:?}",
            planes.iter().map(|n| end.saw(*n)).collect::<Vec<_>>()
        );
        let o = TemplateOpts {
            od: 26.94,
            wall: 0.0,
            paper: 0.1,
            scale_pct: 100.0,
            letter: true,
            rect: Some((19.05, 19.05)),
            base_flat: true,
            slope_flat: false,
        };
        let l = k[0].longest(&o);
        assert!(l > k[0].centre && l < k[0].centre + 40.0, "{l}");
        let b = pdf("Test", &k, &o, &|v| format!("{v:.1} mm"));
        assert!(b.starts_with(b"%PDF"));
    }

    #[test]
    fn star_half_piece_butts_square() {
        let st = star(1828.8, 26.94, Some((19.05, 19.05)));
        let o = TemplateOpts {
            od: 26.94,
            wall: 0.0,
            paper: 0.1,
            scale_pct: 100.0,
            letter: true,
            rect: Some((19.05, 19.05)),
            base_flat: true,
            slope_flat: false,
        };
        // the half piece's crossing end: a square cut, half the through
        // piece's width from the crossing
        let (c, tmin) = st[1].curve(1, &o);
        assert!(c.iter().all(|p| p.1.abs() < 1e-6));
        assert!((tmin - 19.05 / 2.0).abs() < 1e-6, "{tmin}");
    }
}
