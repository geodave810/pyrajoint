// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later

// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};
use pyrajoint::models;
use pyrajoint::parts;
use pyrajoint::scad::{self, CornerStyle, FittingParams, Stops};
use pyrajoint::units::{self, fmt_imperial, fmt_inches, MM_PER_FT, MM_PER_IN};
use pyrajoint::viewer::{self, Grid, Scene, ViewMesh};
use pyrajoint::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Shown at the bottom of the window.
const COPYRIGHT: &str = "© 2026 David Bunch. Free software: GNU GPL v3 or later.";
/// Where people get the source code (the license asks for this).
const SOURCE_URL: &str = "https://github.com/geodave810/pyrajoint";
/// The site this copy is on, linked at the top of the page. build_web.bat sets
/// it from home_link.txt; without that file there is no link.
const HOME_LINK: Option<&str> = option_env!("PYRAJOINT_HOME_LINK");

fn setup_style(ctx: &egui::Context) {
    ctx.style_mut(|st| {
        st.spacing.item_spacing = egui::vec2(6.0, 3.0);
        st.spacing.button_padding = egui::vec2(4.0, 1.0);
    });
}

/// Desktop: Windows, macOS, Linux.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([800.0, 560.0])
            .with_title(format!("PyraJoint v{}", pyrajoint::VERSION))
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon_256.png"))
                    .expect("icon_256.png is a valid PNG"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "PyraJoint",
        options,
        Box::new(|cc| {
            setup_style(&cc.egui_ctx);
            Ok(Box::new(App::default()))
        }),
    )
}

/// Web: the web crate (web/, built by build_web.bat) includes this file and
/// calls start_web() when the page loads.
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
fn main() {
    start_web();
}

/// Web: runs in the <canvas id="the_canvas_id"> of web/site/index.html.
#[cfg(target_arch = "wasm32")]
pub fn start_web() {
    use eframe::wasm_bindgen::JsCast as _;
    let web_options = eframe::WebOptions::default();
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("no window")
            .document()
            .expect("no document");
        // the browser tab shows the version, like the desktop title bar
        document.set_title(&format!("PyraJoint v{}", pyrajoint::VERSION));
        let canvas = document
            .get_element_by_id("the_canvas_id")
            .expect("no canvas with id the_canvas_id")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("the_canvas_id is not a canvas");
        let result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| {
                    setup_style(&cc.egui_ctx);
                    Ok(Box::new(App::default()))
                }),
            )
            .await;
        if let Some(loading) = document.get_element_by_id("loading_text") {
            match result {
                Ok(_) => loading.remove(),
                Err(e) => {
                    loading.set_inner_html(
                        "<p>PyraJoint could not start. See the browser console for details.</p>",
                    );
                    panic!("failed to start eframe: {e:?}");
                }
            }
        }
    });
}

/// Web: hand a text file to the browser as a download.
#[cfg(target_arch = "wasm32")]
fn download(name: &str, text: &str) -> Result<(), String> {
    use eframe::wasm_bindgen::{JsCast as _, JsValue};
    let err = |e: JsValue| format!("{e:?}");
    let parts = js_sys::Array::new();
    parts.push(&JsValue::from_str(text));
    let blob = web_sys::Blob::new_with_str_sequence(&parts).map_err(err)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(err)?;
    let document = web_sys::window()
        .ok_or("no window")?
        .document()
        .ok_or("no document")?;
    let a = document
        .create_element("a")
        .map_err(err)?
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| "not an anchor".to_string())?;
    a.set_href(&url);
    a.set_download(name);
    a.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

/// Web: ask the page to turn .scad files into STL files and download
/// them (window.pyrajointStl in stl.js, which runs OpenSCAD's WebAssembly
/// build). It works on its own and reports in window.pyrajointStatus.
#[cfg(target_arch = "wasm32")]
fn web_stl(files: &[(String, String)]) -> Result<(), String> {
    use eframe::wasm_bindgen::{JsCast as _, JsValue};
    let win = web_sys::window().ok_or("no window")?;
    let f = js_sys::Reflect::get(&win, &JsValue::from_str("pyrajointStl"))
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
        .ok_or("This page can't make STL files: stl.js is missing.")?;
    let list = js_sys::Array::new();
    for (name, text) in files {
        let pair = js_sys::Array::new();
        pair.push(&JsValue::from_str(name));
        pair.push(&JsValue::from_str(text));
        list.push(&pair);
    }
    f.call1(&JsValue::NULL, &list)
        .map_err(|e| format!("Couldn't start OpenSCAD: {e:?}"))?;
    Ok(())
}

/// Web: hand a binary file (a PDF) to the browser as a download.
#[cfg(target_arch = "wasm32")]
fn download_bytes(name: &str, bytes: &[u8], mime: &str) -> Result<(), String> {
    use eframe::wasm_bindgen::{JsCast as _, JsValue};
    let err = |e: JsValue| format!("{e:?}");
    let parts = js_sys::Array::new();
    parts.push(&js_sys::Uint8Array::from(bytes));
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &opts).map_err(err)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(err)?;
    let document = web_sys::window()
        .ok_or("no window")?
        .document()
        .ok_or("no document")?;
    let a = document
        .create_element("a")
        .map_err(err)?
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| "not an anchor".to_string())?;
    a.set_href(&url);
    a.set_download(name);
    a.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

/// Web: ask the page's OpenSCAD for the STL file of a .scad file
/// (window.pyrajointPart in stl.js). It works in the background: ask again
/// until it is there.
#[cfg(target_arch = "wasm32")]
fn web_part(text: &str) -> WebPart {
    use eframe::wasm_bindgen::{JsCast as _, JsValue};
    let answer = web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &JsValue::from_str("pyrajointPart")).ok())
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
        .and_then(|f| f.call1(&JsValue::NULL, &JsValue::from_str(text)).ok());
    let Some(answer) = answer else {
        return WebPart::Failed("this page is missing stl.js".into());
    };
    if let Some(s) = answer.as_string() {
        return match s.strip_prefix("failed: ") {
            Some(why) => WebPart::Failed(why.into()),
            None => WebPart::Wait(s == "loading"),
        };
    }
    match answer.dyn_into::<js_sys::Uint8Array>() {
        Ok(b) => WebPart::Ready(b.to_vec()),
        Err(_) => WebPart::Failed("no STL file came back".into()),
    }
}

#[cfg(target_arch = "wasm32")]
enum WebPart {
    /// Not yet (true: OpenSCAD itself is still loading).
    Wait(bool),
    Ready(Vec<u8>),
    Failed(String),
}

/// Web: what the 3D view is waiting for.
#[cfg(target_arch = "wasm32")]
enum WebWork {
    /// OpenSCAD's STL of this .scad file; true while OpenSCAD is loading.
    Scad(String, bool),
    /// Our own quick mesh, when OpenSCAD can't be had.
    Own(parts::ViewJob),
}

#[cfg(target_arch = "wasm32")]
fn web_status() -> Option<String> {
    use eframe::wasm_bindgen::JsValue;
    let win = web_sys::window()?;
    js_sys::Reflect::get(&win, &JsValue::from_str("pyrajointStatus"))
        .ok()?
        .as_string()
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, PartialEq)]
enum ShapeChoice {
    Preset(Preset),
    CustomEdge,
    CustomFace,
}

#[derive(Clone, Copy, PartialEq)]
enum LenUnit {
    Feet,
    Inches,
    Mm,
}

impl LenUnit {
    fn mm(self) -> f64 {
        match self {
            LenUnit::Feet => MM_PER_FT,
            LenUnit::Inches => MM_PER_IN,
            LenUnit::Mm => 1.0,
        }
    }
    fn label(self) -> &'static str {
        match self {
            LenUnit::Feet => "ft",
            LenUnit::Inches => "in",
            LenUnit::Mm => "mm",
        }
    }
}

/// Fitting sets that can be loaded into the editable offset fields.
const OFFSET_SETS: [(&str, Preset, FittingOffsets); 2] = [
    (
        "3/4\" PVC 51.8° (rev74 / rev34)",
        Preset::EgyptianEdge,
        FittingOffsets::PVC34_EGYPTIAN,
    ),
    (
        "3/4\" PVC 64.1° (rev107 / rev43)",
        Preset::PhiEdge,
        FittingOffsets::PVC34_PHI,
    ),
];

/// Everything the user sets: saved to files and used for undo.
#[derive(Clone, PartialEq)]
struct Setup {
    shape: ShapeChoice,
    /// Sides of the base: 3 (triangle) to 8 (octagon); 4 = square.
    sides: u32,
    custom_angle: f64,
    base_value: f64,
    base_unit: LenUnit,
    pipe_idx: usize,
    use_measured_od: bool,
    measured_od: f64,
    custom_pipe: bool,
    custom_od: f64,
    custom_od_inches: bool,
    custom_material: Material,
    clearance: f64,
    auto_fn: bool,
    seg_len: f64,
    manual_fn: u32,
    offsets: [f64; 3],
    offset_src: OffsetSource,
    fit_wall: f64,
    fit_socket: f64,
    fit_ridge_arc: f64,
    fit_gap: f64,
    fit_corner_style: CornerStyle,
    fit_support_w: f64,
    fit_support_round: f64,
    fit_support_inner_round: f64,
    fit_support_chamfer: f64,
    fit_top_support: bool,
    fit_top_relief: bool,
    fit_simple: bool,
    /// Dome hubs for round pipe: teardrop sockets, inside and out.
    fit_teardrop: bool,
    fit_fins: bool,
    fit_relief_overhang: f64,
    fit_pad: f64,
    fit_pad_margin: f64,
    /// Square/rectangular wood: measured wide and narrow sides, mm.
    measured_w: f64,
    measured_h: f64,
    /// Rectangular wood: base pieces stand on edge (else lie flat).
    rect_on_edge: bool,
    /// Rectangular wood: sloping pieces lie flat, wide side out (else on
    /// edge, narrow side out: stiffer).
    rect_slope_flat: bool,
    /// Rectangular wood on a dome: struts flat (wide side out), the default
    /// for its short struts.
    rect_dome_flat: bool,
    /// Screw hole through each square socket, and its diameter, mm.
    screw_on: bool,
    screw_d: f64,
    /// The same in round pipe's sockets.
    screw_pipe: bool,
    stock_ft: f64,
    /// Stock length typed in rather than picked from the pipe type's list.
    stock_custom: bool,
    kerf_mm: f64,
    use_ceiling: bool,
    ceiling_ft: f64,
    metric: bool,
    show_labels: bool,
    base_material_colour: bool,
    /// Dimensions table: typing a length keeps the angle (true) or the base.
    keep_angle: bool,
    /// Geodesic dome instead of a pyramid.
    dome: bool,
    dome_freq: u32,
    dome_portion: dome::Portion,
    dome_dia: f64,
    dome_dia_unit: LenUnit,
    /// Size the dome from one strut's length instead of the floor.
    dome_by_strut: bool,
    /// Which strut (0 = A).
    dome_strut: usize,
    /// The strut length, in dome_strut_unit.
    dome_strut_len: f64,
    dome_strut_unit: LenUnit,
    /// dome_strut_len is the cut (sawn) length, not centre to centre.
    dome_strut_cut: bool,
    /// 3V: lower the higher base hubs so the dome sits flat.
    dome_level: bool,
    /// Each hub type its own pipe stop (more cut lengths).
    dome_mixed_stops: bool,
    /// Star tetrahedron (merkaba) instead of a pyramid or dome.
    star: bool,
    /// Each tetrahedron's edge, centre to centre.
    star_edge: f64,
    star_edge_unit: LenUnit,
    // printed models
    model_kind: ModelKind,
    /// Solid pyramid: base side, mm.
    model_solid_mm: f64,
    /// Frame pyramid: base across the outside of the rods, mm.
    model_frame_mm: f64,
    /// Double pyramid's second (inner) edge angle.
    model_inner: f64,
    /// Star frame: each tetrahedron's edge, mm.
    model_star_mm: f64,
    model_rod_mm: f64,
    /// Show the printed model's style (solid, double) in the 3D view.
    model_preview: bool,
    /// Wrap templates: pipe wall (saddle cuts fit inside it), paper
    /// thickness, printer scale correction, A4 instead of Letter.
    tpl_wall: f64,
    tpl_paper: f64,
    tpl_scale: f64,
    tpl_a4: bool,
    /// Dome model: solid (vase mode) rather than a rod frame.
    dome_model_solid: bool,
    /// Dome model: the shell (walls, open bottom) rather than vase mode.
    dome_model_shell: bool,
    /// Shell models: wall thickness, mm.
    model_wall: f64,
    /// Dome model: floor diameter of the print, mm.
    model_dome_mm: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum ModelKind {
    Solid,
    /// Walls of a set thickness, open bottom, printed normally.
    Shell,
    Frame,
    Double,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            shape: ShapeChoice::Preset(Preset::EgyptianEdge),
            sides: 4,
            custom_angle: 51.854,
            base_value: 6.0,
            base_unit: LenUnit::Feet,
            pipe_idx: PIPES.iter().position(|p| p.key == "pvc-3/4").unwrap_or(0),
            use_measured_od: false,
            measured_od: 26.7,
            custom_pipe: false,
            custom_od: 26.67,
            custom_od_inches: false,
            custom_material: Material::Pvc,
            clearance: 0.25,
            auto_fn: true,
            seg_len: DEFAULT_SEGMENT_LEN,
            manual_fn: 104,
            offsets: [19.0, 21.7, 26.6],
            offset_src: OffsetSource::Generated,
            fit_wall: 3.0,
            fit_socket: 25.0,
            fit_ridge_arc: 120.0,
            fit_gap: 0.5,
            fit_corner_style: CornerStyle::OutsideUp,
            fit_support_w: 3.0,
            fit_support_round: 1.25,
            fit_support_inner_round: 0.5,
            fit_support_chamfer: 0.75,
            fit_top_support: true,
            fit_top_relief: true,
            fit_simple: true,
            fit_teardrop: true,
            fit_fins: true,
            fit_relief_overhang: 40.0,
            fit_pad: 0.0,
            fit_pad_margin: 2.0,
            measured_w: 19.05,
            measured_h: 19.05,
            rect_on_edge: false,
            rect_slope_flat: false,
            rect_dome_flat: true,
            screw_on: true,
            screw_d: 4.0,
            screw_pipe: false,
            stock_ft: 10.0,
            stock_custom: false,
            kerf_mm: 2.0,
            use_ceiling: true,
            ceiling_ft: 8.0,
            metric: false,
            show_labels: true,
            base_material_colour: false,
            keep_angle: true,
            dome: false,
            dome_freq: 2,
            dome_portion: dome::Portion::Half,
            dome_dia: 12.0,
            dome_dia_unit: LenUnit::Feet,
            dome_by_strut: false,
            dome_strut: 0,
            dome_strut_len: 60.0,
            dome_strut_unit: LenUnit::Inches,
            dome_strut_cut: true,
            dome_level: true,
            dome_mixed_stops: false,
            star: false,
            star_edge: 6.0,
            star_edge_unit: LenUnit::Feet,
            model_kind: ModelKind::Frame,
            model_solid_mm: 150.0,
            model_frame_mm: 2.8 * MM_PER_IN,
            model_inner: (std::f64::consts::PI / 4.0).atan().to_degrees(),
            model_star_mm: 2.0 * MM_PER_IN,
            model_rod_mm: 0.125 * MM_PER_IN,
            model_preview: false,
            tpl_wall: 0.0,
            tpl_paper: 0.1,
            tpl_scale: 100.0,
            tpl_a4: false,
            dome_model_solid: true,
            dome_model_shell: false,
            model_wall: 2.0,
            model_dome_mm: 150.0,
        }
    }
}

struct App {
    cfg: Setup,
    // undo / redo
    committed: Setup,
    history: Vec<Setup>,
    future: Vec<Setup>,
    setup_path: Option<PathBuf>,
    /// Setup as last saved or opened, to show "(edited)".
    saved_cfg: Option<Setup>,
    // generated fittings
    stops_cache: Option<(f64, u32, FittingParams, Stops)>,
    /// (freq, portion, level, diameter, mixed stops, params) -> dome and hub stops
    star_cache: Option<(FittingParams, (f64, f64))>,
    dome_cache: Option<(DomeKey, Option<dome::Dome>, Vec<f64>)>,
    /// Set while saving a printed model instead of the fittings.
    exporting_model: bool,
    /// 3D view: 0 = the frame, then one tab per printed part.
    view_tab: usize,
    /// The fitting viewer's mesh, and its picture as last drawn.
    view_part: PartView,
    /// The Frame tab's picture.
    view_frame: PartView,

    save_dir: Option<PathBuf>,
    save_msg: String,
    // dimensions table
    /// Row being typed in: (row, current text, text when editing started).
    edit: Option<(DimRow, String, String)>,
    dim_msg: String,
    // windows
    help: Option<HelpTopic>,
    // 3D view
    yaw: f32,
    pitch: f32,
    zoom: f32,
    /// 3D view moved across the screen (right-drag, middle-drag or
    /// Shift-drag), pixels.
    pan: Vec2,
    /// Vertex being dragged and the view framing frozen at drag start.
    drag: Option<(Handle, f32, f32)>,
}

type DomeKey = (u32, dome::Portion, bool, f64, bool, FittingParams);

#[derive(Clone, Copy, PartialEq)]
enum DimRow {
    Base,
    Height,
    Edge,
    Slant,
    Total,
    EdgeAngle,
    FaceAngle,
    BaseCut,
    EdgeCut,
}

#[derive(Clone, Copy, PartialEq)]
enum HelpTopic {
    Angles,
    Cutting,
    Printing,
    Editing,
    Shortcuts,
    Domes,
    Star,
    Licenses,
    About,
}

#[derive(Clone, Copy, PartialEq)]
enum OffsetSource {
    /// Follows the fittings this app generates.
    Generated,
    /// Loaded from one of OFFSET_SETS.
    Set(usize),
    /// Typed in by the user.
    Manual,
}

#[derive(Clone, Copy, PartialEq)]
enum Handle {
    Apex,
    Corner(usize),
    /// Double-frame preview: top of the inner pyramid.
    InnerApex,
}

impl Default for App {
    fn default() -> Self {
        let cfg = Setup::default();
        App {
            committed: cfg.clone(),
            cfg,
            history: Vec::new(),
            future: Vec::new(),
            setup_path: None,
            saved_cfg: None,
            stops_cache: None,
            dome_cache: None,
            star_cache: None,
            exporting_model: false,
            view_tab: 0,
            view_part: PartView::default(),
            view_frame: PartView::default(),
            save_dir: None,
            save_msg: String::new(),
            edit: None,
            dim_msg: String::new(),
            help: None,
            yaw: 0.6,
            pitch: 0.35,
            zoom: 1.0,
            pan: Vec2::ZERO,
            drag: None,
        }
    }
}

impl App {
    fn angle(&self) -> AngleSpec {
        match self.cfg.shape {
            ShapeChoice::Preset(p) => p.angle(),
            ShapeChoice::CustomEdge => AngleSpec::Edge(self.cfg.custom_angle),
            ShapeChoice::CustomFace => AngleSpec::Face(self.cfg.custom_angle),
        }
    }
    fn shape_name(&self) -> String {
        let name = match self.cfg.shape {
            ShapeChoice::Preset(p) => p.name().to_string(),
            ShapeChoice::CustomEdge => "Custom (edge angle)".into(),
            ShapeChoice::CustomFace => "Custom (face angle)".into(),
        };
        if self.cfg.sides == 4 {
            name
        } else {
            format!("{name}, {}-sided base", self.cfg.sides)
        }
    }
    fn shape(&self) -> Shape {
        Shape::with_sides(self.base_mm(), self.angle(), self.cfg.sides)
    }
    fn base_mm(&self) -> f64 {
        self.cfg.base_value * self.cfg.base_unit.mm()
    }
    fn fit(&self) -> Fit {
        Fit {
            pipe_od: self.pipe_od(),
            clearance: self.cfg.clearance,
            segments: if self.cfg.auto_fn {
                auto_segments(self.pipe_od() + self.cfg.clearance, self.cfg.seg_len)
            } else {
                self.cfg.manual_fn.max(3)
            },
        }
    }
    /// Turn the 3D view by a mouse drag: all the way round in any
    /// direction, including from underneath. Upside down, left-right is
    /// flipped so the model still turns the way the mouse moves.
    /// A drag in a 3D view: moves it across the screen with the right or
    /// middle button or with Shift held, turns it otherwise.
    fn view_drag(&mut self, ui: &egui::Ui, d: egui::Vec2) {
        if pan_gesture(ui) {
            self.pan += d;
        } else {
            self.orbit(d);
        }
    }

    /// Put the 3D view to a standard direction (yaw, pitch), centred.
    fn set_view(&mut self, yaw: f32, pitch: f32) {
        self.yaw = yaw;
        self.pitch = pitch;
        self.pan = Vec2::ZERO;
    }

    fn orbit(&mut self, d: egui::Vec2) {
        let pi = std::f32::consts::PI;
        let side = if self.pitch.cos() < 0.0 { -1.0 } else { 1.0 };
        self.yaw -= side * d.x * 0.01;
        let mut p = self.pitch + d.y * 0.01;
        if p > pi {
            p -= 2.0 * pi;
        } else if p < -pi {
            p += 2.0 * pi;
        }
        self.pitch = p;
    }

    /// Square or rectangular wood as drawn: (across toward the outside,
    /// across the other way), matching sec_r / sec_t in the .scad.
    /// Sloping pieces / struts lie flat? Domes have their own setting.
    fn strut_flat(&self) -> bool {
        if self.cfg.dome {
            self.cfg.rect_dome_flat
        } else {
            self.cfg.rect_slope_flat
        }
    }

    fn wood_section(&self, sloping: bool) -> Option<(f32, f32)> {
        let flat = if sloping {
            self.strut_flat()
        } else {
            !self.cfg.rect_on_edge
        };
        self.pipe_rect().map(|(w, h)| {
            if flat {
                (h as f32, w as f32)
            } else {
                (w as f32, h as f32)
            }
        })
    }

    /// Square or rectangular wood: (wide, narrow), measured if set.
    fn pipe_rect(&self) -> Option<(f64, f64)> {
        if self.cfg.custom_pipe {
            return None;
        }
        PIPES[self.cfg.pipe_idx].rect.map(|r| {
            if self.cfg.use_measured_od {
                (
                    self.cfg.measured_w.max(self.cfg.measured_h),
                    self.cfg.measured_w.min(self.cfg.measured_h),
                )
            } else {
                r
            }
        })
    }
    fn pipe_od(&self) -> f64 {
        if let Some((w, h)) = self.pipe_rect() {
            // fittings must clear the corners: the diagonal
            return (w * w + h * h).sqrt();
        }
        if self.cfg.custom_pipe {
            self.cfg.custom_od
        } else if self.cfg.use_measured_od {
            self.cfg.measured_od
        } else {
            PIPES[self.cfg.pipe_idx].od
        }
    }
    fn pipe_material(&self) -> Material {
        if self.cfg.custom_pipe {
            self.cfg.custom_material
        } else {
            PIPES[self.cfg.pipe_idx].material
        }
    }
    fn pipe_name(&self) -> String {
        if self.cfg.custom_pipe {
            format!("Custom {:.2} mm OD", self.cfg.custom_od)
        } else {
            PIPES[self.cfg.pipe_idx].name.to_string()
        }
    }
    fn fitting_params(&self) -> FittingParams {
        let f = self.fit();
        FittingParams {
            bore_fn: f.segments,
            wall: self.cfg.fit_wall,
            socket_depth: self.cfg.fit_socket,
            ridge_arc: self.cfg.fit_ridge_arc,
            gap: self.cfg.fit_gap,
            corner_style: self.cfg.fit_corner_style,
            support_w: self.cfg.fit_support_w,
            support_round: self.cfg.fit_support_round,
            support_inner_round: self.cfg.fit_support_inner_round,
            support_chamfer: self.cfg.fit_support_chamfer,
            top_support: self.cfg.fit_top_support,
            top_relief: self.cfg.fit_top_relief,
            simple: self.cfg.fit_simple,
            td_full: self.cfg.fit_teardrop,
            fins: self.cfg.fit_fins,
            relief_overhang: self.cfg.fit_relief_overhang,
            pad: self.cfg.fit_pad,
            pad_margin: self.cfg.fit_pad_margin,
            rect: self.pipe_rect(),
            rect_flat: !self.cfg.rect_on_edge,
            rect_slope_flat: self.strut_flat(),
            screw_d: if match self.pipe_rect() {
                Some(_) => self.cfg.screw_on,
                None => self.cfg.screw_pipe,
            } {
                self.cfg.screw_d
            } else {
                0.0
            },
            ..FittingParams::new(f.pipe_od, f.clearance)
        }
    }

    /// Pipe stops for the generated fittings (cached; the search is not free).
    fn stops(&mut self) -> Stops {
        let shape = Shape::with_sides(1000.0, self.angle(), self.cfg.sides);
        // (the screw hole doesn't move the stops)
        let p = FittingParams {
            screw_d: 0.0,
            ..self.fitting_params()
        };
        if let Some((a, n, cp, st)) = self.stops_cache {
            if a == shape.edge_angle && n == shape.sides && cp == p {
                return st;
            }
        }
        let st = scad::compute_stops(&shape, &p);
        self.stops_cache = Some((shape.edge_angle, shape.sides, p, st));
        st
    }

    /// Keep the allowance fields in step with the generated fittings.
    fn sync_offsets(&mut self) {
        if self.cfg.offset_src == OffsetSource::Generated {
            let st = self.stops();
            self.cfg.offsets = [st.corner_base, st.corner_edge, st.top];
        }
    }

    /// The three .scad files for the current settings: (file name, text).
    fn scad_files(&mut self) -> Vec<(String, String)> {
        if self.exporting_model {
            return self.model_files();
        }
        if self.cfg.star {
            let p = self.fitting_params();
            let name = self.pipe_name();
            let st = self.star_data();
            return models::star_files(&st, &name, &p);
        }
        if self.cfg.dome {
            let p = self.fitting_params();
            let name = self.pipe_name();
            return match self.dome_data() {
                Some((d, stops)) => scad::dome_files(&d, &name, &p, &stops),
                None => Vec::new(),
            };
        }
        let s = self.shape();
        let p = self.fitting_params();
        let st = self.stops();
        let name = self.pipe_name();
        let sided = if s.sides == 4 {
            String::new()
        } else {
            format!("_{}sided", s.sides)
        };
        let tag = format!("{}_{:.2}deg{sided}", scad::slug(&name), s.edge_angle);
        vec![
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
        ]
    }

