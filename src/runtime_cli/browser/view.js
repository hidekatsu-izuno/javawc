"use strict";
const root = document.querySelector("main");
const title = document.querySelector("h1");
const statusLine = document.querySelector("#status");
const socket = new WebSocket(new URL("/ws", location.href).href.replace(/^http/, "ws"));
const nodes = new Map();
const seen = new Set();
const previous = new Map();
const gridBags = new Map();
let current, requestedFocus, boundsSequence = null, status = "", ready = false;

// The guest sends an initial snapshot, then one snapshot per input in order.
// During a snapshot, received identifies the event that produced it. Preserve
// edits made since then, including radio selections affecting adjacent nodes.
let sent = 0, received = 0, lastToggle = 0;

function send(id, op, value = "") {
  if (socket.readyState !== WebSocket.OPEN) return;
  socket.send(JSON.stringify([+id, op, value]));
  sent++;
  if (op <= 5) {
    const node = nodes.get(id);
    if (node) node.lastEdit = sent;
    if (op === 3) lastToggle = sent;
  }
}

// Native disclosure buttons keep menus usable with Tab, Enter and Space.
function closeMenus(target) {
  const nav = target.closest("nav");
  if (!nav) return;
  const top = nav.querySelector(":scope > details[open] > summary");
  for (const menu of nav.querySelectorAll("details[open]")) menu.open = false;
  top?.focus();
}

document.addEventListener("keydown", e => {
  if (!(e.ctrlKey || e.metaKey) || e.altKey || e.isComposing || root.inert ||
      root.querySelector("dialog:modal")) return;
  const code = e.shiftKey ? -e.keyCode : e.keyCode;
  const scope = e.target.closest("section") || root.querySelector("section.active") || root;
  for (const control of scope.querySelectorAll("nav [aria-keyshortcuts]")) {
    if (control.shortcut === code && !control.disabled && !control.closest("[inert]")) {
      e.preventDefault();
      control.click();
      break;
    }
  }
});

document.addEventListener("pointerdown", e => {
  for (const menu of root.querySelectorAll("details[open]")) {
    if (!menu.contains(e.target)) menu.open = false;
  }
});

function textState(node) {
  return {text: node.value, start: node.selectionStart, end: node.selectionEnd,
    backward: node.selectionDirection === "backward"};
}

function reportText(node, id, op) {
  if (node.composing || !node.isConnected) return;
  const previous = node.editState;
  if (!previous) {
    send(id, op, node.value);
    return;
  }
  const state = textState(node);
  if (op === 2 && state.text === previous.text && state.start === previous.start &&
      state.end === previous.end && state.backward === previous.backward) return;
  node.editState = state;
  send(id, op, state);
}

