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
    node.onchange = () => send(id, 2, node.value);
    node.onkeydown = e => {
      if (kind === "text" && !e.isComposing && e.key === "Enter") send(id, 1, node.value);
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

function update(message) {
  const [kind,id,parent,x,y,w,h,positioned,visible,enabled,checked,layout,region,columns,name,description,...rest] = message.split("\t");
  const value = rest.join("\t");
  const node = nodes.get(id) || create(kind, id);
  const owner = nodes.get(parent) || root;
  let container = owner.contentBox || owner;
  if (kind === "menubar") container = owner.menuBox;
  if (kind === "popup") {
    container = owner.closest("dialog") || root;
    node.invoker = owner;
    node.anchorX = +x;
    node.anchorY = +y;
  }
  node.awtParent = parent !== "0" && !kind.startsWith("menu") && kind !== "popup" ? +parent : 0;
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
    if (!(node.lastEdit > received)) {
      if (node.value === node.defaultValue || document.activeElement !== node) node.value = value;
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
    if (box.className !== layout) {
      box.style.gridTemplateRows = box.style.gridTemplateColumns = box.style.gap = box.style.justifyContent = box.style.padding = "";
      box.className = layout;
    }
  }
  current = node;
}

// Supplemental messages follow their component in the same render pass.
function configure(data) {
  const [type, id, a, b, c, ...rest] = data.split("\t");
  const node = type === "input" ? nodes.get(id) : (nodes.get(id)?.contentBox || nodes.get(id));
  switch (type) {
    case "refresh":
      // Layout callbacks can update the display before the next input.
      // The matching ready restores the current sequence number.
      received--;
      break;
    case "bounds":
      boundsSequence = +id;
      break;
    case "direction":
      nodes.get(id).dir = a;
      break;
    case "focus":
      requestedFocus = nodes.get(id);
      break;
    case "input":
      node.nextMask = +a;
      break;
    case "edit":
      node.readOnly = a !== "true";
      if (node.tagName === "TEXTAREA") {
        node.rows = +b || 2;
        node.wrap = +c === 0 || +c === 2 ? "off" : "soft";
        node.style.overflowY = +c >= 2 ? "hidden" : "auto";
        node.style.overflowX = +c === 1 || +c === 3 ? "hidden" : "auto";
      }
      break;
    case "options":
      if (node.lastEdit > received) break;
      node.multiple = b === "true";
      node.size = +a || 1;
      while (node.options.length > +c) node.remove(node.options.length - 1);
      break;
    case "option": {
      if (node.lastEdit > received) break;
      const option = node.options[+a] || node.appendChild(document.createElement("option"));
      const label = [c, ...rest].join("\t");
      if (option.textContent !== label) option.textContent = label;
      option.defaultSelected = b === "true";
      option.selected = option.defaultSelected;
      break;
    }
    case "range":
      node.min = b;
      node.max = c;
      if (!(node.lastEdit > received)) node.value = rest[0];
      node.style.writingMode = +a === 1 ? "vertical-lr" : "horizontal-tb";
      break;
    case "scroll":
      node.style.overflow = ["auto", "scroll", "hidden"][+a];
      node.allowWheel = b === "true";
      if (c === "true") {
        node.lastPosition = rest.join(",");
        node.scrollTo(+rest[0], +rest[1]);
      }
      break;
    case "bag":
      if (a === "false") node.lastGeometry = null;
      gridBags.set(node, {id, report: a !== undefined, cells: [], tracks: [[], []], weights: []});
      node.style.gridTemplateRows = node.style.gridTemplateColumns = "";
      break;
    case "bagtrack":
      if (+b >= 4096) throw new RangeError("GridBagLayout exceeds 4096 tracks");
      gridBags.get(node).tracks[+a][+b] = {size: Math.max(0, +c), weight: Math.max(0, +rest[0])};
      break;
    case "bagcell": {
      const [w, h, wx, wy, anchor, fill, t, l, bottom, r, px, py, minW = -1, minH = -1, baseline = -1] = rest.map(Number);
      gridBags.get(node).cells.push({
        id: a, grid: [+b, +c], span: [w, h], weight: [wx, wy], anchor, fill,
        // AWT Insets use top, left, bottom, right. CSS uses clockwise order.
        margin: [t, r, bottom, l], pad: [px, py], min: [minW, minH], baseline
      });
      break;
    }
    case "cardgap":
      node.style.padding = b + "px " + a + "px";
      break;
    case "flow":
      node.style.justifyContent = ["flex-start", "center", "flex-end", "start", "end"][+a] || "center";
      node.style.padding = c + "px " + b + "px";
      node.style.gap = c + "px " + b + "px";
      break;
    case "border":
      node.style.gap = c + "px " + b + "px";
      break;
    case "grid":
      node.style.gridTemplateColumns = "repeat(" + Math.max(1, +a) + ", minmax(0,1fr))";
      node.style.gap = c + "px " + b + "px";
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
    let canvas = current.querySelector(":scope > canvas");
    if (!canvas) {
      canvas = document.createElement("canvas");
      if (current.className) canvas.className = "backdrop";
      current.prepend(canvas);
    }
    canvas.width = bitmap.width;
    canvas.height = bitmap.height;
    canvas.getContext("2d").drawImage(bitmap, 0, 0);
    bitmap.close();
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
