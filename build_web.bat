@echo off
REM Builds the PyraJoint web page into web\site\pkg.
REM Needs (once): rustup target add wasm32-unknown-unknown  and  cargo install wasm-pack
cd /d "%~dp0"
REM A link back to your own site at the top of the page: put its address, such as
REM https://example.com/, in home_link.txt (which git ignores). No file, no link.
set "PYRAJOINT_HOME_LINK="
if exist home_link.txt set /p PYRAJOINT_HOME_LINK=<home_link.txt
wasm-pack build web --target web --release --out-dir site/pkg
if errorlevel 1 pause & exit /b 1
copy /y COPYRIGHT.txt web\site\ >nul
copy /y LICENSE.txt web\site\ >nul
copy /y THIRD_PARTY_LICENSES.txt web\site\ >nul
if not exist web\site\openscad\openscad.wasm (
  echo.
  echo NOTE: OpenSCAD is not in web\site\openscad yet, so the page can't make STL
  echo files and shows only quick previews. See web\site\openscad\README.txt.
)
findstr /c:"(FILL IN" web\site\openscad\README.txt >nul && (
  echo.
  echo BEFORE PUBLISHING: fill in OpenSCAD's version and source code in
  echo web\site\openscad\README.txt.
)
echo.
echo Built. To view: cd web\site  then  python -m http.server 8000  and open http://localhost:8000
echo To put it on a website: copy everything in web\site, with its folders.
pause
