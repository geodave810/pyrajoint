// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pipe-frame pyramid geometry: presets, edge/face angle conversion,
//! pipe sizes, 3D-print fit clearance and cut lists.
//!
//! Conventions
//! - Square base, side length `base` (centre-line of the base pipes).
//! - Edge angle: corner (hip) pipe to the floor, measured along the diagonal.
//! - Face angle: middle of a face to the floor (what Giza's 51.85° refers to).
//! - All internal lengths are millimetres, angles degrees.

/// The program version (Cargo.toml), for the window title and About.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod dome;
pub mod mesh;
pub mod models;
pub mod parts;
pub mod scad;
pub mod templates;
pub mod units;
pub mod viewer;

use std::f64::consts::PI;

pub const PHI: f64 = 1.618_033_988_749_895;

fn rad(d: f64) -> f64 {
    d * PI / 180.0
}
fn deg(r: f64) -> f64 {
    r * 180.0 / PI
}

// ---------------------------------------------------------------- angles

/// How the user specified the pyramid's steepness.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AngleSpec {
    /// Corner pipe to floor (default — matches the original builds).
    Edge(f64),
    /// Face centre-line to floor.
    Face(f64),
    /// Corner pipe length as a multiple of the base side (1 = equilateral faces).
    EdgeRatio(f64),
    /// Height as a multiple of the base side.
    HeightRatio(f64),
}

/// Centre of an n-sided base to a corner, per unit of side length.
pub fn circumradius_ratio(sides: u32) -> f64 {
    0.5 / (PI / sides as f64).sin()
}

/// Centre of an n-sided base to the middle of a side, per unit of side length.
pub fn apothem_ratio(sides: u32) -> f64 {
    0.5 / (PI / sides as f64).tan()
}

impl AngleSpec {
    /// Height divided by the base side length, for a base with `sides` sides.
    /// Shapes that can't be built (e.g. equilateral faces on 6 sides, which
    /// would be flat) come out very low rather than failing; see `is_possible`.
    pub fn height_ratio(self, sides: u32) -> f64 {
        let rc = circumradius_ratio(sides);
        let r = match self {
            AngleSpec::Edge(a) => rad(a).tan() * rc,
            AngleSpec::Face(a) => rad(a).tan() * apothem_ratio(sides),
            AngleSpec::EdgeRatio(k) => (k * k - rc * rc).max(0.0).sqrt(),
            AngleSpec::HeightRatio(k) => k,
        };
        r.max(1e-3)
    }

    /// False when the shape would be flat or impossible with this many sides.
    pub fn is_possible(self, sides: u32) -> bool {
        match self {
            AngleSpec::EdgeRatio(k) => k > circumradius_ratio(sides) + 1e-6,
            _ => self.height_ratio(sides) > 2e-3,
        }
    }
}

/// Named shapes, with an explanation for the help screen / web page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    GreatPyramid,
    Kepler,
    Equilateral,
    HeightEqualsBase,
    EgyptianEdge,
    PhiEdge,
    // historical (face angles; representative where noted)
    Teotihuacan,
    RedPyramid,
    Khafre,
    BentLower,
    Cestius,
    Nubian,
    SteepNubian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetGroup {
    Mathematical,
    Historical,
}

impl PresetGroup {
    pub fn label(self) -> &'static str {
        match self {
            PresetGroup::Mathematical => "Mathematical designs",
            PresetGroup::Historical => "Historical designs",
        }
    }
}

impl Preset {
    pub const ALL: [Preset; 13] = [
        Preset::GreatPyramid,
        Preset::Kepler,
        Preset::Equilateral,
        Preset::HeightEqualsBase,
        Preset::EgyptianEdge,
        Preset::PhiEdge,
        Preset::Teotihuacan,
        Preset::RedPyramid,
        Preset::Khafre,
        Preset::BentLower,
        Preset::Cestius,
        Preset::Nubian,
        Preset::SteepNubian,
    ];