    /// Desktop: pick a folder and write the files. Web: download them.
    fn export_scad(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut dlg = rfd::FileDialog::new().set_title("Folder for the .scad files");
            if let Some(d) = &self.save_dir {
                dlg = dlg.set_directory(d);
            }
            if let Some(dir) = dlg.pick_folder() {
                self.save_scad(dir);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            // the web version turns the same .scad files into STL files with
            // OpenSCAD's own WebAssembly build, loaded by the page
            let files = web_files(self.scad_files());
            self.save_msg = match web_stl(&files) {
                Ok(()) => format!("Making {} STL file(s)…", files.len()),
                Err(e) => e,
            };
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_scad(&mut self, dir: PathBuf) {
        let files = self.scad_files();
        let mut written = Vec::new();
        for (f, text) in files {
            let path = dir.join(&f);
            match std::fs::write(&path, text) {
                Ok(()) => written.push(f),
                Err(e) => {
                    self.save_msg = format!("Could not write {}: {e}", path.display());
                    return;
                }
            }
        }
        self.save_msg = format!("Saved to {}:\n{}", dir.display(), written.join("\n"));
        self.save_dir = Some(dir);
    }

    fn open_in_openscad(&mut self, kind: &str) {
        let Some(dir) = self.save_dir.clone() else {
            return;
        };
        let s = self.shape();
        let file = dir.join(format!(
            "{kind}_{}_{:.2}deg.scad",
            scad::slug(&self.pipe_name()),
            s.edge_angle
        ));
        let mut candidates = vec![PathBuf::from("openscad")];
        if cfg!(windows) {
            candidates.push(PathBuf::from(r"C:\Program Files\OpenSCAD\openscad.exe"));
            candidates.push(PathBuf::from(
                r"C:\Program Files (x86)\OpenSCAD\openscad.exe",
            ));
        } else if cfg!(target_os = "macos") {
            candidates.push(PathBuf::from(
                "/Applications/OpenSCAD.app/Contents/MacOS/OpenSCAD",
            ));
        }
        for exe in candidates {
            if std::process::Command::new(&exe).arg(&file).spawn().is_ok() {
                self.save_msg = format!("Opened {} in OpenSCAD", file.display());
                return;
            }
        }
        self.save_msg =
            "Couldn't start OpenSCAD. Open the saved file from OpenSCAD instead.".into();
    }

    fn offsets(&self) -> FittingOffsets {
        FittingOffsets {
            corner_base: self.cfg.offsets[0],
            corner_edge: self.cfg.offsets[1],
            top_edge: self.cfg.offsets[2],
        }
    }
    fn len(&self, mm: f64) -> String {
        if self.cfg.metric {
            format!("{mm:.1} mm")
        } else {
            format!("{}   ({mm:.0} mm)", fmt_imperial(mm))
        }
    }
    /// What to cut from one stick, runs of the same piece counted together:
    /// "3 × A 37 1/8\" + B 42 1/4\"".
    fn pieces_text(&self, pieces: &[(String, f64)]) -> String {
        let mut out: Vec<String> = Vec::new();
        let mut i = 0;
        while i < pieces.len() {
            let (n, l) = &pieces[i];
            let mut k = 1;
            while i + k < pieces.len()
                && pieces[i + k].0 == *n
                && (pieces[i + k].1 - l).abs() < 0.01
            {
                k += 1;
            }
            let one = format!("{n} {}", self.short(*l));
            out.push(if k > 1 { format!("{k} × {one}") } else { one });
            i += k;
        }
        out.join(" + ")
    }

    fn short(&self, mm: f64) -> String {
        if self.cfg.metric {
            format!("{mm:.0} mm")
        } else {
            fmt_inches(mm)
        }
    }
}

// ------------------------------------------------------------------ UI

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.shortcuts(ctx);
        // allowances follow the generated fittings even when Cutting is collapsed
        self.sync_offsets();

        self.menu_ui(ctx);
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let file = match &self.setup_path {
                    Some(p) => p
                        .file_name()
                        .map(|f| f.to_string_lossy().to_string())
                        .unwrap_or_default(),
                    None => "Unsaved setup".to_string(),
                };
                let changed = self.saved_cfg.as_ref().is_some_and(|c| *c != self.cfg);
                ui.label(egui::RichText::new(file).strong());
                if changed {
                    ui.label(egui::RichText::new("(edited)").weak());
                }
                if !self.save_msg.is_empty() {
                    ui.separator();
                    ui.label(
                        egui::RichText::new(self.save_msg.lines().next().unwrap_or("")).weak(),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(COPYRIGHT).weak().small());
                });
            });
        });
        // web: make queued STL files, one per frame so the page keeps drawing
        self.stl_step(ctx);

        egui::SidePanel::left("inputs")
            .resizable(true)
            .default_width(265.0)
            .max_width((ctx.screen_rect().width() * 0.35).max(265.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.inputs_ui(ui));
            });

        // never let either panel squeeze the 3D view away
        let screen_w = ctx.screen_rect().width();
        egui::SidePanel::right("results")
            .resizable(true)
            .default_width(372.0)
            .max_width((screen_w * 0.45).max(372.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.results_ui(ui));
            });

        egui::CentralPanel::default().show(ctx, |ui| self.view_ui(ui));
        self.help_ui(ctx);

        // record an undo step once the user has let go
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.memory(|m| m.focused().is_some());
        if !busy && self.cfg != self.committed {
            let prev = std::mem::replace(&mut self.committed, self.cfg.clone());
            self.history.push(prev);
            if self.history.len() > 200 {
                self.history.remove(0);
            }
            self.future.clear();
        }
    }
}

// ------------------------------------------------------------------ menus, files, undo

impl App {
    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let cmd = Modifiers::COMMAND;
        let cmd_shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let hit = |m: Modifiers, k: Key| {
            ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)))
        };
        if hit(cmd_shift, Key::S) {
            self.save_setup(true);
        } else if hit(cmd, Key::S) {
            self.save_setup(false);
        }
        if hit(cmd, Key::O) {
            self.open_setup();
        }
        // leave Ctrl+Z / Ctrl+Y to text boxes while one is being typed in
        if ctx.memory(|m| m.focused().is_none()) {
            if hit(cmd_shift, Key::Z) || hit(cmd, Key::Y) {
                self.redo();
            } else if hit(cmd, Key::Z) {
                self.undo();
            }
        }
    }

    fn undo(&mut self) {
        if let Some(prev) = self.history.pop() {
            self.future.push(self.cfg.clone());
            self.cfg = prev.clone();
            self.committed = prev;
            self.edit = None;
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.future.pop() {
            self.history.push(self.cfg.clone());
            self.cfg = next.clone();
            self.committed = next;
            self.edit = None;
        }
    }

    fn new_setup(&mut self) {
        self.cfg = Setup::default();
        self.setup_path = None;
        self.saved_cfg = None;
        self.edit = None;
        self.save_msg = "New setup".into();
    }

    #[cfg(target_arch = "wasm32")]
    fn save_setup(&mut self, _save_as: bool) {
        match download("my_pyramid.pyramid", &self.cfg.to_text()) {
            Ok(()) => {
                self.save_msg = "Setup downloaded as my_pyramid.pyramid".into();
                self.saved_cfg = Some(self.cfg.clone());
            }
            Err(e) => self.save_msg = format!("Download failed: {e}"),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn open_setup(&mut self) {
        self.save_msg =
            "Opening setup files isn't in the web version yet; use the desktop app.".into();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_setup(&mut self, save_as: bool) {
        let path = if save_as {
            None
        } else {
            self.setup_path.clone()
        };
        let path = path.or_else(|| {
            rfd::FileDialog::new()
                .set_title("Save pyramid setup")
                .add_filter("Pyramid setup", &["pyramid"])
                .set_file_name("my_pyramid.pyramid")
                .save_file()
        });
        if let Some(p) = path {
            match std::fs::write(&p, self.cfg.to_text()) {
                Ok(()) => {
                    self.save_msg = format!("Saved {}", p.display());
                    self.setup_path = Some(p);
                    self.saved_cfg = Some(self.cfg.clone());
                }
                Err(e) => self.save_msg = format!("Could not save {}: {e}", p.display()),
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_setup(&mut self) {
        let Some(p) = rfd::FileDialog::new()
            .set_title("Open pyramid setup")
            .add_filter("Pyramid setup", &["pyramid"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read_to_string(&p)
            .map_err(|e| e.to_string())
            .and_then(|t| Setup::from_text(&t))
        {
            Ok(cfg) => {
                self.cfg = cfg;
                self.edit = None;
                self.save_msg = format!("Opened {}", p.display());
                self.setup_path = Some(p);
                self.saved_cfg = Some(self.cfg.clone());
            }
            Err(e) => self.save_msg = format!("Could not open {}: {e}", p.display()),
        }
    }

    fn menu_ui(&mut self, ctx: &egui::Context) {
        if let Some(url) = HOME_LINK.map(str::trim).filter(|u| u.starts_with("http")) {
            let name = url
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .trim_start_matches("www.")
                .trim_end_matches('/');
            egui::TopBottomPanel::top("home").show(ctx, |ui| {
                ui.add_space(2.0);
                let col = if ui.visuals().dark_mode {
                    Color32::from_rgb(255, 185, 80)
                } else {
                    Color32::from_rgb(170, 85, 0)
                };
                // (the font has no thin arrow)
                let text = egui::RichText::new(format!("⬅ {name}")).color(col);
                ui.hyperlink_to(text, url);
                ui.add_space(2.0);
            });
        }
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New").clicked() {
                        ui.close_menu();
                        self.new_setup();
                    }
                    if ui
                        .add(egui::Button::new("Open setup…").shortcut_text("Ctrl+O"))
                        .clicked()
                    {
                        ui.close_menu();
                        self.open_setup();
                    }
                    if ui
                        .add(egui::Button::new("Save setup").shortcut_text("Ctrl+S"))
                        .clicked()
                    {
                        ui.close_menu();
                        self.save_setup(false);
                    }
                    if ui
                        .add(egui::Button::new("Save setup as…").shortcut_text("Ctrl+Shift+S"))
                        .clicked()
                    {
                        ui.close_menu();
                        self.save_setup(true);
                    }
                    ui.separator();
                    let save_label = if cfg!(target_arch = "wasm32") {
                        "Download fittings as STL"
                    } else {
                        "Save OpenSCAD fittings…"
                    };
                    if ui.button(save_label).clicked() {
                        ui.close_menu();
                        self.export_scad();
                    }
                    if !cfg!(target_arch = "wasm32") {
                        ui.separator();
                        if ui.button("Exit").clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                });
                ui.menu_button("Edit", |ui| {
                    if ui
                        .add_enabled(
                            !self.history.is_empty(),
                            egui::Button::new("Undo").shortcut_text("Ctrl+Z"),
                        )
                        .clicked()
                    {
                        ui.close_menu();
                        self.undo();
                    }
                    if ui
                        .add_enabled(
                            !self.future.is_empty(),
                            egui::Button::new("Redo").shortcut_text("Ctrl+Y"),
                        )
                        .clicked()
                    {
                        ui.close_menu();
                        self.redo();
                    }
                    ui.separator();
                    if ui.button("Copy cut list").clicked() {
                        ui.ctx().copy_text(self.cut_list_text());
                        self.save_msg = "Cut list copied".into();
                        ui.close_menu();
                    }
                    if ui.button("Copy dimensions").clicked() {
                        ui.ctx().copy_text(self.dims_text());
                        self.save_msg = "Dimensions copied".into();
                        ui.close_menu();
                    }
                });
                ui.menu_button("View", |ui| {
                    ui.checkbox(&mut self.cfg.metric, "Metric only");
                    ui.checkbox(&mut self.cfg.show_labels, "Labels in 3D view");
                    ui.checkbox(
                        &mut self.cfg.base_material_colour,
                        "Base pipes in pipe colour",
                    );
                    ui.separator();
                    ui.menu_button("Standard views", |ui| {
                        let h = std::f32::consts::FRAC_PI_2;
                        for (label, yaw, pitch) in [
                            ("Front", 0.0, 0.0),
                            ("Back", std::f32::consts::PI, 0.0),
                            ("Left", h, 0.0),
                            ("Right", -h, 0.0),
                            ("Top", 0.0, h),
                            ("Bottom", 0.0, -h),
                            ("Isometric", -std::f32::consts::FRAC_PI_4, 0.6155),
                        ] {
                            if ui.button(label).clicked() {
                                self.set_view(yaw, pitch);
                                ui.close_menu();
                            }
                        }
                    });
                    if ui
                        .button("Centre the 3D view")
                        .on_hover_text(
                            "Undo any moving across (right-drag, middle-drag or Shift-drag).",
                        )
                        .clicked()
                    {
                        self.pan = Vec2::ZERO;
                        ui.close_menu();
                    }
                    if ui.button("Reset 3D view").clicked() {
                        self.yaw = 0.6;
                        self.pitch = 0.35;
                        self.zoom = 1.0;
                        self.pan = Vec2::ZERO;
                        ui.close_menu();
                    }
                    if !cfg!(target_arch = "wasm32") {
                        ui.separator();
                        ui.menu_button("Window size", |ui| {
                            // inner sizes; the title bar and taskbar take the rest of the screen
                            for (label, w, h) in [
                                ("Small: fits a 1024 × 768 screen", 1016.0, 690.0),
                                ("Medium: 1280 × 800", 1272.0, 740.0),
                                ("Large: 1600 × 900", 1592.0, 840.0),
                            ] {
                                if ui.button(label).clicked() {
                                    let ctx = ui.ctx();
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                                        egui::vec2(w, h),
                                    ));
                                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(
                                        egui::pos2(0.0, 0.0),
                                    ));
                                    ui.close_menu();
                                }
                            }
                            ui.separator();
                            if ui.button("Maximize").clicked() {
                                ui.ctx()
                                    .send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                                ui.close_menu();
                            }
                        });
                    }
                });
                ui.menu_button("Help", |ui| {
                    for (t, label) in [
                        (HelpTopic::Angles, "Edge angle vs face angle"),
                        (HelpTopic::Cutting, "Cut lengths and fitting allowances"),
                        (HelpTopic::Printing, "Printing the fittings"),
                        (HelpTopic::Editing, "Dragging and typing sizes"),
                        (HelpTopic::Shortcuts, "Keyboard shortcuts"),
                        (HelpTopic::Domes, "Geodesic domes"),
                        (HelpTopic::Star, "Star tetrahedron and printed models"),
                    ] {
                        if ui.button(label).clicked() {
                            self.help = Some(t);
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    if ui.button("Licenses").clicked() {
                        self.help = Some(HelpTopic::Licenses);
                        ui.close_menu();
                    }
                    if ui.button("About PyraJoint").clicked() {
                        self.help = Some(HelpTopic::About);
                        ui.close_menu();
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("PyraJoint v{}", pyrajoint::VERSION)).strong(),
                    );
                });
            });
        });
    }

    fn help_ui(&mut self, ctx: &egui::Context) {
        let Some(topic) = self.help else { return };
        let (title, body) = help_text(topic);
        let mut open = true;
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .default_width(480.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(500.0)
                    .show(ui, |ui| {
                        if topic == HelpTopic::About {
                            ui.heading(format!("PyraJoint v{}", pyrajoint::VERSION));
                            ui.add_space(4.0);
                        }
                        for para in body.split("\n\n") {
                            ui.label(para);
                            ui.add_space(6.0);
                        }
                        if matches!(topic, HelpTopic::Licenses | HelpTopic::About) {
                            ui.hyperlink_to("PyraJoint's source code", SOURCE_URL);
                        }
                        if topic == HelpTopic::Licenses && cfg!(target_arch = "wasm32") {
                            ui.hyperlink_to("PyraJoint's copyright notice", "COPYRIGHT.txt");
                            ui.hyperlink_to("PyraJoint's license (GPL 3)", "LICENSE.txt");
                            ui.hyperlink_to("Full license texts", "THIRD_PARTY_LICENSES.txt");
                            ui.hyperlink_to(
                                "OpenSCAD: license and source code",
                                "openscad/README.txt",
                            );
                        }
                    });
            });
        if !open {
            self.help = None;
        }
    }

    fn cut_list_text(&self) -> String {
        let s = self.shape();
        let cuts = cut_lengths(&s, &self.offsets());
        let plan = plan_cuts(&cuts, self.cfg.stock_ft * MM_PER_FT, self.cfg.kerf_mm);
        let mut t = format!(
            "Pyramid cut list\t{}\nPipe\t{}\nBase (c-c)\t{}\nHeight\t{}\nEdge angle\t{:.3}°\nFace angle\t{:.3}°\n\nQty\tPiece\tCut length\n{}\tbase\t{}\n{}\tedge\t{}\n\nSticks\tCut from each\tLeft over each\n",
            self.shape_name(),
            self.pipe_name(),
            self.len(s.base),
            self.len(s.height),
            s.edge_angle,
            s.face_angle,
            cuts.count,
            self.len(cuts.base_cut),
            cuts.count,
            self.len(cuts.edge_cut)
        );
        for (k, st) in plan.grouped() {
            let parts = self.pieces_text(&st.pieces);
            t += &format!("{k}\t{}\t{}\n", parts, self.short(st.waste));
        }
        t
    }

    fn dims_text(&self) -> String {
        let s = self.shape();
        let cuts = cut_lengths(&s, &self.offsets());
        let mut t = format!(
            "Pyramid\t{}\nPipe\t{}\n",
            self.shape_name(),
            self.pipe_name()
        );
        for row in DIM_ROWS {
            t += &format!(
                "{}\t{}\n",
                dim_label(row),
                self.dim_value_text(row, &s, &cuts)
            );
        }
        t
    }
}

const DIM_ROWS: [DimRow; 9] = [
    DimRow::Base,
    DimRow::Height,
    DimRow::Edge,
    DimRow::Slant,
    DimRow::Total,
    DimRow::EdgeAngle,
    DimRow::FaceAngle,
    DimRow::BaseCut,
    DimRow::EdgeCut,
];

fn dim_label(row: DimRow) -> &'static str {
    match row {
        DimRow::Base => "Base (c-c)",
        DimRow::Height => "Height (c-c)",
        DimRow::Edge => "Edge pipe (c-c)",
        DimRow::Slant => "Slant height",
        DimRow::Total => "Total pipe (c-c)",
        DimRow::EdgeAngle => "Edge angle",
        DimRow::FaceAngle => "Face angle",
        DimRow::BaseCut => "Base pipe cut",
        DimRow::EdgeCut => "Edge pipe cut",
    }
}

fn help_text(t: HelpTopic) -> (&'static str, &'static str) {
    match t {
        HelpTopic::Angles => ("Edge angle vs face angle", "The base can have 3 to 8 sides (Shape > Base); 4 is a square. A 3-sided base with equilateral faces is a regular tetrahedron.\n\nEdge angle: the corner (edge) pipe measured against the floor, along the line from the centre of the base to that corner. This is how the original 51.85° and 64.09° copper and PVC pyramids were designed, and it is the default.\n\nFace angle: the middle of a face measured against the floor. Published angles for real pyramids, such as the Great Pyramid's 51.85°, are face angles.\n\nThe same pyramid has a steeper face angle than edge angle. Using the Great Pyramid's 51.85° as an edge angle makes a pyramid about 41% taller than the real proportions.\n\nPick Custom (edge angle) or Custom (face angle) to type either one; the other is shown in the dimensions table."),
        HelpTopic::Cutting => ("Cut lengths and fitting allowances", "All the main dimensions are centre to centre: from where the pipe centre-lines meet at one fitting to where they meet at the next.\n\nThe pipe itself is shorter, because each end stops inside a fitting before the centre-lines meet. The fitting allowance is that distance, for the corner's base socket, the corner's angled socket and the top. Each base pipe loses two corner-base allowances; each edge pipe loses one corner-angled and one top allowance.\n\nBy default the allowances follow the fittings this app generates, so they update with the angle and pipe size. You can load the values of the original rev74/rev107 fittings, or type measured ones under Advanced > Cutting.\n\nThe stick plan fits the pieces onto stock lengths, allowing for the blade width, and counts identical sticks together. Pick the stock length under the pipe Type and Size: the list has the lengths that pipe is usually sold in (PVC and copper 10 or 20 ft, EMT 10 ft, metric 3 to 6 m, dowels 36\", 48\" or 72\"), or Custom length."),
        HelpTopic::Printing => ("Printing the fittings", "File > Save OpenSCAD fittings writes three files: the corner, the top and a set of fit-test rings.\n\nPrint the rings first. Slide each onto your pipe and use the clearance of the one that fits best (Advanced > 3D-print fit). Measure your pipe with calipers and enter it as the measured OD: real pipe varies by maker.\n\nThe corner prints with the outside of the corner up and its three socket ends resting on the bed, with a support wall between them. The top prints the way it sits, standing on its four socket ends.\n\nEach .scad file lists its settings at the top. You can change wall thickness, socket depth and the stop ridges there, or set print_ready = false to see the fitting the way it sits in the pyramid."),
        HelpTopic::Editing => ("Dragging and typing sizes", "Drag the top or a corner in the 3D view to change the size. With a preset shape the angle stays the same and everything scales. With a Custom angle, dragging the top changes the angle and dragging a corner changes the base.\n\nIn the Dimensions table, click any value, type a new one and press Enter (Esc cancels). Lengths can be typed as 92 5/16, 7' 8 5/16\", 92.3125, or 2344 mm.\n\nTyping a length keeps the angle by default, so the whole pyramid scales. Switch to keep the base and the angle changes instead (the shape becomes Custom). Typing an angle keeps the base.\n\nTyping a cut length works backwards from the pipe you have: for example, enter the edge pipe cut to see what pyramid it makes."),
        HelpTopic::Shortcuts => ("Keyboard shortcuts", "Ctrl+O    Open setup\n\nCtrl+S    Save setup\n\nCtrl+Shift+S    Save setup as\n\nCtrl+Z    Undo\n\nCtrl+Y or Ctrl+Shift+Z    Redo\n\nEnter    Apply a typed value      Esc    Cancel it\n\nOn a Mac, use Cmd instead of Ctrl."),
        HelpTopic::Domes => ("Geodesic domes", "Pick Geodesic dome at the top of the left panel.\n\n1V: 3/4 of an icosahedron (the Magidome style). 11 hubs and 25 struts, all one length (about 0.59 x the floor diameter), a level pentagon base, height about 0.81 x the floor diameter. Every hub is the same 5-socket hub; the 5 base hubs use 4 sockets.\n\n2V: two strut lengths (A and B), a half sphere. 3V: five lengths, rounder, as 5/8 or 3/8 of a sphere. The size is the floor diameter, across the widest base hubs, centre to centre. Or size it by a strut: pick the letter, give its cut length (or centre to centre) and the other struts and the floor follow. The 1-4 buttons set the cut length to get that many struts from one stock stick.\n\nA 3V dome's base hubs don't all sit at the same height. Level the base lowers the higher ones so the dome stands flat; the struts that reach them get a little longer, so there can be an extra strut length.\n\nStrut lengths are centre to centre; the cut list takes off the hub allowance (where each pipe end stops inside a hub) at both ends. By default every hub uses the same stop, so each letter has one cut length.\n\nSave .scad files writes one hub per hub type and a set of fit-test sockets. Hubs print outside face down, the sockets angling up toward the dome's centre. Some base hubs are mirror images: print those mirrored in the slicer (the hub table says how many).\n\nSquare or rectangular wood (Wood rectangle types: square dowels, 1x2, 2x2, battens): the hubs get square sockets, each turned so a flat face of the wood lies on the dome's surface, with a 45° roof over the socket and a screw hole through its inside face. Rectangular wood can lie wide side out or stand on edge. Measure your wood: lumber is rarely its nominal size. Pyramids and star tetrahedrons can use square wood too: base pieces lie with a face on the floor, edge pieces face out from the pyramid's axis, and star pieces face out from its centre."),
        HelpTopic::Star => ("Star tetrahedron and printed models", "Star tetrahedron (top of the left panel): two tetrahedra through each other, a merkaba. Each edge of one tetrahedron crosses an edge of the other at their middles, so a pipe build has 8 corners (three sockets, 60° apart, like a tetrahedron's), 6 crossings (four sockets in a plane, 90° apart) and 24 pipes, all the same length. The size is each tetrahedron's edge, centre to centre.\n\nSave .scad files writes the corner, the crossing and fit-test rings. Corners print joint up, the three sockets leaning down 35.3°; crossings print as an X standing on two legs, with a fin between them.\n\nPrinted models (under Advanced) are small models to print whole: a solid pyramid for vase mode, a rod frame, a double frame (a second pyramid on the same corners, 38.15° by default) or, in star mode, a star tetrahedron frame. They use the pyramid's sides and angle from the left panel."),
        HelpTopic::Licenses => ("Licenses", "PyraJoint: © 2026 David Bunch.\n\nPyraJoint is free software under the GNU General Public License, version 3 or later. You can use it for anything, share it and change it. If you pass on a copy or a changed version, it has to stay under the same license, with its source code. It comes with no warranty.\n\nWhat you make with it is yours: use, change, share or sell the files and the printed parts as you like. The license doesn't apply to them.\n\nOpenSCAD (openscad.org) is a separate program under the GNU General Public License, version 2 or later, and comes with no warranty. The web version runs OpenSCAD's own WebAssembly build in the page to make the STL files and the 3D view of the printed parts; its license and where to get its source code are in the site's openscad folder. The desktop program doesn't contain OpenSCAD: it writes .scad files for it.\n\nPyraJoint is built with Rust, egui and other open-source libraries, and egui's fonts (Ubuntu, Hack, Noto Emoji and emoji-icon-font). Their licenses are in THIRD_PARTY_LICENSES.txt, which comes with the program and is on the web site."),
        HelpTopic::About => ("About PyraJoint", "Calculator and printed-fitting generator for pipe-frame pyramids in PVC, EMT, copper and wood dowel.\n\nWorks out dimensions, angles, cut lengths and a cutting plan for any pyramid shape and pipe size, and generates the fittings to 3D print: OpenSCAD files in the desktop program, and on the web STL files made from those same files by OpenSCAD running in the page. The 3D view's tabs show each printed part as it sits on the bed.\n\nThe fitting designs are based on the original OpenSCAD corner and top models (rev74, rev107, rev34 and rev43) and the original lengths spreadsheet.\n\nBuilt with Rust and egui.\n\n© 2026 David Bunch. Free software under the GNU General Public License, version 3 or later, with no warranty (see Help > Licenses)."),
    }
}

