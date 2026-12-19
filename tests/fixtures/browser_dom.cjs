// Optional end-to-end checks for the HTML display, including keyboard input.
const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const { join } = require("node:path");
const { createInterface } = require("node:readline");
const { chromium } = require("playwright-core");

const [, , cli, work] = process.argv;

async function controls(page) {
  const role = (role, name) => page.getByRole(role, { name, exact: true });
  const expect = text => page.getByText(text, { exact: true }).waitFor();
  await role("combobox", "Color").selectOption({ label: "Blue" });
  await expect("Blue 1");
  await role("listbox", "Items").selectOption([{ label: "First" }, { label: "Second" }]);
  await expect("Selected 2 1");
  await role("listbox", "Items").selectOption({ label: "Second" });
  await expect("Selected 1 2");
  await role("radio", "B").check();
  await expect("B false");
  const area = role("textbox", "Notes");
  assert.equal(await area.evaluate(e => e.cols), 18);
  await area.fill("abc\ndef");
  await area.press("Tab");
  await expect("Edit 7");
  await role("slider", "Volume").press("End");
  await expect("Level 90");
  await role("button", "Remove").click();
  await expect("Remaining 7");
  assert.equal(await area.count(), 0);
  assert.equal(await page.locator("canvas").count(), 0);
}

async function menus(page) {
  const heading = page.getByText("File", { exact: true });
  await heading.press("Enter");
  await page.getByText("Options", { exact: true }).press("Space");
  await page.getByRole("checkbox", { name: "Preview" }).press("Space");
  await page.getByText("Preview true").waitFor();
  for (const confirm of [false, true]) {
    await heading.press("Enter");
    await page.getByRole("button", { name: "Apply" }).press("Enter");
    const dialog = page.getByRole("dialog", { name: "Confirm save" });
    await dialog.waitFor();
    assert(await dialog.evaluate(el => el.matches(":modal")));
    if (confirm) await dialog.getByRole("button", { name: "OK" }).click();
    else await page.keyboard.press("Escape");
    await page.getByText(confirm ? "Approved" : "Cancelled").waitFor();
    await dialog.waitFor({ state: "detached" });
    assert(await heading.evaluate(el => el === document.activeElement));
  }
  await page.keyboard.press("Control+s");
  const modal = page.getByRole("dialog", { name: "Confirm save" });
  await modal.getByRole("button", { name: "Close" }).click();
  await page.getByText("Cancelled").waitFor();
  await page.getByRole("button", { name: "Inspect" }).click();
  await page.getByText("Inspecting").waitFor();
  const details = page.getByRole("dialog", { name: "Details" });
  assert.equal(await details.evaluate(el => el.matches(":modal")), false);
  await page.getByRole("button", { name: "Reset" }).press("Space");
  await page.getByText("Reset clicked").waitFor();
  await details.getByRole("button", { name: "Done" }).click();
  await details.waitFor({ state: "detached" });
}

async function frames(page) {
  const editor = page.getByRole("region", { name: "Editor" });
  const tools = page.getByRole("region", { name: "Tools" });
  const target = tools.getByRole("button", { name: "Options" });
  await page.waitForFunction(() => document.activeElement.textContent === "Options");
  await target.press("Control+k");
  await editor.getByText("Selected Tools").waitFor();
  await editor.getByRole("button", { name: "Show tools" }).press("Control+k");
  await editor.getByText("Selected Editor").waitFor();
  const menu = page.getByRole("navigation", { name: "Tool options" });
  await target.click({ button: "right" });
  await menu.waitFor();
  await page.keyboard.press("Escape");
  await menu.waitFor({ state: "detached" });
  await target.click({ button: "right" });
  await menu.getByRole("button", { name: "Choose" }).click();
  await editor.getByText("Chosen").waitFor();
  await tools.getByRole("button", { name: "Close" }).click();
  await tools.waitFor({ state: "detached" });
  await editor.getByText("Tools closed").waitFor();
  await editor.getByRole("button", { name: "Show tools" }).click();
  await target.waitFor();
}

async function cards(page) {
  const button = name => page.getByRole("button", { name });
  const pane = page.getByRole("region", { name: "Document" });
  await button("Next").click();
  await pane.waitFor();
  await button("Next").waitFor({ state: "hidden" });
  await button("Back").click();
  await button("Next").waitFor();
  await pane.waitFor({ state: "hidden" });
  await button("Jump").click();
  await page.getByText("Scroll 180").waitFor();
  assert.deepEqual(await pane.evaluate(el => [el.scrollLeft, el.scrollTop]), [12, 180]);
  await pane.evaluate(el => el.scrollTo(12, 240));
  await page.getByText("Scroll 240").waitFor();
}