    pub fn group(self) -> PresetGroup {
        match self {
            Preset::GreatPyramid
            | Preset::Kepler
            | Preset::Equilateral
            | Preset::HeightEqualsBase
            | Preset::EgyptianEdge
            | Preset::PhiEdge => PresetGroup::Mathematical,
            _ => PresetGroup::Historical,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Preset::GreatPyramid => "giza",
            Preset::Kepler => "kepler",
            Preset::Equilateral => "equilateral",
            Preset::HeightEqualsBase => "square",
            Preset::EgyptianEdge => "egyptian-edge",
            Preset::PhiEdge => "phi-edge",
            Preset::Teotihuacan => "teotihuacan",
            Preset::RedPyramid => "red",
            Preset::Khafre => "khafre",
            Preset::BentLower => "bent",
            Preset::Cestius => "cestius",
            Preset::Nubian => "nubian",
            Preset::SteepNubian => "steep-nubian",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Preset::GreatPyramid => "Great Pyramid (pi)",
            Preset::Kepler => "Kepler / golden",
            Preset::Equilateral => "Equilateral",
            Preset::HeightEqualsBase => "Height = base",
            Preset::EgyptianEdge => "Egyptian angle on edge",
            Preset::PhiEdge => "Phi edge (edge = phi x base)",
            Preset::Teotihuacan => "Teotihuacan (Sun)",
            Preset::RedPyramid => "Red Pyramid (Egypt)",
            Preset::Khafre => "Khafre (Egypt)",
            Preset::BentLower => "Bent Pyramid, lower (Egypt)",
            Preset::Cestius => "Pyramid of Cestius (Rome)",
            Preset::Nubian => "Nubian (Meroe style)",
            Preset::SteepNubian => "Steep Nubian",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Preset::GreatPyramid => "True Giza proportions: perimeter of the base equals the circumference of a circle whose radius is the height. Face angle atan(4/pi) = 51.85 deg.",
            Preset::Kepler => "Slant height up the middle of a face is phi x half the base. Within 0.02 deg of the Great Pyramid, which is why the two are often confused.",
            Preset::Equilateral => "Every pipe is the same length and each face is an equilateral triangle. Easiest build: one cut length. With 3 sides it is a regular tetrahedron; not possible with 6 or more sides (it would be flat).",
            Preset::HeightEqualsBase => "As tall as it is wide.",
            Preset::EgyptianEdge => "The Great Pyramid's 51.85 deg applied to the corner edge instead of the face, so about 41% taller than true Giza. The original 51.8 copper/PVC design.",
            Preset::PhiEdge => "Each corner pipe is phi x the base length. The original 64.1 deg PVC design.",
            Preset::Teotihuacan => "Pyramid of the Sun, Mexico. A low, broad shape. Representative slope: the real one is stepped and has no single face angle.",
            Preset::RedPyramid => "Sneferu's Red Pyramid at Dahshur, the first successful smooth-sided Egyptian pyramid. Low and wide.",
            Preset::Khafre => "Khafre's pyramid at Giza. Its face is a 3-4-5 triangle: rises 4 for every 3 across.",
            Preset::BentLower => "Lower part of Sneferu's Bent Pyramid at Dahshur, before the slope was reduced partway up.",
            Preset::Cestius => "Roman tomb pyramid of Gaius Cestius, about 12 BC. Much steeper than the Egyptian ones.",
            Preset::Nubian => "Steep, narrow pyramids of the Kingdom of Kush at Meroe, Sudan. Representative slope; they vary.",
            Preset::SteepNubian => "The steepest Nubian style. Representative slope; very tall for its base.",
        }
    }

    pub fn angle(self) -> AngleSpec {
        match self {
            Preset::GreatPyramid => AngleSpec::Face(deg((4.0 / PI).atan())),
            Preset::Kepler => AngleSpec::Face(deg((1.0 / PHI).acos())),
            Preset::Equilateral => AngleSpec::EdgeRatio(1.0),
            Preset::HeightEqualsBase => AngleSpec::HeightRatio(1.0),
            Preset::EgyptianEdge => AngleSpec::Edge(deg((4.0 / PI).atan())),
            Preset::PhiEdge => AngleSpec::EdgeRatio(PHI),
            Preset::Teotihuacan => AngleSpec::Face(32.5),
            Preset::RedPyramid => AngleSpec::Face(43.36),
            Preset::Khafre => AngleSpec::Face(deg((4.0_f64 / 3.0).atan())),
            Preset::BentLower => AngleSpec::Face(54.46),
            Preset::Cestius => AngleSpec::Face(68.0),
            Preset::Nubian => AngleSpec::Face(73.0),
            Preset::SteepNubian => AngleSpec::Face(81.0),
        }
    }

    pub fn from_key(s: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.key() == s)
    }
}

// ---------------------------------------------------------------- shape

/// Centre-line geometry of the frame: a pyramid on a regular base with
/// `sides` sides (4 = square).
#[derive(Debug, Clone, Copy)]
pub struct Shape {
    pub sides: u32,
    /// Length of one base side (centre to centre).
    pub base: f64,
    pub height: f64,
    pub edge_len: f64,
    pub slant_height: f64,
    pub edge_angle: f64,
    pub face_angle: f64,
    /// Centre of the base to a corner.
    pub circumradius: f64,
    /// Centre of the base to the middle of a side.
    pub apothem: f64,
    /// Angle between the corner pipe and each base pipe it meets.
    pub corner_edge_to_base: f64,
    /// Angle between the two base pipes at a corner.
    pub base_corner: f64,
    /// Angle between two neighbouring corner pipes at the apex.
    pub apex_adjacent: f64,
    /// Largest angle between two corner pipes at the apex (opposite pipes
    /// when the number of sides is even).
    pub apex_opposite: f64,
    /// Angle between two neighbouring faces (inside), along a corner pipe.
    pub dihedral_faces: f64,
}

