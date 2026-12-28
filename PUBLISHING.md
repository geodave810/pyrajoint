# Publishing PyraJoint on GitHub

Repository: https://github.com/geodave810/pyrajoint

PyraJoint is under the GNU GPL, version 3 or later. The web page and the Help
window point people to this repository for the source code, so make it
**public** before (or when) the site goes up. Whenever you update the site,
push the same version here.

## 1. Before the first upload

In the project folder (PowerShell):

    cargo build --release
    build_web.bat             # optional: check the web version locally (see README)

`cargo build` creates **Cargo.lock**. Keep it and commit it: it pins the
exact library versions so GitHub builds the same thing you tested.

### OpenSCAD and licenses

The web version comes with OpenSCAD, which is under the GNU General Public
License. Before the site goes public, in `web\site\openscad`:

1. Put in `openscad.js` and `openscad.wasm` from
   `OpenSCAD-2026.11-RC1-WebAssembly-web.zip` (commit them too, or GitHub's
   own build of the site won't have them).
2. Put `openscad-2026.11-RC1.src.tar.gz`, that version's source code, there
   as well. Both are on OpenSCAD's release page, linked in the folder's
   `README.txt`.
3. When you move to a newer OpenSCAD, replace all three and change the version
   and source lines in `README.txt`.

`build_web.bat` reminds you if any of this is missing. The license files
(COPYRIGHT.txt, LICENSE.txt, THIRD_PARTY_LICENSES.txt) are copied to the site
and into the desktop downloads for you. After updating libraries (`cargo update`), run
`python tools/licenses.py` to bring THIRD_PARTY_LICENSES.txt up to date.

## 2. Create the repository

1. github.com > **+** > **New repository**
2. Name: `pyrajoint`, **Public** (or start Private and change it under
   Settings > General > Danger Zone > Change visibility), leave README/.gitignore/license unticked
   (the project already has them). Create.

## 3. Upload the code

With GitHub Desktop (it makes the repository on GitHub too, so skip step 2):

1. File > New repository. Name: `pyrajoint`. Local path: the folder that
   **contains** the project folder. The line at the bottom must show the
   project folder itself, not a second `pyrajoint` inside it. Leave README
   unticked, and Git ignore and License at None. Create repository.
2. If the Changes tab lists files, type a summary and Commit to main.
3. Publish repository, with "Keep this code private" unticked.

Or, after step 2, in PowerShell in the project folder:

    git init
    git add .
    git commit -m "PyraJoint v0.30.1"
    git branch -M main
    git remote add origin https://github.com/geodave810/pyrajoint.git
    git push -u origin main

The **Actions** tab then shows CI and Web running.

## 4. The web version

Every push to main builds it. Open Actions > Web > the latest run >
Artifacts > **pyrajoint-web** to download it.

To put it on your own website: unzip it into any folder on the site
(e.g. `/pyramid/`) and open that folder's `index.html` in a browser. The paths
are relative, so any folder works. The server must send `.wasm` files as
`application/wasm` (most do).

To use GitHub Pages instead (`https://geodave810.github.io/pyrajoint/`):
Pages needs the repository to be **public**, or a **GitHub Pro** account for
a private one. Then:

1. Settings > Pages > Build and deployment > Source: **GitHub Actions**
2. Settings > Secrets and variables > Actions > **Variables** >
   New repository variable: `DEPLOY_PAGES` = `true`
3. Actions > Web > **Run workflow** (or push any change)

For a link back to your own site at the top of the page ("← example.com"), put
the site's address in a file called `home_link.txt` next to `build_web.bat`
before building. Git ignores that file, so GitHub's own builds have no link.

## 5. Windows, macOS and Linux downloads

Bump `version` in Cargo.toml and add a CHANGELOG entry, commit, push, then:

    git tag v0.30.1
    git push origin v0.30.1

Actions > Release builds them all. When it finishes, the repository's
**Releases** page has:

- `pyrajoint-windows-x64.zip` (PyraJoint.exe + pyrajoint-cli.exe)
- `pyrajoint-macos-universal.tar.gz` (Apple Silicon and Intel)
- `pyrajoint-linux-x64.tar.gz`
- `pyrajoint-web.zip` (the web version, to unzip into a folder of a website)

While the repository is private, its releases are private too.

The programs aren't code-signed, so the first run shows a warning:
- Windows SmartScreen: **More info > Run anyway**
- macOS: right-click PyraJoint > **Open** > Open (or System Settings >
  Privacy & Security > Open Anyway)

## Build-time allowance (private repositories)

Private repositories get a monthly allowance of free Actions time (about
2,000 Linux minutes on a free account). Windows minutes count double and
macOS minutes ten times. Each push uses roughly 10 Linux minutes (CI + Web);
each release roughly 10 Windows + 10 macOS + 5 Linux minutes, which counts as
about 125 minutes. Public repositories don't use the allowance.