async function gridbag(page) {
  const first = page.getByRole("textbox", { name: "First" });
  const last = page.getByRole("textbox", { name: "Last" });
  const resize = page.getByRole("button", { name: "Resize" });
  const near = (actual, expected) => assert(Math.abs(actual - expected) < 1, actual + " vs " + expected);
  // Child messages precede the end-of-update layout pass.
  const aligned = side => page.waitForFunction(value =>
    document.querySelector(".gridbag > button")?.style.justifySelf === value, side);
  await aligned("end");
  const a = await first.boundingBox(), b = await last.boundingBox();
  const result = await page.getByText("Waiting").boundingBox();
  const button = await resize.boundingBox();
  near(a.y, b.y);
  near(b.x - a.x - a.width, 20);
  near(result.x, a.x);
  near(result.x + result.width, b.x + b.width);
  near(button.x + button.width, b.x + b.width);
  assert(result.y > a.y && result.y + result.height < button.y);
  await first.fill("Grace");
  await last.fill("Hopper");
  await resize.click();
  await aligned("start");
  const changed = await page.getByText("Grace Hopper").boundingBox();
  near((await first.boundingBox()).width - a.width, 50);
  near((await last.boundingBox()).width - b.width, 100);
  near(changed.height - result.height, 40);
  // The page centers the entire frame again after the resize.
  near((await resize.boundingBox()).x, (await first.boundingBox()).x);
}

async function text(page) {
  const title = page.getByRole("textbox", { name: "Title" });
  const notes = page.getByRole("textbox", { name: "Notes" });
  const range = () => title.evaluate(el => [el.selectionStart, el.selectionEnd]);
  const expect = value => page.getByText(value, { exact: true }).waitFor();
  assert.deepEqual(await range(), [0, 3]);
  await title.fill("A😀字");
  await expect("Edit 1 at 4");
  await title.evaluate(el => el.setSelectionRange(1, 3, "backward"));
  await title.press("Enter");
  await expect("1-3 at 1 😀 edits 1");
  await notes.focus();
  await notes.evaluate(el => el.setSelectionRange(9, 13, "forward"));
  await page.getByRole("button", { name: "Inspect notes" }).click();
  await expect("9-13 at 13 Line edits 1");
  await page.waitForFunction(() => document.activeElement.getAttribute("aria-label") === "Title");
  assert.deepEqual(await range(), [0, 4]);
}

async function actions(page) {
  const box = page.getByRole("checkbox", { name: "Notify" });
  await box.check();
  await page.getByText("Checked", { exact: true }).waitFor();
  await box.uncheck();
  await page.getByText("Unchecked", { exact: true }).waitFor();
  const preset = page.getByRole("button", { name: "Preset" });
  await preset.click();
  await page.getByText("Applied 1").waitFor();
  const level = page.getByRole("slider", { name: "Level" });
  assert.equal(await level.inputValue(), "90");
  const list = page.getByRole("listbox", { name: "Options" });
  assert.deepEqual(await list.locator("option:checked").allTextContents(), ["Three"]);
  await level.press("Home");
  await page.getByText("Adjusted 0").waitFor();
  await page.getByRole("button", { name: "Apply" }).click();
  await page.getByText("Applied 2").waitFor();
}

async function styles(page) {
  const sample = page.locator("main").getByText("JavaWC", { exact: true });
  const measure = page.getByRole("button", { name: "Measure" });
  const appearance = () => sample.evaluate(el => {
    const s = getComputedStyle(el);
    return [s.cursor, s.color, s.backgroundColor, s.fontFamily, s.fontSize, s.fontWeight];
  });
  assert.deepEqual(await appearance(), ["pointer", "rgb(12, 34, 56)", "rgb(210, 230, 250)", "monospace", "20px", "700"]);
  const width = Math.round((await sample.boundingBox()).width);
  await measure.click();
  await page.getByText(new RegExp("^Width " + width + " height [1-9][0-9]*$")).waitFor();
  await measure.click();
  await page.getByText("Cleared").waitFor();
  assert.equal((await appearance())[0], "crosshair");
  assert.notEqual((await appearance())[4], "20px");
}

