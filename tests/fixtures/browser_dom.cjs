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

async function applet(page) {
  const button = page.getByRole("button", { name: "Count" });
  const pixel = () => page.locator("canvas").evaluate(canvas =>
    Array.from(canvas.getContext("2d").getImageData(22, 73, 1, 1).data));
  assert.deepEqual(await pixel(), [255, 0, 0, 255]);
  await button.press("Space");
  await page.getByText("Count 1").waitFor();
  assert.deepEqual(await pixel(), [0, 0, 255, 255]);
  assert(await button.evaluate(e => e === document.activeElement));
  const panel = page.locator("main > div");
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
  assert.equal(await page.locator("canvas").count(), 0);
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
    for (const [name, test] of Object.entries({ main, controls, applet, menus, frames, cards })) {
      await check(browser, name, test);
    }
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
