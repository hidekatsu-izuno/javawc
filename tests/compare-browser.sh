#!/usr/bin/env bash
# Compile a manifest-free JAR once per entry and use the same artifacts in both modes.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/classes"
javac --release 8 -d "$work/classes" tests/fixtures/Browser{SyncLayout,CardLayout,MenuBar,Layouts,Counter,CounterApplet,Session,Applet,Main,Controls,Menus,Frames,WindowState,Cards,GridBag,Direction,ComponentEvents,Focus,Provider,Keys,Transfer,Input,Styles,Actions,Text,MenuAccess,PaintWheel}.java
jar cf "$work/sample.jar" -C "$work/classes" .
for args in '--applet-class=' '--applet-class=demo.BrowserMain' '--main-class=demo.BrowserApplet' '--main-class=Missing' '--main-class=demo.BrowserMain --applet-class=demo.BrowserApplet'; do
    if "$cli" compile $args "$work/sample.jar" -o "$work/invalid.wasm" 2>"$work/error"; then
        echo "unexpected success: $args" >&2
        exit 1
    fi
done
# Retain the full widget suite for the Rust migration. Run it explicitly
# with --widgets once the corresponding APIs have been restored.
if [[ ${1:-} != --widgets ]]; then
    "$cli" compile --main-class=demo.BrowserPaintWheel "$work/sample.jar" -o "$work/paintwheel.wasm"
    "$cli" compile --main-class=demo.BrowserSyncLayout "$work/sample.jar" -o "$work/synclayout.wasm"
    "$cli" compile --main-class=demo.BrowserControls "$work/sample.jar" -o "$work/controls.wasm"
    "$cli" compile --main-class=demo.BrowserCards "$work/sample.jar" -o "$work/cards.wasm"
    "$cli" compile --main-class=demo.BrowserDirection "$work/sample.jar" -o "$work/direction.wasm"
    echo '{"compile":["--main-class=demo.BrowserSession"]}' > "$work/config.json"
    "$cli" compile --config "$work/config.json" "$work/sample.jar" -o "$work/session.wasm"
    "$cli" compile --main-class=demo.BrowserMain "$work/sample.jar" -o "$work/main.wasm"
    "$cli" compile --main-class=demo.BrowserCounter "$work/sample.jar" -o "$work/counter.wasm"
    "$cli" compile --applet-class=demo.BrowserCounterApplet "$work/sample.jar" -o "$work/counterApplet.wasm"
    "$cli" compile --main-class=demo.BrowserMenus "$work/sample.jar" -o "$work/menus.wasm"
    "$cli" compile --main-class=demo.BrowserMenuBar "$work/sample.jar" -o "$work/menubar.wasm"
    "$cli" compile --main-class=demo.BrowserCardLayout "$work/sample.jar" -o "$work/cardlayout.wasm"
    "$cli" compile --main-class=demo.BrowserGridBag "$work/sample.jar" -o "$work/gridbag.wasm"
    "$cli" compile --main-class=demo.BrowserLayouts "$work/sample.jar" -o "$work/layouts.wasm"
    "$cli" run "$work/paintwheel.wasm" > "$work/actual"
    printf 'headless swatch\n' > "$work/expected"
    diff -u "$work/expected" "$work/actual"
    "$cli" run "$work/layouts.wasm" > "$work/actual"
    printf '8,6\n' > "$work/expected"
    diff -u "$work/expected" "$work/actual"
    mv "$work/sample.jar" "$work/unused.jar"
    for entry in counter counterApplet; do
        if "$cli" run "$work/$entry.wasm" > "$work/out" 2>&1; then
            echo "unexpected headless launch: $entry" >&2
            exit 1
        fi
        grep -F 'java.awt.HeadlessException' "$work/out"
    done
    "$cli" run "$work/main.wasm" -- argument > "$work/actual"
    printf 'headless argument\nno screen\n' > "$work/expected"
    diff -u "$work/expected" "$work/actual"
    for property in '' '-Djava.awt.headless=false'; do
        "$cli" run $property "$work/session.wasm" -- argument > "$work/actual"
        printf 'headless argument\n' > "$work/expected"
        diff -u "$work/expected" "$work/actual"
    done
    python3 tests/fixtures/serve_browser.py "$cli" "$work" session paintwheel synclayout controls cards direction menus cardlayout gridbag menubar layouts counter counterApplet main
    if [[ -n ${JAVAWC_CHROMIUM:-} ]]; then
        node tests/fixtures/browser_dom.cjs "$cli" "$work" session
    fi
    exit 0
