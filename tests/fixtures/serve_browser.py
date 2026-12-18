"""Exercise browser events and lifecycle over a real WebSocket (websocket-client)."""
import json
from pathlib import Path
import re
import subprocess
import sys
import time
from urllib.request import urlopen
import websocket


def render(ws):
    frames = []
    while True:
        data = ws.recv()
        assert data, "browser display closed"
        if data == "ready":
            return frames
        frames.append(data)


def node(frames, kind):
    return next(row.split("\t") for row in frames if isinstance(row, str) and row.startswith(kind + "\t"))


def send(ws, kind, op, value="", *, frames):
    ws.send(json.dumps([int(node(frames, kind)[1]), op, value]))
    return render(ws)


def expect_rejection(addr, status, **options):
    try:
        connection = websocket.create_connection(addr, timeout=5, **options)
    except websocket.WebSocketBadStatusException as error:
        assert error.status_code == status, error
    else:
        connection.close()
        raise AssertionError(f"expected HTTP {status} during WebSocket upgrade")


def controls(ws, frames):
    assert node(frames, "grid")[2:] == ["2", "6", "4"]
    assert node(frames, "area")[-1] == "memo!"
    assert node(frames, "range")[2:] == ["0", "0", "90", "30"]
    for kind, op, value, expected in [
        ("choice", 4, "2", "Blue 1"),
        ("list", 4, "2", "Selected 2 1"),
        ("list", 4, "-1", "Selected 1 2"),
        ("area", 2, "abc\ndef", "Edit 7"),
        ("scrollbar", 5, "99", "Level 90"),
    ]:
        frames = send(ws, kind, op, value, frames=frames)
        assert node(frames, "label")[-1] == expected, frames
    boxes = [s.split("\t") for s in frames if s.startswith("checkbox\t")]
    assert boxes[0][13] == boxes[1][13] != "0"
    ws.send(json.dumps([int(boxes[1][1]), 3, "true"]))
    frames = render(ws)
    assert node(frames, "label")[-1] == "B false"
    frames = send(ws, "button", 1, frames=frames)
    assert node(frames, "label")[-1] == "Remaining 7"
    assert not any(s.startswith("area\t") for s in frames)


def menus(ws, frames):
    assert node(frames, "menubar")
    assert node(frames, "menu")[-1] == "File"
    frames = send(ws, "menucheck", 3, "true", frames=frames)
    assert node(frames, "label")[-1] == "Preview true"
    for confirm in (False, True):
        items = [s.split("\t") for s in frames if s.startswith("menuitem\t")]
        assert [row[-1] for row in items] == ["-", "Apply"]
        ws.send(json.dumps([int(items[1][1]), 1, ""]))
        frames = render(ws)
        dialog = node(frames, "dialog")
        assert dialog[-1] == "Confirm save" and dialog[10] == "true"
        # Modal input is checked by the guest as well as the browser.
        before = node(frames, "label")[-1]
        frames = send(ws, "button", 1, frames=frames)
        assert node(frames, "label")[-1] == before
        if confirm:
            buttons = [s.split("\t") for s in frames if s.startswith("button\t")]
            assert buttons[-1][-1] == "OK"
            ws.send(json.dumps([int(buttons[-1][1]), 1, ""]))
            frames = render(ws)
        else:
            frames = send(ws, "dialog", 7, frames=frames)
        assert not any(s.startswith("dialog\t") for s in frames)
        assert node(frames, "label")[-1] == ("Approved" if confirm else "Cancelled")


def windows(ws, frames):
    def labels(kind):
        return [s.split("\t") for s in frames if s.startswith(kind + "\t")]

    def event(row, op, value=""):
        ws.send(json.dumps([int(row[1]), op, value]))
        return render(ws)

    editor, tools = labels("frame")
    assert [editor[-1], tools[-1]] == ["Editor", "Tools"]
    assert [editor[10], tools[10]] == ["false", "true"]
    frames = event(editor, 8)
    assert [row[10] for row in labels("frame")] == ["true", "false"]
    reopen, target = labels("button")
    frames = event(target, 6, "".join(map(chr, (502, 0, 16392, 16393, 1, 3))))
    popup = node(frames, "popup")
    assert popup[2:5] == [target[1], "8", "9"]
    frames = event(labels("menuitem")[-1], 1)
    assert node(frames, "label")[-1] == "Chosen" and not labels("popup")
    frames = event(tools, 7)
    assert len(labels("frame")) == 1 and node(frames, "label")[-1] == "Tools closed"
    frames = event(target, 6, "".join(map(chr, (502, 0, 16392, 16393, 1, 3))))
    assert not labels("popup")
    frames = event(reopen, 1)
    assert [row[1] for row in labels("frame")] == [editor[1], tools[1]]