function create(kind, id) {
  const tags = {button: "button", text: "input", checkbox: "label", label: "span",
    frame: "section", popup: "nav", menubar: "nav", menu: "details", menuitem: "button", menucheck: "label",
    dialog: "dialog", area: "textarea", choice: "select", list: "select", scrollbar: "input"};
  const node = document.createElement(tags[kind] || "div");
  node.id = "awt-" + id;
  if (kind === "button" || kind === "menuitem") node.onclick = () => {
    if (kind === "menuitem") closeMenus(node);
    send(id, 1);
  };
  if (kind === "menu") {
    node.contentBox = document.createElement("div");
    node.append(document.createElement("summary"), node.contentBox);
    node.onkeydown = e => {
      if (e.key === "Escape" && node.open) {
        e.stopPropagation();
        node.open = false;
        node.firstChild.focus();
      }
    };
  }
  if (kind === "popup") {
    node.popover = "auto";
    node.className = "popup";
    node.onbeforetoggle = e => {
      if (e.newState === "closed" && node.isConnected) send(id, 9);
    };
  }
  if (kind === "dialog" || kind === "frame") {
    const heading = document.createElement("h2");
    heading.id = node.id + "-title";
    const close = document.createElement("button");
    close.textContent = "×";
    close.setAttribute("aria-label", "Close");
    close.onclick = () => send(id, 7);
    node.oncancel = e => {
      e.preventDefault();
      send(id, 7);
    };
    const header = document.createElement("header");
    header.append(heading, close);
    node.setAttribute("aria-labelledby", heading.id);
    node.contentBox = document.createElement("div");
    if (kind === "frame") {
      node.menuBox = document.createElement("div");
      node.append(header, node.menuBox, node.contentBox);
      node.onpointerdown = node.onfocusin = () => {
        if (!node.classList.contains("active")) {
          node.classList.add("active");
          send(id, 8);
        }
      };
    } else node.append(header, node.contentBox);
  }
  if (kind === "text" || kind === "area") {
    node.maxLength = 8192;
    node.onchange = () => reportText(node, id, 2);
    node.oncompositionstart = () => { node.composing = true; };
    node.oncompositionend = () => {
      node.composing = false;
      if (node.editState) reportText(node, id, 2);
    };
    const edit = e => {
      if (node.editState && !e.isComposing) reportText(node, id, 2);
    };
    for (const type of ["input", "select", "selectionchange", "keyup", "pointerup"])
      node.addEventListener(type, edit);
    node.onkeydown = e => {
      if (kind === "text" && !e.isComposing && e.key === "Enter") reportText(node, id, 1);
    };
  }
  if (kind === "checkbox" || kind === "menucheck") {
    const input = document.createElement("input");
    input.type = "checkbox";
    input.onchange = () => {
      if (kind === "menucheck") closeMenus(node);
      send(id, 3, String(input.checked));
    };
    node.append(input, document.createTextNode(""));
  }
  if (kind === "choice" || kind === "list") {
    node.onchange = () => {
      for (const opt of node.options) {
        if (opt.selected !== opt.defaultSelected && (node.multiple || opt.selected)) {
          send(id, 4, String((opt.index + 1) * (opt.selected ? 1 : -1)));
        }
        opt.defaultSelected = opt.selected;
      }
    };
    if (kind === "list") {
      node.ondblclick = () => send(id, 1);
      node.onkeydown = e => { if (e.key === "Enter") send(id, 1); };
    }
  }
  if (kind === "scrollpane") {
    node.tabIndex = 0;
    node.setAttribute("role", "region");
    node.addEventListener("wheel", e => {
      if (!node.allowWheel && !e.ctrlKey) e.preventDefault();
    }, {passive: false});
    node.onscroll = () => {
      const pos = Math.round(node.scrollLeft) + "," + Math.round(node.scrollTop);
      if (pos !== node.lastPosition) {
        node.lastPosition = pos;
        send(id, 10, pos);
      }
    };
  }
  if (kind === "scrollbar") {
    node.type = "range";
    node.onchange = () => send(id, 5, node.value);
  }
  nodes.set(id, node);
  return node;
}