impl Shape {
    /// Square base (4 sides).
    pub fn new(base: f64, angle: AngleSpec) -> Shape {
        Shape::with_sides(base, angle, 4)
    }

    pub fn with_sides(base: f64, angle: AngleSpec, sides: u32) -> Shape {
        let n = sides.max(3);
        let h = angle.height_ratio(n) * base;
        let rc = circumradius_ratio(n) * base;
        let ap = apothem_ratio(n) * base;
        let edge_len = (h * h + rc * rc).sqrt();
        let slant = (h * h + ap * ap).sqrt();
        let edge_angle = deg((h / rc).atan());
        let face_angle = deg((h / ap).atan());
        let base_corner = 180.0 - 360.0 / n as f64;
        // each base pipe is base_corner/2 away from the corner pipe's direction
        let corner_edge_to_base = deg((rc * rad(base_corner / 2.0).cos() / edge_len).acos());
        let l2 = edge_len * edge_len;
        let between = |k: u32| {
            let t = 2.0 * PI * k as f64 / n as f64;
            deg(((rc * rc * t.cos() + h * h) / l2).clamp(-1.0, 1.0).acos())
        };
        let apex_adjacent = between(1);
        let apex_opposite = between(n / 2);
        // outward normals of two neighbouring faces
        let corner = |k: f64| {
            let t = 2.0 * PI * k / n as f64;
            [rc * t.cos(), rc * t.sin(), 0.0]
        };
        let apex = [0.0, 0.0, h];
        let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let len = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let n1 = cross(sub(corner(0.0), apex), sub(corner(1.0), apex));
        let n2 = cross(sub(corner(-1.0), apex), sub(corner(0.0), apex));
        let dot = n1[0] * n2[0] + n1[1] * n2[1] + n1[2] * n2[2];
        let dihedral_faces = 180.0 - deg((dot / (len(n1) * len(n2))).clamp(-1.0, 1.0).acos());
        Shape {
            sides: n,
            base,
            height: h,
            edge_len,
            slant_height: slant,
            edge_angle,
            face_angle,
            circumradius: rc,
            apothem: ap,
            corner_edge_to_base,
            base_corner,
            apex_adjacent,
            apex_opposite,
            dihedral_faces,
        }
    }

    pub fn total_pipe(&self) -> f64 {
        self.sides as f64 * (self.base + self.edge_len)
    }
}

/// Largest base side that keeps the pyramid under `max_height`.
pub fn max_base_for_height(angle: AngleSpec, sides: u32, max_height: f64) -> f64 {
    max_height / angle.height_ratio(sides)
}

// ---------------------------------------------------------------- pipe

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    Pvc,
    Copper,
    Steel,
    Wood,
}