async function focus(page) {
  const field = name => page.getByRole("textbox", { name });
  const active = name => field(name).evaluate(el => document.activeElement === el);
  await page.getByText("First +L", { exact: true }).waitFor();
  assert(await active("First"));
  assert.equal(await field("Skip").evaluate(el => el.tabIndex), -1);
  await page.keyboard.press("Tab");
  await page.getByText("First to Last", { exact: true }).waitFor();
  assert(await active("Last"));
  await page.getByRole("button", { name: "Move" }).click();
  await page.getByText("First +L-L+R-R", { exact: true }).waitFor();
  assert(await active("First"));
  const press = async (key, target) => {
    await page.keyboard.press(key);
    await page.waitForFunction(name => {
      const el = document.activeElement;
      return (el.getAttribute("aria-label") || el.textContent) === name;
    }, target);
  };
  await press("Tab", "Last");
  await press("Shift+Tab", "First");
  await press("Enter", "Move");
  await press("Tab", "First");
  await press("Shift+Tab", "Move");
  await press("Shift+Tab", "Last");
  await press("Enter", "Move");
  // Activating Move again clears the policy and restores DOM order.
  await press("Enter", "Last");
  await press("Tab", "First");
}

async function events(page) {
  const field = page.getByRole("textbox", { name: "Sample" });
  const change = page.getByRole("button", { name: "Change" });
  let expected = "size move";
  // The initial layout callback updates the label without any user input.
  await page.getByText(expected, { exact: true }).waitFor();
  await field.fill("Kept");
  for (const suffix of ["size move", "hide", "show", "stopped"]) {
    await change.click();
    expected += " " + suffix;
    await page.getByText(expected, { exact: true }).waitFor();
    if (suffix === "hide") {
      await field.waitFor({ state: "hidden" });
    } else {
      assert.equal(await field.inputValue(), "Kept");
      const bounds = await field.evaluate(el => [el.offsetLeft, el.offsetTop, el.offsetWidth, el.offsetHeight]);
      assert.deepEqual(bounds, [24, 70, suffix === "stopped" ? 210 : 180, 36]);
    }
  }
}

async function direction(page) {
  const field = name => page.getByRole("textbox", { name }).boundingBox();
  const label = text => page.getByText(text, { exact: true }).boundingBox();
  const near = (a, b) => assert(Math.abs(a - b) < 1, a + " vs " + b);
  const toggle = page.getByRole("button", { name: "Switch" });
  let expected;
  for (const dir of ["", "rtl", "ltr"]) {
    if (dir) await toggle.click();
    await page.waitForFunction(value => {
      const box = document.querySelector(".gridbag");
      return box?.parentElement.dir === value && box.style.gridTemplateColumns;
    }, dir);
    const a = await field("Alpha"), b = await field("Beta");
    if (expected) {
      const title = await page.locator("section h2").textContent();
      const match = /^Grid (\d+)x(\d+) @ (-?\d+),(-?\d+) \[(\d+)\] Alpha (-?\d+),(-?\d+) (\d+)x(\d+)$/.exec(title);
      assert(match, title);
      // CSS positions can be fractional. AWT returns whole pixels.
      expected.forEach((n, i) => near(Number(match[i + 1]), n));
    }
    const box = await page.locator(".gridbag").boundingBox();
    expected = [a.width + 10, a.height + 6, Math.min(a.x, b.x) - box.x - 5,
      a.y - box.y - 3, dir === "rtl" ? 1 : 0, a.x - box.x, a.y - box.y, a.width, a.height];
    const early = await label("Early"), late = await label("Late");
    const start = await label("Start"), west = await label("West");
    near(early.y + 12, late.y + 26);
    // The label and button inherit the same font but have different borders.
    const textTop = el => {
      const range = document.createRange();
      range.selectNodeContents(el);
      return range.getBoundingClientRect().top;
    };
    const nameTop = await page.getByText("Name", { exact: true }).evaluate(textTop);
    assert(Math.abs(nameTop - await toggle.evaluate(textTop)) <= 1);
    near(a.width, b.width);
    // The equivalent OpenJDK Panel has 278 or 538 usable pixels after
    // the frame border. Each field has five pixels of inset on each side.
    near(a.width, dir === "rtl" ? 259 : 129);
    if (dir === "rtl") {
      assert(a.x > b.x && a.width > 210);
      near(start.x + start.width, a.x + a.width);
      near(west.x, b.x);
      near(early.x + early.width, a.x + a.width);
      near(late.x, b.x);
    } else {
      assert(a.x < b.x && a.width >= 70 && a.width < 210);
      near(start.x, a.x);
      near(west.x, a.x);
      near(early.x, a.x);
      near(late.x + late.width, b.x + b.width);
    }
  }
}