// ------------------------------------------------------------------ setup files

impl Setup {
    fn to_text(&self) -> String {
        let shape = match self.shape {
            ShapeChoice::Preset(p) => format!("preset:{}", p.key()),
            ShapeChoice::CustomEdge => "custom-edge".into(),
            ShapeChoice::CustomFace => "custom-face".into(),
        };
        let unit = match self.base_unit {
            LenUnit::Feet => "ft",
            LenUnit::Inches => "in",
            LenUnit::Mm => "mm",
        };
        let mat = match self.custom_material {
            Material::Pvc => "pvc",
            Material::Copper => "copper",
            Material::Steel => "steel",
            Material::Wood => "wood",
        };
        let src = match self.offset_src {
            OffsetSource::Generated => "generated".to_string(),
            OffsetSource::Set(i) => format!("set:{i}"),
            OffsetSource::Manual => "manual".to_string(),
        };
        let corner = match self.fit_corner_style {
            CornerStyle::OutsideUp => "outside",
            CornerStyle::SocketsUp => "up",
        };
        let lines = [
            format!("# PyraJoint setup (v{})", pyrajoint::VERSION),
            format!("shape = {shape}"),
            format!("sides = {}", self.sides),
            format!("custom_angle = {}", self.custom_angle),
            format!("base = {}", self.base_value),
            format!("base_unit = {unit}"),
            format!("pipe = {}", PIPES[self.pipe_idx].key),
            format!("use_measured_od = {}", self.use_measured_od),
            format!("measured_od = {}", self.measured_od),
            format!("custom_pipe = {}", self.custom_pipe),
            format!("custom_od = {}", self.custom_od),
            format!("custom_od_inches = {}", self.custom_od_inches),
            format!("custom_material = {mat}"),
            format!("clearance = {}", self.clearance),
            format!("auto_fn = {}", self.auto_fn),
            format!("seg_len = {}", self.seg_len),
            format!("manual_fn = {}", self.manual_fn),
            format!(
                "offsets = {},{},{}",
                self.offsets[0], self.offsets[1], self.offsets[2]
            ),
            format!("offset_source = {src}"),
            format!("fit_wall = {}", self.fit_wall),
            format!("fit_socket = {}", self.fit_socket),
            format!("fit_ridge_arc = {}", self.fit_ridge_arc),
            format!("fit_gap = {}", self.fit_gap),
            format!("fit_corner = {corner}"),
            format!("fit_support_w = {}", self.fit_support_w),
            format!("fit_support_round = {}", self.fit_support_round),
            format!("fit_support_inner_round = {}", self.fit_support_inner_round),
            format!("fit_support_chamfer = {}", self.fit_support_chamfer),
            format!("fit_top_support = {}", self.fit_top_support),
            format!("fit_top_relief = {}", self.fit_top_relief),
            format!("fit_simple = {}", self.fit_simple),
            format!("fit_teardrop = {}", self.fit_teardrop),
            format!("fit_fins = {}", self.fit_fins),
            format!("fit_relief_overhang = {}", self.fit_relief_overhang),
            format!("fit_pad = {}", self.fit_pad),
            format!("fit_pad_margin = {}", self.fit_pad_margin),
            format!("stock_ft = {}", self.stock_ft),
            format!("stock_custom = {}", self.stock_custom),
            format!("measured_w = {}", self.measured_w),
            format!("measured_h = {}", self.measured_h),
            format!("rect_on_edge = {}", self.rect_on_edge),
            format!("rect_slope_flat = {}", self.rect_slope_flat),
            format!("rect_dome_flat = {}", self.rect_dome_flat),
            format!("screw_on = {}", self.screw_on),
            format!("screw_d = {}", self.screw_d),
            format!("screw_pipe = {}", self.screw_pipe),
            format!("dome_by_strut = {}", self.dome_by_strut),
            format!("dome_strut = {}", self.dome_strut),
            format!("dome_strut_len = {}", self.dome_strut_len),
            format!(
                "dome_strut_unit = {}",
                match self.dome_strut_unit {
                    LenUnit::Feet => "ft",
                    LenUnit::Inches => "in",
                    LenUnit::Mm => "mm",
                }
            ),
            format!("dome_strut_cut = {}", self.dome_strut_cut),
            format!("kerf_mm = {}", self.kerf_mm),
            format!("use_ceiling = {}", self.use_ceiling),
            format!("ceiling_ft = {}", self.ceiling_ft),
            format!("metric = {}", self.metric),
            format!("show_labels = {}", self.show_labels),
            format!("base_material_colour = {}", self.base_material_colour),
            format!("keep_angle = {}", self.keep_angle),
            format!("dome = {}", self.dome),
            format!("dome_freq = {}", self.dome_freq),
            format!("dome_portion = {}", self.dome_portion.key()),
            format!("dome_diameter = {}", self.dome_dia),
            format!(
                "dome_diameter_unit = {}",
                match self.dome_dia_unit {
                    LenUnit::Feet => "ft",
                    LenUnit::Inches => "in",
                    LenUnit::Mm => "mm",
                }
            ),
            format!("dome_level = {}", self.dome_level),
            format!("dome_mixed_stops = {}", self.dome_mixed_stops),
            format!("star = {}", self.star),
            format!("star_edge = {}", self.star_edge),
            format!(
                "star_edge_unit = {}",
                match self.star_edge_unit {
                    LenUnit::Feet => "ft",
                    LenUnit::Inches => "in",
                    LenUnit::Mm => "mm",
                }
            ),
            format!(
                "model_kind = {}",
                match self.model_kind {
                    ModelKind::Solid => "solid",
                    ModelKind::Shell => "shell",
                    ModelKind::Frame => "frame",
                    ModelKind::Double => "double",
                }
            ),
            format!("model_solid_mm = {}", self.model_solid_mm),
            format!("model_frame_mm = {}", self.model_frame_mm),
            format!("model_inner = {}", self.model_inner),
            format!("model_star_mm = {}", self.model_star_mm),
            format!("model_rod_mm = {}", self.model_rod_mm),
            format!("model_preview = {}", self.model_preview),
            format!("tpl_wall = {}", self.tpl_wall),
            format!("tpl_paper = {}", self.tpl_paper),
            format!("tpl_scale = {}", self.tpl_scale),
            format!("tpl_a4 = {}", self.tpl_a4),
            format!("dome_model_solid = {}", self.dome_model_solid),
            format!("dome_model_shell = {}", self.dome_model_shell),
            format!("model_wall = {}", self.model_wall),
            format!("model_dome_mm = {}", self.model_dome_mm),
        ];
        lines.join("\n") + "\n"
    }

    fn from_text(t: &str) -> Result<Setup, String> {
        let mut m = std::collections::HashMap::new();
        for line in t.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                m.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
        if !m.contains_key("shape") || !m.contains_key("base") {
            return Err("not a PyraJoint setup file".into());
        }
        let mut c = Setup::default();
        let num = |k: &str, d: f64| m.get(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(d);
        let flag = |k: &str, d: bool| m.get(k).map(|v| v == "true").unwrap_or(d);
        let text = |k: &str| m.get(k).map(String::as_str).unwrap_or("");

        c.shape = match text("shape") {
            "custom-edge" => ShapeChoice::CustomEdge,
            "custom-face" => ShapeChoice::CustomFace,
            v => ShapeChoice::Preset(
                v.strip_prefix("preset:")
                    .and_then(Preset::from_key)
                    .ok_or(format!("unknown shape '{v}'"))?,
            ),
        };
        c.sides = (num("sides", 4.0) as u32).clamp(3, 8);
        c.custom_angle = num("custom_angle", c.custom_angle);
        c.base_value = num("base", c.base_value);
        c.base_unit = match text("base_unit") {
            "in" => LenUnit::Inches,
            "mm" => LenUnit::Mm,
            _ => LenUnit::Feet,
        };
        if let Some(i) = PIPES.iter().position(|p| p.key == text("pipe")) {
            c.pipe_idx = i;
        }
        c.use_measured_od = flag("use_measured_od", c.use_measured_od);
        c.measured_od = num("measured_od", c.measured_od);
        c.custom_pipe = flag("custom_pipe", c.custom_pipe);
        c.custom_od = num("custom_od", c.custom_od);
        c.custom_od_inches = flag("custom_od_inches", c.custom_od_inches);
        c.custom_material = match text("custom_material") {
            "copper" => Material::Copper,
            "steel" => Material::Steel,
            "wood" => Material::Wood,
            _ => Material::Pvc,
        };
        c.clearance = num("clearance", c.clearance);
        c.auto_fn = flag("auto_fn", c.auto_fn);
        c.seg_len = num("seg_len", c.seg_len);
        c.manual_fn = num("manual_fn", c.manual_fn as f64) as u32;
        let offs: Vec<f64> = text("offsets")
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        if offs.len() == 3 {
            c.offsets = [offs[0], offs[1], offs[2]];
        }
        c.offset_src = match text("offset_source") {
            "manual" => OffsetSource::Manual,
            v => match v.strip_prefix("set:").and_then(|i| i.parse::<usize>().ok()) {
                Some(i) if i < OFFSET_SETS.len() => OffsetSource::Set(i),
                _ => OffsetSource::Generated,
            },
        };
        c.fit_wall = num("fit_wall", c.fit_wall);
        c.fit_socket = num("fit_socket", c.fit_socket);
        c.fit_ridge_arc = num("fit_ridge_arc", c.fit_ridge_arc);
        c.fit_gap = num("fit_gap", c.fit_gap);
        c.fit_support_w = num("fit_support_w", c.fit_support_w);
        c.fit_support_round = num("fit_support_round", c.fit_support_round);
        c.fit_support_inner_round = num("fit_support_inner_round", c.fit_support_inner_round);
        c.fit_support_chamfer = num("fit_support_chamfer", c.fit_support_chamfer);
        c.fit_top_support = flag("fit_top_support", c.fit_top_support);
        c.fit_top_relief = flag("fit_top_relief", c.fit_top_relief);
        c.fit_simple = flag("fit_simple", c.fit_simple);
        c.fit_teardrop = flag("fit_teardrop", c.fit_teardrop);
        c.fit_fins = flag("fit_fins", c.fit_fins);
        c.fit_relief_overhang = num("fit_relief_overhang", c.fit_relief_overhang);
        c.fit_pad = num("fit_pad", c.fit_pad);
        c.fit_pad_margin = num("fit_pad_margin", c.fit_pad_margin);
        c.fit_corner_style = match text("fit_corner") {
            "up" => CornerStyle::SocketsUp,
            _ => CornerStyle::OutsideUp,
        };
        c.stock_ft = num("stock_ft", c.stock_ft);
        // older setups: custom if the length isn't one of the type's
        let listed = stock_options(&c)
            .iter()
            .any(|(_, mm)| (mm / MM_PER_FT - c.stock_ft).abs() < 1e-3);
        c.stock_custom = flag("stock_custom", !listed);
        c.measured_w = num("measured_w", c.measured_w);
        c.measured_h = num("measured_h", c.measured_h);
        c.rect_on_edge = flag("rect_on_edge", c.rect_on_edge);
        c.rect_slope_flat = flag("rect_slope_flat", c.rect_slope_flat);
        c.rect_dome_flat = flag("rect_dome_flat", c.rect_dome_flat);
        c.screw_on = flag("screw_on", c.screw_on);
        c.screw_d = num("screw_d", c.screw_d);
        c.screw_pipe = flag("screw_pipe", c.screw_pipe);
        c.dome_by_strut = flag("dome_by_strut", c.dome_by_strut);
        c.dome_strut = num("dome_strut", 0.0) as usize;
        c.dome_strut_len = num("dome_strut_len", c.dome_strut_len);
        c.dome_strut_unit = match text("dome_strut_unit") {
            "ft" => LenUnit::Feet,
            "mm" => LenUnit::Mm,
            _ => LenUnit::Inches,
        };
        c.dome_strut_cut = flag("dome_strut_cut", c.dome_strut_cut);
        c.kerf_mm = num("kerf_mm", c.kerf_mm);
        c.use_ceiling = flag("use_ceiling", c.use_ceiling);
        c.ceiling_ft = num("ceiling_ft", c.ceiling_ft);
        c.metric = flag("metric", c.metric);
        c.show_labels = flag("show_labels", c.show_labels);
        c.base_material_colour = flag("base_material_colour", c.base_material_colour);
        c.keep_angle = flag("keep_angle", c.keep_angle);
        c.dome = flag("dome", c.dome);
        c.dome_freq = match num("dome_freq", 2.0) as u32 {
            1 => 1,
            3 => 3,
            _ => 2,
        };
        c.dome_portion = dome::Portion::from_key(text("dome_portion"))
            .filter(|p| dome::portions(c.dome_freq).iter().any(|a| a.0 == *p))
            .unwrap_or(dome::portions(c.dome_freq)[0].0);
        c.dome_dia = num("dome_diameter", c.dome_dia);
        c.dome_dia_unit = match text("dome_diameter_unit") {
            "in" => LenUnit::Inches,
            "mm" => LenUnit::Mm,
            _ => LenUnit::Feet,
        };
        c.dome_level = flag("dome_level", c.dome_level);
        c.dome_mixed_stops = flag("dome_mixed_stops", c.dome_mixed_stops);
        c.star = flag("star", c.star) && !c.dome;
        c.star_edge = num("star_edge", c.star_edge);
        c.star_edge_unit = match text("star_edge_unit") {
            "in" => LenUnit::Inches,
            "mm" => LenUnit::Mm,
            _ => LenUnit::Feet,
        };
        c.model_kind = match text("model_kind") {
            "solid" => ModelKind::Solid,
            "shell" => ModelKind::Shell,
            "double" => ModelKind::Double,
            _ => ModelKind::Frame,
        };
        c.model_solid_mm = num("model_solid_mm", c.model_solid_mm);
        c.model_frame_mm = num("model_frame_mm", c.model_frame_mm);
        c.model_inner = num("model_inner", c.model_inner);
        c.model_star_mm = num("model_star_mm", c.model_star_mm);
        c.model_rod_mm = num("model_rod_mm", c.model_rod_mm);
        c.model_preview = flag("model_preview", c.model_preview);
        c.tpl_wall = num("tpl_wall", c.tpl_wall);
        c.tpl_paper = num("tpl_paper", c.tpl_paper);
        c.tpl_scale = num("tpl_scale", c.tpl_scale);
        c.tpl_a4 = flag("tpl_a4", c.tpl_a4);
        c.dome_model_solid = flag("dome_model_solid", c.dome_model_solid);
        c.dome_model_shell = flag("dome_model_shell", c.dome_model_shell);
        c.model_wall = num("model_wall", c.model_wall);
        c.model_dome_mm = num("model_dome_mm", c.model_dome_mm);
        Ok(c)
    }
}

const BLUE: Color32 = Color32::from_rgb(70, 130, 200);
const COPPER: Color32 = Color32::from_rgb(196, 112, 62);
const GREEN: Color32 = Color32::from_rgb(60, 160, 90);
const TEAL: Color32 = Color32::from_rgb(30, 160, 160);

/// Collapsible group for the advanced settings (closed at start).
fn advanced(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let col = if ui.visuals().dark_mode {
        Color32::from_rgb(255, 185, 80)
    } else {
        Color32::from_rgb(170, 85, 0)
    };
    egui::CollapsingHeader::new(egui::RichText::new(title).size(15.0).strong().color(col))
        .default_open(false)
        .show(ui, add);
}

/// Results card with a coloured title and border.
fn card(ui: &mut egui::Ui, title: &str, accent: Color32, add: impl FnOnce(&mut egui::Ui)) {
    let fill = if ui.visuals().dark_mode {
        Color32::from_gray(34)
    } else {
        Color32::from_gray(250)
    };
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.5_f32, accent))
        .rounding(6.0)
        .inner_margin(egui::Margin::same(6.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(title.to_uppercase())
                    .size(15.0)
                    .strong()
                    .color(accent),
            );
            ui.add_space(2.0);
            add(ui);
        });
    ui.add_space(5.0);
}

/// Bold, coloured section title with a rule under it.
fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(6.0);
    let col = if ui.visuals().dark_mode {
        Color32::from_rgb(255, 185, 80)
    } else {
        Color32::from_rgb(170, 85, 0)
    };
    ui.label(
        egui::RichText::new(title.to_uppercase())
            .size(17.0)
            .strong()
            .color(col),
    );
    ui.separator();
}

fn drag(ui: &mut egui::Ui, v: &mut f64, speed: f64, min: f64, max: f64, suffix: &str) {
    ui.add(egui::DragValue::new(&mut *v).speed(speed).suffix(suffix));
    *v = v.clamp(min, max);
}