impl Material {
    /// Display colour (sRGB) for the 3D view.
    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Material::Pvc => (238, 238, 232),
            Material::Copper => (196, 112, 62),
            Material::Steel => (168, 174, 182),
            Material::Wood => (214, 172, 118),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipeSize {
    pub key: &'static str,
    /// Heading used to group sizes in lists.
    pub group: &'static str,
    pub name: &'static str,
    /// Nominal outside diameter, mm. For square or rectangular wood: the
    /// wide side.
    pub od: f64,
    pub material: Material,
    /// Square or rectangular wood: (wide side, narrow side), mm.
    pub rect: Option<(f64, f64)>,
}

impl PipeSize {
    /// Diameter of the circle round the section: the OD for round pipe,
    /// the diagonal for square or rectangular wood (what must clear).
    pub fn round_od(&self) -> f64 {
        match self.rect {
            Some((w, h)) => (w * w + h * h).sqrt(),
            None => self.od,
        }
    }
}

const fn pipe(
    key: &'static str,
    group: &'static str,
    name: &'static str,
    od: f64,
    material: Material,
) -> PipeSize {
    PipeSize {
        key,
        group,
        name,
        od,
        material,
        rect: None,
    }
}

/// Square or rectangular wood, w >= h, mm.
const fn lumber(
    key: &'static str,
    group: &'static str,
    name: &'static str,
    w: f64,
    h: f64,
) -> PipeSize {
    PipeSize {
        key,
        group,
        name,
        od: w,
        material: Material::Wood,
        rect: Some((w, h)),
    }
}

use Material::*;

/// ODs: Sch 40 PVC per ASTM D1785, EMT per ANSI C80.3, US copper tube
/// (nominal + 1/8"), metric PVC per ISO 1452 / EN 1329, metric copper per
/// EN 1057, metric steel conduit per EN 61386; wood dowels at their exact
/// inch or mm size. US types first, then metric. Real pipe varies, and dowels are often a little undersize and
/// out of round: measure.
pub const PIPES: &[PipeSize] = &[
    pipe("pvc-1/2", "PVC Sch 40 (US)", "1/2\" PVC", 21.34, Pvc),
    pipe("pvc-3/4", "PVC Sch 40 (US)", "3/4\" PVC", 26.67, Pvc),
    pipe("pvc-1", "PVC Sch 40 (US)", "1\" PVC", 33.40, Pvc),
    pipe("pvc-1-1/4", "PVC Sch 40 (US)", "1-1/4\" PVC", 42.16, Pvc),
    pipe("pvc-1-1/2", "PVC Sch 40 (US)", "1-1/2\" PVC", 48.26, Pvc),
    pipe("pvc-2", "PVC Sch 40 (US)", "2\" PVC", 60.33, Pvc),
    pipe("emt-1/2", "EMT conduit (US)", "1/2\" EMT", 17.93, Steel),
    pipe("emt-3/4", "EMT conduit (US)", "3/4\" EMT", 23.42, Steel),
    pipe("emt-1", "EMT conduit (US)", "1\" EMT", 29.54, Steel),
    pipe("emt-1-1/4", "EMT conduit (US)", "1-1/4\" EMT", 38.35, Steel),
    pipe("emt-1-1/2", "EMT conduit (US)", "1-1/2\" EMT", 44.20, Steel),
    pipe("emt-2", "EMT conduit (US)", "2\" EMT", 55.80, Steel),
    pipe(
        "cu-1/2",
        "Copper (US)",
        "1/2\" copper (5/8\" OD)",
        15.88,
        Copper,
    ),
    pipe(
        "cu-3/4",
        "Copper (US)",
        "3/4\" copper (7/8\" OD)",
        22.23,
        Copper,
    ),
    pipe(
        "cu-1",
        "Copper (US)",
        "1\" copper (1-1/8\" OD)",
        28.58,
        Copper,
    ),
    pipe(
        "cu-1-1/4",
        "Copper (US)",
        "1-1/4\" copper (1-3/8\" OD)",
        34.93,
        Copper,
    ),
    pipe(
        "cu-1-1/2",
        "Copper (US)",
        "1-1/2\" copper (1-5/8\" OD)",
        41.28,
        Copper,
    ),
    pipe(
        "cu-2",
        "Copper (US)",
        "2\" copper (2-1/8\" OD)",
        53.98,
        Copper,
    ),
    pipe(
        "dowel-1/8",
        "Wood dowel (US)",
        "1/8\" dowel (3.18 mm)",
        3.1750,
        Wood,
    ),
    pipe(
        "dowel-3/16",
        "Wood dowel (US)",
        "3/16\" dowel (4.76 mm)",
        4.7625,
        Wood,
    ),
    pipe(
        "dowel-1/4",
        "Wood dowel (US)",
        "1/4\" dowel (6.35 mm)",
        6.3500,
        Wood,
    ),
    pipe(
        "dowel-5/16",
        "Wood dowel (US)",
        "5/16\" dowel (7.94 mm)",
        7.9375,
        Wood,
    ),
    pipe(
        "dowel-3/8",
        "Wood dowel (US)",
        "3/8\" dowel (9.53 mm)",
        9.5250,
        Wood,
    ),
    pipe(
        "dowel-7/16",
        "Wood dowel (US)",
        "7/16\" dowel (11.11 mm)",
        11.1125,
        Wood,
    ),
    pipe(
        "dowel-1/2",
        "Wood dowel (US)",
        "1/2\" dowel (12.70 mm)",
        12.7000,
        Wood,
    ),
    pipe(
        "dowel-5/8",
        "Wood dowel (US)",
        "5/8\" dowel (15.88 mm)",
        15.8750,
        Wood,
    ),
    pipe(
        "dowel-3/4",
        "Wood dowel (US)",
        "3/4\" dowel (19.05 mm)",
        19.0500,
        Wood,
    ),
    pipe(
        "dowel-7/8",
        "Wood dowel (US)",
        "7/8\" dowel (22.23 mm)",
        22.2250,
        Wood,
    ),
    pipe(
        "dowel-1",
        "Wood dowel (US)",
        "1\" dowel (25.40 mm)",
        25.4000,
        Wood,
    ),
    pipe(
        "dowel-1-1/4",
        "Wood dowel (US)",
        "1-1/4\" dowel (31.75 mm)",
        31.7500,
        Wood,
    ),
    pipe(
        "dowel-1-1/2",
        "Wood dowel (US)",
        "1-1/2\" dowel (38.10 mm)",
        38.1000,
        Wood,
    ),
    lumber(
        "sq-3/8",
        "Wood rectangle (US)",
        "3/8\" square (9.53 mm)",
        9.525,
        9.525,
    ),
    lumber(
        "sq-1/2",
        "Wood rectangle (US)",
        "1/2\" square (12.70 mm)",
        12.7,
        12.7,
    ),
    lumber(
        "sq-3/4",
        "Wood rectangle (US)",
        "3/4\" square (19.05 mm)",
        19.05,
        19.05,
    ),
    lumber(
        "sq-1",
        "Wood rectangle (US)",
        "1\" square (25.40 mm)",
        25.4,
        25.4,
    ),
    lumber(
        "lum-1x2",
        "Wood rectangle (US)",
        "1x2 (3/4\" x 1-1/2\")",
        38.1,
        19.05,
    ),
    lumber(
        "lum-2x2",
        "Wood rectangle (US)",
        "2x2 (1-1/2\" square)",
        38.1,
        38.1,
    ),
    pipe("mpvc-16", "PVC (metric)", "16 mm PVC", 16.0, Pvc),
    pipe("mpvc-20", "PVC (metric)", "20 mm PVC", 20.0, Pvc),
    pipe("mpvc-25", "PVC (metric)", "25 mm PVC", 25.0, Pvc),
    pipe("mpvc-32", "PVC (metric)", "32 mm PVC", 32.0, Pvc),
    pipe("mpvc-40", "PVC (metric)", "40 mm PVC", 40.0, Pvc),
    pipe("mpvc-50", "PVC (metric)", "50 mm PVC", 50.0, Pvc),
    pipe("mpvc-63", "PVC (metric)", "63 mm PVC", 63.0, Pvc),
    pipe("mcu-12", "Copper (metric)", "12 mm copper", 12.0, Copper),
    pipe("mcu-15", "Copper (metric)", "15 mm copper", 15.0, Copper),
    pipe("mcu-18", "Copper (metric)", "18 mm copper", 18.0, Copper),
    pipe("mcu-22", "Copper (metric)", "22 mm copper", 22.0, Copper),
    pipe("mcu-28", "Copper (metric)", "28 mm copper", 28.0, Copper),
    pipe("mcu-35", "Copper (metric)", "35 mm copper", 35.0, Copper),
    pipe("mcu-42", "Copper (metric)", "42 mm copper", 42.0, Copper),
    pipe("mcu-54", "Copper (metric)", "54 mm copper", 54.0, Copper),
    pipe(
        "mconduit-16",
        "Steel conduit (metric)",
        "16 mm steel conduit",
        16.0,
        Steel,
    ),
    pipe(
        "mconduit-20",
        "Steel conduit (metric)",
        "20 mm steel conduit",
        20.0,
        Steel,
    ),
    pipe(
        "mconduit-25",
        "Steel conduit (metric)",
        "25 mm steel conduit",
        25.0,
        Steel,
    ),
    pipe(
        "mconduit-32",
        "Steel conduit (metric)",
        "32 mm steel conduit",
        32.0,
        Steel,
    ),
    pipe("mdowel-6", "Wood dowel (metric)", "6 mm dowel", 6.0, Wood),
    pipe("mdowel-8", "Wood dowel (metric)", "8 mm dowel", 8.0, Wood),
    pipe(
        "mdowel-10",
        "Wood dowel (metric)",
        "10 mm dowel",
        10.0,
        Wood,
    ),
    pipe(
        "mdowel-12",
        "Wood dowel (metric)",
        "12 mm dowel",
        12.0,
        Wood,
    ),
    pipe(
        "mdowel-14",
        "Wood dowel (metric)",
        "14 mm dowel",
        14.0,
        Wood,
    ),
    pipe(
        "mdowel-15",
        "Wood dowel (metric)",
        "15 mm dowel",
        15.0,
        Wood,
    ),
    pipe(
        "mdowel-16",
        "Wood dowel (metric)",
        "16 mm dowel",
        16.0,
        Wood,
    ),
    pipe(
        "mdowel-18",
        "Wood dowel (metric)",
        "18 mm dowel",
        18.0,
        Wood,
    ),
    pipe(
        "mdowel-20",
        "Wood dowel (metric)",
        "20 mm dowel",
        20.0,
        Wood,
    ),
    pipe(
        "mdowel-22",
        "Wood dowel (metric)",
        "22 mm dowel",
        22.0,
        Wood,
    ),
    pipe(
        "mdowel-25",
        "Wood dowel (metric)",
        "25 mm dowel",
        25.0,
        Wood,
    ),
    pipe(
        "mdowel-28",
        "Wood dowel (metric)",
        "28 mm dowel",
        28.0,
        Wood,
    ),
    pipe(
        "mdowel-30",
        "Wood dowel (metric)",
        "30 mm dowel",
        30.0,
        Wood,
    ),
    lumber(
        "msq-10",
        "Wood rectangle (metric)",
        "10 mm square",
        10.0,
        10.0,
    ),
    lumber(
        "msq-12",
        "Wood rectangle (metric)",
        "12 mm square",
        12.0,
        12.0,
    ),
    lumber(
        "msq-15",
        "Wood rectangle (metric)",
        "15 mm square",
        15.0,
        15.0,
    ),
    lumber(
        "msq-20",
        "Wood rectangle (metric)",
        "20 mm square",
        20.0,
        20.0,
    ),
    lumber(
        "msq-25",
        "Wood rectangle (metric)",
        "25 mm square",
        25.0,
        25.0,
    ),
    lumber(
        "msq-30",
        "Wood rectangle (metric)",
        "30 mm square",
        30.0,
        30.0,
    ),
    lumber(
        "mbat-19x38",
        "Wood rectangle (metric)",
        "19 x 38 mm batten",
        38.0,
        19.0,
    ),
    lumber(
        "mbat-25x38",
        "Wood rectangle (metric)",
        "25 x 38 mm batten",
        38.0,
        25.0,
    ),
    lumber(
        "mbat-25x50",
        "Wood rectangle (metric)",
        "25 x 50 mm batten",
        50.0,
        25.0,
    ),
];

pub fn pipe_by_key(k: &str) -> Option<&'static PipeSize> {
    PIPES.iter().find(|p| p.key == k)
}

