// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later

//! PyraJoint in the browser. The app itself is the desktop program's
//! src/bin/gui.rs, included here and started when the page loads.
//! Build with build_web.bat (wasm-pack) into web/site/pkg.

#[path = "../../src/bin/gui.rs"]
#[allow(dead_code, unused_attributes)]
mod app;

use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    app::start_web();
}