impl App {
    fn inputs_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let mode = if self.cfg.star {
                2
            } else if self.cfg.dome {
                1
            } else {
                0
            };
            for (m, label) in [
                (0, "Pyramid"),
                (1, "Geodesic dome"),
                (2, "Star tetrahedron"),
            ] {
                if ui
                    .selectable_label(mode == m, egui::RichText::new(label).strong())
                    .clicked()
                {
                    self.cfg.dome = m == 1;
                    self.cfg.star = m == 2;
                }
            }
        });
        ui.add_space(6.0);
        if self.cfg.star {
            self.star_inputs_ui(ui);
        } else if self.cfg.dome {
            self.dome_inputs_ui(ui);
        } else {
            self.pyramid_inputs_ui(ui);
        }
        ui.add_space(8.0);
        section(ui, "Pipe");
        // pipe type, then size within that type
        let mut groups: Vec<&'static str> = Vec::new();
        for p in PIPES {
            if !groups.contains(&p.group) {
                groups.push(p.group);
            }
        }
        const CUSTOM: &str = "Custom diameter";
        let cur_group = if self.cfg.custom_pipe {
            CUSTOM
        } else {
            PIPES[self.cfg.pipe_idx].group
        };
        let mut pick: Option<usize> = None;
        let mut go_custom = false;
        egui::Grid::new("pipe_pick").num_columns(2).show(ui, |ui| {
            ui.label("Type");
            egui::ComboBox::from_id_salt("pipe_type")
                .width(190.0)
                .height(400.0)
                .selected_text(cur_group)
                .show_ui(ui, |ui| {
                    for g in &groups {
                        if ui.selectable_label(*g == cur_group, *g).clicked() && *g != cur_group {
                            // the size in the new type nearest the current diameter
                            let od = self.pipe_od();
                            pick = PIPES
                                .iter()
                                .enumerate()
                                .filter(|(_, p)| p.group == *g)
                                .min_by(|x, y| (x.1.od - od).abs().total_cmp(&(y.1.od - od).abs()))
                                .map(|(i, _)| i);
                        }
                    }
                    ui.separator();
                    if ui.selectable_label(self.cfg.custom_pipe, CUSTOM).clicked() {
                        go_custom = true;
                    }
                });
            ui.end_row();
            if !self.cfg.custom_pipe {
                ui.label("Size");
                egui::ComboBox::from_id_salt("pipe_size")
                    .width(190.0)
                    .height(400.0)
                    .selected_text(PIPES[self.cfg.pipe_idx].name)
                    .show_ui(ui, |ui| {
                        for (i, p) in PIPES.iter().enumerate() {
                            if p.group == cur_group
                                && ui
                                    .selectable_label(self.cfg.pipe_idx == i, p.name)
                                    .clicked()
                            {
                                pick = Some(i);
                            }
                        }
                    });
            }
        });
        if let Some(i) = pick {
            if self.cfg.pipe_idx != i {
                // a measurement of the old pipe doesn't apply to the new one
                self.cfg.use_measured_od = false;
                self.cfg.measured_od = PIPES[i].od;
                if let Some((w, h)) = PIPES[i].rect {
                    self.cfg.measured_w = w;
                    self.cfg.measured_h = h;
                }
            }
            self.cfg.pipe_idx = i;
            self.cfg.custom_pipe = false;
        }
        if go_custom && !self.cfg.custom_pipe {
            // start from the pipe that was selected
            self.cfg.custom_od = self.pipe_od();
            self.cfg.custom_material = PIPES[self.cfg.pipe_idx].material;
            self.cfg.custom_pipe = true;
        }
        self.stock_ui(ui);
        if self.cfg.custom_pipe {
            ui.horizontal(|ui| {
                ui.label("Outside diameter");
                if self.cfg.custom_od_inches {
                    let mut v = self.cfg.custom_od / MM_PER_IN;
                    drag(ui, &mut v, 0.001, 0.1, 12.0, " in");
                    self.cfg.custom_od = v * MM_PER_IN;
                } else {
                    drag(ui, &mut self.cfg.custom_od, 0.01, 3.0, 300.0, " mm");
                }
                ui.selectable_value(&mut self.cfg.custom_od_inches, false, "mm");
                ui.selectable_value(&mut self.cfg.custom_od_inches, true, "in");
            });
            ui.label(
                egui::RichText::new(format!(
                    "= {:.2} mm = {:.3}\"",
                    self.cfg.custom_od,
                    self.cfg.custom_od / MM_PER_IN
                ))
                .weak(),
            );
            ui.horizontal(|ui| {
                ui.label("Material");
                ui.selectable_value(&mut self.cfg.custom_material, Material::Pvc, "PVC");
                ui.selectable_value(&mut self.cfg.custom_material, Material::Copper, "Copper");
                ui.selectable_value(&mut self.cfg.custom_material, Material::Steel, "Steel");
                ui.selectable_value(&mut self.cfg.custom_material, Material::Wood, "Wood");
            });
        } else if let Some((w, h)) = PIPES[self.cfg.pipe_idx].rect {
            ui.label(
                egui::RichText::new(if (w - h).abs() < 0.01 {
                    format!("Nominal {w:.2} mm square")
                } else {
                    format!("Nominal {w:.2} x {h:.2} mm")
                })
                .weak(),
            );
            ui.label(
                egui::RichText::new(
                    "Lumber and square dowels vary: measure a few pieces and use your sizes.",
                )
                .weak()
                .small(),
            );
            ui.checkbox(&mut self.cfg.use_measured_od, "Use my measured size");
            if self.cfg.use_measured_od {
                ui.horizontal(|ui| {
                    ui.label("Wide");
                    drag(ui, &mut self.cfg.measured_w, 0.01, 3.0, 300.0, " mm");
                    ui.label("Narrow");
                    drag(ui, &mut self.cfg.measured_h, 0.01, 3.0, 300.0, " mm");
                });
            }
        } else {
            ui.label(
                egui::RichText::new(format!("Nominal OD {:.2} mm", PIPES[self.cfg.pipe_idx].od))
                    .weak(),
            );
            let nominal = PIPES[self.cfg.pipe_idx].od;
            if PIPES[self.cfg.pipe_idx].material == Material::Wood {
                ui.label(
                    egui::RichText::new(
                        "Dowels are often a little undersize or oval: measure a few and use the measured OD.",
                    )
                    .weak()
                    .small(),
                );
            }
            if ui
                .checkbox(&mut self.cfg.use_measured_od, "Use my measured OD")
                .changed()
                && self.cfg.use_measured_od
                && (self.cfg.measured_od - nominal).abs() > nominal * 0.2
            {
                // start from the nominal size, not a value left over from another pipe
                self.cfg.measured_od = nominal;
            }
            if self.cfg.use_measured_od {
                ui.horizontal(|ui| {
                    ui.label("Measured OD");
                    drag(ui, &mut self.cfg.measured_od, 0.01, 3.0, 300.0, " mm");
                });
            }
        }

        ui.add_space(10.0);
        section(ui, "Advanced");
        advanced(ui, "3D-print fit", |ui| {
            ui.horizontal(|ui| {
                ui.label("Clearance (on diameter)");
                drag(ui, &mut self.cfg.clearance, 0.01, 0.0, 3.0, " mm");
            });
            ui.label(
                egui::RichText::new(format!("= {:.3} mm per side", self.cfg.clearance / 2.0))
                    .weak(),
            );
            ui.checkbox(&mut self.cfg.auto_fn, "Auto $fn (multiple of 4)");
            if self.cfg.auto_fn {
                ui.horizontal(|ui| {
                    ui.label("Segment length");
                    drag(ui, &mut self.cfg.seg_len, 0.01, 0.1, 5.0, " mm");
                });
                ui.label(
                    egui::RichText::new(format!(
                        "$fn = round((d·π/4) / {:.2}) × 4 = {}",
                        self.cfg.seg_len,
                        self.fit().segments
                    ))
                    .weak(),
                );
            } else {
                ui.horizontal(|ui| {
                    ui.label("OpenSCAD $fn");
                    let mut n = self.cfg.manual_fn as f64;
                    drag(ui, &mut n, 1.0, 3.0, 1024.0, "");
                    self.cfg.manual_fn = n.round() as u32;
                });
            }
            ui.add_space(4.0);
            self.print_fit_info(ui);
        });
        advanced(ui, "Cutting", |ui| {
            if !self.cfg.dome && !self.cfg.star {
                ui.label("Fitting allowance (pipe-end stop distances)");
                ui.label(
                    egui::RichText::new(
                        "From where the pipe centre-lines meet to where the pipe end stops.",
                    )
                    .weak(),
                );
                self.sync_offsets();
                egui::Grid::new("offsets").num_columns(2).show(ui, |ui| {
                    for (i, name) in [
                        "Corner, base socket",
                        "Corner, angled socket",
                        "Top, angled socket",
                    ]
                    .iter()
                    .enumerate()
                    {
                        ui.label(*name);
                        let before = self.cfg.offsets[i];
                        drag(ui, &mut self.cfg.offsets[i], 0.1, 0.0, 500.0, " mm");
                        if self.cfg.offsets[i] != before {
                            self.cfg.offset_src = OffsetSource::Manual;
                        }
                        ui.end_row();
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Load:");
                    if ui.button("Generated fittings").clicked() {
                        self.cfg.offset_src = OffsetSource::Generated;
                    }
                    for (i, (name, _, o)) in OFFSET_SETS.iter().enumerate() {
                        if ui.button(*name).clicked() {
                            self.cfg.offsets = [o.corner_base, o.corner_edge, o.top_edge];
                            self.cfg.offset_src = OffsetSource::Set(i);
                        }
                    }
                    if ui.button("Zero (centre to centre)").clicked() {
                        self.cfg.offsets = [0.0; 3];
                        self.cfg.offset_src = OffsetSource::Manual;
                    }
                });
                ui.label(
                    egui::RichText::new(match self.cfg.offset_src {
                        OffsetSource::Generated => {
                            "Following the fittings generated below (updates with angle and pipe)"
                                .to_string()
                        }
                        OffsetSource::Set(i) => format!(
                            "Values from {} (calculated from the old .scad, not measured)",
                            OFFSET_SETS[i].0
                        ),
                        OffsetSource::Manual => "Your own values".to_string(),
                    })
                    .weak(),
                );
            }
            ui.horizontal(|ui| {
                ui.label("Blade kerf");
                drag(ui, &mut self.cfg.kerf_mm, 0.1, 0.0, 10.0, " mm");
            });
            if !self.cfg.dome {
                self.templates_ui(ui);
            }
        });
        let fit_title = if cfg!(target_arch = "wasm32") {
            "Printed fittings (STL)"
        } else {
            "Printed fittings (OpenSCAD)"
        };
        let model_title = if cfg!(target_arch = "wasm32") {
            "Printed models (STL)"
        } else {
            "Printed models (OpenSCAD)"
        };
        advanced(ui, fit_title, |ui| {
            egui::Grid::new("fitparams").num_columns(2).show(ui, |ui| {
                ui.label("Wall thickness");
                drag(ui, &mut self.cfg.fit_wall, 0.1, 1.6, 10.0, " mm");
                ui.end_row();
                ui.label("Socket depth");
                drag(ui, &mut self.cfg.fit_socket, 0.5, 8.0, 100.0, " mm");
                ui.end_row();
                ui.label("Stop ridge arc");
                drag(ui, &mut self.cfg.fit_ridge_arc, 5.0, 20.0, 360.0, "°");
                ui.end_row();
                ui.label("Gap between pipe ends");
                drag(ui, &mut self.cfg.fit_gap, 0.1, 0.0, 10.0, " mm");
                ui.end_row();
            });
            if self.cfg.star {
                self.star_fittings_ui(ui);
                return;
            }
            if self.cfg.dome {
                self.dome_fittings_ui(ui);
                return;
            }
            if self.pipe_rect().is_some() {
                let st = self.stops();
                ui.label(
                    egui::RichText::new(format!(
                        "Wood stops {:.1} mm from a corner's centre, {:.1} mm from the top's",
                        st.corner_base, st.top
                    ))
                    .weak(),
                );
                self.sockets_ui(ui);
                self.wood_save_ui(
                    ui,
                    "Corners and the top print outside face down, sockets rising toward the inside, on slanted props.",
                );
                return;
            }
            self.sockets_ui(ui);
            ui.label("Corner on the print bed");
            ui.radio_value(
                &mut self.cfg.fit_corner_style,
                CornerStyle::OutsideUp,
                CornerStyle::OutsideUp.label(),
            );
            ui.radio_value(
                &mut self.cfg.fit_corner_style,
                CornerStyle::SocketsUp,
                CornerStyle::SocketsUp.label(),
            );
            if self.cfg.fit_corner_style == CornerStyle::OutsideUp {
                egui::Grid::new("pad").num_columns(2).show(ui, |ui| {
                    ui.label("Support wall")
                        .on_hover_text("Thickness of the support's three walls, and the width of the triangle band they stand on.");
                    drag(ui, &mut self.cfg.fit_support_w, 0.1, 0.8, 10.0, " mm");
                    ui.end_row();
                    ui.label("Corner rounding, outside")
                        .on_hover_text("Radius of the rounded corners of the support's base triangle.");
                    drag(ui, &mut self.cfg.fit_support_round, 0.05, 0.0, 5.0, " mm");
                    ui.end_row();
                    ui.label("Corner rounding, inside")
                        .on_hover_text("Radius of the corners of the hollow inside the base triangle.");
                    drag(ui, &mut self.cfg.fit_support_inner_round, 0.05, 0.0, 3.0, " mm");
                    ui.end_row();
                    ui.label("Bottom edge chamfer")
                        .on_hover_text("45° chamfer along both bottom edges of the support band. 0 = none.");
                    drag(ui, &mut self.cfg.fit_support_chamfer, 0.05, 0.0, 2.0, " mm");
                    ui.end_row();
                    ui.label("Extra bed pad")
                        .on_hover_text("Optional solid plate on the bed under the support, like a built-in brim. 0 = none.");
                    drag(ui, &mut self.cfg.fit_pad, 0.1, 0.0, 5.0, " mm");
                    ui.end_row();
                    if self.cfg.fit_pad > 0.0 {
                        ui.label("Pad reaches past support");
                        drag(ui, &mut self.cfg.fit_pad_margin, 0.5, 0.0, 15.0, " mm");
                        ui.end_row();
                    }
                });
            }
            {
                let lean = scad::corner_lean(self.shape().edge_angle, self.cfg.sides);
                if lean > 55.0 {
                    ui.colored_label(
                        Color32::from_rgb(210, 120, 40),
                        format!(
                            "The corner's sockets lean {lean:.0}° from vertical on the bed. Above about 55° the inside top of each socket may sag; a slower print or a finer layer helps."
                        ),
                    );
                }
            }
            ui.checkbox(&mut self.cfg.fit_simple, "Simple build (pipes with spheres)")
                .on_hover_text("Each socket is a pipe with a sphere on its joint end: the outer pipes are joined, the inner pipes cut out, and the bottom cut flush with the bed. Off = the older design with a hull between the sockets and shell supports.");
            if self.cfg.fit_simple {
                ui.checkbox(&mut self.cfg.fit_fins, "Fins under the joint")
                    .on_hover_text("Thin fins (support wall thick) from the bed up to the low point between each pair of sockets.");
            }
            ui.checkbox(&mut self.cfg.fit_top_support, "Support under the top's joint (older design)")
                .on_hover_text("Hollow support between the top's sockets, like the corner's. Uses the same wall, rounding and chamfer settings.");
            ui.checkbox(&mut self.cfg.fit_top_relief, "Pointed relief under the top's joint")
                .on_hover_text("Cuts a pointed relief (one side per socket) up into the flat underside where the top's sockets join, so it prints without a flat overhang.");
            if self.cfg.fit_top_relief {
                ui.horizontal(|ui| {
                    ui.label("Relief overhang")
                        .on_hover_text("How far the cut-out's faces lean from vertical. Most printers manage 40-45°.");
                    drag(ui, &mut self.cfg.fit_relief_overhang, 1.0, 10.0, 60.0, "°");
                });
            }
            let st = self.stops();
            ui.label(
                egui::RichText::new(format!(
                    "Pipe ends stop at {:.1} (corner base), {:.1} (corner edge), {:.1} mm (top)",
                    st.corner_base, st.corner_edge, st.top
                ))
                .weak(),
            );
            let label = if cfg!(target_arch = "wasm32") {
                "Download STL files"
            } else {
                "Save .scad files to folder…"
            };
            if ui.button(label).clicked() {
                self.export_scad();
            }
            if self.save_dir.is_some() && !cfg!(target_arch = "wasm32") {
                ui.horizontal(|ui| {
                    if ui.button("Open corner in OpenSCAD").clicked() {
                        self.open_in_openscad("corner");
                    }
                    if ui.button("Open top").clicked() {
                        self.open_in_openscad("top");
                    }
                });
            }
            if !self.save_msg.is_empty() {
                ui.label(egui::RichText::new(&self.save_msg).small());
            }
        });
        advanced(ui, model_title, |ui| self.models_ui(ui));
        advanced(ui, "Display", |ui| {
            ui.checkbox(&mut self.cfg.metric, "Metric only");
            ui.checkbox(&mut self.cfg.show_labels, "Labels in 3D view");
            ui.checkbox(
                &mut self.cfg.base_material_colour,
                "Base pipes in pipe colour",
            );
            if ui.button("Reset view").clicked() {
                self.yaw = 0.6;
                self.pitch = 0.35;
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
            }
        });
    }

    fn pyramid_inputs_ui(&mut self, ui: &mut egui::Ui) {
        section(ui, "Shape");
        ui.horizontal(|ui| {
            ui.label("Base");
            for (n, label, tip) in [
                (3, "3", "Triangle base (equilateral faces = tetrahedron)"),
                (4, "4", "Square base"),
                (5, "5", "Pentagon base"),
                (6, "6", "Hexagon base"),
                (7, "7", "Heptagon base"),
                (8, "8", "Octagon base"),
            ] {
                ui.selectable_value(&mut self.cfg.sides, n, label)
                    .on_hover_text(tip);
            }
            ui.label(
                egui::RichText::new(match self.cfg.sides {
                    3 => "triangle",
                    4 => "square",
                    5 => "pentagon",
                    6 => "hexagon",
                    7 => "heptagon",
                    _ => "octagon",
                })
                .weak(),
            );
        });
        if self.cfg.sides == 3 && self.cfg.shape == ShapeChoice::Preset(Preset::Equilateral) {
            ui.label(
                egui::RichText::new(
                    "Regular tetrahedron: all 6 pipes are the same length and every joint is the same 3-way fitting, so you can print 4 corners.",
                )
                .weak()
                .small(),
            );
        }
        let prev_shape = self.cfg.shape;
        let prev = Shape::with_sides(1000.0, self.angle(), self.cfg.sides);
        egui::ComboBox::from_id_salt("shape")
            .width(260.0)
            .selected_text(self.shape_name())
            .height(520.0)
            .show_ui(ui, |ui| {
                let mut group = None;
                for p in Preset::ALL {
                    if group != Some(p.group()) {
                        if group.is_some() {
                            ui.separator();
                        }
                        group = Some(p.group());
                        ui.label(egui::RichText::new(p.group().label()).strong());
                    }
                    ui.selectable_value(&mut self.cfg.shape, ShapeChoice::Preset(p), p.name());
                }
                ui.separator();
                ui.label(egui::RichText::new("Custom designs").strong());
                ui.selectable_value(
                    &mut self.cfg.shape,
                    ShapeChoice::CustomEdge,
                    "Custom (edge angle)",
                );
                ui.selectable_value(
                    &mut self.cfg.shape,
                    ShapeChoice::CustomFace,
                    "Custom (face angle)",
                );
            });
        if self.cfg.shape != prev_shape {
            // start the custom angle from whatever shape was showing
            match self.cfg.shape {
                ShapeChoice::CustomEdge => self.cfg.custom_angle = prev.edge_angle,
                ShapeChoice::CustomFace => self.cfg.custom_angle = prev.face_angle,
                ShapeChoice::Preset(_) => {}
            }
        }
        match self.cfg.shape {
            ShapeChoice::Preset(p) => {
                ui.label(egui::RichText::new(p.description()).weak());
            }
            ShapeChoice::CustomEdge | ShapeChoice::CustomFace => {
                ui.horizontal(|ui| {
                    ui.label(if self.cfg.shape == ShapeChoice::CustomEdge {
                        "Edge angle (corner pipe to floor)"
                    } else {
                        "Face angle (middle of face to floor)"
                    });
                });
                drag(ui, &mut self.cfg.custom_angle, 0.05, 10.0, 85.0, "°");
                let face = self.cfg.shape == ShapeChoice::CustomFace;
                egui::ComboBox::from_id_salt("reset")
                    .width(260.0)
                    .selected_text("Reset angle to…")
                    .height(520.0)
                    .show_ui(ui, |ui| {
                        let mut group = None;
                        for p in Preset::ALL {
                            if group != Some(p.group()) {
                                group = Some(p.group());
                                ui.label(egui::RichText::new(p.group().label()).strong());
                            }
                            let sh = Shape::with_sides(1000.0, p.angle(), self.cfg.sides);
                            let a = if face { sh.face_angle } else { sh.edge_angle };
                            if ui
                                .selectable_label(false, format!("{}  ({a:.2}°)", p.name()))
                                .clicked()
                            {
                                self.cfg.custom_angle = a;
                            }
                        }
                    });
                ui.label(
                    egui::RichText::new("Tip: drag the top or a corner in the 3D view.").weak(),
                );
            }
        }
        if !self.is_custom() {
            ui.label(
                egui::RichText::new("Tip: drag the top or a corner in the 3D view to resize.")
                    .weak(),
            );
        }

        ui.add_space(8.0);
        section(ui, "Size");
        ui.horizontal(|ui| {
            ui.label("Base");
            drag(ui, &mut self.cfg.base_value, 0.05, 0.1, 100_000.0, "");
            for u in [LenUnit::Feet, LenUnit::Inches, LenUnit::Mm] {
                let old = self.cfg.base_unit;
                if ui
                    .selectable_value(&mut self.cfg.base_unit, u, u.label())
                    .changed()
                {
                    // keep the same physical size when switching units
                    self.cfg.base_value = self.cfg.base_value * old.mm() / u.mm();
                }
            }
        });
        egui::ComboBox::from_id_salt("std_base")
            .width(260.0)
            .selected_text("Standard base sizes…")
            .show_ui(ui, |ui| {
                ui.label(egui::RichText::new("Feet").strong());
                for ft in [2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0] {
                    if ui.selectable_label(false, format!("{ft} ft")).clicked() {
                        self.cfg.base_value = ft * MM_PER_FT / self.cfg.base_unit.mm();
                    }
                }
                ui.separator();
                ui.label(egui::RichText::new("Metres").strong());
                for m in [1.0, 1.5, 2.0, 2.5, 3.0, 3.5] {
                    if ui.selectable_label(false, format!("{m} m")).clicked() {
                        self.cfg.base_value = m * 1000.0 / self.cfg.base_unit.mm();
                    }
                }
            });
        ui.checkbox(&mut self.cfg.use_ceiling, "Check ceiling height");
        if self.cfg.use_ceiling {
            ui.horizontal(|ui| {
                ui.label("Ceiling");
                drag(ui, &mut self.cfg.ceiling_ft, 0.05, 1.0, 100.0, " ft");
            });
        }
    }

    fn results_ui(&mut self, ui: &mut egui::Ui) {
        if self.cfg.star {
            self.star_results_ui(ui);
            return;
        }
        if self.cfg.dome {
            self.dome_results_ui(ui);
            return;
        }
        let s = self.shape();
        let fit = self.fit();
        let cuts_now = cut_lengths(&s, &self.offsets());

        ui.add_space(2.0);
        card(ui, "Dimensions", BLUE, |ui| {
            if !self.angle().is_possible(self.cfg.sides) {
                ui.colored_label(
                    Color32::from_rgb(210, 70, 60),
                    format!(
                        "This shape isn't possible with a {}-sided base: it would be flat.",
                        self.cfg.sides
                    ),
                );
            }
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("A new length keeps the").weak())
                    .on_hover_text("Click any value below, type a new one and press Enter.\nAngle: the whole pyramid scales.\nBase: the angle changes (shape becomes Custom).");
                ui.selectable_value(&mut self.cfg.keep_angle, true, "angle");
                ui.selectable_value(&mut self.cfg.keep_angle, false, "base");
            });
            egui::Grid::new("dims")
                .num_columns(3)
                .striped(true)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    for row in DIM_ROWS {
                        let key = matches!(row, DimRow::Base | DimRow::Height | DimRow::Total);
                        if key {
                            ui.label(egui::RichText::new(dim_label(row)).strong());
                        } else {
                            ui.label(dim_label(row));
                        }
                        let text = self.dim_value_text(row, &s, &cuts_now);
                        self.dim_cell(ui, row, text, key);
                        ui.label(
                            egui::RichText::new(self.dim_alt_text(row, &s, &cuts_now))
                                .weak()
                                .small(),
                        );
                        ui.end_row();
                    }
                });
            if !self.dim_msg.is_empty() {
                ui.colored_label(Color32::from_rgb(210, 120, 40), self.dim_msg.clone());
            }
            if self.cfg.use_ceiling {
                let ceiling = self.cfg.ceiling_ft * MM_PER_FT;
                let top = s.height + fit.pipe_od / 2.0;
                let max_b =
                    max_base_for_height(self.angle(), self.cfg.sides, ceiling - fit.pipe_od / 2.0);
                let (col, msg) = if top <= ceiling {
                    (
                        GREEN,
                        format!(
                            "Fits under the ceiling, {} to spare",
                            self.short(ceiling - top)
                        ),
                    )
                } else {
                    (
                        Color32::from_rgb(210, 70, 60),
                        format!("Too tall by {}", self.short(top - ceiling)),
                    )
                };
                ui.colored_label(col, msg)
                    .on_hover_text(format!("Largest base that fits: {}", self.len(max_b)));
                ui.label(
                    egui::RichText::new(format!("Largest base that fits: {}", self.short(max_b)))
                        .weak()
                        .small(),
                );
            }
        });

        card(ui, "Angles", COPPER, |ui| {
            egui::Grid::new("angles")
                .num_columns(2)
                .striped(true)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    let rows = [
                        ("Base pipes at a corner", s.base_corner),
                        ("Edge pipe to base pipe", s.corner_edge_to_base),
                        ("Apex, neighbouring edges", s.apex_adjacent),
                        (
                            if s.sides % 2 == 0 {
                                "Apex, opposite edges"
                            } else {
                                "Apex, widest pair"
                            },
                            s.apex_opposite,
                        ),
                        ("Between faces", s.dihedral_faces),
                    ];
                    for (k, v) in rows {
                        ui.label(k);
                        ui.monospace(format!("{v:.3}°"));
                        ui.end_row();
                    }
                });
        });

        card(ui, "Cut list", GREEN, |ui| {
            let cuts = cuts_now;
            if cuts.base_cut <= 0.0 || cuts.edge_cut <= 0.0 {
                ui.colored_label(Color32::RED, "Fitting allowance is longer than the pipe.");
                return;
            }
            let off = self.offsets();
            if off.corner_base + off.corner_edge + off.top_edge > 0.0 {
                ui.label(
                    egui::RichText::new(format!(
                        "Allowance taken off: base {:.1} mm, edge {:.1} mm",
                        2.0 * off.corner_base,
                        off.corner_edge + off.top_edge
                    ))
                    .weak()
                    .small(),
                )
                .on_hover_text(format!(
                    "Base: 2 × {:.1} mm (corner base sockets)\nEdge: {:.1} mm corner + {:.1} mm top",
                    off.corner_base, off.corner_edge, off.top_edge
                ));
            }
            let fitting_edge = match self.cfg.offset_src {
                OffsetSource::Set(i) => Some(OFFSET_SETS[i].1.angle()),
                _ => None,
            };
            if let Some(AngleSpec::Edge(fa)) = fitting_edge {
                if (fa - s.edge_angle).abs() > 0.05 {
                    ui.colored_label(
                        Color32::from_rgb(210, 120, 40),
                        format!(
                            "Allowances are for {fa:.2}° fittings; this pyramid is {:.2}°.",
                            s.edge_angle
                        ),
                    );
                }
            }

            let stock = self.cfg.stock_ft * MM_PER_FT;
            let plan = plan_cuts(&cuts, stock, self.cfg.kerf_mm);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "From {} sticks: {} needed",
                        self.short(stock),
                        plan.sticks.len()
                    ))
                    .strong(),
                );
                if ui
                    .small_button("Copy")
                    .on_hover_text(
                        "Copy the cut list (tab-separated: pastes into a spreadsheet or a note)",
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(self.cut_list_text());
                    self.save_msg = "Cut list copied".into();
                }
            });
            egui::Grid::new("sticks")
                .num_columns(3)
                .striped(true)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Sticks").weak());
                    ui.label(egui::RichText::new("Cut from each").weak());
                    ui.label(egui::RichText::new("Left over each").weak());
                    ui.end_row();
                    for (k, st) in plan.grouped() {
                        let parts = self.pieces_text(&st.pieces);
                        ui.monospace(format!("{k} ×"));
                        ui.monospace(parts);
                        ui.monospace(self.short(st.waste));
                        ui.end_row();
                    }
                });
            for (n, l) in &plan.too_long {
                ui.colored_label(
                    Color32::from_rgb(210, 120, 40),
                    format!(
                        "{n} {} is longer than stock: needs a coupling",
                        self.short(*l)
                    ),
                );
            }
        });
    }

    /// Bore sizes for printing (shown under Advanced > 3D-print fit).
    fn print_fit_info(&self, ui: &mut egui::Ui) {
        let fit = self.fit();
        egui::Grid::new("fit")
            .num_columns(2)
            .striped(true)
            .spacing([8.0, 2.0])
            .show(ui, |ui| {
                let rows = [
                    ("Pipe OD", format!("{:.2} mm", fit.pipe_od)),
                    ("Target bore", format!("{:.3} mm", fit.target_bore())),
                    ("OpenSCAD cylinder d=", format!("{:.3} mm", fit.scad_bore())),
                    (
                        "Uncompensated flats",
                        format!("{:.3} mm", fit.uncompensated_flats()),
                    ),
                ];
                for (k, v) in rows {
                    ui.label(k);
                    ui.monospace(v);
                    ui.end_row();
                }
            });
        ui.label(
            egui::RichText::new(format!(
                "At $fn={} a hole typed as d={:.2} prints {:.3} mm small across the flats; the d= above corrects for that.",
                fit.segments,
                fit.target_bore(),
                fit.target_bore() - fit.uncompensated_flats()
            ))
            .weak()
            .small(),
        );
    }

    // -------------------------------------------------------------- dimensions table

    fn dim_value_text(&self, row: DimRow, s: &Shape, cuts: &CutLengths) -> String {
        let len = |mm: f64| {
            if self.cfg.metric {
                format!("{mm:.1} mm")
            } else {
                fmt_inches(mm)
            }
        };
        match row {
            DimRow::Base => len(s.base),
            DimRow::Height => len(s.height),
            DimRow::Edge => len(s.edge_len),
            DimRow::Slant => len(s.slant_height),
            DimRow::Total => len(s.total_pipe()),
            DimRow::EdgeAngle => format!("{:.3}°", s.edge_angle),
            DimRow::FaceAngle => format!("{:.3}°", s.face_angle),
            DimRow::BaseCut => len(cuts.base_cut),
            DimRow::EdgeCut => len(cuts.edge_cut),
        }
    }

    /// Same value in other units, shown faintly beside the cell.
    fn dim_alt_text(&self, row: DimRow, s: &Shape, cuts: &CutLengths) -> String {
        let mm = match row {
            DimRow::Base => s.base,
            DimRow::Height => s.height,
            DimRow::Edge => s.edge_len,
            DimRow::Slant => s.slant_height,
            DimRow::Total => s.total_pipe(),
            DimRow::BaseCut => cuts.base_cut,
            DimRow::EdgeCut => cuts.edge_cut,
            DimRow::EdgeAngle | DimRow::FaceAngle => return "keeps base".into(),
        };
        if self.cfg.metric {
            fmt_inches(mm)
        } else {
            let feet = fmt_imperial(mm);
            let ft = feet
                .split(" (")
                .nth(1)
                .map(|x| x.trim_end_matches(')').to_string());
            match ft {
                Some(f) => format!("{f}  {mm:.0} mm"),
                None => format!("{mm:.0} mm"),
            }
        }
    }

    fn dim_cell(&mut self, ui: &mut egui::Ui, row: DimRow, display: String, strong: bool) {
        let mut buf = match &self.edit {
            Some((r, t, _)) if *r == row => t.clone(),
            _ => display.clone(),
        };
        let mut te = egui::TextEdit::singleline(&mut buf)
            .desired_width(130.0)
            .font(egui::TextStyle::Monospace);
        if strong {
            te = te.text_color(ui.visuals().strong_text_color());
        }
        let resp = ui
            .add_sized([112.0, 18.0], te)
            .on_hover_text("Click, type a new value, press Enter (Esc cancels)");
        if resp.lost_focus() {
            let cancelled = ui.input(|i| i.key_pressed(egui::Key::Escape));
            let original = match self.edit.take() {
                Some((r, _, o)) if r == row => o,
                _ => display,
            };
            if !cancelled && buf.trim() != original.trim() {
                self.apply_dim(row, &buf);
            }
        } else if resp.has_focus() {
            let original = match &self.edit {
                Some((r, _, o)) if *r == row => o.clone(),
                _ => display,
            };
            self.edit = Some((row, buf, original));
        }
    }

    /// Switch a preset to Custom (same edge angle) so the angle can change.
    fn make_custom(&mut self) {
        if let ShapeChoice::Preset(_) = self.cfg.shape {
            let e = Shape::with_sides(1000.0, self.angle(), self.cfg.sides).edge_angle;
            self.cfg.shape = ShapeChoice::CustomEdge;
            self.cfg.custom_angle = e;
        }
    }

    fn set_base_mm(&mut self, mm: f64) {
        self.cfg.base_value = mm.max(10.0) / self.cfg.base_unit.mm();
    }

    /// Apply a typed value from the dimensions table.
    fn apply_dim(&mut self, row: DimRow, text: &str) {
        self.dim_msg.clear();
        let s = self.shape();
        let off = self.offsets();

        if matches!(row, DimRow::EdgeAngle | DimRow::FaceAngle) {
            let t = text
                .trim()
                .trim_end_matches(|c: char| c == '°' || c == 'd' || c == ' ');
            let Ok(a) = t.trim_end_matches("deg").trim().parse::<f64>() else {
                self.dim_msg = format!("Couldn't read '{text}' as an angle");
                return;
            };
            if !(5.0..=85.0).contains(&a) {
                self.dim_msg = "Angle must be between 5° and 85°".into();
                return;
            }
            self.cfg.shape = if row == DimRow::EdgeAngle {
                ShapeChoice::CustomEdge
            } else {
                ShapeChoice::CustomFace
            };
            self.cfg.custom_angle = a;
            return;
        }

        let unit = if self.cfg.metric { 1.0 } else { MM_PER_IN };
        let v = match units::parse_length(text, unit) {
            Ok(v) if v > 0.0 => v,
            _ => {
                self.dim_msg = format!("Couldn't read '{text}' as a length");
                return;
            }
        };

        match row {
            DimRow::Base => return self.set_base_mm(v),
            DimRow::BaseCut => return self.set_base_mm(v + 2.0 * off.corner_base),
            _ => {}
        }

        if self.cfg.keep_angle {
            let target_edge = v + off.corner_edge + off.top_edge;
            let factor = match row {
                DimRow::Height => v / s.height,
                DimRow::Edge => v / s.edge_len,
                DimRow::Slant => v / s.slant_height,
                DimRow::Total => v / s.total_pipe(),
                DimRow::EdgeCut => target_edge / s.edge_len,
                _ => 1.0,
            };
            self.set_base_mm(s.base * factor);
            return;
        }

        // keep the base, change the angle
        let b = s.base;
        let n_sides = self.cfg.sides;
        let height_for = |row: DimRow, v: f64, off: &FittingOffsets| -> Option<f64> {
            let from_edge = |e: f64| {
                let rc = b * circumradius_ratio(n_sides);
                let h2 = e * e - rc * rc;
                (h2 > 0.0).then(|| h2.sqrt())
            };
            match row {
                DimRow::Height => Some(v),
                DimRow::Edge => from_edge(v),
                DimRow::Slant => {
                    let ap = b * apothem_ratio(n_sides);
                    let h2 = v * v - ap * ap;
                    (h2 > 0.0).then(|| h2.sqrt())
                }
                DimRow::Total => from_edge(v / n_sides as f64 - b),
                DimRow::EdgeCut => from_edge(v + off.corner_edge + off.top_edge),
                _ => None,
            }
        };
        self.make_custom();
        // a few passes: generated allowances change with the angle
        let passes = if row == DimRow::EdgeCut { 4 } else { 1 };
        for _ in 0..passes {
            let off = self.offsets();
            match height_for(row, v, &off) {
                Some(h) => self.set_angle_from(h, b),
                None => {
                    self.dim_msg = "Too short to reach the top from this base".into();
                    return;
                }
            }
            self.sync_offsets();
        }
    }

    // -------------------------------------------------------------- 3D view

    fn is_custom(&self) -> bool {
        matches!(
            self.cfg.shape,
            ShapeChoice::CustomEdge | ShapeChoice::CustomFace
        )
    }

    /// Set the custom angle from a height and base (mm).
    fn set_angle_from(&mut self, height: f64, base: f64) {
        let run = match self.cfg.shape {
            ShapeChoice::CustomEdge => base * circumradius_ratio(self.cfg.sides),
            _ => base * apothem_ratio(self.cfg.sides),
        };
        self.cfg.custom_angle = (height / run).atan().to_degrees().clamp(10.0, 85.0);
    }

    fn camera(&self, rect: egui::Rect, s: &Shape) -> Camera {
        let (extent, z_mid) = match self.drag {
            Some((_, e, z)) => (e, z),
            None => (
                (s.base as f32).max(s.height as f32) * 1.5,
                s.height as f32 * 0.35,
            ),
        };
        Camera {
            centre: rect.center() + Vec2::new(0.0, rect.height() * 0.15) + self.pan,
            scale: rect.width().min(rect.height()) / extent * self.zoom,
            cy: self.yaw.cos(),
            sy: self.yaw.sin(),
            cp: self.pitch.cos(),
            sp: self.pitch.sin(),
            z_mid,
            extent,
        }
    }

    fn view_ui(&mut self, ui: &mut egui::Ui) {
        let tabs = self.view_tabs();
        if self.view_tab > tabs.len() {
            self.view_tab = 0;
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.view_tab, 0, "Frame");
            for (i, t) in tabs.iter().enumerate() {
                ui.selectable_value(&mut self.view_tab, i + 1, t.as_str());
            }
        });
        if self.view_tab > 0 {
            self.part_view_ui(ui, self.view_tab - 1);
            return;
        }
        if self.cfg.star {
            self.star_view_ui(ui);
            return;
        }
        if self.cfg.dome {
            self.dome_view_ui(ui);
            return;
        }
        let size = ui.available_size();
        let (response, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
        let rect = response.rect;

        // ---- interaction (uses the shape as it was at the start of the frame)
        let s0 = self.shape();
        let cam0 = self.camera(rect, &s0);
        let double_shown = self.cfg.model_preview && self.cfg.model_kind == ModelKind::Double;
        let inner_h0 = s0.circumradius * self.cfg.model_inner.to_radians().tan();
        let mut handles = vertices(&s0);
        if double_shown {
            handles.push((Handle::InnerApex, [0.0, 0.0, inner_h0 as f32]));
        }
        let near = |pos: Pos2| -> Option<Handle> {
            let mut best: Option<(f32, Handle)> = None;
            for (h, p) in &handles {
                let d = cam0.project(*p).0.distance(pos);
                if d < 14.0 && best.map_or(true, |b| d < b.0) {
                    best = Some((d, *h));
                }
            }
            best.map(|b| b.1)
        };
        let hovered = response.hover_pos().and_then(near);

        if response.drag_started() && !pan_gesture(ui) {
            if let Some(h) = response.interact_pointer_pos().and_then(near) {
                self.drag = Some((h, cam0.extent, cam0.z_mid));
            }
        }
        if response.dragged()
            || response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            let d = response.drag_delta();
            match self.drag {
                Some((Handle::Apex, _, _)) => {
                    // vertical screen motion -> height
                    let dz = -d.y / (cam0.scale * cam0.cp.max(0.2));
                    let h = (s0.height + dz as f64).max(s0.base * 0.05);
                    if self.is_custom() {
                        // base stays, angle changes
                        self.set_angle_from(h, s0.base);
                    } else {
                        // angle stays, base grows with the height
                        let new_base = (h / self.angle().height_ratio(self.cfg.sides)).max(50.0);
                        self.cfg.base_value = new_base / self.cfg.base_unit.mm();
                    }
                }
                Some((Handle::InnerApex, _, _)) => {
                    // vertical screen motion -> inner height, on the same corners
                    let dz = -d.y / (cam0.scale * cam0.cp.max(0.2));
                    let rc = s0.circumradius;
                    let h2 = (inner_h0 + dz as f64).max(rc * 0.02);
                    self.cfg.model_inner = (h2 / rc).atan().to_degrees().clamp(1.0, 89.0);
                }
                Some((Handle::Corner(i), _, _)) => {
                    // move the corner along its diagonal; height stays put
                    let c = handles[i + 1].1;
                    let a = cam0.project(c).0;
                    let b = cam0.project([c[0] * 2.0, c[1] * 2.0, 0.0]).0;
                    let dir = b - a; // screen motion for doubling the base
                    let k = (d.dot(dir) / dir.length_sq().max(1.0)) as f64;
                    let new_base = (s0.base * (1.0 + k)).max(50.0);
                    self.cfg.base_value = new_base / self.cfg.base_unit.mm();
                    if self.is_custom() {
                        // height stays, angle changes
                        self.set_angle_from(s0.height, new_base);
                    }
                }
                None => {
                    self.view_drag(ui, d);
                }
            }
        }
        if response.drag_stopped() {
            self.drag = None;
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.zoom = (self.zoom * (1.0 + scroll * 0.002)).clamp(0.2, 8.0);
            }
        }
        let active = self.drag.map(|d| d.0).or(hovered);
        match (self.drag, hovered) {
            (Some((Handle::Apex, _, _)), _)
            | (None, Some(Handle::Apex))
            | (Some((Handle::InnerApex, _, _)), _)
            | (None, Some(Handle::InnerApex)) => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical)
            }
            (Some(_), _) => ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing),
            (None, Some(_)) => ui.ctx().set_cursor_icon(egui::CursorIcon::Grab),
            _ => {}
        }

        // ---- draw (with the updated shape)
        let s = self.shape();
        let fit = self.fit();
        let cam = self.camera(rect, &s);
        let dark = ui.visuals().dark_mode;
        let bg = if dark {
            Color32::from_gray(28)
        } else {
            Color32::from_gray(236)
        };
        let back = [bg.r(); 3];

        let b = s.base as f32;
        let h = s.height as f32;

        // floor grid, 1 ft squares
        let grid = floor_grid(b * 0.75 + MM_PER_FT as f32, dark);
        let mut lines = Vec::new();

        let mut ceiling_label = None;
        // ceiling outline
        if self.cfg.use_ceiling {
            let ceil = (self.cfg.ceiling_ft * MM_PER_FT) as f32;
            let too_tall = s.height + fit.pipe_od / 2.0 > self.cfg.ceiling_ft * MM_PER_FT;
            let col = if too_tall {
                Color32::from_rgba_unmultiplied(220, 70, 60, 170)
            } else {
                Color32::from_rgba_unmultiplied(110, 140, 200, 120)
            };
            let e = b * 0.75;
            let sq = [[-e, -e], [e, -e], [e, e], [-e, e]];
            let up = |p: [f32; 2]| [p[0], p[1], ceil];
            for i in 0..4 {
                lines.push((up(sq[i]), up(sq[(i + 1) % 4]), mixed(col, back)));
            }
            ceiling_label = Some((cam.p([e, -e, ceil]), col));
        }

        // frame
        let verts = vertices(&s);
        let apex = verts[0].1;
        let corners: Vec<[f32; 3]> = verts[1..].iter().map(|v| v.1).collect();
        let mut pipes: Vec<([f32; 3], [f32; 3], bool)> = Vec::new();
        let nc = corners.len();
        for i in 0..nc {
            pipes.push((corners[i], corners[(i + 1) % nc], true));
            pipes.push((corners[i], apex, false));
        }
        let preview = if self.cfg.model_preview {
            // a shell looks like the solid from outside
            Some(match self.cfg.model_kind {
                ModelKind::Shell => ModelKind::Solid,
                k => k,
            })
        } else {
            None
        };
        if preview == Some(ModelKind::Double) {
            // the inner pyramid on the same corners
            let h2 = s.circumradius as f32 * (self.cfg.model_inner as f32).to_radians().tan();
            for c in &corners {
                pipes.push((*c, [0.0, 0.0, h2], false));
            }
        }
        let width = (fit.pipe_od as f32 * cam.scale).max(2.5);
        let material = self.view_colour();
        let contrast = [80u8, 130, 205];
        let mut mesh = ViewMesh::default();
        if preview == Some(ModelKind::Solid) {
            // the printed model as it comes off the bed: its faces, open
            // underneath (vase mode prints no bottom); a shell also shows its
            // inside faces and the wall's thickness round the bottom
            let mid = [0.0f32, 0.0, h * 0.3];
            let away = |f: &Vec<[f32; 3]>, sign: f32| {
                let k = f.len() as f32;
                let c = [
                    f.iter().map(|p| p[0]).sum::<f32>() / k,
                    f.iter().map(|p| p[1]).sum::<f32>() / k,
                    f.iter().map(|p| p[2]).sum::<f32>() / k,
                ];
                [
                    sign * (c[0] - mid[0]),
                    sign * (c[1] - mid[1]),
                    sign * (c[2] - mid[2]),
                ]
            };
            let mut faces: Vec<(Vec<[f32; 3]>, [f32; 3])> = Vec::new();
            for i in 0..nc {
                let f = vec![corners[i], corners[(i + 1) % nc], apex];
                let o = away(&f, 1.0);
                faces.push((f, o));
            }
            if self.cfg.model_kind == ModelKind::Shell && nc >= 3 {
                // the wall at the view's scale: the model's base side is shown
                // as this pyramid's
                let side = {
                    let (p, q) = (corners[0], corners[1]);
                    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()
                };
                let w = self.cfg.model_wall as f32 * side / self.cfg.model_solid_mm.max(1.0) as f32;
                // the inside is the same pyramid lowered by the wall's height
                // across a face, cut off at the floor
                let apothem = side / (2.0 * (std::f32::consts::PI / nc as f32).tan());
                let slant = (apothem * apothem + h * h).sqrt();
                let drop = w * slant / apothem.max(1e-6);
                let k = ((h - drop) / h).max(0.0);
                if k > 0.0 {
                    let inner: Vec<[f32; 3]> =
                        corners.iter().map(|c| [c[0] * k, c[1] * k, c[2]]).collect();
                    let apex_in = [apex[0], apex[1], apex[2] - drop];
                    for i in 0..nc {
                        let f = vec![inner[i], inner[(i + 1) % nc], apex_in];
                        let o = away(&f, -1.0);
                        faces.push((f, o));
                        faces.push((
                            vec![
                                corners[i],
                                corners[(i + 1) % nc],
                                inner[(i + 1) % nc],
                                inner[i],
                            ],
                            [0.0, 0.0, -1.0],
                        ));
                    }
                }
            }
            for (f, out) in &faces {
                mesh.face(
                    &f.iter().map(|p| d3(*p)).collect::<Vec<_>>(),
                    d3(*out),
                    material,
                );
            }
        }
        let (wood_base, wood_slope) = (self.wood_section(false), self.wood_section(true));
        for (a, c, is_base) in &pipes {
            if preview == Some(ModelKind::Solid) {
                break;
            }
            let col = if *is_base && !self.cfg.base_material_colour {
                contrast
            } else {
                material
            };
            if let Some((sx, sy)) = if *is_base { wood_base } else { wood_slope } {
                // base pieces lie on the floor; edge pieces face out from the axis
                let toward = if *is_base {
                    [0.0, 0.0, -1.0]
                } else {
                    [(a[0] + c[0]) / 2.0, (a[1] + c[1]) / 2.0, 0.0]
                };
                let least = 2.5 / cam.scale;
                mesh.board(
                    d3(*a),
                    d3(*c),
                    d3(toward),
                    sx.max(least) as f64,
                    sy.max(least) as f64,
                    col,
                );
                continue;
            }
            mesh.pipe(d3(*a), d3(*c), (width / cam.scale / 2.0) as f64, col);
        }

        // fittings and drag handles
        let fit_col = [TEAL.r(), TEAL.g(), TEAL.b()];
        let accent = Color32::from_rgb(255, 170, 40);
        let inner_apex = [
            0.0f32,
            0.0,
            (s.circumradius * self.cfg.model_inner.to_radians().tan()) as f32,
        ];
        let mut shown = verts.clone();
        if preview == Some(ModelKind::Double) {
            shown.push((Handle::InnerApex, inner_apex));
        }
        let r = (width * 0.9).max(4.5);
        if preview != Some(ModelKind::Solid) {
            for (_, p) in &shown {
                mesh.ball(d3(*p), (r / cam.scale) as f64, fit_col);
            }
        }
        self.frame_picture(ui, &painter, rect, &cam, mesh, grid, lines);
        if let (Some((at, col)), true) = (ceiling_label, self.cfg.show_labels) {
            painter.text(
                at,
                Align2::LEFT_BOTTOM,
                "ceiling",
                FontId::proportional(13.0),
                col,
            );
        }
        for (hd, p) in &shown {
            let sp = cam.p(*p);
            {
                let on = active == Some(*hd);
                painter.circle_stroke(
                    sp,
                    r + if on { 6.0 } else { 3.0 },
                    Stroke::new(if on { 2.5_f32 } else { 1.0_f32 }, accent),
                );
            }
        }

        // labels
        let txt = if dark {
            Color32::from_gray(232)
        } else {
            Color32::from_gray(25)
        };
        let font = FontId::proportional(14.0);
        if self.cfg.show_labels {
            let front = -(s.apothem as f32); // middle of the front base pipe
            let c1 = corners[1];
            painter.text(
                cam.p([0.0, front, 0.0]) + Vec2::new(0.0, 14.0),
                Align2::CENTER_TOP,
                format!("base {}", self.short(s.base)),
                font.clone(),
                txt,
            );
            painter.text(
                cam.p([c1[0] / 2.0, c1[1] / 2.0, h / 2.0]) + Vec2::new(12.0, 0.0),
                Align2::LEFT_CENTER,
                format!("edge {}  @ {:.2}°", self.short(s.edge_len), s.edge_angle),
                font.clone(),
                txt,
            );
            painter.text(
                cam.p(apex) + Vec2::new(0.0, -16.0),
                Align2::CENTER_BOTTOM,
                format!("height {}", self.short(s.height)),
                font.clone(),
                txt,
            );
        }
        // live readout while dragging
        if let Some((hd, _, _)) = self.drag {
            let pos = match hd {
                Handle::Apex => cam.p(apex),
                Handle::Corner(i) => cam.p(corners[i]),
                Handle::InnerApex => cam.p(inner_apex),
            };
            let label = match self.cfg.shape {
                _ if hd == Handle::InnerApex => format!(
                    "inner edge {:.2}°\nheight {}",
                    self.cfg.model_inner,
                    self.short(s.circumradius * self.cfg.model_inner.to_radians().tan())
                ),
                ShapeChoice::CustomFace => {
                    format!("face {:.2}°  (edge {:.2}°)", s.face_angle, s.edge_angle)
                }
                _ => format!("edge {:.2}°  (face {:.2}°)", s.edge_angle, s.face_angle),
            };
            let label = if hd == Handle::InnerApex {
                label
            } else {
                format!(
                    "{label}\nbase {}  height {}",
                    self.short(s.base),
                    self.short(s.height)
                )
            };
            let galley = painter.layout_no_wrap(label, font, txt);
            let at = pos + Vec2::new(18.0, 18.0);
            let box_rect = egui::Rect::from_min_size(at, galley.size()).expand(6.0);
            painter.rect_filled(
                box_rect,
                4.0,
                if dark {
                    Color32::from_black_alpha(200)
                } else {
                    Color32::from_white_alpha(230)
                },
            );
            painter.galley(at, galley, txt);
        }

        let hint = if preview == Some(ModelKind::Double) {
            "Drag the inner top: inner angle · drag top or corner: outer · drag background: rotate · right-drag or Shift-drag: move · scroll: zoom"
        } else if self.is_custom() {
            "Drag top: angle · drag corner: base · drag background: rotate · right-drag or Shift-drag: move · scroll: zoom"
        } else {
            "Drag top or corner: resize · drag background: rotate · right-drag or Shift-drag: move · scroll: zoom"
        };
        painter.text(
            rect.left_bottom() + Vec2::new(10.0, -10.0),
            Align2::LEFT_BOTTOM,
            hint,
            FontId::proportional(12.0),
            if dark {
                Color32::from_gray(140)
            } else {
                Color32::from_gray(110)
            },
        );
    }
}