// ---------------------------------------------------------------- fit

/// Default OpenSCAD segment length (mm) for automatic $fn.
pub const DEFAULT_SEGMENT_LEN: f64 = 0.7;

/// Automatic $fn: segments about `seg_len` long, rounded to a multiple of 4
/// so vertices land on the four quadrants (x/y axes).
/// Same as `round(((d * PI) / 4) / seg_len) * 4` in OpenSCAD.
pub fn auto_segments(d: f64, seg_len: f64) -> u32 {
    let quarter = (d * PI / 4.0) / seg_len.max(0.01);
    (quarter.round().max(1.0) as u32) * 4
}

/// How a printed socket should be sized so the pipe actually fits.
#[derive(Debug, Clone, Copy)]
pub struct Fit {
    /// Pipe OD as measured with calipers (defaults to nominal).
    pub pipe_od: f64,
    /// Extra diameter added to the bore. 0.25 mm = 0.125 mm per side.
    pub clearance: f64,
    /// OpenSCAD $fn used for the bore.
    pub segments: u32,
}

impl Fit {
    /// Bore diameter the pipe should see (true round hole).
    pub fn target_bore(&self) -> f64 {
        self.pipe_od + self.clearance
    }

    /// Diameter to put in `cylinder(d=...)` so the *flats* of the polygon,
    /// not just its corners, clear the pipe. OpenSCAD puts polygon corners on
    /// the circle, so the hole is undersize by a factor cos(180/$fn).
    pub fn scad_bore(&self) -> f64 {
        self.target_bore() / self.polygon_factor()
    }