async function applet(page) {
  const panel = page.getByRole("region", { name: "Counter" });
  assert.equal(await panel.getAttribute("aria-description"), "Count clicks and draw a square");
  const button = panel.getByRole("button", { name: "Count" });
  const pixel = () => page.locator("canvas").evaluate(canvas =>
    Array.from(canvas.getContext("2d").getImageData(22, 73, 1, 1).data));
  assert.deepEqual(await pixel(), [255, 0, 0, 255]);
  await button.press("Space");
  await page.getByText("Count 1").waitFor();
  assert.deepEqual(await pixel(), [0, 0, 255, 255]);
  assert(await button.evaluate(e => e === document.activeElement));
  await button.press("Shift+Tab");
  await page.getByText("Focus true").waitFor();
  await panel.click({ position: { x: 22, y: 73 } });
  await page.getByText("Click 22,73 button 1").waitFor();
  await panel.press("k");
  await page.getByText("Typed k").waitFor();
}

async function main(page) {
  await page.getByRole("textbox", { name: "Greeting" }).fill("hello 世界");
  await page.getByRole("checkbox", { name: "Uppercase" }).check();
  await page.getByRole("button", { name: "Apply" }).click();
  await page.getByText("HELLO 世界").waitFor();
  // Queue a text edit and a toggle in one turn. The text response must
  // never roll back the checkbox, even transiently.
  await page.evaluate(() => {
    const box = document.querySelector("input[type=checkbox]");
    const field = document.querySelector("input:not([type])");
    const checked = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "checked");
    window.reverted = false;
    Object.defineProperty(box, "checked", {
      get() { return checked.get.call(this); },
      set(value) {
        if (value) window.reverted = true;
        checked.set.call(this, value);
      }
    });
    field.value = "second";
    field.dispatchEvent(new Event("change"));
    box.click();
    document.querySelector("main section button:not([aria-label])").click();
  });
  await page.getByText("second", { exact: true }).waitFor();
  assert.equal(await page.evaluate(() => window.reverted), false);
  assert.equal(await page.locator("canvas").count(), 0);
}

async function paintwheel(page) {
  const pixel = (x, y) => page.locator("canvas").evaluate((canvas, [px, py]) =>
    Array.from(canvas.getContext("2d").getImageData(px, py, 1, 1).data), [x, y]);
  assert.deepEqual(await pixel(25, 25), [255, 0, 0, 255]);
  assert.deepEqual(await pixel(5, 5), [240, 240, 240, 255]);
  await page.getByRole("button", { name: "Toggle" }).click();
  await page.getByText("Badge 2", { exact: true }).waitFor();
  assert.deepEqual(await pixel(25, 25), [0, 0, 255, 255]);
  assert.deepEqual(await pixel(5, 5), [240, 240, 240, 255]);
  await page.getByRole("button", { name: "Clear" }).click();
  await page.getByText("Cleared", { exact: true }).waitFor();
  assert.deepEqual(await pixel(25, 25), [0, 0, 0, 0]);
  assert.deepEqual(await pixel(5, 5), [240, 240, 240, 255]);
  const board = page.locator('[aria-label="Board"]');
  assert.equal(await board.getAttribute("aria-description"), "Patch canvas board");
  const box = await board.boundingBox();
  await page.mouse.move(box.x + 45, box.y + 35);
  await page.mouse.wheel(0, 200);
  await page.getByText(/^Wheel 2 units 6 type 0 at /).waitFor();
  assert.deepEqual(await pixel(85, 25), [0, 180, 0, 255]);
  assert.deepEqual(await pixel(5, 5), [240, 240, 240, 255]);
}

async function menuaccess(page) {
  await page.getByRole("navigation", { name: "Main menu" }).waitFor();
  await page.getByRole("combobox", { name: "Theme" }).waitFor();
  await page.getByRole("button", { name: "Trigger" }).click();
  await page.getByText("Saved 1 Save", { exact: true }).waitFor();
}

async function check(browser, kind, test) {
  const server = spawn(cli, ["serve", "--listen=127.0.0.1:0", join(work, kind + ".wasm")],
    { stdio: ["ignore", "inherit", "pipe"] });
  const exit = once(server, "exit");
  try {
    const lines = createInterface({ input: server.stderr });
    lines.on("line", line => console.error(line));
    const [line] = await Promise.race([once(lines, "line"), exit]);
    const url = String(line).match(/http:\/\/127\.0\.0\.1:\d+\//)?.[0];
    assert(url, "missing listener URL");
    const page = await browser.newPage();
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(url);
    await page.locator("button:visible").first().waitFor({ timeout: 120000 });
    page.setDefaultTimeout(10000);
    await test(page);
    assert.deepEqual(errors, []);
    await page.close();
    console.log("PASS browser DOM", kind);
  } finally {
    server.kill();
    await exit;
  }
}

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.JAVAWC_CHROMIUM });
  try {
    for (const [name, test] of Object.entries({ main, controls, applet, menus, frames, cards, gridbag, direction, events, focus, styles, actions, text, menuaccess, paintwheel })) {
      await check(browser, name, test);
    }
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