// Listener bits are shared with Component.inputMask. Keep native keyboard
// activation and text editing, and make interactive drawing surfaces tabbable.
function bindInput(node, id, mask) {
  if ((node.inputMask || 0) === mask) return;
  node.inputMask = mask;
  node.events?.abort();
  const control = node.tagName === "LABEL" ? node.firstChild : node;
  control.awtFocusId = +id;
  if (mask & 32) {
    control.tabIndex = -1;
    if (document.activeElement === control) control.blur();
  } else if ((control.tagName === "DIV" || control.tagName === "SPAN") && (mask & 76)) control.tabIndex = 0;
  else control.removeAttribute("tabindex");
  if (!mask) return;
  node.events = new AbortController();
  function on(type, callback) {
    control.addEventListener(type, e => {
      if (e.target === control) callback(e);
    }, {signal: node.events.signal});
  }
  function modifiers(e) {
    return (e.shiftKey ? 64 : 0) | (e.ctrlKey ? 128 : 0) | (e.metaKey ? 256 : 0)
      | (e.altKey ? 512 : 0) | (e.buttons & 1 ? 1024 : 0)
      | (e.buttons & 4 ? 2048 : 0) | (e.buttons & 2 ? 4096 : 0);
  }
  const emit = (...fields) => send(id, 6, String.fromCharCode(...fields));
  const position = v => Math.max(0, Math.min(32767, Math.round(v) + 16384));
  function mouse(e, code) {
    const button = [500,501,502].includes(code) ? e.button + 1 : 0;
    // The target is always the control. Its local coordinates retain the
    // correct pixel when the browser rounds clientX/Y on fractional layouts.
    emit(code, modifiers(e), position(e.offsetX), position(e.offsetY),
      e.detail, button);
  }
  if (mask & 16) {
    on("contextmenu", e => {
      e.preventDefault();
      // Right clicks already generate a mouseReleased event. Keyboard
      // invocation has no matching release, so dispatch one at the origin.
      if (e.button !== 2) emit(502, modifiers(e), position(0), position(0), 1, 3);
    });
  }
  if (mask & 1) {
    on("click", e => mouse(e, 500));
    on("auxclick", e => mouse(e, 500));
    on("mousedown", e => mouse(e, 501));
    on("mouseup", e => mouse(e, 502));
    on("mouseenter", e => mouse(e, 504));
    on("mouseleave", e => mouse(e, 505));
  }
  if (mask & 2) {
    const signal = node.events.signal;
    let last;
    on("mousemove", e => {
      if (!last) requestAnimationFrame(() => {
        if (!signal.aborted && node.isConnected) mouse(last, last.buttons ? 506 : 503);
        last = null;
      });
      last = e;
    });
  }
  if (mask & 32) {
    on("focus", () => control.blur());
  } else if (mask & 76) {
    // Encode the opposite component as two bytes to avoid unpaired UTF-16 surrogates.
    function focus(e, code) {
      const other = e.relatedTarget?.awtFocusId || 0;
      emit(code, other & 255, other >> 8);
    }
    on("focus", e => focus(e, 1004));
    on("blur", e => focus(e, 1005));
  }
  // Leave ordinary Tab navigation to the browser. Explicit AWT policies
  // resolve the destination in Java and return a focus request.
  if (mask & (128 | 256)) {
    on("keydown", e => {
      if (e.key !== "Tab" || e.isComposing || e.ctrlKey || e.altKey || e.metaKey) return;
      e.preventDefault();
      if (mask & 128) {
        e.stopImmediatePropagation();
        emit(9, e.shiftKey ? 1 : 0);
      }
    });
  }
  if (mask & 512) {
    const signal = node.events.signal;
    let pending = null;
    on("wheel", e => {
      const delta = Math.abs(e.deltaY) >= Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
      if (!delta) return;
      const block = e.deltaMode === 2 ? 1 : 0;
      const amount = block ? 1 : 3;
      const raw = e.deltaMode === 0 ? delta / 100 : delta;
      const steps = raw > 0 ? Math.max(1, Math.round(raw)) : Math.min(-1, Math.round(raw));
      if (!pending) {
        pending = {mods: modifiers(e), x: position(e.offsetX), y: position(e.offsetY), block, amount, steps};
        requestAnimationFrame(() => {
          const batch = pending;
          pending = null;
          if (!batch || signal.aborted || !node.isConnected) return;
          const clamped = Math.max(-16383, Math.min(16383, batch.steps));
          if (clamped !== 0) emit(507, batch.mods, batch.x, batch.y, batch.block, batch.amount, 16384 + clamped);
        });
      } else {
        pending.mods = modifiers(e);
        pending.x = position(e.offsetX);
        pending.y = position(e.offsetY);
        pending.steps += steps;
      }
    });
  }
  if (mask & 4) {
    function key(e, code) {
      if (e.isComposing) return;
      const special = {Enter: 10, Backspace: 8, Tab: 9, Delete: 127, Escape: 27};
      const char = e.key.length === 1 ? e.key.charCodeAt(0) : (special[e.key] ?? 65535);
      emit(code, modifiers(e), special[e.key] ?? e.keyCode, char);
      if (code === 401 && char !== 65535) emit(400, modifiers(e), 0, char);
    }
    on("keydown", e => key(e, 401));
    on("keyup", e => key(e, 402));
  }
}

