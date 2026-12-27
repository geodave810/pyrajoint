#!/usr/bin/env python3
# PyraJoint. Copyright (C) 2026 David Bunch
# SPDX-License-Identifier: GPL-3.0-or-later
"""Writes THIRD_PARTY_LICENSES.txt: the open-source software PyraJoint
contains, on every platform, with its license texts. Run it in the project
folder after changing or updating libraries (needs Python and cargo):

    python tools/licenses.py
"""
import collections
import json
import os
import subprocess

PLATFORMS = [
    (".", "x86_64-pc-windows-msvc"),
    (".", "aarch64-apple-darwin"),
    (".", "x86_64-unknown-linux-gnu"),
    ("web", "wasm32-unknown-unknown"),
]
RULE = "=" * 76


def shipped():
    """Libraries that end up in the programs (not build tools)."""
    found = {}
    for folder, platform in PLATFORMS:
        out = subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--filter-platform", platform],
            cwd=folder, capture_output=True, check=True).stdout
        data = json.loads(out)
        nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
        todo = [p["id"] for p in data["packages"] if p["source"] is None]
        seen = set()
        while todo:
            i = todo.pop()
            if i in seen:
                continue
            seen.add(i)
            todo += [d["pkg"] for d in nodes[i]["deps"]
                     if any(k["kind"] is None for k in d["dep_kinds"])]
        for p in data["packages"]:
            if p["id"] in seen and p["source"]:
                found[(p["name"], p["version"])] = p
    return [found[k] for k in sorted(found)]


def texts(p):
    folder = os.path.dirname(p["manifest_path"])
    names = [f for f in sorted(os.listdir(folder))
             if f.upper().startswith(("LICEN", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT"))
             and os.path.isfile(os.path.join(folder, f))]
    if p["name"] == "epaint_default_fonts":
        names += ["fonts/" + f for f in sorted(os.listdir(folder + "/fonts")) if f.endswith(".txt")]
    for f in names:
        with open(os.path.join(folder, f), encoding="utf-8", errors="replace") as h:
            yield f, h.read().replace("\r\n", "\n").strip()


def main():
    libs = shipped()
    lines = [
        "THIRD-PARTY SOFTWARE IN PYRAJOINT",
        "",
        "PyraJoint itself is (c) 2026 David Bunch, under the GNU GPL v3 or later (COPYRIGHT.txt).",
        "It contains or comes with the software below, which belongs to its own",
        "authors and is used under its own licenses.",
        "",
        RULE,
        "1. OPENSCAD (web version only)",
        RULE,
        "",
        "The web version comes with OpenSCAD's WebAssembly build, in its openscad",
        "folder, and runs it as a separate program: it gives it a .scad file and gets",
        "an STL file back. The desktop program does not contain OpenSCAD.",
        "",
        "OpenSCAD is Copyright (C) 2009-2026 The OpenSCAD Developers.",
        "It is free software: you can redistribute it and/or modify it",
        "under the terms of the GNU General Public License as published by the Free",
        "Software Foundation, either version 2 of the License, or (at your option) any",
        "later version. It is distributed WITHOUT ANY WARRANTY; without even the",
        "implied warranty of merchantability or fitness for a particular purpose.",
        "",
        "Web site: https://openscad.org   Source code: https://github.com/openscad/openscad",
        "On the web site, openscad/README.txt says which version this is and where its",
        "source code is; openscad/GPL-2.txt and GPL-3.txt are the license texts.",
        "",
        RULE,
        "2. FONTS (inside the program, from egui)",
        RULE,
        "",
        "Ubuntu Light (Ubuntu Font Licence 1.0), Hack (MIT and Bitstream Vera),",
        "Noto Emoji (SIL Open Font License 1.1) and emoji-icon-font (MIT).",
        "Their licenses are in part 4, under epaint_default_fonts.",
        "",
        RULE,
        "3. RUST LIBRARIES",
        RULE,
        "",
        "PyraJoint is built with Rust, whose standard library is under the MIT or",
        "Apache 2.0 license (https://github.com/rust-lang/rust), and these libraries.",
        "Not every platform's program contains all of them. Where a library offers a",
        "choice of licenses, PyraJoint uses it under any of those it offers.",
        "",
    ]
    for p in libs:
        lines.append(f"{p['name']} {p['version']}: {p['license'] or 'see part 4'}")
        if p.get("repository"):
            lines.append(f"    {p['repository']}")
    by_text = collections.OrderedDict()
    without = []
    apache = mit = None
    for p in libs:
        got = False
        for f, t in texts(p):
            got = True
            by_text.setdefault(" ".join(t.split()), (t, []))[1].append(f"{p['name']} {p['version']} ({f})")
            if apache is None and "Apache License" in t[:200] and "TERMS AND CONDITIONS" in t:
                apache = t
        if not got:
            without.append(p)
    lines += ["", RULE, "4. LICENSE TEXTS", RULE, ""]
    if without:
        lines += [
            "These libraries' packages name their license but don't include its text. The",
            "Apache License 2.0 is printed in full further down; the MIT license is:",
            "",
        ]
        for p in without:
            who = ", ".join(p["authors"]) or f"the {p['name']} authors"
            lines.append(f"    {p['name']} {p['version']}: {p['license']}. Copyright (c) {who}")
        lines += ["", MIT, ""]
    for t, users in by_text.values():
        lines += ["-" * 76, "For: " + ", ".join(users), "-" * 76, "", t, ""]
    with open("THIRD_PARTY_LICENSES.txt", "w", encoding="utf-8", newline="\n") as h:
        h.write("\n".join(lines) + "\n")
    print(f"THIRD_PARTY_LICENSES.txt: {len(libs)} libraries, {len(by_text)} license texts")
    for p in libs:
        l = p["license"] or ""
        if "GPL" in l and " OR " not in l:
            print("  note: check", p["name"], l)
    assert apache, "the Apache License text is missing"


MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""

if __name__ == "__main__":
    main()