fi
echo '{"compile":["--main-class=demo.BrowserMain"]}' > "$work/config.json"
"$cli" compile --config "$work/config.json" --applet-class=demo.BrowserApplet "$work/sample.jar" -o "$work/applet.wasm"
"$cli" compile --main-class demo.BrowserMain "$work/sample.jar" -o "$work/main.wasm"
"$cli" compile --main-class=demo.BrowserControls "$work/sample.jar" -o "$work/controls.wasm"
"$cli" compile --main-class=demo.BrowserMenus "$work/sample.jar" -o "$work/menus.wasm"
"$cli" compile --main-class=demo.BrowserFrames "$work/sample.jar" -o "$work/frames.wasm"
"$cli" compile --main-class=demo.BrowserWindowState "$work/sample.jar" -o "$work/windowstate.wasm"
"$cli" compile --main-class=demo.BrowserCards "$work/sample.jar" -o "$work/cards.wasm"
"$cli" compile --main-class=demo.BrowserGridBag "$work/sample.jar" -o "$work/gridbag.wasm"
"$cli" compile --main-class=demo.BrowserDirection "$work/sample.jar" -o "$work/direction.wasm"
"$cli" compile --main-class=demo.BrowserComponentEvents "$work/sample.jar" -o "$work/events.wasm"
"$cli" compile --main-class=demo.BrowserFocus "$work/sample.jar" -o "$work/focus.wasm"
"$cli" compile --main-class=demo.BrowserProvider "$work/sample.jar" -o "$work/provider.wasm"
"$cli" compile --main-class=demo.BrowserKeys "$work/sample.jar" -o "$work/keys.wasm"
"$cli" compile --main-class=demo.BrowserTransfer "$work/sample.jar" -o "$work/transfer.wasm"
"$cli" compile --main-class=demo.BrowserInput "$work/sample.jar" -o "$work/input.wasm"
"$cli" compile --main-class=demo.BrowserStyles "$work/sample.jar" -o "$work/styles.wasm"
"$cli" compile --main-class=demo.BrowserActions "$work/sample.jar" -o "$work/actions.wasm"
"$cli" compile --main-class=demo.BrowserText "$work/sample.jar" -o "$work/text.wasm"
"$cli" compile --main-class=demo.BrowserMenuAccess "$work/sample.jar" -o "$work/menuaccess.wasm"
"$cli" compile --main-class=demo.BrowserPaintWheel "$work/sample.jar" -o "$work/paintwheel.wasm"
mv "$work/sample.jar" "$work/unused.jar"
"$cli" run "$work/main.wasm" -- argument > "$work/actual"
printf 'headless argument\nno screen\n' > "$work/expected"
diff -u "$work/expected" "$work/actual"
# Display selection belongs to the launcher, even with an explicit property.
"$cli" run -Djava.awt.headless=false "$work/main.wasm" -- argument > "$work/actual"
diff -u "$work/expected" "$work/actual"
if "$cli" run "$work/applet.wasm" > "$work/out" 2>&1; then
    echo 'headless applet unexpectedly started' >&2
    exit 1
fi
grep -Fq 'java.awt.HeadlessException' "$work/out"
python3 tests/fixtures/serve_browser.py "$cli" "$work"
if [[ -n ${JAVAWC_CHROMIUM:-} ]]; then
    node tests/fixtures/browser_dom.cjs "$cli" "$work"
fi