const cursorNames = ["default", "crosshair", "text", "wait", "sw-resize", "se-resize",
  "nw-resize", "ne-resize", "n-resize", "s-resize", "w-resize", "e-resize", "pointer", "move"];

const MAX_CANVAS = 4096;
const VALID_LAYOUTS = new Set(["flow", "border", "grid", "card", "gridbag", "fixed", ""]);

function boundedInt(v, min, max) {
  const n = Number(v);
  if (!Number.isInteger(n) || n < min || n > max) return null;
  return n;
}

function cssColor(value) {
  if (!value) return "";
  const n = Number(value);
  if (!Number.isFinite(n)) return "";
  return "rgba(" + [(n >> 16) & 255, (n >> 8) & 255, n & 255, (n >>> 24) / 255].join(",") + ")";
}

function fontSpec(style, size, name) {
  if (!Number.isFinite(size) || !(size > 0)) return null;
  const clamped = Math.min(MAX_CANVAS, size);
  const logical = new Map([
    ["dialog", "system-ui"], ["dialoginput", "monospace"], ["serif", "serif"],
    ["sansserif", "sans-serif"], ["monospaced", "monospace"]
  ]);
  const clean = typeof name === "string" ? name : "";
  const family = logical.get(clean.toLowerCase()) || CSS.escape(clean) || "system-ui";
  return {
    italic: (style & 2) ? "italic" : "normal",
    bold: (style & 1) ? "bold" : "normal",
    size: clamped + "px",
    family
  };
}

function cssFont(style, size, name) {
  const spec = fontSpec(style, size, name);
  if (!spec) return "";
  return (spec.italic === "italic" ? "italic " : "") + (spec.bold === "bold" ? "bold " : "") + spec.size + " " + spec.family;
}

function appearance(node, foreground, background, cursor, style, size, name) {
  node.style.color = cssColor(foreground);
  node.style.backgroundColor = cssColor(background);
  node.style.cursor = cursorNames[cursor] || "";
  const spec = fontSpec(style, size, name);
  if (spec) {
    node.style.fontStyle = spec.italic;
    node.style.fontWeight = spec.bold;
    node.style.fontSize = spec.size;
    node.style.fontFamily = spec.family;
  } else {
    node.style.fontStyle = node.style.fontWeight = node.style.fontSize = node.style.fontFamily = "";
  }
  if (node.tagName === "LABEL") node.firstChild.style.cursor = node.style.cursor;
}

let measuring;
function measureFont(data) {
  const [, mode, style, size, name, ...text] = data.split("\t");
  if (!measuring) measuring = document.createElement("canvas").getContext("2d");
  measuring.font = cssFont(+style, +size, name) || "1px system-ui";
  const pixels = n => +size > 0 ? Math.min(2147483647, Math.max(0, Math.round(n))) : 0;
  let result;
  if (mode === "widths") {
    result = Array.from({length: 256}, (_, i) => pixels(measuring.measureText(String.fromCharCode(i)).width));
  } else {
    const metrics = measuring.measureText(text.join("\t"));
    const sample = measuring.measureText("Mg");
    result = [pixels(metrics.width), pixels(sample.fontBoundingBoxAscent ?? sample.actualBoundingBoxAscent),
      pixels(sample.fontBoundingBoxDescent ?? sample.actualBoundingBoxDescent)];
  }
  // This is a reply to a blocked guest call, not a new user action.
  socket.send(JSON.stringify([0, 13, result]));
}