/// Apex first, then the corners, in world mm (z up, base on z=0). A square
/// base has its corners at (+-b/2, +-b/2); other bases keep corner 0 and 1
/// at the front.
fn vertices(s: &Shape) -> Vec<(Handle, [f32; 3])> {
    let rc = s.circumradius as f32;
    let h = s.height as f32;
    let n = s.sides as usize;
    let front = std::f32::consts::FRAC_PI_2 * 3.0 - std::f32::consts::PI / n as f32;
    let mut v = vec![(Handle::Apex, [0.0, 0.0, h])];
    for k in 0..n {
        let a = front + std::f32::consts::TAU * k as f32 / n as f32;
        v.push((Handle::Corner(k), [rc * a.cos(), rc * a.sin(), 0.0]));
    }
    v
}

struct Camera {
    centre: Pos2,
    scale: f32,
    cy: f32,
    sy: f32,
    cp: f32,
    sp: f32,
    z_mid: f32,
    extent: f32,
}

impl Camera {
    /// Screen point and depth (larger = further away).
    fn project(&self, p: [f32; 3]) -> (Pos2, f32) {
        let x1 = p[0] * self.cy - p[1] * self.sy;
        let y1 = p[0] * self.sy + p[1] * self.cy;
        let z = p[2] - self.z_mid;
        let up = z * self.cp + y1 * self.sp;
        let depth = y1 * self.cp - z * self.sp;
        (
            self.centre + Vec2::new(x1 * self.scale, -up * self.scale),
            depth,
        )
    }
    fn p(&self, p: [f32; 3]) -> Pos2 {
        self.project(p).0
    }
}

/// Moving the 3D view across rather than turning it: right or middle
/// button, or Shift held.
fn pan_gesture(ui: &egui::Ui) -> bool {
    ui.input(|i| i.pointer.secondary_down() || i.pointer.middle_down() || i.modifiers.shift)
}

fn d3(p: [f32; 3]) -> [f64; 3] {
    p.map(|x| x as f64)
}

/// A see-through colour as it looks on the background.
fn mixed(c: Color32, back: [u8; 3]) -> [u8; 3] {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    let k = a as f32 / 255.0;
    std::array::from_fn(|i| ([r, g, b][i] as f32 * k + back[i] as f32 * (1.0 - k)) as u8)
}

/// The floor in 1 ft squares, out to `half` at least.
fn floor_grid(half: f32, dark: bool) -> Grid {
    Grid {
        at: [0.0, 0.0],
        half,
        square: MM_PER_FT as f32,
        colour: if dark { [52; 3] } else { [212; 3] },
    }
}

impl App {
    /// The pipe's colour in the 3D views.
    fn view_colour(&self) -> [u8; 3] {
        let c = self.pipe_material().rgb();
        if c.0 > 230 && c.1 > 230 {
            [225, 215, 190] // white PVC: a little warmer so the shading shows
        } else {
            [c.0, c.1, c.2]
        }
    }

    /// Draw the frame view's solids, floor and lines.
    #[allow(clippy::too_many_arguments)]
    fn frame_picture(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        rect: Rect,
        cam: &Camera,
        mut mesh: ViewMesh,
        grid: Grid,
        lines: Vec<([f32; 3], [f32; 3], [u8; 3])>,
    ) {
        let (ppp, w, h) = picture_size(ui, rect);
        let c = cam.centre - rect.min;
        let scene = Scene {
            width: w,
            height: h,
            samples: 2,
            centre: [c.x * ppp, c.y * ppp],
            scale: cam.scale * ppp,
            yaw: self.yaw,
            pitch: self.pitch,
            target: [0.0, 0.0, cam.z_mid],
            line: ppp,
            background: if ui.visuals().dark_mode {
                [28; 3]
            } else {
                [236; 3]
            },
            colour: [120; 3],
            bed: Some(grid),
            lines,
        };
        // no outlines on boards a few pixels wide: they would be all outline
        let solid = self.cfg.model_preview
            && if self.cfg.dome {
                self.cfg.dome_model_solid
            } else {
                matches!(self.cfg.model_kind, ModelKind::Solid | ModelKind::Shell)
            };
        let narrow = self
            .pipe_rect()
            .map_or(self.fit().pipe_od, |(a, b)| a.min(b));
        if (self.cfg.star || !solid) && narrow as f32 * cam.scale < 8.0 {
            mesh.edges.clear();
        }
        if *self.view_frame.mesh != mesh {
            self.view_frame.show(Arc::new(mesh));
        }
        self.view_frame.paint(ui, painter, rect, scene);
    }
}

/// Pixels per point, and the picture's width and height in real screen
/// pixels, so it is sharp on high-resolution screens.
fn picture_size(ui: &egui::Ui, rect: Rect) -> (f32, usize, usize) {
    let ppp = ui.ctx().pixels_per_point();
    let px = |x: f32| ((x * ppp).round() as usize).clamp(1, 4096);
    (ppp, px(rect.width()), px(rect.height()))
}

// ------------------------------------------------------------------ geodesic dome

/// One colour per strut letter (A, B, C, ...).
const STRUT_COLS: [Color32; 8] = [
    Color32::from_rgb(220, 90, 70),
    Color32::from_rgb(70, 130, 210),
    Color32::from_rgb(70, 170, 90),
    Color32::from_rgb(225, 170, 40),
    Color32::from_rgb(160, 90, 200),
    Color32::from_rgb(40, 170, 170),
    Color32::from_rgb(200, 110, 160),
    Color32::from_rgb(130, 130, 130),
];

fn strut_col(t: usize) -> Color32 {
    STRUT_COLS[t % STRUT_COLS.len()]
}

fn swatch(ui: &mut egui::Ui, col: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 2.0, col);
}

impl App {
    fn dome_dia_mm(&self) -> f64 {
        self.cfg.dome_dia * self.cfg.dome_dia_unit.mm()
    }

    /// The dome for the current settings and each hub type's pipe stop.
    /// The star's sizes. Where its pipes stop is slow to work out (this is
    /// asked for several times in every frame), so it is kept.
    fn star_data(&mut self) -> models::Star {
        // (the screw hole doesn't move the stops)
        let p = FittingParams {
            screw_d: 0.0,
            ..self.fitting_params()
        };
        let stops = match &self.star_cache {
            Some((q, s)) if *q == p => *s,
            _ => {
                let s = models::star_stops(&p);
                self.star_cache = Some((p, s));
                s
            }
        };
        models::star_with(self.star_edge_mm(), stops)
    }

    fn dome_data(&mut self) -> Option<(dome::Dome, Vec<f64>)> {
        let key: DomeKey = (
            self.cfg.dome_freq,
            self.cfg.dome_portion,
            self.cfg.dome_level,
            self.dome_dia_mm(),
            self.cfg.dome_mixed_stops,
            self.fitting_params(),
        );
        let stale = match &self.dome_cache {
            Some(c) => c.0 != key,
            None => true,
        };
        if stale {
            let d = dome::build(key.0, key.1, key.2, key.3);
            // hub directions don't change with the size: reuse the stops
            // when only the diameter moved
            let reuse = match (&self.dome_cache, &d) {
                (Some(c), Some(d)) => {
                    let k = &c.0;
                    k.0 == key.0
                        && k.1 == key.1
                        && k.2 == key.2
                        && k.4 == key.4
                        && k.5 == key.5
                        && c.2.len() == d.hub_types.len()
                }
                _ => false,
            };
            let stops = if reuse {
                self.dome_cache
                    .as_ref()
                    .map(|c| c.2.clone())
                    .unwrap_or_default()
            } else {
                d.as_ref()
                    .map(|d| scad::dome_stops(d, &key.5, key.4))
                    .unwrap_or_default()
            };
            self.dome_cache = Some((key, d, stops));
        }
        let c = self.dome_cache.as_ref()?;
        c.1.clone().map(|d| (d, c.2.clone()))
    }

