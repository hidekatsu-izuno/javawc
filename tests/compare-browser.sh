#!/usr/bin/env bash
# Compile a manifest-free JAR once per entry and use the same artifacts in both modes.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/classes"
javac --release 8 -d "$work/classes" tests/fixtures/Browser{Applet,Main,Controls,Menus,Frames,Cards,GridBag,Direction,ComponentEvents,Focus,Styles,Actions,Text,MenuAccess,PaintWheel}.java
jar cf "$work/sample.jar" -C "$work/classes" .
for args in '--applet-class=' '--applet-class=demo.BrowserMain' '--main-class=demo.BrowserApplet' '--main-class=Missing' '--main-class=demo.BrowserMain --applet-class=demo.BrowserApplet'; do
    if "$cli" compile $args "$work/sample.jar" -o "$work/invalid.wasm" 2>"$work/error"; then
        echo "unexpected success: $args" >&2
        exit 1
    fi
done
echo '{"compile":["--main-class=demo.BrowserMain"]}' > "$work/config.json"
"$cli" compile --config "$work/config.json" --applet-class=demo.BrowserApplet "$work/sample.jar" -o "$work/applet.wasm"
"$cli" compile --main-class demo.BrowserMain "$work/sample.jar" -o "$work/main.wasm"
"$cli" compile --main-class=demo.BrowserControls "$work/sample.jar" -o "$work/controls.wasm"
"$cli" compile --main-class=demo.BrowserMenus "$work/sample.jar" -o "$work/menus.wasm"
"$cli" compile --main-class=demo.BrowserFrames "$work/sample.jar" -o "$work/frames.wasm"
"$cli" compile --main-class=demo.BrowserCards "$work/sample.jar" -o "$work/cards.wasm"
"$cli" compile --main-class=demo.BrowserGridBag "$work/sample.jar" -o "$work/gridbag.wasm"
"$cli" compile --main-class=demo.BrowserDirection "$work/sample.jar" -o "$work/direction.wasm"
"$cli" compile --main-class=demo.BrowserComponentEvents "$work/sample.jar" -o "$work/events.wasm"
"$cli" compile --main-class=demo.BrowserFocus "$work/sample.jar" -o "$work/focus.wasm"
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