function update(message) {
  const [kind,id,parent,x,y,w,h,positioned,visible,enabled,checked,layout,region,columns,name,description,...rest] = message.split("\t");
  if (!kind || !id || description === undefined) return;
  const value = rest.join("\t");
  const node = nodes.get(id) || create(kind, id);
  const owner = nodes.get(parent) || root;
  let container = owner.contentBox || owner;
  if (kind === "menubar") container = owner.menuBox || container;
  if (kind === "popup") {
    container = owner.closest("dialog") || root;
    node.invoker = owner;
    node.anchorX = Number.isFinite(+x) ? +x : 0;
    node.anchorY = Number.isFinite(+y) ? +y : 0;
  }
  node.awtParent = parent !== "0" && !kind.startsWith("menu") && kind !== "popup" ? +parent : 0;
  if (node.hasAppearance) {
    appearance(node, "", "", -1, 0, 0, "");
    node.hasAppearance = false;
  }
  node.removeAttribute("dir");
  node.nextMask = 0;
  seen.add(id);
  const last = previous.get(container);
  const next = last ? last.nextElementSibling : container.querySelector(":scope > [id]");
  if (next !== node) container.insertBefore(node, next);
  previous.set(container, node);
  const control = kind === "checkbox" || kind === "menucheck" ? node.firstChild : node;
  node.hidden = visible !== "true";
  control.disabled = enabled !== "true" || owner.inert;
  node.inert = control.disabled;
  // Give the applet a named landmark without changing native keyboard behavior.
  if (kind === "applet") node.setAttribute("role", name ? "region" : "group");
  if (name || (kind === "popup" && value)) control.setAttribute("aria-label", name || value);
  else control.removeAttribute("aria-label");
  if (description) control.setAttribute("aria-description", description);
  else control.removeAttribute("aria-description");
  node.style.width = +w > 0 ? w + "px" : "";
  node.style.height = +h > 0 ? h + "px" : "";
  node.style.position = "";
  node.style.gridArea = "";
  if (node.gridBagChild) {
    node.style.margin = node.style.justifySelf = node.style.alignSelf = "";
    node.gridBagChild = false;
  }
  if ((positioned === "true" && container !== root) || container.className === "fixed") {
    node.style.position = "absolute";
    node.style.left = x + "px";
    node.style.top = y + "px";
  }
  if (container.className === "gridbag") {
    node.gridBagChild = true;
    node.style.position = "";
    if (!node.style.width) node.style.width = "max-content";
  }
  if (container.className === "border") {
    node.style.gridArea = ["North","West","South","East"].includes(region) ? region.toLowerCase() : "center";
  }
  if (kind === "menuitem" || kind === "menucheck") {
    control.shortcut = +columns;
    const key = Math.abs(control.shortcut);
    if ((key >= 48 && key <= 57) || (key >= 65 && key <= 90)) {
      const suffix = (control.shortcut < 0 ? "Shift+" : "") + String.fromCharCode(key);
      control.setAttribute("aria-keyshortcuts", "Control+" + suffix + " Meta+" + suffix);
    } else control.removeAttribute("aria-keyshortcuts");
  }
  if (kind === "frame") {
    node.classList.toggle("active", checked === "true");
    node.querySelector("h2").textContent = name || value || "JavaWC";
    if (checked === "true") document.title = value || "JavaWC";
  }
  if (kind === "menu") {
    if (node.firstChild.textContent !== value) node.firstChild.textContent = value;
    node.firstChild.setAttribute("aria-disabled", String(node.inert));
  } else if (kind === "menuitem" && value === "-") {
    node.disabled = true;
    node.setAttribute("role", "separator");
    node.textContent = "";
  } else if (kind === "menuitem" || kind === "button" || kind === "label") {
    node.removeAttribute("role");
    if (node.textContent !== value) node.textContent = value;
  } else if (kind === "text" || kind === "area") {
    if (!node.composing && !(node.lastEdit > received)) {
      if (node.value !== value && (node.editState || node.value === node.defaultValue ||
          document.activeElement !== node)) node.value = value;
      node.defaultValue = value;
    }
    if (kind === "text") node.size = +columns || 20;
    else node.cols = +columns || 20;
  } else if (kind === "checkbox" || kind === "menucheck") {
    const grouped = kind === "checkbox" && +columns;
    const type = grouped ? "radio" : "checkbox";
    const group = grouped ? "group-" + columns : "";
    if (control.type !== type) control.type = type;
    if (control.name !== group) control.name = group;
    if (lastToggle <= received) control.checked = checked === "true";
    node.lastChild.data = value;
  } else if (["frame", "applet", "panel", "dialog"].includes(kind)) {
    if (kind === "dialog") {
      node.querySelector("h2").textContent = name || value;
      node.modal = checked === "true";
    }
    const box = node.contentBox || node;
    const safeLayout = VALID_LAYOUTS.has(layout) ? layout : "";
    if (box.className !== safeLayout) {
      box.style.gridTemplateRows = box.style.gridTemplateColumns = box.style.gap = box.style.justifyContent = box.style.padding = "";
      box.className = safeLayout;
    }
  }
  current = node;
}