    /// Bore you'd actually get across the flats if you DIDN'T compensate.
    pub fn uncompensated_flats(&self) -> f64 {
        self.target_bore() * self.polygon_factor()
    }

    fn polygon_factor(&self) -> f64 {
        rad(180.0 / self.segments as f64).cos()
    }

    pub fn radial_clearance(&self) -> f64 {
        self.clearance / 2.0
    }

    /// Clearance values for a test-fit coupon (print, try, pick the best).
    pub fn coupon_steps(&self) -> Vec<f64> {
        [0.0, 0.1, 0.2, 0.25, 0.3, 0.4, 0.5].to_vec()
    }
}

// ---------------------------------------------------------------- cuts

/// Distance from where the centre-lines meet to where the pipe end stops
/// inside a fitting, measured along the pipe axis.
#[derive(Debug, Clone, Copy)]
pub struct FittingOffsets {
    /// Corner fitting, base (horizontal) socket.
    pub corner_base: f64,
    /// Corner fitting, angled socket.
    pub corner_edge: f64,
    /// Top fitting, angled socket.
    pub top_edge: f64,
}

impl FittingOffsets {
    /// No fittings: lengths are centre-to-centre (the original spreadsheet).
    pub const NONE: FittingOffsets = FittingOffsets {
        corner_base: 0.0,
        corner_edge: 0.0,
        top_edge: 0.0,
    };

    /// 3/4" PVC, 51.85 deg edge design: Corner rev74 + Top rev34.
    /// Corner base 19.0: pipe-stop marker in rev74 (no stop ridge; pipes butt).
    /// Corner edge 21.7: rev74 marker (geometry says the pipe meets the base
    /// pipes at ~21.3). Top 26.6: apex at 72.4 mm along the socket axis, stop
    /// ridge (TopBump) face at 45.8.
    pub const PVC34_EGYPTIAN: FittingOffsets = FittingOffsets {
        corner_base: 19.0,
        corner_edge: 21.7,
        top_edge: 26.6,
    };

    /// 3/4" PVC, 64.09 deg edge (phi) design: Corner rev107 + Top rev43.
    /// Corner base 13.5: stop ridges centred 10.5 mm from the vertex.
    /// Corner edge 18.3: where the angled pipe meets the two base pipes.
    /// Top 52.4: steeper angle puts the apex 98.2 mm up the socket axis,
    /// stop ridge face at 45.8.
    pub const PVC34_PHI: FittingOffsets = FittingOffsets {
        corner_base: 13.5,
        corner_edge: 18.3,
        top_edge: 52.4,
    };

    /// Old name kept for compatibility.
    pub const PVC34_ESTIMATE: FittingOffsets = Self::PVC34_EGYPTIAN;
}