    fn dome_inputs_ui(&mut self, ui: &mut egui::Ui) {
        section(ui, "Dome");
        ui.horizontal(|ui| {
            ui.label("Frequency");
            for f in dome::FREQUENCIES {
                ui.selectable_value(&mut self.cfg.dome_freq, f, format!("{f}V"))
                    .on_hover_text(if f == 1 {
                        "1V: one strut length and one hub for all 11 hubs (25 struts), 3/4 of a sphere. Tall, with a level pentagon base. The Magidome style."
                    } else if f == 2 {
                        "2V: two strut lengths, a half sphere."
                    } else {
                        "3V: five strut lengths, rounder. 5/8 or 3/8 of a sphere."
                    });
            }
        });
        let avail = dome::portions(self.cfg.dome_freq);
        if !avail.iter().any(|a| a.0 == self.cfg.dome_portion) {
            if let Some(a) = avail.first() {
                self.cfg.dome_portion = a.0;
            }
        }
        ui.horizontal(|ui| {
            ui.label("Portion");
            for (p, _) in &avail {
                ui.selectable_value(
                    &mut self.cfg.dome_portion,
                    *p,
                    format!("{} sphere", p.label()),
                );
            }
        });
        if self.cfg.dome_freq == 3 {
            ui.checkbox(&mut self.cfg.dome_level, "Level the base")
                .on_hover_text("A 3V dome's base hubs aren't all at the same height. This lowers the higher ones so the dome stands flat; the struts reaching them get a little longer.");
        }

        ui.add_space(8.0);
        section(ui, "Size");
        ui.horizontal(|ui| {
            ui.label("Size by");
            ui.selectable_value(&mut self.cfg.dome_by_strut, false, "Floor diameter");
            ui.selectable_value(&mut self.cfg.dome_by_strut, true, "Strut length");
        });
        if self.cfg.dome_by_strut {
            self.dome_strut_size_ui(ui);
        } else {
            ui.label("Floor diameter (across the base hubs)");
            ui.horizontal(|ui| {
                drag(ui, &mut self.cfg.dome_dia, 0.05, 0.1, 100_000.0, "");
                for u in [LenUnit::Feet, LenUnit::Inches, LenUnit::Mm] {
                    let old = self.cfg.dome_dia_unit;
                    if ui
                        .selectable_value(&mut self.cfg.dome_dia_unit, u, u.label())
                        .changed()
                    {
                        self.cfg.dome_dia = self.cfg.dome_dia * old.mm() / u.mm();
                    }
                }
            });
            egui::ComboBox::from_id_salt("std_dome")
                .width(260.0)
                .selected_text("Standard dome sizes…")
                .show_ui(ui, |ui| {
                    ui.label(egui::RichText::new("Feet").strong());
                    for ft in [4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 20.0, 24.0] {
                        if ui.selectable_label(false, format!("{ft} ft")).clicked() {
                            self.cfg.dome_dia = ft * MM_PER_FT / self.cfg.dome_dia_unit.mm();
                        }
                    }
                    ui.separator();
                    ui.label(egui::RichText::new("Metres").strong());
                    for m in [1.0, 2.0, 3.0, 4.0, 5.0, 6.0] {
                        if ui.selectable_label(false, format!("{m} m")).clicked() {
                            self.cfg.dome_dia = m * 1000.0 / self.cfg.dome_dia_unit.mm();
                        }
                    }
                });
        }
        ui.checkbox(&mut self.cfg.use_ceiling, "Check ceiling height");
        if self.cfg.use_ceiling {
            ui.horizontal(|ui| {
                ui.label("Ceiling");
                drag(ui, &mut self.cfg.ceiling_ft, 0.05, 1.0, 100.0, " ft");
            });
        }
    }

    /// The screw hole, and for square or rectangular wood how it sits.
    fn sockets_ui(&mut self, ui: &mut egui::Ui) {
        let Some((w, h)) = self.pipe_rect() else {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.cfg.screw_pipe, "Screw hole")
                    .on_hover_text("A hole through each socket's wall, halfway along the pipe in it, for a screw to hold the pipe. On the outside of a pyramid or star, on the inside of a dome.");
                if self.cfg.screw_pipe {
                    drag(ui, &mut self.cfg.screw_d, 0.1, 1.0, 10.0, " mm");
                }
            });
            return;
        };
        {
            ui.label(egui::RichText::new("Square wood sockets").strong());
            if (w - h).abs() > 0.01 {
                egui::Grid::new("wood_lie").num_columns(2).show(ui, |ui| {
                    if !self.cfg.dome && !self.cfg.star {
                        ui.label("Base pieces");
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.cfg.rect_on_edge, false, "Flat")
                                .on_hover_text("Wide side down on the floor.");
                            ui.selectable_value(&mut self.cfg.rect_on_edge, true, "On edge")
                                .on_hover_text("Narrow side down: taller, stiffer.");
                        });
                        ui.end_row();
                    }
                    ui.label(if self.cfg.dome || self.cfg.star {
                        "Struts"
                    } else {
                        "Sloping pieces"
                    });
                    let v = if self.cfg.dome {
                        &mut self.cfg.rect_dome_flat
                    } else {
                        &mut self.cfg.rect_slope_flat
                    };
                    ui.horizontal(|ui| {
                        ui.selectable_value(v, false, "On edge")
                            .on_hover_text("Narrow side out (on top): much stiffer along the span, the usual way for long sloping members.");
                        ui.selectable_value(v, true, "Flat")
                            .on_hover_text("Wide side out (on top): easier to cover, and plenty stiff for short struts such as a dome's.");
                    });
                    ui.end_row();
                });
            }
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.cfg.screw_on, "Screw hole")
                    .on_hover_text("A hole through each socket's inside face, halfway along it, for a screw into the wood.");
                if self.cfg.screw_on {
                    drag(ui, &mut self.cfg.screw_d, 0.1, 1.0, 10.0, " mm");
                }
            });
            ui.label(
                egui::RichText::new(
                    "Each socket is turned so the wood lies as set here, a face on the outside surface or the floor, with a 45° roof where needed so it prints without support.",
                )
                .weak()
                .small(),
            );
            ui.separator();
        }
    }

    /// Square wood, pyramid or star: the save button (its fittings have
    /// none of the round fittings' options).
    fn wood_save_ui(&mut self, ui: &mut egui::Ui, note: &str) {
        ui.label(egui::RichText::new(note).weak().small());
        let label = if cfg!(target_arch = "wasm32") {
            "Download STL files"
        } else {
            "Save .scad files to folder…"
        };
        if ui.button(label).clicked() {
            self.export_scad();
        }
        if !self.save_msg.is_empty() {
            ui.label(egui::RichText::new(&self.save_msg).small());
        }
    }

    fn dome_fittings_ui(&mut self, ui: &mut egui::Ui) {
        self.sockets_ui(ui);
        if self.pipe_rect().is_none() {
            ui.checkbox(&mut self.cfg.fit_teardrop, "Teardrop sockets")
                .on_hover_text("On: each socket is a teardrop inside and out, running up to a 45° point, so its ceiling prints without sagging. The pipe still sits in the round part. Off: round outside, with the ceiling's point flattened to a narrow strip.");
        }
        ui.checkbox(&mut self.cfg.dome_mixed_stops, "Each hub type its own pipe stop")
            .on_hover_text("Off: every hub uses the deepest stop, so each strut letter has one cut length. On: hubs with more room let the pipes in further, which gives more cut lengths.");
        if let Some((_, stops)) = self.dome_data() {
            let lo = stops.iter().cloned().fold(f64::MAX, f64::min);
            let hi = stops.iter().cloned().fold(0.0, f64::max);
            let text = if (hi - lo).abs() < 0.05 {
                format!("Pipe ends stop {hi:.1} mm from each hub centre")
            } else {
                format!("Pipe ends stop {lo:.1} to {hi:.1} mm from the hub centres")
            };
            ui.label(egui::RichText::new(text).weak());
        }
        ui.label(
            egui::RichText::new(
                "Hubs print outside face down, the sockets angling up toward the dome's centre.",
            )
            .weak()
            .small(),
        );
        let label = if cfg!(target_arch = "wasm32") {
            "Download hub STL files"
        } else {
            "Save hub .scad files to folder…"
        };
        if ui.button(label).clicked() {
            self.export_scad();
        }
        if !self.save_msg.is_empty() {
            ui.label(egui::RichText::new(&self.save_msg).small());
        }
    }

    fn dome_cut_text(&mut self) -> String {
        let Some((d, stops)) = self.dome_data() else {
            return String::new();
        };
        let mut out = String::from("Strut\tCount\tCentre to centre (mm)\tCut (mm)\tCut\n");
        for c in dome::strut_cuts(&d, &stops) {
            out += &format!(
                "{}\t{}\t{:.1}\t{:.1}\t{}\n",
                c.letter,
                c.count,
                c.length,
                c.cut,
                fmt_imperial(c.cut)
            );
        }
        out
    }

    fn dome_results_ui(&mut self, ui: &mut egui::Ui) {
        let Some((d, stops)) = self.dome_data() else {
            ui.colored_label(Color32::from_rgb(210, 70, 60), "Can't build that dome.");
            return;
        };
        let od = self.fit().pipe_od;
        ui.add_space(2.0);
        card(ui, "Dome", BLUE, |ui| {
            egui::Grid::new("dome_dims")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Floor diameter");
                    ui.monospace(self.len(d.floor_diameter));
                    ui.end_row();
                    ui.label("Height (to top hub centre)");
                    ui.monospace(self.len(d.height));
                    ui.end_row();
                    ui.label("Sphere radius");
                    ui.monospace(self.len(d.radius));
                    ui.end_row();
                    ui.label("Hubs / struts");
                    ui.monospace(format!("{} / {}", d.vertices.len(), d.edges.len()));
                    ui.end_row();
                    if d.levelled {
                        ui.label("Base levelled");
                        ui.monospace(format!("lowered up to {}", self.short(d.level_drop)));
                        ui.end_row();
                    }
                });
            if self.cfg.use_ceiling && d.height + od / 2.0 > self.cfg.ceiling_ft * MM_PER_FT {
                ui.colored_label(
                    Color32::from_rgb(210, 120, 40),
                    format!("Taller than the {} ft ceiling.", self.cfg.ceiling_ft),
                );
            }
        });

        let cuts = dome::strut_cuts(&d, &stops);
        card(ui, "Struts", COPPER, |ui| {
            egui::Grid::new("dome_struts")
                .num_columns(4)
                .striped(true)
                .spacing([10.0, 2.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Strut").weak());
                    ui.label(egui::RichText::new("Count").weak());
                    ui.label(egui::RichText::new("Centre to centre").weak());
                    ui.label(egui::RichText::new("Cut").weak());
                    ui.end_row();
                    for c in &cuts {
                        let t = d
                            .strut_types
                            .iter()
                            .position(|t| t.letter == c.letter)
                            .unwrap_or(0);
                        ui.horizontal(|ui| {
                            swatch(ui, strut_col(t));
                            ui.strong(c.letter.to_string());
                        });
                        ui.monospace(format!("{}", c.count));
                        ui.monospace(self.short(c.length));
                        ui.monospace(self.short(c.cut));
                        ui.end_row();
                    }
                });
            if cuts.iter().any(|c| c.cut <= 0.0) {
                ui.colored_label(Color32::RED, "The hubs take up more than a strut's length.");
            }
        });

        card(ui, "Hubs", TEAL, |ui| {
            egui::Grid::new("dome_hubs")
                .num_columns(4)
                .striped(true)
                .spacing([10.0, 2.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Hub").weak());
                    ui.label(egui::RichText::new("Count").weak());
                    ui.label(egui::RichText::new("Sockets").weak());
                    ui.label(egui::RichText::new("Notes").weak());
                    ui.end_row();
                    for (h, st) in d.hub_types.iter().zip(&stops) {
                        let letters: String = h
                            .sockets
                            .iter()
                            .map(|s| d.strut_types[s.1].letter)
                            .collect();
                        let mut notes = Vec::new();
                        if h.base {
                            notes.push("base".to_string());
                        }
                        if h.mirrored > 0 {
                            notes.push(format!("{} mirrored", h.mirrored));
                        }
                        notes.push(format!("stop {st:.1} mm"));
                        ui.strong(&h.name);
                        ui.monospace(format!("{}", h.count));
                        ui.monospace(format!("{} ({letters})", h.sockets.len()));
                        ui.label(notes.join(", "));
                        ui.end_row();
                    }
                });
            ui.label(
                egui::RichText::new("Print the mirrored ones mirrored in the slicer.")
                    .weak()
                    .small(),
            );
        });

        card(ui, "Cut list", GREEN, |ui| {
            let stock = self.cfg.stock_ft * MM_PER_FT;
            let pieces: Vec<(String, f64)> = cuts
                .iter()
                .filter(|c| c.cut > 0.0)
                .flat_map(|c| std::iter::repeat((c.letter.to_string(), c.cut)).take(c.count))
                .collect();
            let plan = plan_pieces(pieces, stock, self.cfg.kerf_mm);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "From {} sticks: {} needed",
                        self.short(stock),
                        plan.sticks.len()
                    ))
                    .strong(),
                );
                if ui
                    .small_button("Copy")
                    .on_hover_text("Copy the strut list (tab-separated: pastes into a spreadsheet)")
                    .clicked()
                {
                    let t = self.dome_cut_text();
                    ui.ctx().copy_text(t);
                    self.save_msg = "Strut list copied".into();
                }
            });
            egui::Grid::new("dome_sticks")
                .num_columns(3)
                .striped(true)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Sticks").weak());
                    ui.label(egui::RichText::new("Cut from each").weak());
                    ui.label(egui::RichText::new("Left over each").weak());
                    ui.end_row();
                    for (k, st) in plan.grouped() {
                        let parts = self.pieces_text(&st.pieces);
                        ui.monospace(format!("{k} ×"));
                        ui.monospace(parts);
                        ui.monospace(self.short(st.waste));
                        ui.end_row();
                    }
                });
            for (n, l) in &plan.too_long {
                ui.colored_label(
                    Color32::from_rgb(210, 120, 40),
                    format!(
                        "{n} {} is longer than stock: needs a coupling",
                        self.short(*l)
                    ),
                );
            }
        });
    }

    fn dome_view_ui(&mut self, ui: &mut egui::Ui) {
        let size = ui.available_size();
        let (response, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
        let rect = response.rect;
        if response.dragged()
            || response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            let d = response.drag_delta();
            self.view_drag(ui, d);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.zoom = (self.zoom * (1.0 + scroll * 0.002)).clamp(0.2, 8.0);
            }
            ui.ctx().set_cursor_icon(if response.dragged() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
        }

        let dark = ui.visuals().dark_mode;
        let bg = if dark {
            Color32::from_gray(28)
        } else {
            Color32::from_gray(236)
        };
        painter.rect_filled(rect, 0.0, bg);
        let Some((d, _)) = self.dome_data() else {
            return;
        };
        let od = self.fit().pipe_od;
        let dia = d.floor_diameter as f32;
        let h = d.height as f32;
        let extent = dia.max(h) * 1.25;
        let cam = Camera {
            centre: rect.center() + Vec2::new(0.0, rect.height() * 0.1) + self.pan,
            scale: rect.width().min(rect.height()) / extent * self.zoom,
            cy: self.yaw.cos(),
            sy: self.yaw.sin(),
            cp: self.pitch.cos(),
            sp: self.pitch.sin(),
            z_mid: h * 0.4,
            extent,
        };

        // floor grid, 1 ft squares
        let back = [bg.r(); 3];
        let grid = floor_grid(dia * 0.6 + MM_PER_FT as f32, dark);
        let mut lines = Vec::new();
        let mut mesh = ViewMesh::default();
        let mut ceiling_label = None;

        // ceiling ring
        if self.cfg.use_ceiling {
            let ceil = (self.cfg.ceiling_ft * MM_PER_FT) as f32;
            let too_tall = d.height + od / 2.0 > self.cfg.ceiling_ft * MM_PER_FT;
            let col = if too_tall {
                Color32::from_rgba_unmultiplied(220, 70, 60, 170)
            } else {
                Color32::from_rgba_unmultiplied(110, 140, 200, 120)
            };
            let r = dia * 0.6;
            let at = |k: i32| {
                let a = std::f32::consts::TAU * k as f32 / 64.0;
                [r * a.cos(), r * a.sin(), ceil]
            };
            for k in 0..64 {
                lines.push((at(k), at(k + 1), mixed(col, back)));
            }
            ceiling_label = Some((cam.p([r, 0.0, ceil]), col));
        }

        // struts
        let v3 = |p: [f64; 3]| [p[0] as f32, p[1] as f32, p[2] as f32];
        let solid = self.cfg.model_preview && self.cfg.dome_model_solid;
        if solid {
            // the vase-mode model: every triangle filled in, open underneath;
            // a shell also shows its inside and the wall round the bottom
            let tris = models::dome_triangles(&d);
            let sphere_c = [0.0f32, 0.0, (d.height - d.radius) as f32];
            let mut faces: Vec<(Vec<[f32; 3]>, [f32; 3])> = Vec::new();
            let centre_of = |f: &[[f32; 3]]| {
                let k = f.len() as f32;
                [
                    f.iter().map(|p| p[0]).sum::<f32>() / k,
                    f.iter().map(|p| p[1]).sum::<f32>() / k,
                    f.iter().map(|p| p[2]).sum::<f32>() / k,
                ]
            };
            let out_of = |f: &[[f32; 3]], sign: f32| {
                let m = centre_of(f);
                [
                    sign * (m[0] - sphere_c[0]),
                    sign * (m[1] - sphere_c[1]),
                    sign * (m[2] - sphere_c[2]),
                ]
            };
            for t in &tris {
                let f: Vec<[f32; 3]> = t.iter().map(|&i| v3(d.vertices[i])).collect();
                let o = out_of(&f, 1.0);
                faces.push((f, o));
            }
            if self.cfg.dome_model_shell {
                // the wall at the view's scale; the inside drawn as the dome
                // drawn in by the wall: across at the floor, down at the top
                let w = (self.cfg.model_wall * d.floor_diameter / self.cfg.model_dome_mm.max(1.0))
                    as f32;
                let r_floor = (d.floor_diameter / 2.0) as f32;
                let ht = d.height as f32;
                let (kx, kz) = ((1.0 - w / r_floor).max(0.0), (1.0 - w / ht).max(0.0));
                let inner = |p: [f32; 3]| [p[0] * kx, p[1] * kx, p[2] * kz];
                for t in &tris {
                    let f: Vec<[f32; 3]> = t.iter().map(|&i| inner(v3(d.vertices[i]))).collect();
                    let o = out_of(&f, -1.0);
                    faces.push((f, o));
                }
                // the wall's bottom edge: edges used by one triangle (the rim)
                let mut count: std::collections::HashMap<(usize, usize), usize> =
                    std::collections::HashMap::new();
                for t in &tris {
                    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[0], t[2])] {
                        *count.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                    }
                }
                for ((a, b), n) in count {
                    if n == 1 {
                        let (pa, pb) = (v3(d.vertices[a]), v3(d.vertices[b]));
                        faces.push((vec![pa, pb, inner(pb), inner(pa)], [0.0, 0.0, -1.0]));
                    }
                }
            }
            let col = self.view_colour();
            for (f, out) in &faces {
                mesh.face(&f.iter().map(|p| d3(*p)).collect::<Vec<_>>(), d3(*out), col);
            }
        }
        let width = (od as f32 * cam.scale).max(2.0);
        let wood = self.wood_section(true);
        let centre_z = (d.height - d.radius) as f32;
        for (e, &(a, b)) in d.edges.iter().enumerate() {
            if solid {
                break;
            }
            let c = strut_col(d.edge_type[e]);
            let col = [c.r(), c.g(), c.b()];
            if let Some((sx, sy)) = wood {
                // a face toward the outside, square to the line from the sphere centre
                let (va, vb) = (v3(d.vertices[a]), v3(d.vertices[b]));
                let toward = [
                    (va[0] + vb[0]) / 2.0,
                    (va[1] + vb[1]) / 2.0,
                    (va[2] + vb[2]) / 2.0 - centre_z,
                ];
                let least = 2.0 / cam.scale;
                mesh.board(
                    d3(va),
                    d3(vb),
                    d3(toward),
                    sx.max(least) as f64,
                    sy.max(least) as f64,
                    col,
                );
                continue;
            }
            mesh.pipe(
                d.vertices[a],
                d.vertices[b],
                (width / cam.scale / 2.0) as f64,
                col,
            );
        }
        // hubs
        let hub_col = [225u8, 222, 214];
        let hub_r = (width * 0.9).max(3.0);
        let mut hovered: Option<(f32, usize)> = None;
        for (i, p) in d.vertices.iter().enumerate() {
            let sp = cam.p(v3(*p));
            if !solid {
                mesh.ball(*p, (hub_r / cam.scale) as f64, hub_col);
            }
            if let Some(m) = response.hover_pos() {
                let dist = sp.distance(m);
                if dist < hub_r + 6.0 && hovered.map_or(true, |h| dist < h.0) {
                    hovered = Some((dist, i));
                }
            }
        }
        self.frame_picture(ui, &painter, rect, &cam, mesh, grid, lines);
        if let (Some((at, col)), true) = (ceiling_label, self.cfg.show_labels) {
            painter.text(
                at,
                Align2::LEFT_BOTTOM,
                "ceiling",
                FontId::proportional(13.0),
                col,
            );
        }
        let text_col = if dark {
            Color32::from_gray(225)
        } else {
            Color32::from_gray(30)
        };
        if let Some((_, i)) = hovered {
            let h = &d.hub_types[d.vertex_hub[i]];
            painter.text(
                cam.p(v3(d.vertices[i])) + Vec2::new(hub_r + 4.0, -hub_r - 4.0),
                Align2::LEFT_BOTTOM,
                format!("{} ({} sockets)", h.name, h.sockets.len()),
                FontId::proportional(14.0),
                text_col,
            );
        }

        // legend
        if self.cfg.show_labels {
            let mut y = rect.top() + 10.0;
            for (t, st) in d.strut_types.iter().enumerate() {
                let r = egui::Rect::from_min_size(
                    Pos2::new(rect.left() + 10.0, y + 2.0),
                    Vec2::splat(12.0),
                );
                painter.rect_filled(r, 2.0, strut_col(t));
                painter.text(
                    Pos2::new(rect.left() + 28.0, y),
                    Align2::LEFT_TOP,
                    format!("{}  {} ×  {}", st.letter, st.count, self.short(st.length)),
                    FontId::proportional(14.0),
                    text_col,
                );
                y += 18.0;
            }
        }
        painter.text(
            rect.left_bottom() + Vec2::new(10.0, -8.0),
            Align2::LEFT_BOTTOM,
            "Drag to turn, right-drag or Shift-drag to move, scroll to zoom, point at a hub for its type",
            FontId::proportional(12.0),
            if dark {
                Color32::from_gray(120)
            } else {
                Color32::from_gray(130)
            },
        );
    }
}

// ------------------------------------------------------------------ star tetrahedron, printed models

/// Length typed in mm or inches: a drag box in mm with the inches beside it.
fn mm_drag(ui: &mut egui::Ui, v: &mut f64, min: f64, max: f64) {
    drag(ui, v, 0.1, min, max, " mm");
    ui.label(egui::RichText::new(format!("{:.3}\"", *v / MM_PER_IN)).weak());
}

impl App {
    fn star_edge_mm(&self) -> f64 {
        self.cfg.star_edge * self.cfg.star_edge_unit.mm()
    }

    fn star_inputs_ui(&mut self, ui: &mut egui::Ui) {
        section(ui, "Star tetrahedron");
        ui.label(
            egui::RichText::new(
                "Two tetrahedra through each other (a merkaba). Built from pipe: 8 corners, 6 crossings where an edge of one tetrahedron crosses an edge of the other, and 24 pipes.",
            )
            .weak(),
        );
        ui.add_space(8.0);
        section(ui, "Size");
        ui.label("Edge of each tetrahedron (centre to centre)");
        ui.horizontal(|ui| {
            drag(ui, &mut self.cfg.star_edge, 0.05, 0.1, 100_000.0, "");
            for u in [LenUnit::Feet, LenUnit::Inches, LenUnit::Mm] {
                let old = self.cfg.star_edge_unit;
                if ui
                    .selectable_value(&mut self.cfg.star_edge_unit, u, u.label())
                    .changed()
                {
                    self.cfg.star_edge = self.cfg.star_edge * old.mm() / u.mm();
                }
            }
        });
        egui::ComboBox::from_id_salt("std_star")
            .width(260.0)
            .selected_text("Standard sizes…")
            .show_ui(ui, |ui| {
                ui.label(egui::RichText::new("Feet").strong());
                for ft in [2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0] {
                    if ui.selectable_label(false, format!("{ft} ft")).clicked() {
                        self.cfg.star_edge = ft * MM_PER_FT / self.cfg.star_edge_unit.mm();
                    }
                }
                ui.separator();
                ui.label(egui::RichText::new("Metres").strong());
                for m in [1.0, 1.5, 2.0, 2.5, 3.0] {
                    if ui.selectable_label(false, format!("{m} m")).clicked() {
                        self.cfg.star_edge = m * 1000.0 / self.cfg.star_edge_unit.mm();
                    }
                }
            });
        ui.checkbox(&mut self.cfg.use_ceiling, "Check ceiling height");
        if self.cfg.use_ceiling {
            ui.horizontal(|ui| {
                ui.label("Ceiling");
                drag(ui, &mut self.cfg.ceiling_ft, 0.05, 1.0, 100.0, " ft");
            });
        }
    }

    fn star_fittings_ui(&mut self, ui: &mut egui::Ui) {
        let st = self.star_data();
        ui.label(
            egui::RichText::new(format!(
                "Pipe ends stop {:.1} mm from a corner's centre, {:.1} mm from a crossing's",
                st.corner_stop, st.cross_stop
            ))
            .weak(),
        );
        if self.pipe_rect().is_some() {
            self.sockets_ui(ui);
            self.wood_save_ui(
                ui,
                "Corners print point down, their three sockets rising 54.7°; crossings print flat, all four sockets level.",
            );
            return;
        }
        self.sockets_ui(ui);
        ui.checkbox(&mut self.cfg.fit_fins, "Fins under the joint")
            .on_hover_text("Thin fins (support wall thick) from the bed up to the low point between the lower sockets.");
        ui.label(
            egui::RichText::new(
                "Corners print joint up with their three sockets leaning down 35.3°; crossings print as an X standing on two legs.",
            )
            .weak()
            .small(),
        );
        let label = if cfg!(target_arch = "wasm32") {
            "Download STL files"
        } else {
            "Save .scad files to folder…"
        };
        if ui.button(label).clicked() {
            self.export_scad();
        }
        if !self.save_msg.is_empty() {
            ui.label(egui::RichText::new(&self.save_msg).small());
        }
    }

