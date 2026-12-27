// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later
// Source code: https://github.com/geodave810/pyrajoint
//
// OpenSCAD in the background, so the page stays usable while it works.
import { render } from './openscad_run.js';

self.onmessage = async (e) => {
    try {
        const out = await render(e.data);
        // a copy of just the file, handed over without copying it again
        const bytes = out.slice();
        self.postMessage({ bytes }, [bytes.buffer]);
    } catch (err) {
        self.postMessage({ error: err.message, missing: !!err.missing });
    }
};
self.postMessage({ ready: true });