#[derive(Debug, Clone, Copy)]
pub struct CutLengths {
    pub base_cut: f64,
    pub edge_cut: f64,
    /// How many of each (= number of sides).
    pub count: u32,
}

pub fn cut_lengths(shape: &Shape, off: &FittingOffsets) -> CutLengths {
    CutLengths {
        base_cut: shape.base - 2.0 * off.corner_base,
        edge_cut: shape.edge_len - off.corner_edge - off.top_edge,
        count: shape.sides,
    }
}

// ---------------------------------------------------------------- stock

#[derive(Debug, Clone)]
pub struct Stick {
    pub pieces: Vec<(String, f64)>,
    pub waste: f64,
}

#[derive(Debug, Clone)]
pub struct CutPlan {
    pub sticks: Vec<Stick>,
    pub too_long: Vec<(String, f64)>,
}

impl CutPlan {
    /// Identical sticks counted together: (how many, the stick).
    pub fn grouped(&self) -> Vec<(usize, Stick)> {
        let same = |a: &Stick, b: &Stick| {
            a.pieces.len() == b.pieces.len()
                && (a.waste - b.waste).abs() < 1e-6
                && a.pieces
                    .iter()
                    .zip(&b.pieces)
                    .all(|(x, y)| x.0 == y.0 && (x.1 - y.1).abs() < 1e-6)
        };
        let mut out: Vec<(usize, Stick)> = Vec::new();
        for st in &self.sticks {
            match out.iter_mut().find(|(_, g)| same(g, st)) {
                Some(g) => g.0 += 1,
                None => out.push((1, st.clone())),
            }
        }
        out
    }
}

/// First-fit-decreasing on stock sticks for the pyramid's base and edge pipes.
pub fn plan_cuts(cuts: &CutLengths, stock: f64, kerf: f64) -> CutPlan {
    let mut pieces: Vec<(String, f64)> = Vec::new();
    for _ in 0..cuts.count {
        pieces.push(("base".to_string(), cuts.base_cut));
        pieces.push(("edge".to_string(), cuts.edge_cut));
    }
    plan_pieces(pieces, stock, kerf)
}