    fn star_results_ui(&mut self, ui: &mut egui::Ui) {
        let st = self.star_data();
        let od = self.fit().pipe_od;
        ui.add_space(2.0);
        card(ui, "Star tetrahedron", BLUE, |ui| {
            egui::Grid::new("star_dims")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Edge (each tetrahedron)");
                    ui.monospace(self.len(st.edge));
                    ui.end_row();
                    ui.label("Corner to crossing");
                    ui.monospace(self.len(st.half_edge));
                    ui.end_row();
                    ui.label("Point to point");
                    ui.monospace(self.len(st.point_to_point));
                    ui.end_row();
                    ui.label("Cube it fits in");
                    ui.monospace(self.len(st.cube));
                    ui.end_row();
                });
            if self.cfg.use_ceiling && st.point_to_point + od > self.cfg.ceiling_ft * MM_PER_FT {
                ui.colored_label(
                    Color32::from_rgb(210, 120, 40),
                    format!(
                        "Standing on a point it is taller than the {} ft ceiling.",
                        self.cfg.ceiling_ft
                    ),
                );
            }
        });
        card(ui, "Fittings", TEAL, |ui| {
            egui::Grid::new("star_fit")
                .num_columns(3)
                .striped(true)
                .spacing([10.0, 2.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Fitting").weak());
                    ui.label(egui::RichText::new("Count").weak());
                    ui.label(egui::RichText::new("Notes").weak());
                    ui.end_row();
                    ui.strong("Corner");
                    ui.monospace(format!("{}", models::STAR_CORNERS));
                    ui.label(format!(
                        "3 sockets, 60° apart; stop {:.1} mm",
                        st.corner_stop
                    ));
                    ui.end_row();
                    ui.strong("Crossing");
                    ui.monospace(format!("{}", models::STAR_CROSSES));
                    ui.label(format!(
                        "4 sockets in a plane, 90°; stop {:.1} mm",
                        st.cross_stop
                    ));
                    ui.end_row();
                });
        });
        card(ui, "Cut list", GREEN, |ui| {
            if st.cut <= 0.0 {
                ui.colored_label(
                    Color32::RED,
                    "The fittings take up more than a pipe's length.",
                );
                return;
            }
            ui.horizontal(|ui| {
                ui.strong(format!("{} pipes", models::STAR_PIPES));
                ui.monospace(self.len(st.cut));
            });
            ui.label(
                egui::RichText::new(format!(
                    "Each: corner to crossing {:.1} mm, less {:.1} (corner) and {:.1} (crossing)",
                    st.half_edge, st.corner_stop, st.cross_stop
                ))
                .weak()
                .small(),
            );
            let stock = self.cfg.stock_ft * MM_PER_FT;
            let pieces: Vec<(String, f64)> = (0..models::STAR_PIPES)
                .map(|_| ("P".to_string(), st.cut))
                .collect();
            let plan = plan_pieces(pieces, stock, self.cfg.kerf_mm);
            ui.label(
                egui::RichText::new(format!(
                    "From {} sticks: {} needed",
                    self.short(stock),
                    plan.sticks.len()
                ))
                .strong(),
            );
            egui::Grid::new("star_sticks")
                .num_columns(3)
                .striped(true)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Sticks").weak());
                    ui.label(egui::RichText::new("Cut from each").weak());
                    ui.label(egui::RichText::new("Left over each").weak());
                    ui.end_row();
                    for (k, s) in plan.grouped() {
                        let parts = self.pieces_text(&s.pieces);
                        ui.monospace(format!("{k} ×"));
                        ui.monospace(parts);
                        ui.monospace(self.short(s.waste));
                        ui.end_row();
                    }
                });
            for (n, l) in &plan.too_long {
                ui.colored_label(
                    Color32::from_rgb(210, 120, 40),
                    format!(
                        "{n} {} is longer than stock: needs a coupling",
                        self.short(*l)
                    ),
                );
            }
        });
    }

    fn star_view_ui(&mut self, ui: &mut egui::Ui) {
        let size = ui.available_size();
        let (response, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
        let rect = response.rect;
        if response.dragged()
            || response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            let d = response.drag_delta();
            self.view_drag(ui, d);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.zoom = (self.zoom * (1.0 + scroll * 0.002)).clamp(0.2, 8.0);
            }
        }
        let dark = ui.visuals().dark_mode;
        painter.rect_filled(
            rect,
            0.0,
            if dark {
                Color32::from_gray(28)
            } else {
                Color32::from_gray(236)
            },
        );
        let edge = self.star_edge_mm();
        let (a, b) = models::star_points(edge);
        let f = |p: [f64; 3]| [p[0] as f32, p[1] as f32, p[2] as f32];
        let h = (edge / 2f64.sqrt() * 3f64.sqrt()) as f32;
        let extent = h * 1.3;
        let cam = Camera {
            centre: rect.center() + Vec2::new(0.0, rect.height() * 0.05) + self.pan,
            scale: rect.width().min(rect.height()) / extent * self.zoom,
            cy: self.yaw.cos(),
            sy: self.yaw.sin(),
            cp: self.pitch.cos(),
            sp: self.pitch.sin(),
            z_mid: h * 0.5,
            extent,
        };
        // floor grid, 1 ft squares
        let grid = floor_grid(h * 0.5 + MM_PER_FT as f32, dark);
        let mut mesh = ViewMesh::default();
        // pipes: half edges
        let mut pipes: Vec<([f32; 3], [f32; 3], usize)> = Vec::new();
        for (t, pts) in [a, b].iter().enumerate() {
            for i in 0..4 {
                for j in i + 1..4 {
                    let p = f(pts[i]);
                    let q = f(pts[j]);
                    let m = [
                        (p[0] + q[0]) / 2.0,
                        (p[1] + q[1]) / 2.0,
                        (p[2] + q[2]) / 2.0,
                    ];
                    pipes.push((p, m, t));
                    pipes.push((m, q, t));
                }
            }
        }
        let od = self.fit().pipe_od as f32;
        let width = (od * cam.scale).max(2.0);
        let cols = [
            Color32::from_rgb(196, 112, 62),
            Color32::from_rgb(70, 130, 210),
        ];
        let wood = self.wood_section(true);
        let star_c = {
            let n = pipes.len().max(1) as f32;
            let s = pipes.iter().fold([0.0f32; 3], |s, (p, q, _)| {
                [
                    s[0] + (p[0] + q[0]) / 2.0,
                    s[1] + (p[1] + q[1]) / 2.0,
                    s[2] + (p[2] + q[2]) / 2.0,
                ]
            });
            [s[0] / n, s[1] / n, s[2] / n]
        };
        for (p, q, t) in &pipes {
            let c = cols[*t];
            let col = [c.r(), c.g(), c.b()];
            if let Some((sx, sy)) = wood {
                // a face toward the outside, square to the line from the star's centre
                let toward = [
                    (p[0] + q[0]) / 2.0 - star_c[0],
                    (p[1] + q[1]) / 2.0 - star_c[1],
                    (p[2] + q[2]) / 2.0 - star_c[2],
                ];
                let least = 2.0 / cam.scale;
                mesh.board(
                    d3(*p),
                    d3(*q),
                    d3(toward),
                    sx.max(least) as f64,
                    sy.max(least) as f64,
                    col,
                );
                continue;
            }
            mesh.pipe(d3(*p), d3(*q), (width / cam.scale / 2.0) as f64, col);
        }
        // fittings: corners and crossings
        let r = ((width * 0.9).max(3.0) / cam.scale) as f64;
        let light = [225u8, 222, 214];
        for p in a.iter().chain(b.iter()) {
            mesh.ball(*p, r, light);
        }
        for (p, q, _) in &pipes {
            // each crossing is the middle of an edge: draw it once per half
            let is_mid = !a.iter().chain(b.iter()).any(|c| {
                let c = f(*c);
                (c[0] - p[0]).abs() + (c[1] - p[1]).abs() + (c[2] - p[2]).abs() < 1.0
            });
            if is_mid {
                // a cross-shaped fitting: a sleeve along each of the two
                // pieces, square to the line from the star's centre
                let d: [f32; 3] = std::array::from_fn(|k| q[k] - p[k]);
                let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
                let end = |s: f64| -> [f64; 3] {
                    std::array::from_fn(|k| p[k] as f64 + s * 2.0 * r * (d[k] / l) as f64)
                };
                if let Some((sx, sy)) = wood {
                    let toward: [f32; 3] = std::array::from_fn(|k| p[k] - star_c[k]);
                    let least = 2.0 / cam.scale;
                    let grow = 0.6 * r;
                    mesh.board(
                        end(-1.0),
                        end(1.0),
                        d3(toward),
                        sx.max(least) as f64 + grow,
                        sy.max(least) as f64 + grow,
                        light,
                    );
                } else {
                    mesh.pipe(end(-1.0), end(1.0), 0.85 * r, light);
                }
            }
        }
        self.frame_picture(ui, &painter, rect, &cam, mesh, grid, Vec::new());
        let text_col = if dark {
            Color32::from_gray(225)
        } else {
            Color32::from_gray(30)
        };
        if self.cfg.show_labels {
            let items = [
                (cols[0], "Tetrahedron pointing up"),
                (cols[1], "Tetrahedron pointing down"),
            ];
            let mut y = rect.top() + 10.0;
            for (c, t) in items {
                let rr = egui::Rect::from_min_size(
                    Pos2::new(rect.left() + 10.0, y + 2.0),
                    Vec2::splat(12.0),
                );
                painter.rect_filled(rr, 2.0, c);
                painter.text(
                    Pos2::new(rect.left() + 28.0, y),
                    Align2::LEFT_TOP,
                    t,
                    FontId::proportional(14.0),
                    text_col,
                );
                y += 18.0;
            }
            painter.text(
                Pos2::new(rect.left() + 10.0, y + 2.0),
                Align2::LEFT_TOP,
                "balls: corners, crosses: crossings",
                FontId::proportional(14.0),
                text_col,
            );
        }
        painter.text(
            rect.left_bottom() + Vec2::new(10.0, -8.0),
            Align2::LEFT_BOTTOM,
            "Drag to turn, right-drag or Shift-drag to move, scroll to zoom",
            FontId::proportional(12.0),
            if dark {
                Color32::from_gray(120)
            } else {
                Color32::from_gray(130)
            },
        );
    }

    /// Printed models: settings and save button (pyramid or star mode).
    fn models_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Small models to print whole, rather than fittings.").weak());
        if self.cfg.dome {
            ui.horizontal(|ui| {
                let (solid, shell) = (self.cfg.dome_model_solid, self.cfg.dome_model_shell);
                if ui.radio(solid && !shell, "Solid (vase mode)").clicked() {
                    self.cfg.dome_model_solid = true;
                    self.cfg.dome_model_shell = false;
                }
                if ui
                    .radio(solid && shell, "Shell")
                    .on_hover_text("Walls of a set thickness and an open bottom, printed normally: for domes whose top is too flat for vase mode.")
                    .clicked()
                {
                    self.cfg.dome_model_solid = true;
                    self.cfg.dome_model_shell = true;
                }
                if ui.radio(!solid, "Frame").clicked() {
                    self.cfg.dome_model_solid = false;
                }
            });
            ui.checkbox(&mut self.cfg.model_preview, "Show in the 3D view")
                .on_hover_text("Solid: the dome drawn with its triangles filled in. The frame is the normal view.");
            egui::Grid::new("dome_model").num_columns(2).show(ui, |ui| {
                if self.cfg.dome_model_solid {
                    ui.label("Floor diameter");
                } else {
                    ui.label(if self.pipe_rect().is_some() {
                        "Floor, outside of bars"
                    } else {
                        "Floor, outside of rods"
                    });
                }
                ui.horizontal(|ui| mm_drag(ui, &mut self.cfg.model_dome_mm, 10.0, 2000.0));
                ui.end_row();
                if self.cfg.dome_model_solid && self.cfg.dome_model_shell {
                    ui.label("Wall thickness")
                        .on_hover_text("Square to the faces. Round the top, where faces are flatter than 30°, the inside rises at 30° instead, so the top is a little thicker and has no flat ceiling inside.");
                    ui.horizontal(|ui| mm_drag(ui, &mut self.cfg.model_wall, 0.4, 20.0));
                    ui.end_row();
                }
                if !self.cfg.dome_model_solid {
                    self.model_rod_ui(ui);
                }
            });
            ui.label(
                egui::RichText::new(format!(
                    "Uses the dome above: {}V {}{}.",
                    self.cfg.dome_freq,
                    self.cfg.dome_portion.label(),
                    if self.cfg.dome_freq == 3 && self.cfg.dome_level {
                        ", base levelled"
                    } else {
                        ""
                    }
                ))
                .weak()
                .small(),
            );
        } else if self.cfg.star {
            ui.label("Star tetrahedron frame");
            egui::Grid::new("star_model").num_columns(2).show(ui, |ui| {
                ui.label("Edge of each tetrahedron");
                ui.horizontal(|ui| mm_drag(ui, &mut self.cfg.model_star_mm, 5.0, 1000.0));
                ui.end_row();
                self.model_rod_ui(ui);
            });
            ui.label(
                egui::RichText::new(
                    "Prints with a face of its cube on the bed: two pieces cross flat on the bed.",
                )
                .weak()
                .small(),
            );
        } else {
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut self.cfg.model_kind,
                    ModelKind::Solid,
                    "Solid (vase mode)",
                );
                ui.radio_value(&mut self.cfg.model_kind, ModelKind::Shell, "Shell")
                    .on_hover_text(
                        "Walls of a set thickness and an open bottom, printed normally.",
                    );
                ui.radio_value(&mut self.cfg.model_kind, ModelKind::Frame, "Frame");
                ui.radio_value(&mut self.cfg.model_kind, ModelKind::Double, "Double frame");
            });
            ui.checkbox(&mut self.cfg.model_preview, "Show in the 3D view")
                .on_hover_text("Solid: the pyramid drawn as a solid. Double frame: the inner pyramid added. Shown at the pyramid's size, in its proportions.");
            egui::Grid::new("pyr_model").num_columns(2).show(ui, |ui| {
                match self.cfg.model_kind {
                    ModelKind::Solid | ModelKind::Shell => {
                        ui.label("Base side");
                        ui.horizontal(|ui| mm_drag(ui, &mut self.cfg.model_solid_mm, 5.0, 2000.0));
                        ui.end_row();
                        if self.cfg.model_kind == ModelKind::Shell {
                            ui.label("Wall thickness")
                                .on_hover_text("Square to the faces.");
                            ui.horizontal(|ui| mm_drag(ui, &mut self.cfg.model_wall, 0.4, 20.0));
                            ui.end_row();
                        }
                    }
                    ModelKind::Frame | ModelKind::Double => {
                        ui.label(if self.pipe_rect().is_some() {
                            "Base, outside of bars"
                        } else {
                            "Base, outside of rods"
                        });
                        ui.horizontal(|ui| mm_drag(ui, &mut self.cfg.model_frame_mm, 5.0, 2000.0));
                        ui.end_row();
                        self.model_rod_ui(ui);
                    }
                }
                if self.cfg.model_kind == ModelKind::Double {
                    ui.label("Inner pyramid edge angle")
                        .on_hover_text("The second pyramid shares the base corners. 38.15° (90 - 51.854) is the one in the 2\" double pyramid.");
                    ui.horizontal(|ui| {
                        drag(ui, &mut self.cfg.model_inner, 0.1, 5.0, 85.0, "°");
                        egui::ComboBox::from_id_salt("inner_presets")
                            .width(70.0)
                            .selected_text("Set…")
                            .show_ui(ui, |ui| {
                                let e = self.shape().edge_angle;
                                for (label, v) in [
                                    (format!("38.15° (90 - 51.854)"), 38.146),
                                    (format!("{:.2}° (90 - outer)", 90.0 - e), 90.0 - e),
                                    ("45°".to_string(), 45.0),
                                    ("51.85° (Egyptian edge)".to_string(), 51.854),
                                    ("half the outer height".to_string(), (e.to_radians().tan() / 2.0).atan().to_degrees()),
                                ] {
                                    if ui.selectable_label(false, label).clicked() {
                                        self.cfg.model_inner = v;
                                    }
                                }
                            });
                    });
                    ui.end_row();
                }
            });
            let s = self.shape();
            ui.label(
                egui::RichText::new(format!(
                    "Uses the pyramid above: {} sides, edge angle {:.2}°.",
                    s.sides, s.edge_angle
                ))
                .weak()
                .small(),
            );
        }
        let label = if cfg!(target_arch = "wasm32") {
            "Download model STL"
        } else {
            "Save model .scad to folder…"
        };
        if ui.button(label).clicked() {
            self.exporting_model = true;
            self.export_scad();
            self.exporting_model = false;
        }
    }

    /// The bars of a printed frame when the frame is of square or
    /// rectangular wood: its proportions, the rod size being the wide side,
    /// turned the way the wood is set to lie.
    fn model_wood(&self) -> Option<models::Wood> {
        let (a, b) = self.pipe_rect()?;
        let wide = self.cfg.model_rod_mm;
        Some(models::Wood {
            wide,
            narrow: wide * a.min(b) / a.max(b).max(1e-6),
            base_flat: !self.cfg.rect_on_edge,
            slope_flat: self.strut_flat(),
        })
    }

    /// The row for a frame model's rod size.
    fn model_rod_ui(&mut self, ui: &mut egui::Ui) {
        let wood = self.model_wood();
        match &wood {
            Some(w) if w.wide - w.narrow > 1e-6 => {
                ui.label("Bar, wide side")
                    .on_hover_text("The bars have the proportions of the wood chosen above, and lie the way it is set to.");
            }
            Some(_) => {
                ui.label("Bar width");
            }
            None => {
                ui.label("Rod diameter");
            }
        }
        ui.horizontal(|ui| {
            mm_drag(ui, &mut self.cfg.model_rod_mm, 0.4, 20.0);
            if let Some(w) = wood.filter(|w| w.wide - w.narrow > 1e-6) {
                ui.label(egui::RichText::new(format!("× {:.2} mm", w.narrow)).weak());
            }
        });
        ui.end_row();
    }

    fn model_files(&mut self) -> Vec<(String, String)> {
        if self.cfg.dome {
            let Some((d, _)) = self.dome_data() else {
                return Vec::new();
            };
            let b = self.cfg.model_dome_mm;
            let tag = format!("{}V_{}", d.freq, d.portion.key().replace('/', "-"));
            return vec![if self.cfg.dome_model_solid && self.cfg.dome_model_shell {
                let w = self.cfg.model_wall;
                (
                    format!("dome_shell_{tag}_{b:.0}mm_{w:.1}wall.scad"),
                    models::dome_shell_scad(&d, b, w),
                )
            } else if self.cfg.dome_model_solid {
                (
                    format!("dome_solid_{tag}_{b:.0}mm.scad"),
                    models::dome_solid_scad(&d, b),
                )
            } else {
                (
                    format!("dome_frame_{tag}_{b:.0}mm.scad"),
                    match self.model_wood() {
                        Some(w) => models::bars_scad(&models::bars_dome(&d, b, &w), &w),
                        None => models::dome_frame_scad(&d, b, self.cfg.model_rod_mm),
                    },
                )
            }];
        }
        if self.cfg.star {
            let e = self.cfg.model_star_mm;
            return vec![(
                format!("star_frame_{e:.0}mm.scad"),
                match self.model_wood() {
                    Some(w) => models::bars_scad(&models::bars_star(e, &w), &w),
                    None => models::frame_star_scad(e, self.cfg.model_rod_mm),
                },
            )];
        }
        let s = self.shape();
        let (n, ea) = (s.sides, s.edge_angle);
        match self.cfg.model_kind {
            ModelKind::Solid => {
                let b = self.cfg.model_solid_mm;
                vec![(
                    format!("pyramid_solid_{b:.0}mm_{ea:.2}deg_{n}sided.scad"),
                    models::solid_pyramid_scad(n, b, ea),
                )]
            }
            ModelKind::Shell => {
                let (b, w) = (self.cfg.model_solid_mm, self.cfg.model_wall);
                vec![(
                    format!("pyramid_shell_{b:.0}mm_{ea:.2}deg_{n}sided_{w:.1}wall.scad"),
                    models::shell_pyramid_scad(n, b, ea, w),
                )]
            }
            ModelKind::Frame | ModelKind::Double => {
                let b = self.cfg.model_frame_mm;
                let double = self.cfg.model_kind == ModelKind::Double;
                let kind = if double { "double" } else { "frame" };
                let inner = if double { self.cfg.model_inner } else { 0.0 };
                vec![(
                    format!("pyramid_{kind}_{b:.0}mm_{ea:.2}deg_{n}sided.scad"),
                    match self.model_wood() {
                        Some(w) => {
                            models::bars_scad(&models::bars_pyramid(n, b, &w, ea, inner), &w)
                        }
                        None => models::frame_pyramid_scad(n, b, self.cfg.model_rod_mm, ea, inner),
                    },
                )]
            }
        }
    }
}

// ------------------------------------------------------------------ printed parts: viewer and STL

impl App {
    /// The printed fittings for the current mode, as solids.
    fn parts_list(&mut self) -> Vec<pyrajoint::parts::Part> {
        let p = self.fitting_params();
        use pyrajoint::parts;
        let name = self.pipe_name();
        if self.cfg.star {
            let st = self.star_data();
            parts::star_parts(&st, &name, &p)
        } else if self.cfg.dome {
            match self.dome_data() {
                Some((d, stops)) => parts::dome_parts(&d, &name, &p, &stops),
                None => Vec::new(),
            }
        } else {
            parts::pyramid_parts(&self.shape(), &name, &p)
        }
    }

    /// The printed model (Advanced > Printed models) as a part.
    fn model_part(&mut self) -> Option<pyrajoint::parts::Part> {
        use pyrajoint::parts;
        let rod = self.cfg.model_rod_mm;
        if self.cfg.dome {
            let (d, _) = self.dome_data()?;
            let b = self.cfg.model_dome_mm;
            let tag = format!("{}V_{}", d.freq, d.portion.key().replace('/', "-"));
            if self.cfg.dome_model_solid && self.cfg.dome_model_shell {
                let w = self.cfg.model_wall;
                return Some(parts::solid_part(
                    format!("dome_shell_{tag}_{b:.0}mm_{w:.1}wall"),
                    parts::shell_dome(&d, b, w),
                ));
            }
            return Some(if self.cfg.dome_model_solid {
                parts::mesh_part(
                    format!("dome_solid_{tag}_{b:.0}mm"),
                    parts::solid_dome(&d, b),
                )
            } else {
                parts::solid_part(
                    format!("dome_frame_{tag}_{b:.0}mm"),
                    match self.model_wood() {
                        Some(w) => parts::frame_bars(&models::bars_dome(&d, b, &w)),
                        None => parts::frame_dome(&d, b, rod),
                    },
                )
            });
        }
        if self.cfg.star {
            let e = self.cfg.model_star_mm;
            return Some(parts::solid_part(
                format!("star_frame_{e:.0}mm"),
                match self.model_wood() {
                    Some(w) => parts::frame_bars(&models::bars_star(e, &w)),
                    None => parts::frame_star(e, rod),
                },
            ));
        }
        let s = self.shape();
        let (n, ea) = (s.sides, s.edge_angle);
        Some(match self.cfg.model_kind {
            ModelKind::Solid => {
                let b = self.cfg.model_solid_mm;
                parts::mesh_part(
                    format!("pyramid_solid_{b:.0}mm_{ea:.2}deg_{n}sided"),
                    parts::solid_pyramid(n, b, ea),
                )
            }
            ModelKind::Shell => {
                let (b, w) = (self.cfg.model_solid_mm, self.cfg.model_wall);
                parts::solid_part(
                    format!("pyramid_shell_{b:.0}mm_{ea:.2}deg_{n}sided_{w:.1}wall"),
                    parts::shell_pyramid(n, b, ea, w),
                )
            }
            ModelKind::Frame | ModelKind::Double => {
                let b = self.cfg.model_frame_mm;
                let double = self.cfg.model_kind == ModelKind::Double;
                let kind = if double { "double" } else { "frame" };
                let inner = if double { self.cfg.model_inner } else { 0.0 };
                parts::solid_part(
                    format!("pyramid_{kind}_{b:.0}mm_{ea:.2}deg_{n}sided"),
                    match self.model_wood() {
                        Some(w) => parts::frame_bars(&models::bars_pyramid(n, b, &w, ea, inner)),
                        None => parts::frame_pyramid(n, b, rod, ea, inner),
                    },
                )
            }
        })
    }

    /// Names of the 3D view's tabs after "Frame".
    fn view_tabs(&mut self) -> Vec<String> {
        let mut v: Vec<String> = if self.cfg.star {
            vec!["Corner".into(), "Crossing".into(), "Fit rings".into()]
        } else if self.cfg.dome {
            match self.dome_data() {
                Some((d, _)) => d
                    .hub_types
                    .iter()
                    .map(|h| format!("Hub {}", h.name))
                    .collect(),
                None => Vec::new(),
            }
        } else {
            vec!["Corner".into(), "Top".into(), "Fit rings".into()]
        };
        // (wood has fit-test sockets, as .scad only)
        if self.pipe_rect().is_some() {
            v.retain(|t| t != "Fit rings");
        }
        v.push("Printed model".into());
        v
    }

