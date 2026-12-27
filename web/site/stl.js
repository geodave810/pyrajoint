// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later
// Source code: https://github.com/geodave810/pyrajoint
//
// STL files for the web version. The program hands this page the same .scad
// files the desktop version saves; OpenSCAD's own WebAssembly build (in the
// openscad folder, see README) turns each into an STL file, for the 3D view
// and for downloading. Finished ones are remembered, so downloading a part
// that has been shown needs no new work.

const KEEP = 60e6;          // bytes of finished files to remember
const made = new Map();     // .scad text -> STL bytes, the last used at the end
const failed = new Map();   // .scad text -> message
let loaded = false;         // OpenSCAD has made something
let missing = null;         // message, once OpenSCAD turns out not to be here

let queue = [];             // files to download: { text, resolve, reject }
let wanted = null;          // text of the part the 3D view is waiting for
let busy = false;

// ------------------------------------------------------- the background worker

let worker = null;
let answer = null;          // { resolve, reject } for what the worker is doing

function startWorker() {
    return new Promise((resolve) => {
        let w;
        try {
            w = new Worker(new URL('./openscad_worker.js', import.meta.url), { type: 'module' });
        } catch (e) {
            resolve(null);
            return;
        }
        w.onmessage = (e) => {
            if (e.data.ready) {
                resolve(w);
                return;
            }
            const a = answer;
            answer = null;
            if (!a) return;
            if (e.data.bytes) {
                a.resolve(e.data.bytes);
            } else {
                const err = new Error(e.data.error);
                err.missing = e.data.missing;
                a.reject(err);
            }
        };
        w.onerror = (e) => {
            e.preventDefault();
            resolve(null);              // could not start: use the page itself
            const a = answer;
            answer = null;
            worker = null;              // broke down: a new one next time
            if (a) a.reject(new Error('OpenSCAD stopped: ' + (e.message || 'unknown reason')));
        };
    });
}

async function make(text) {
    if (!worker) worker = startWorker();
    const w = await worker;
    if (!w) {
        // no background workers in this browser: the page waits meanwhile
        worker = Promise.resolve(null);
        await new Promise((r) => setTimeout(r, 50));
        return (await import('./openscad_run.js')).render(text);
    }
    return new Promise((resolve, reject) => {
        answer = { resolve, reject };
        w.postMessage(text);
    });
}

// ------------------------------------------------------- one thing at a time

function remember(text, bytes) {
    made.delete(text);
    made.set(text, bytes);
    let sum = 0;
    for (const b of made.values()) sum += b.length;
    for (const [t, b] of made) {
        if (sum <= KEEP || t === text) break;
        made.delete(t);
        sum -= b.length;
    }
}

async function pump() {
    if (busy) return;
    busy = true;
    try {
        while (queue.length || wanted !== null) {
            const job = queue.shift() || { text: wanted };
            if (job.text === wanted) wanted = null;
            const { text } = job;
            try {
                let bytes = made.get(text);
                if (!bytes) bytes = await make(text);
                loaded = true;
                remember(text, bytes);
                if (job.resolve) job.resolve(bytes);
            } catch (e) {
                if (e.missing) missing = e.message;
                failed.set(text, e.message);
                if (failed.size > 50) failed.delete(failed.keys().next().value);
                if (job.reject) job.reject(e);
            }
        }
    } finally {
        busy = false;
    }
}

// ------------------------------------------------------- called by the program

// The 3D view asks for a part, again and again until it is there. Gives the
// STL's bytes, or "loading", "working" or "failed: why". Only the part asked
// for last is worked on next, so passing sizes don't pile up.
window.pyrajointPart = (text) => {
    const bytes = made.get(text);
    if (bytes) {
        remember(text, bytes);
        return bytes;
    }
    if (missing) return 'failed: ' + missing;
    if (failed.has(text)) return 'failed: ' + failed.get(text);
    wanted = text;
    pump();
    return loaded ? 'working' : 'loading';
};

function save(name, bytes) {
    const url = URL.createObjectURL(new Blob([bytes], { type: 'model/stl' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 10000);
}

// Download STL files; files: [[name.scad, text], ...]. Reports in
// window.pyrajointStatus.
window.pyrajointStl = async (files) => {
    const status = (s) => { window.pyrajointStatus = s; };
    try {
        for (let i = 0; i < files.length; i++) {
            const [scad, text] = files[i];
            const name = scad.replace(/\.scad$/, '.stl');
            status(`Making STL ${i + 1} of ${files.length}: ${name}…`);
            failed.delete(text);
            const bytes = made.get(text) || await new Promise((resolve, reject) => {
                queue.push({ text, resolve, reject });
                pump();
            });
            save(name, bytes);
        }
        status(`Downloaded ${files.length} STL file(s)`);
    } catch (e) {
        status('STL failed: ' + e.message);
    }
};