/// First-fit-decreasing on stock sticks; `kerf` is lost per cut.
pub fn plan_pieces(mut pieces: Vec<(String, f64)>, stock: f64, kerf: f64) -> CutPlan {
    pieces.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let mut sticks: Vec<(Vec<(String, f64)>, f64)> = Vec::new(); // (pieces, used)
    let mut too_long = Vec::new();
    for p in pieces {
        if p.1 > stock {
            too_long.push(p);
            continue;
        }
        let need = |used: f64| if used == 0.0 { p.1 } else { p.1 + kerf };
        match sticks.iter_mut().find(|s| s.1 + need(s.1) <= stock + 1e-9) {
            Some(s) => {
                s.1 += need(s.1);
                s.0.push(p);
            }
            None => {
                let l = p.1;
                sticks.push((vec![p], l))
            }
        }
    }
    CutPlan {
        sticks: sticks
            .into_iter()
            .map(|(pieces, used)| Stick {
                pieces,
                waste: stock - used,
            })
            .collect(),
        too_long,
    }
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    const FT: f64 = 304.8;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() < tol, "{a} vs {b}");
    }

    #[test]
    fn spreadsheet_egyptian_rows() {
        // pyramid_Lengths_Print.xls, 51.854 rows: base ft -> edge inches
        for (b, edge_in, h_ft) in [
            (1.0, 13.737620664721664, 0.900317156801901),
            (6.0, 82.42572398832999, 5.401902940811407),
            (8.735, 119.99811650634375, 7.8642703646646055),
        ] {
            let s = Shape::new(b * FT, Preset::EgyptianEdge.angle());
            close(s.edge_len / 25.4, edge_in, 0.01);
            close(s.height / FT, h_ft, 0.001);
        }
    }

    #[test]
    fn spreadsheet_phi_rows() {
        for (b, edge_in) in [(1.0, 19.416440078914228), (6.87, 133.39094334214073)] {
            let s = Shape::new(b * FT, Preset::PhiEdge.angle());
            close(s.edge_len / 25.4, edge_in, 0.01);
        }
        let s = Shape::new(1000.0, Preset::PhiEdge.angle());
        close(s.edge_len / s.base, PHI, 1e-9);
        close(s.edge_angle, 64.0864, 0.0005);
    }

    #[test]
    fn face_edge_conversion() {
        let s = Shape::new(1000.0, Preset::EgyptianEdge.angle());
        close(s.face_angle, 60.954, 0.001);
        let s = Shape::new(1000.0, Preset::GreatPyramid.angle());
        close(s.face_angle, 51.854, 0.001);
        close(s.edge_angle, 41.997, 0.001);
        let s = Shape::new(1000.0, AngleSpec::Face(64.0864));
        close(s.edge_angle, 55.506, 0.001);
    }

    #[test]
    fn historical_edge_angles() {
        // face -> edge conversions from the suggestions list
        for (p, edge) in [
            (Preset::Teotihuacan, 24.25),
            (Preset::RedPyramid, 33.73),
            (Preset::Khafre, 43.31),
            (Preset::Cestius, 60.26),
            (Preset::Nubian, 66.62),
            (Preset::SteepNubian, 77.37),
        ] {
            close(Shape::new(1000.0, p.angle()).edge_angle, edge, 0.01);
        }
    }

    #[test]
    fn dowel_sizes_in_mm() {
        let d = pipe_by_key("dowel-3/8").unwrap();
        close(d.od, 9.525, 1e-9);
        assert_eq!(d.material, Material::Wood);
        assert!(d.name.contains("9.53 mm"));
        // keys are unique
        for (i, a) in PIPES.iter().enumerate() {
            assert!(PIPES[i + 1..].iter().all(|b| b.key != a.key), "{}", a.key);
        }
    }

    #[test]
    fn other_sides() {
        // equilateral triangle base = regular tetrahedron
        let t = Shape::with_sides(1000.0, Preset::Equilateral.angle(), 3);
        close(t.edge_len, 1000.0, 1e-6);
        close(t.dihedral_faces, 70.5288, 1e-3);
        close(t.apex_adjacent, 60.0, 1e-6);
        close(t.base_corner, 60.0, 1e-9);
        close(t.corner_edge_to_base, 60.0, 1e-6);
        // pentagon and hexagon bases
        let p = Shape::with_sides(1000.0, AngleSpec::Face(51.854), 5);
        close(p.face_angle, 51.854, 1e-6);
        close(p.base_corner, 108.0, 1e-9);
        let h = Shape::with_sides(1000.0, AngleSpec::Edge(45.0), 6);
        close(h.circumradius, 1000.0, 1e-6);
        close(h.height, 1000.0, 1e-6);
        assert!(!Preset::Equilateral.angle().is_possible(6));
        assert!(Preset::Equilateral.angle().is_possible(5));
        // four sides unchanged
        let s4 = Shape::with_sides(1000.0, Preset::EgyptianEdge.angle(), 4);
        close(s4.apex_opposite, 76.292, 1e-3);
        close(s4.dihedral_faces, 103.634, 1e-3);
        close(
            Shape::new(1000.0, Preset::HeightEqualsBase.angle()).face_angle,
            63.435,
            1e-3,
        );
        let c = cut_lengths(
            &Shape::with_sides(1000.0, Preset::Khafre.angle(), 6),
            &FittingOffsets::NONE,
        );
        let n: usize = plan_cuts(&c, 3048.0, 2.0)
            .sticks
            .iter()
            .map(|s| s.pieces.len())
            .sum();
        assert_eq!(n, 12);
    }

    #[test]
    fn equilateral() {
        let s = Shape::new(1000.0, Preset::Equilateral.angle());
        close(s.edge_len, 1000.0, 1e-6);
        close(s.apex_adjacent, 60.0, 1e-6);
        close(s.corner_edge_to_base, 60.0, 1e-6);
    }

    #[test]
    fn fit_matches_original_file() {
        let f = Fit {
            pipe_od: 26.7,
            clearance: 0.25,
            segments: 104,
        };
        close(f.target_bore(), 26.95, 1e-9);
        close(f.radial_clearance(), 0.125, 1e-9);
        // $fn=24 loses ~0.23 mm across the flats
        let f24 = Fit { segments: 24, ..f };
        close(f24.uncompensated_flats(), 26.719, 0.001);
        close(f24.scad_bore() * (PI / 24.0).cos(), 26.95, 1e-9);
    }

    #[test]
    fn auto_fn_multiple_of_four() {
        // user's formula: round(((OD*3.14)/4)/.7)*4
        assert_eq!(auto_segments(26.95, 0.7), 120);
        assert_eq!(auto_segments(32.95, 0.7), 148);
        for d in [5.0, 17.3, 26.95, 100.0] {
            assert_eq!(auto_segments(d, 0.7) % 4, 0);
        }
    }

    #[test]
    fn cut_plan_fits_sticks() {
        let s = Shape::new(6.0 * FT, Preset::EgyptianEdge.angle());
        let c = cut_lengths(&s, &FittingOffsets::NONE);
        let p = plan_cuts(&c, 10.0 * FT, 2.0);
        assert!(p.too_long.is_empty());
        let n: usize = p.sticks.iter().map(|s| s.pieces.len()).sum();
        assert_eq!(n, 8);
        let g = p.grouped();
        assert_eq!(g.iter().map(|(k, _)| k).sum::<usize>(), p.sticks.len());
        assert!(
            g.len() <= 2,
            "6 ft egyptian: one edge and one base per stick type"
        );
        assert!(p.sticks.iter().all(|s| s.waste >= -1e-9));
    }
}
