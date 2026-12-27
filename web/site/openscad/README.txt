OPENSCAD IN PYRAJOINT'S WEB VERSION

openscad.js and openscad.wasm in this folder are OpenSCAD (https://openscad.org),
the WebAssembly build made by the OpenSCAD project, unchanged. PyraJoint's page
runs it as a separate program, in the browser, to turn .scad files into the STL
files you see in the 3D view and download.

OpenSCAD is Copyright (C) 2009-2026 The OpenSCAD Developers.
It is free software: you can redistribute it and/or modify it
under the terms of the GNU General Public License as published by the Free
Software Foundation, either version 2 of the License, or (at your option) any
later version. It is distributed WITHOUT ANY WARRANTY; without even the implied
warranty of merchantability or fitness for a particular purpose. The license
texts are GPL-2.txt and GPL-3.txt in this folder.

    Version used here:     OpenSCAD 2026.11-RC1
                           (from OpenSCAD-2026.11-RC1-WebAssembly-web.zip)
    Its source code:       openscad-2026.11-RC1.src.tar.gz in this folder

The project's current source code: https://github.com/openscad/openscad


FOR WHOEVER SETS UP THIS SITE

Keep these together, all from the same OpenSCAD version: openscad.js,
openscad.wasm and the source code archive named above. All three are at
https://github.com/openscad/openscad/releases/tag/openscad-2026.11-RC1
(the first two are inside the WebAssembly-web zip). The GPL wants people who
get OpenSCAD from your site to be able to get that version's source code. When
you change to a newer OpenSCAD, replace all three and change the two lines
above.