def cards(ws, frames):
    def state():
        return next(row.split("\t")[-1] for row in frames
                    if row.startswith("label\t") and not row.endswith("Page two"))

    buttons = {s.split("\t")[-1]: int(s.split("\t")[1])
               for s in frames if s.startswith("button\t")}
    assert node(frames, "scrollpane")[8] == "false"
    frames = send(ws, "scrollpane", 10, "0,50", frames=frames)
    assert state() == "Waiting"
    for button, expected in [("Next", "Second"), ("Back", "First"), ("Jump", "Scroll 180")]:
        ws.send(json.dumps([buttons[button], 1, ""]))
        frames = render(ws)
        assert state() == expected, frames
        assert (node(frames, "scrollpane")[8] == "true") == (button != "Back")
    assert node(frames, "scroll")[-2:] == ["12", "180"]
    frames = send(ws, "scrollpane", 10, "12,240", frames=frames)
    assert state() == "Scroll 240"


def probe(cli, work, name):
    log = work / (name + ".log")
    with log.open("w") as output:
        process = subprocess.Popen([cli, "serve", "--listen=127.0.0.1:0", work / (name + ".wasm")],
                                   stdout=output, stderr=output)
        try:
            for _ in range(300):
                url = re.search(r"http://127\.0\.0\.1:\d+/", log.read_text())
                if url or process.poll() is not None:
                    break
                time.sleep(.1)
            assert url, log.read_text()
            base = url.group(0)
            assert b"/view.js" in urlopen(base, timeout=5).read()
            assert b"WebSocket" in urlopen(base + "view.js", timeout=5).read()
            addr = base.replace("http://", "ws://") + "ws"
            expect_rejection(addr, 403, origin="http://invalid.example")
            ws = websocket.create_connection(addr, timeout=180)
            try:
                frames = render(ws)
                expect_rejection(addr, 409)
                if name != "cards":
                    assert node(frames, "label")[-1] == "Waiting"
                if name == "cards":
                    cards(ws, frames)
                elif name == "frames":
                    windows(ws, frames)
                elif name == "menus":
                    menus(ws, frames)
                elif name == "controls":
                    controls(ws, frames)
                elif name == "applet":
                    assert "status\tStarted" in frames
                    image = next(x for x in frames if isinstance(x, bytes))
                    assert image.startswith(b"\x89PNG")
                    frames = send(ws, "button", 1, frames=frames)
                    assert node(frames, "label")[-1] == "Count 1"
                    assert next(x for x in frames if isinstance(x, bytes)) != image
                    for fields, expected in [
                        ([1004], "Focus true"),
                        ([500, 0, 16384 + 22, 16384 + 73, 1, 1], "Click 22,73 button 1"),
                        ([400, 0, 0, ord("k")], "Typed k"),
                    ]:
                        frames = send(ws, "applet", 6, "".join(map(chr, fields)), frames=frames)
                        assert node(frames, "label")[-1] == expected, frames
                else:
                    assert node(frames, "text")[14] == "Greeting"
                    frames = send(ws, "text", 2, "Hello 世界", frames=frames)
                    frames = send(ws, "checkbox", 3, "true", frames=frames)
                    frames = send(ws, "button", 1, frames=frames)
                    assert node(frames, "label")[-1] == "HELLO 世界"
            finally:
                ws.close()
            if name in ("applet", "controls"):
                lifecycle = (["init", "start", "stop", "destroy"] if name == "applet"
                             else ["opened", "closing", "closed"])
                for _ in range(100):
                    if lifecycle[-1] in log.read_text().splitlines():
                        break
                    time.sleep(.05)
                assert [s for s in log.read_text().splitlines() if s in lifecycle] == lifecycle
            print("PASS browser", name)
        except Exception:
            print(log.read_text(), file=sys.stderr)
            raise
        finally:
            process.terminate()
            process.wait(timeout=5)


for mode in ("main", "applet", "controls", "menus", "frames", "cards"):
    probe(sys.argv[1], Path(sys.argv[2]), mode)
