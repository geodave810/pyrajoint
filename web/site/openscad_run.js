// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later
// Source code: https://github.com/geodave810/pyrajoint
//
// Runs OpenSCAD (a separate program, see openscad/README.txt and
// THIRD_PARTY_LICENSES.txt) on a .scad file and gives back the STL file.
// Used by openscad_worker.js, or by the page itself in a browser that can't
// run it in the background.

let OpenSCAD = null;
// newest OpenSCAD first, then older ways of asking for the fast engine
let ways = [
    ['--backend=manifold', '--export-format=binstl'],
    ['--backend=manifold'],
    ['--enable=manifold'],
    [],
];

export async function render(text) {
    if (!OpenSCAD) {
        try {
            OpenSCAD = (await import('./openscad/openscad.js')).default;
        } catch (e) {
            const err = new Error("OpenSCAD isn't on this site yet: put openscad.js and openscad.wasm in the openscad folder (see README).");
            err.missing = true;
            throw err;
        }
    }
    let errors = [];
    for (let i = 0; i < ways.length; i++) {
        const log = [];
        let inst;
        try {
            // a fresh copy each time: OpenSCAD runs once and is done
            inst = await OpenSCAD({
                noInitialRun: true,
                print: () => {},
                printErr: (t) => log.push(String(t)),
            });
        } catch (e) {
            const err = new Error('OpenSCAD could not start (' + (e && e.message ? e.message : e) + '). Is openscad.wasm in the openscad folder?');
            err.missing = true;
            throw err;
        }
        inst.FS.writeFile('/in.scad', text);
        let code = 1;
        try {
            code = inst.callMain(['/in.scad', ...ways[i], '-o', '/out.stl']);
        } catch (e) {
            log.push('ERROR: ' + e);
        }
        try {
            const out = inst.FS.readFile('/out.stl');
            if (out && out.length > 0 && (code === 0 || code === undefined)) {
                ways = ways.slice(i, i + 1); // this way works here: keep to it
                return out;
            }
        } catch (e) { /* no file: try the next way */ }
        const found = log.filter((l) => /ERROR/.test(l));
        if (found.length) errors = found;
    }
    throw new Error(errors.join(' ') || 'OpenSCAD failed');
}