// Supplemental messages follow their component in the same render pass.
function configure(data) {
  const [type, id, a, b, c, ...rest] = data.split("\t");
  const target = nodes.get(id);
  const node = type === "input" ? target : (target?.contentBox || target);
  switch (type) {
    case "appearance": {
      if (!target) break;
      appearance(target, a, b, +c, +rest[0], +rest[1], rest[2]);
      target.hasAppearance = true;
      break;
    }
    case "refresh":
      // Layout callbacks can update the display before the next input.
      // The matching ready restores the current sequence number.
      received--;
      break;
    case "bounds":
      boundsSequence = +id;
      break;
    case "direction":
      if (target && (a === "ltr" || a === "rtl")) target.dir = a;
      break;
    case "focus":
      if (target) requestedFocus = target;
      break;
    case "input":
      if (target) target.nextMask = +a;
      break;
    case "patch": {
      if (!target) break;
      const pw = boundedInt(a, 1, MAX_CANVAS), ph = boundedInt(b, 1, MAX_CANVAS);
      const px = pw === null ? null : boundedInt(c, 0, pw - 1);
      const py = ph === null ? null : boundedInt(rest[0], 0, ph - 1);
      if (pw !== null && ph !== null && px !== null && py !== null) {
        target.pendingPatch = { w: pw, h: ph, x: px, y: py };
      }
      break;
    }
    case "edit":
      if (!node) break;
      node.readOnly = a !== "true";
      // Older guests send no selection and still commit on change or Enter.
      if (rest.length >= 3 && !node.composing && !(node.lastEdit > received)) {
        const [start, end, caret] = rest.map(Number);
        const reverse = start !== end && caret === start;
        if (node.selectionStart !== start || node.selectionEnd !== end ||
            (start !== end && (node.selectionDirection === "backward") !== reverse))
          node.setSelectionRange(start, end, reverse ? "backward" : "forward");
        node.editState = textState(node);
      }
      if (node.tagName === "TEXTAREA") {
        node.rows = +b || 2;
        node.wrap = +c === 0 || +c === 2 ? "off" : "soft";
        node.style.overflowY = +c >= 2 ? "hidden" : "auto";
        node.style.overflowX = +c === 1 || +c === 3 ? "hidden" : "auto";
      }
      break;
    case "options":
      if (!node || node.lastEdit > received) break;
      node.multiple = b === "true";
      node.size = +a || 1;
      while (node.options.length > +c) node.remove(node.options.length - 1);
      break;
    case "option": {
      if (!node || node.lastEdit > received) break;
      const option = node.options[+a] || node.appendChild(document.createElement("option"));
      const label = [c, ...rest].join("\t");
      if (option.textContent !== label) option.textContent = label;
      option.defaultSelected = b === "true";
      option.selected = option.defaultSelected;
      break;
    }
    case "range":
      if (!node) break;
      node.min = b;
      node.max = c;
      if (!(node.lastEdit > received)) node.value = rest[0];
      node.style.writingMode = +a === 1 ? "vertical-lr" : "horizontal-tb";
      break;
    case "scroll":
      if (!node) break;
      node.style.overflow = ["auto", "scroll", "hidden"][+a] || "auto";
      node.allowWheel = b === "true";
      if (c === "true") {
        node.lastPosition = rest.join(",");
        node.scrollTo(+rest[0], +rest[1]);
      }
      break;
    case "bag":
      if (!node) break;
      if (a === "false") node.lastGeometry = null;
      gridBags.set(node, {id, report: a !== undefined, cells: [], tracks: [[], []], weights: []});
      node.style.gridTemplateRows = node.style.gridTemplateColumns = "";
      break;
    case "bagtrack": {
      if (!node || !gridBags.has(node)) break;
      const axis = boundedInt(a, 0, 1), track = boundedInt(b, 0, 4095);
      const size = Number(c), weight = Number(rest[0]);
      if (axis === null || track === null || !Number.isFinite(size) || !Number.isFinite(weight)) break;
      gridBags.get(node).tracks[axis][track] = {size: Math.max(0, size), weight: Math.max(0, weight)};
      break;
    }
    case "bagcell": {
      if (!node || !gridBags.has(node)) break;
      const [w, h, wx, wy, anchor, fill, t, l, bottom, r, px, py, minW = -1, minH = -1, baseline = -1] = rest.map(Number);
      gridBags.get(node).cells.push({
        id: a, grid: [+b, +c], span: [w, h], weight: [wx, wy], anchor, fill,
        // AWT Insets use top, left, bottom, right. CSS uses clockwise order.
        margin: [t, r, bottom, l], pad: [px, py], min: [minW, minH], baseline
      });
      break;
    }
    case "cardgap":
      if (!node) break;
      node.style.padding = Math.max(0, +b || 0) + "px " + Math.max(0, +a || 0) + "px";
      break;
    case "flow":
      if (!node) break;
      node.style.justifyContent = ["flex-start", "center", "flex-end", "start", "end"][+a] || "center";
      node.style.padding = Math.max(0, +c || 0) + "px " + Math.max(0, +b || 0) + "px";
      node.style.gap = Math.max(0, +c || 0) + "px " + Math.max(0, +b || 0) + "px";
      break;
    case "border":
      if (!node) break;
      node.style.gap = Math.max(0, +c || 0) + "px " + Math.max(0, +b || 0) + "px";
      break;
    case "grid":
      if (!node) break;
      node.style.gridTemplateColumns = "repeat(" + Math.max(1, Math.min(4096, Math.trunc(+a) || 1)) + ", minmax(0,1fr))";
      node.style.gap = Math.max(0, +c || 0) + "px " + Math.max(0, +b || 0) + "px";
      break;
    default:
      update(data);
  }
}