    /// Web: show what the page's OpenSCAD is doing (it runs on its own,
    /// outside this program, and reports in window.pyrajointStatus).
    fn stl_step(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(s) = web_status() {
                if s != self.save_msg {
                    self.save_msg = s.clone();
                }
                if s.ends_with('…') {
                    ctx.request_repaint_after(std::time::Duration::from_millis(300));
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = ctx;
        }
    }

    /// The part on tab i of the 3D view (`model`: the last tab, the printed
    /// model).
    fn nth_part(&mut self, i: usize, model: bool) -> Option<parts::Part> {
        if model {
            self.model_part()
        } else {
            self.parts_list().into_iter().nth(i)
        }
    }

    /// The 3D view of one printed part, as it sits on the print bed.
    fn part_view_ui(&mut self, ui: &mut egui::Ui, i: usize) {
        let tabs = self.view_tabs();
        // only what changes the parts (not the pyramid's size, say)
        let sh = self.shape();
        let c = &self.cfg;
        let key = format!(
            "{i}|{:?}|{:.5}|{}|{}|{}|{}|{}|{}|{}|{:?}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.fitting_params(),
            sh.edge_angle,
            sh.sides,
            c.star,
            c.dome,
            c.dome_freq,
            c.dome_portion.key(),
            c.dome_level,
            c.dome_mixed_stops,
            c.model_kind,
            c.model_solid_mm,
            c.model_frame_mm,
            c.model_inner,
            c.model_star_mm,
            c.model_rod_mm,
            c.dome_model_solid,
            c.model_dome_mm,
            c.dome_model_shell,
            c.model_wall
        );
        // web: OpenSCAD makes the shape from the .scad file, which any
        // setting may change
        #[cfg(target_arch = "wasm32")]
        let key = format!("{key}|{}", c.to_text());
        if self.view_part.key != key && !self.view_part.recall(&key, (i, c.star, c.dome)) {
            // a changed size keeps the old picture until the new one is
            // ready; another part doesn't
            let which = (i, self.cfg.star, self.cfg.dome);
            if self.view_part.which != which {
                self.view_part.which = which;
                self.view_part.show(Arc::default());
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let part = self.nth_part(i, i + 1 == tabs.len());
                self.view_part.start(key, part, ui.ctx());
            }
            #[cfg(target_arch = "wasm32")]
            {
                let files = if i + 1 == tabs.len() {
                    self.model_files()
                } else {
                    self.scad_files().into_iter().skip(i).collect()
                };
                let text = web_files(files).into_iter().next().map(|f| f.1);
                self.view_part.start_scad(key, text, ui.ctx());
            }
        }
        self.view_part.collect(ui.ctx());
        #[cfg(target_arch = "wasm32")]
        if let Some(why) = self.view_part.failed.take() {
            // no OpenSCAD: our own mesh of the same part
            let part = self.nth_part(i, i + 1 == tabs.len());
            let key = self.view_part.key.clone();
            self.view_part.start(key, part, ui.ctx());
            self.view_part.note = Some(why);
        }
        let size = ui.available_size();
        let (response, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
        let rect = response.rect;
        if response.dragged()
            || response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            let d = response.drag_delta();
            self.view_drag(ui, d);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.zoom = (self.zoom * (1.0 + scroll * 0.002)).clamp(0.2, 8.0);
            }
        }
        let dark = ui.visuals().dark_mode;
        painter.rect_filled(
            rect,
            0.0,
            if dark {
                Color32::from_gray(28)
            } else {
                Color32::from_gray(236)
            },
        );
        let (lo, hi) = self.view_part.mesh.bounds();
        if self.view_part.mesh.tris.is_empty() {
            if self.view_part.busy() {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    self.view_part.busy_text(),
                    FontId::proportional(16.0),
                    Color32::from_gray(130),
                );
            }
            return;
        }
        let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]) * 1.4;
        let (ppp, w, h) = picture_size(ui, rect);
        let scene = Scene {
            width: w,
            height: h,
            samples: 1,
            centre: [
                w as f32 / 2.0 + self.pan.x * ppp,
                h as f32 / 2.0 + self.pan.y * ppp,
            ],
            scale: rect.width().min(rect.height()) / extent * self.zoom * ppp,
            yaw: self.yaw,
            pitch: self.pitch,
            target: [
                (lo[0] + hi[0]) / 2.0,
                (lo[1] + hi[1]) / 2.0,
                (lo[2] + hi[2]) / 2.0,
            ],
            line: ppp,
            background: if dark { [28; 3] } else { [236; 3] },
            colour: self.view_colour(),
            bed: Some(Grid {
                at: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0],
                half: extent * 0.5,
                square: 10.0,
                colour: if dark { [55; 3] } else { [205; 3] },
            }),
            lines: Vec::new(),
        };
        self.view_part.paint(ui, &painter, rect, scene);
        let text_col = if dark {
            Color32::from_gray(200)
        } else {
            Color32::from_gray(60)
        };
        let mut what = tabs.get(i).cloned().unwrap_or_default();
        // (on the web, OpenSCAD shows the design as it is)
        let own = !cfg!(target_arch = "wasm32") || self.view_part.note.is_some();
        if own && !self.cfg.fit_simple && !self.cfg.dome && i + 1 < tabs.len() {
            what += " (simple build; your .scad files use the older design)";
        }
        painter.text(
            rect.left_top() + Vec2::new(10.0, 10.0),
            Align2::LEFT_TOP,
            format!(
                "{what}: as it sits on the print bed, {:.0} × {:.0} × {:.0} mm{}",
                hi[0] - lo[0],
                hi[1] - lo[1],
                hi[2] - lo[2],
                if self.view_part.busy() {
                    format!("  ({})", self.view_part.busy_text())
                } else {
                    String::new()
                }
            ),
            FontId::proportional(14.0),
            text_col,
        );
        if let Some(why) = &self.view_part.note {
            painter.text(
                rect.left_top() + Vec2::new(10.0, 30.0),
                Align2::LEFT_TOP,
                format!("Quick preview, not from OpenSCAD: {why}"),
                FontId::proportional(12.0),
                Color32::from_gray(130),
            );
        }
        painter.text(
            rect.left_bottom() + Vec2::new(10.0, -8.0),
            Align2::LEFT_BOTTOM,
            "Drag: turn · right-drag or Shift-drag: move · scroll: zoom",
            FontId::proportional(12.0),
            if dark {
                Color32::from_gray(120)
            } else {
                Color32::from_gray(130)
            },
        );
    }
}

/// Web: .scad files as the page's OpenSCAD can take them: it has no fonts.
#[cfg(target_arch = "wasm32")]
fn web_files(files: Vec<(String, String)>) -> Vec<(String, String)> {
    files
        .into_iter()
        .map(|(n, t)| (n, t.replace("use_font = true;", "use_font = false;")))
        .collect()
}

/// Web: the time, in milliseconds.
#[cfg(target_arch = "wasm32")]
fn web_ms() -> f64 {
    js_sys::Date::now()
}

/// What to say while OpenSCAD works: the seconds so far or, if this tab's part
/// was made before, about how far along that makes it.
#[cfg(target_arch = "wasm32")]
fn wait_text(loading: bool, ms: f64, last: Option<f64>) -> String {
    match last {
        _ if loading => format!("Loading OpenSCAD… {:.0} s", (ms / 1000.0).floor()),
        // never says it is done before it is
        Some(l) if ms < l => format!("Drawing… about {:.0} %", (100.0 * ms / l).min(95.0)),
        Some(_) => format!("Drawing… almost done, {:.0} s", (ms / 1000.0).floor()),
        None => format!("Drawing… {:.0} s", (ms / 1000.0).floor()),
    }
}

/// The part shown in the 3D view: made away from the window's own thread
/// and drawn again only when something moves.
#[derive(Default)]
struct PartView {
    /// What it shows: everything it depends on, and which part it is.
    key: String,
    which: (usize, bool, bool),
    mesh: Arc<ViewMesh>,
    /// Finished meshes, the last used at the end, so that going back to a
    /// fitting shows it at once.
    kept: Vec<(String, Arc<ViewMesh>)>,
    /// Turned false to stop work on a part no longer shown.
    wanted: Arc<AtomicBool>,
    #[cfg(not(target_arch = "wasm32"))]
    coming: Option<std::sync::mpsc::Receiver<ViewMesh>>,
    /// Web: the shape still being made, by OpenSCAD in the background or, if
    /// it can't be had, by us for a moment in every frame (no threads here).
    #[cfg(target_arch = "wasm32")]
    coming: Option<WebWork>,
    /// Web: why OpenSCAD couldn't make the part just asked for.
    #[cfg(target_arch = "wasm32")]
    failed: Option<String>,
    /// Web: when OpenSCAD was asked for the part, and how long it took for
    /// each tab's part before (ms). It doesn't say how far along it is.
    #[cfg(target_arch = "wasm32")]
    asked: f64,
    #[cfg(target_arch = "wasm32")]
    took: std::collections::HashMap<(usize, bool, bool), f64>,
    /// Why the part shown is our own mesh instead of OpenSCAD's (web).
    note: Option<String>,
    /// Counts the meshes, so a new one is drawn.
    version: u32,
    drawn: Option<(String, egui::TextureHandle)>,
    /// The view as last seen, and when it last changed.
    seen: (String, f64),
}

impl PartView {
    fn busy(&self) -> bool {
        self.coming.is_some()
    }

    fn busy_text(&self) -> String {
        #[cfg(target_arch = "wasm32")]
        match &self.coming {
            Some(WebWork::Scad(_, loading)) => {
                let ms = web_ms() - self.asked;
                let last = self.took.get(&self.which).copied();
                return wait_text(*loading, ms, last);
            }
            Some(WebWork::Own(job)) => return format!("Drawing… {:.0} %", 100.0 * job.progress()),
            _ => {}
        }
        "Drawing…".to_string()
    }

    fn start(&mut self, key: String, part: Option<parts::Part>, ctx: &egui::Context) {
        self.wanted.store(false, Ordering::Relaxed);
        self.wanted = Arc::new(AtomicBool::new(true));
        self.key = key;
        self.coming = None;
        let Some(part) = part else {
            self.show(Arc::default());
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (tx, rx) = std::sync::mpsc::channel();
            let (wanted, ctx) = (self.wanted.clone(), ctx.clone());
            std::thread::spawn(move || {
                if let Some(m) = part.view_job(8, wanted).run() {
                    let _ = tx.send(m);
                    ctx.request_repaint();
                }
            });
            self.coming = Some(rx);
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.coming = Some(WebWork::Own(part.view_job(8, self.wanted.clone())));
            ctx.request_repaint();
        }
    }

    /// Web: show OpenSCAD's STL of a .scad file.
    #[cfg(target_arch = "wasm32")]
    fn start_scad(&mut self, key: String, text: Option<String>, ctx: &egui::Context) {
        self.wanted.store(false, Ordering::Relaxed);
        self.key = key;
        self.failed = None;
        self.asked = web_ms();
        self.coming = text.map(|t| WebWork::Scad(t, false));
        if self.coming.is_none() {
            self.show(Arc::default());
        }
        ctx.request_repaint();
    }

    fn show(&mut self, m: Arc<ViewMesh>) {
        self.mesh = m;
        self.version += 1;
    }

    /// A finished mesh: show it, and keep it for later.
    fn finished(&mut self, m: ViewMesh) {
        let m = Arc::new(m);
        self.show(m.clone());
        self.kept.push((self.key.clone(), m));
        let room = if cfg!(target_arch = "wasm32") {
            100_000_000
        } else {
            300_000_000
        };
        while self.kept.len() > 1 && self.kept.iter().map(|k| k.1.bytes()).sum::<usize>() > room {
            self.kept.remove(0);
        }
    }

    /// Show a mesh made earlier, if it is still kept.
    fn recall(&mut self, key: &str, which: (usize, bool, bool)) -> bool {
        let Some(i) = self.kept.iter().position(|k| k.0 == key) else {
            return false;
        };
        let k = self.kept.remove(i);
        self.wanted.store(false, Ordering::Relaxed);
        self.coming = None;
        self.key = key.to_string();
        self.which = which;
        self.show(k.1.clone());
        self.kept.push(k);
        true
    }

    /// Draw it into rect.
    fn paint(&mut self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect, scene: Scene) {
        if let Some(tex) = self.picture(ui.ctx(), scene) {
            painter.image(
                tex,
                rect,
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }

    /// Take over whatever is ready.
    fn collect(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            use std::sync::mpsc::TryRecvError;
            loop {
                match self.coming.as_ref().map(|rx| rx.try_recv()) {
                    Some(Ok(m)) => self.finished(m),
                    Some(Err(TryRecvError::Disconnected)) => self.coming = None,
                    Some(Err(TryRecvError::Empty)) => {
                        ctx.request_repaint_after(std::time::Duration::from_millis(100));
                        break;
                    }
                    None => break,
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            match self.coming.as_mut() {
                Some(WebWork::Scad(text, loading)) => match web_part(text) {
                    WebPart::Wait(l) => {
                        *loading = l;
                        ctx.request_repaint_after(std::time::Duration::from_millis(50));
                    }
                    WebPart::Ready(bytes) => {
                        // (not the first, which waits for OpenSCAD to load,
                        // nor one the page had ready)
                        let ms = web_ms() - self.asked;
                        if !*loading && ms > 200.0 {
                            self.took.insert(self.which, ms);
                        }
                        self.coming = None;
                        match ViewMesh::from_stl(&bytes) {
                            Some(m) => {
                                self.note = None;
                                self.finished(m);
                            }
                            None => self.failed = Some("its STL file can't be read".into()),
                        }
                    }
                    WebPart::Failed(why) => {
                        self.coming = None;
                        self.failed = Some(why);
                    }
                },
                Some(WebWork::Own(_)) => {
                    let begin = web_ms();
                    while let Some(WebWork::Own(job)) = self.coming.as_mut() {
                        if let Some(m) = job.step() {
                            self.coming = None;
                            self.finished(m);
                        }
                        if web_ms() - begin > 30.0 {
                            ctx.request_repaint();
                            break;
                        }
                    }
                }
                None => {}
            }
        }
    }

    /// The picture for this view, made anew if anything has changed.
    fn picture(&mut self, ctx: &egui::Context, mut sc: Scene) -> Option<egui::TextureId> {
        let now = ctx.input(|i| i.time);
        let what = format!("{}|{sc:?}", self.version);
        if self.seen.0 != what {
            self.seen = (what.clone(), now);
        }
        let still = now - self.seen.1 > 0.15;
        if still {
            sc.samples = if sc.width * sc.height > 3_000_000 {
                2
            } else {
                3
            };
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(170));
        }
        let what = format!("{what}|{}", sc.samples);
        if self.drawn.as_ref().map_or(true, |d| d.0 != what) {
            let img = egui::ColorImage::from_rgba_unmultiplied(
                [sc.width, sc.height],
                &viewer::render(&self.mesh, &sc),
            );
            let opt = egui::TextureOptions::LINEAR;
            match &mut self.drawn {
                Some((k, t)) => {
                    t.set(img, opt);
                    *k = what;
                }
                None => self.drawn = Some((what, ctx.load_texture("part", img, opt))),
            }
        }
        self.drawn.as_ref().map(|d| d.1.id())
    }
}

// ------------------------------------------------------------------ wrap templates

impl App {
    fn templates_ui(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        let wood = self.pipe_rect().is_some();
        ui.label(egui::RichText::new("Cutting templates (no fittings)").strong())
            .on_hover_text(if wood {
                "For wood joined without fittings (glued, screwed or plated): print, fold round each end, mark the straight line on every face and saw. The cut list also gives mitre-saw settings. Pieces are mitred on the plane halfway between them; on the star, half pieces butt square against the piece running through."
            } else {
                "For pipe that is soldered or welded together: print, wrap round each pipe end, mark along the line and cut. Where pipes meet they are mitred on the plane halfway between them; on the star, half pipes are cut in a saddle round the pipe running through the crossing."
            });
        egui::Grid::new("tpl").num_columns(2).show(ui, |ui| {
            ui.label("Paper thickness")
                .on_hover_text("Paper wrapped round a pipe lies a little outside it, so the pattern is drawn round the middle of the paper: π × (pipe OD + paper). Copy paper is about 0.1 mm.");
            drag(ui, &mut self.cfg.tpl_paper, 0.01, 0.0, 1.0, " mm");
            ui.end_row();
            ui.label("Printer scale")
                .on_hover_text("Each page has a 100 mm check bar. If it prints 99 mm, set 101 %.");
            drag(ui, &mut self.cfg.tpl_scale, 0.1, 90.0, 110.0, " %");
            ui.end_row();
            if self.cfg.star && !wood {
                ui.label("Pipe wall")
                    .on_hover_text("Saddle cuts fit the inside of the wall, the usual fit for welding. 0 = fit the outside.");
                drag(ui, &mut self.cfg.tpl_wall, 0.05, 0.0, 10.0, " mm");
                ui.end_row();
            }
            ui.label("Paper");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.cfg.tpl_a4, false, "Letter");
                ui.selectable_value(&mut self.cfg.tpl_a4, true, "A4");
            });
            ui.end_row();
        });
        let label = if cfg!(target_arch = "wasm32") {
            "Download cutting templates (PDF)"
        } else {
            "Save cutting templates (PDF)…"
        };
        if ui.button(label).clicked() {
            self.save_templates();
        }
    }

    fn templates_pdf(&mut self) -> (String, Vec<u8>) {
        use pyrajoint::templates;
        let od = self.fit().pipe_od;
        let opts = templates::TemplateOpts {
            od,
            wall: self.cfg.tpl_wall,
            paper: self.cfg.tpl_paper,
            scale_pct: self.cfg.tpl_scale,
            letter: !self.cfg.tpl_a4,
            // square or rectangular wood, lying as the fittings hold it
            rect: self.pipe_rect(),
            base_flat: !self.cfg.rect_on_edge,
            slope_flat: self.strut_flat(),
        };
        let pipe = self.pipe_name();
        let short = pipe.split(" (").next().unwrap_or(&pipe).to_string();
        let (title, kinds, file) = if self.cfg.star {
            let e = self.star_edge_mm();
            (
                format!("Star tetrahedron, {} edges, {short}", self.short(e)),
                templates::star(e, od, opts.wood(true)),
                format!("cutting_templates_star_{}.pdf", scad::slug(&short)),
            )
        } else {
            let s = self.shape();
            (
                format!(
                    "{}-sided pyramid, {} base, edge angle {:.2}°, {short}",
                    s.sides,
                    self.short(s.base),
                    s.edge_angle
                ),
                templates::pyramid(&s),
                format!(
                    "cutting_templates_{:.2}deg_{}.pdf",
                    s.edge_angle,
                    scad::slug(&short)
                ),
            )
        };
        let fmt = |v: f64| self.len(v);
        let bytes = templates::pdf(&title, &kinds, &opts, &fmt);
        (file, bytes)
    }

    fn save_templates(&mut self) {
        let (file, bytes) = self.templates_pdf();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut dlg = rfd::FileDialog::new()
                .set_title("Save cutting templates")
                .add_filter("PDF", &["pdf"])
                .set_file_name(&file);
            if let Some(d) = &self.save_dir {
                dlg = dlg.set_directory(d);
            }
            if let Some(p) = dlg.save_file() {
                self.save_msg = match std::fs::write(&p, &bytes) {
                    Ok(()) => format!("Saved {}", p.display()),
                    Err(e) => format!("Couldn't save {}: {e}", p.display()),
                };
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.save_msg = match download_bytes(&file, &bytes, "application/pdf") {
                Ok(()) => format!("Downloaded {file}"),
                Err(e) => format!("Download failed: {e}"),
            };
        }
    }
}

// ------------------------------------------------------------------ stock lengths

/// The usual stock lengths (label, mm) for the selected pipe type.
fn stock_options(c: &Setup) -> Vec<(&'static str, f64)> {
    let ft = |f: f64| f * MM_PER_FT;
    let m = |v: f64| v * 1000.0;
    let inch = |v: f64| v * MM_PER_IN;
    if !c.custom_pipe {
        match PIPES[c.pipe_idx].group {
            "PVC Sch 40 (US)" => return vec![("10 ft", ft(10.0)), ("20 ft", ft(20.0))],
            "EMT conduit (US)" => return vec![("10 ft", ft(10.0))],
            "Copper (US)" => {
                return vec![
                    ("10 ft", ft(10.0)),
                    ("20 ft", ft(20.0)),
                    ("5 ft", ft(5.0)),
                    ("2 ft", ft(2.0)),
                ]
            }
            "PVC (metric)" => return vec![("3 m", m(3.0)), ("4 m", m(4.0)), ("6 m", m(6.0))],
            "Copper (metric)" => return vec![("3 m", m(3.0)), ("5 m", m(5.0)), ("2 m", m(2.0))],
            "Steel conduit (metric)" => return vec![("3 m", m(3.0))],
            "Wood rectangle (US)" => {
                return vec![
                    ("8 ft", ft(8.0)),
                    ("10 ft", ft(10.0)),
                    ("36\"", inch(36.0)),
                    ("48\"", inch(48.0)),
                ]
            }
            "Wood rectangle (metric)" => {
                return vec![
                    ("2.4 m", m(2.4)),
                    ("3 m", m(3.0)),
                    ("1 m", m(1.0)),
                    ("2 m", m(2.0)),
                ]
            }
            "Wood dowel (metric)" => {
                return vec![
                    ("1 m", m(1.0)),
                    ("2 m", m(2.0)),
                    ("1.2 m", m(1.2)),
                    ("2.4 m", m(2.4)),
                ]
            }
            "Wood dowel (US)" => {
                return vec![
                    ("36\"", inch(36.0)),
                    ("48\"", inch(48.0)),
                    ("72\"", inch(72.0)),
                ]
            }
            _ => {}
        }
    }
    let mat = if c.custom_pipe {
        c.custom_material
    } else {
        PIPES[c.pipe_idx].material
    };
    match mat {
        Material::Wood => vec![
            ("36\"", inch(36.0)),
            ("48\"", inch(48.0)),
            ("72\"", inch(72.0)),
        ],
        Material::Steel => vec![("10 ft", ft(10.0)), ("3 m", m(3.0))],
        _ => vec![
            ("10 ft", ft(10.0)),
            ("20 ft", ft(20.0)),
            ("3 m", m(3.0)),
            ("6 m", m(6.0)),
        ],
    }
}

impl App {
    fn stock_ui(&mut self, ui: &mut egui::Ui) {
        let opts = stock_options(&self.cfg);
        let cur_mm = self.cfg.stock_ft * MM_PER_FT;
        let found = opts.iter().find(|(_, mm)| (mm - cur_mm).abs() < 0.5);
        // a new pipe type: move to its usual length unless typed in
        if !self.cfg.stock_custom && found.is_none() {
            if let Some((_, mm)) = opts.first() {
                self.cfg.stock_ft = mm / MM_PER_FT;
            }
        }
        let cur_mm = self.cfg.stock_ft * MM_PER_FT;
        let shown = if self.cfg.stock_custom {
            "Custom length".to_string()
        } else {
            opts.iter()
                .find(|(_, mm)| (mm - cur_mm).abs() < 0.5)
                .map(|(l, _)| l.to_string())
                .unwrap_or_else(|| self.short(cur_mm))
        };
        egui::Grid::new("stock_pick").num_columns(2).show(ui, |ui| {
            ui.label("Stock")
                .on_hover_text("The length the pipe is sold in. The cut list plans the pieces onto sticks this long.");
            egui::ComboBox::from_id_salt("stock_len")
                .width(190.0)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (label, mm) in &opts {
                        let on = !self.cfg.stock_custom && (mm - cur_mm).abs() < 0.5;
                        if ui.selectable_label(on, *label).clicked() {
                            self.cfg.stock_ft = mm / MM_PER_FT;
                            self.cfg.stock_custom = false;
                        }
                    }
                    ui.separator();
                    if ui
                        .selectable_label(self.cfg.stock_custom, "Custom length…")
                        .clicked()
                    {
                        self.cfg.stock_custom = true;
                    }
                });
            ui.end_row();
            if self.cfg.stock_custom {
                ui.label("");
                ui.horizontal(|ui| {
                    if self.cfg.metric {
                        let mut v = self.cfg.stock_ft * MM_PER_FT / 1000.0;
                        drag(ui, &mut v, 0.01, 0.3, 12.0, " m");
                        self.cfg.stock_ft = v * 1000.0 / MM_PER_FT;
                    } else {
                        let mut v = self.cfg.stock_ft * 12.0;
                        drag(ui, &mut v, 0.25, 12.0, 480.0, " in");
                        self.cfg.stock_ft = v / 12.0;
                    }
                });
                ui.end_row();
            }
        });
    }

    /// Size the dome from one strut: sets the floor diameter to match.
    fn dome_strut_size_ui(&mut self, ui: &mut egui::Ui) {
        let Some(unit_dome) = dome::build(
            self.cfg.dome_freq,
            self.cfg.dome_portion,
            self.cfg.dome_level,
            1000.0,
        ) else {
            return;
        };
        let n = unit_dome.strut_types.len();
        if self.cfg.dome_strut >= n {
            self.cfg.dome_strut = 0;
        }
        // hub stops don't depend on the size
        let stops = self.dome_data().map(|d| d.1).unwrap_or_default();
        let cuts = if stops.len() == unit_dome.hub_types.len() {
            dome::strut_cuts(&unit_dome, &stops)
        } else {
            Vec::new()
        };
        ui.horizontal(|ui| {
            ui.label("Strut");
            for (i, t) in unit_dome.strut_types.iter().enumerate() {
                ui.selectable_value(&mut self.cfg.dome_strut, i, t.letter.to_string())
                    .on_hover_text(format!("{} struts of this length", t.count));
            }
            ui.separator();
            ui.selectable_value(&mut self.cfg.dome_strut_cut, true, "Cut length")
                .on_hover_text("The length you saw, after the hubs' allowances");
            ui.selectable_value(&mut self.cfg.dome_strut_cut, false, "Centre to centre");
        });
        ui.horizontal(|ui| {
            drag(ui, &mut self.cfg.dome_strut_len, 0.05, 0.01, 100_000.0, "");
            for u in [LenUnit::Feet, LenUnit::Inches, LenUnit::Mm] {
                let old = self.cfg.dome_strut_unit;
                if ui
                    .selectable_value(&mut self.cfg.dome_strut_unit, u, u.label())
                    .changed()
                {
                    self.cfg.dome_strut_len = self.cfg.dome_strut_len * old.mm() / u.mm();
                }
            }
        });
        // fill the stock: 1, 2 or 3 struts from a stick
        let stock = self.cfg.stock_ft * MM_PER_FT;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("From a {} stick:", self.short(stock))).weak());
            for k in 1..=4 {
                if ui
                    .small_button(format!("{k}"))
                    .on_hover_text(format!(
                        "Cut length for {k} struts from one stick (less {} blade kerf{})",
                        self.short(self.cfg.kerf_mm),
                        if k > 1 { " per cut" } else { "" }
                    ))
                    .clicked()
                {
                    let cut = (stock - (k as f64 - 1.0) * self.cfg.kerf_mm) / k as f64;
                    self.cfg.dome_strut_cut = true;
                    self.cfg.dome_strut_len = cut / self.cfg.dome_strut_unit.mm();
                }
            }
        });
        let t = &unit_dome.strut_types[self.cfg.dome_strut];
        let want = self.cfg.dome_strut_len * self.cfg.dome_strut_unit.mm();
        // centre to centre scales with the dome; the hub allowance doesn't
        let allow = cuts
            .iter()
            .filter(|c| c.letter == t.letter)
            .map(|c| c.length - c.cut)
            .fold(f64::NAN, f64::min);
        let cc = if self.cfg.dome_strut_cut {
            want + if allow.is_finite() { allow } else { 0.0 }
        } else {
            want
        };
        let dia = 1000.0 * cc / t.length;
        if dia > 1.0 {
            self.cfg.dome_dia = dia / self.cfg.dome_dia_unit.mm();
        }
        ui.label(
            egui::RichText::new(format!(
                "Floor diameter {}; the other struts follow.",
                self.short(dia)
            ))
            .weak(),
        );
        if self.cfg.dome_strut_cut && cuts.iter().filter(|c| c.letter == t.letter).count() > 1 {
            ui.label(
                egui::RichText::new(format!(
                    "With each hub type its own stop, {} has more than one cut length: this sizes the longest.",
                    t.letter
                ))
                .weak()
                .small(),
            );
        }
    }
}