function reportBounds(sequence) {
  if (socket.readyState !== WebSocket.OPEN) return;
  // Each content box is positioned, so offsets are local to the Java
  // parent and stay stable when the document or a ScrollPane scrolls.
  const rows = [];
  for (const [id, node] of nodes) {
    if (!node.awtParent || !node.getClientRects().length) continue;
    if (rows.length === 4096) {
      socket.send(JSON.stringify([sequence | 1, 12, rows]));
      rows.length = 0;
    }
    rows.push([+id, node.awtParent, node.offsetLeft, node.offsetTop, node.offsetWidth, node.offsetHeight]);
  }
  if (rows.length) socket.send(JSON.stringify([sequence, 12, rows]));
}

async function render(data) {
  if (data instanceof Blob) {
    const bitmap = await createImageBitmap(data);
    try {
      if (!current || bitmap.width > MAX_CANVAS || bitmap.height > MAX_CANVAS) return;
      let canvas = current.querySelector(":scope > canvas");
      if (!canvas) {
        canvas = document.createElement("canvas");
        if (current.className) canvas.className = "backdrop";
        current.prepend(canvas);
      }
      const patch = current.pendingPatch;
      current.pendingPatch = null;
      if (patch) {
        if (patch.x + bitmap.width > patch.w || patch.y + bitmap.height > patch.h) return;
        if (canvas.width !== patch.w || canvas.height !== patch.h) {
          canvas.width = patch.w;
          canvas.height = patch.h;
        }
        const ctx = canvas.getContext("2d");
        ctx.clearRect(patch.x, patch.y, bitmap.width, bitmap.height);
        ctx.drawImage(bitmap, patch.x, patch.y);
      } else {
        canvas.width = bitmap.width;
        canvas.height = bitmap.height;
        canvas.getContext("2d").drawImage(bitmap, 0, 0);
      }
    } finally {
      bitmap.close();
    }
  } else if (data === "ready") {
    received++;
    for (const [id, node] of nodes) {
      if (!seen.has(id)) {
        if (node instanceof HTMLDialogElement) node.close();
        if (node.matches(".popup:popover-open")) {
          node.onbeforetoggle = null;
          node.hidePopover();
          node.invoker.focus();
        }
        node.parentNode?.removeChild(node);
        nodes.delete(id);
        node.events?.abort();
      } else {
        bindInput(node, id, node.nextMask);
        if (node.classList.contains("popup") && !node.matches(":popover-open")) {
          const rect = node.invoker.getBoundingClientRect();
          node.showPopover();
          node.style.left = Math.max(0, Math.min(innerWidth - node.offsetWidth, rect.left + node.anchorX)) + "px";
          node.style.top = Math.max(0, Math.min(innerHeight - node.offsetHeight, rect.top + node.anchorY)) + "px";
          node.querySelector("button:enabled, input:enabled, summary")?.focus();
        }
        if (node instanceof HTMLDialogElement && !node.open) {
          if (node.modal) node.showModal();
          else node.show();
        }
      }
    }
    // Resolve inner panels first so their preferred sizes reach the parent.
    for (const [box, bag] of Array.from(gridBags).reverse()) {
      for (const cell of bag.cells) cell.node = nodes.get(cell.id);
      layoutGridBag(box, bag);
    }
    // Reports have no reply and must not advance the input sequence.
    for (const [box, bag] of gridBags) {
      if (!bag.report || !box.getClientRects().length) continue;
      const report = JSON.stringify([+bag.id, 11, gridGeometry(box, bag)]);
      if (box.lastGeometry !== report && socket.readyState === WebSocket.OPEN) {
        socket.send(report);
        box.lastGeometry = report;
      }
    }
    gridBags.clear();
    if (boundsSequence !== null) {
      reportBounds(boundsSequence);
      boundsSequence = null;
    }
    if (requestedFocus) {
      const control = requestedFocus.tagName === "LABEL" ? requestedFocus.firstChild : requestedFocus;
      if (control.tabIndex < 0) control.tabIndex = -1;
      control.focus();
      requestedFocus = null;
    }
    seen.clear();
    previous.clear();
    ready = true;
    statusLine.textContent = status;
  } else if (data.startsWith("metrics\t")) {
    measureFont(data);
  } else if (data.startsWith("status\t")) {
    status = data.slice(7);
  } else {
    configure(data);
  }
}

let pending = Promise.resolve();
socket.onopen = () => { statusLine.textContent = "Starting Java…"; };
socket.onmessage = e => {
  pending = pending.then(() => render(e.data)).catch(() => {
    statusLine.textContent = "Display update failed";
    socket.close();
  });
};
socket.onclose = () => {
  pending.then(() => {
    for (const dialog of root.querySelectorAll("dialog[open]")) dialog.close();
    root.inert = true;
    statusLine.textContent = ready ? "Disconnected" : "Unable to open display. Check the server log and close other sessions.";
  });
};
