// Resolve relative coordinates against occupied rows and columns. The first
// pass finds the extent. The second expands RELATIVE and REMAINDER spans.
function placeCells(cells, limits) {
  const edges = [[], []];
  const extent = [0, 0];
  let row = -1, column = -1;
  for (const cell of cells) {
    const pos = cell.grid.slice();
    const size = cell.span.map(n => Math.max(1, n));
    if (pos[0] < 0 && pos[1] < 0) {
      if (column >= 0) pos[0] = column;
      else pos[1] = Math.max(0, row);
    }
    function expand(axis) {
      if (limits && cell.span[axis] <= 0) {
        size[axis] = Math.max(1, limits[axis] - pos[axis] + cell.span[axis]);
      }
      if (pos[axis] + size[axis] > 4096) throw new RangeError("GridBagLayout exceeds 4096 tracks");
    }
    for (let axis = 0; axis < 2; axis++) {
      if (pos[axis] >= 0) continue;
      const other = 1 - axis;
      expand(other);
      let edge = 0;
      for (let j = pos[other]; j < pos[other] + size[other]; j++) {
        edge = Math.max(edge, edges[axis][j] || 0);
      }
      pos[axis] = edge - pos[axis] - 1;
    }
    for (let axis = 0; axis < 2; axis++) {
      expand(axis);
      const end = pos[axis] + size[axis];
      extent[axis] = Math.max(extent[axis], end);
      for (let j = pos[axis]; j < end; j++) edges[1 - axis][j] = pos[1 - axis] + size[1 - axis];
    }
    if (!cell.span[0] && !cell.span[1]) row = column = -1;
    else if (!cell.span[1] && row < 0) column = pos[0] + size[0];
    else if (!cell.span[0] && column < 0) row = pos[1] + size[1];
    cell.pos = pos;
    cell.size = size;
  }
  return extent;
}

// A spanning component contributes only the weight and minimum size still
// missing after shorter spans. With no weights the last track absorbs it.
function gridTracks(bag, axis, tracks, length, available) {
  const {cells} = bag;
  const weights = Array.from({length}, (_, i) => tracks[i]?.weight || 0);
  const pixels = Array.from({length}, (_, i) => tracks[i]?.size || 0);
  const minimum = pixels.slice();
  const sorted = cells.slice().sort((a, b) => a.size[axis] - b.size[axis]);
  for (const cell of sorted) {
    const start = cell.pos[axis], end = start + cell.size[axis];
    const total = list => list.slice(start, end).reduce((a, b) => a + b, 0);
    function increase(list, minimum) {
      let delta = minimum - total(list);
      if (!(delta > 0)) return;
      let sum = total(weights);
      for (let j = start; j < end && sum > 0; j++) {
        const part = delta * weights[j] / sum;
        sum -= weights[j];
        list[j] += part;
        delta -= part;
      }
      list[end - 1] += delta;
    }
    increase(weights, cell.weight[axis]);
    increase(pixels, cell.extent[axis]);
    increase(minimum, cell.minimum[axis]);
  }
  bag.weights[axis] = weights;
  const total = weights.reduce((a, b) => a + b, 0);
  // When preferred sizes no longer fit, distribute space starting with
  // minimum sizes. A hidden container has no measurable area yet.
  const preferred = pixels.reduce((a, b) => a + b, 0);
  const sizes = available > 0 && available < preferred ? minimum : pixels;
  const base = sizes.reduce((a, b) => a + b, 0);
  return sizes.map((n, i) => {
    if (!weights[i]) return n + "px";
    const ratio = weights[i] / total;
    return "max(" + minimum[i] + "px, calc(" + n + "px + (100% - " + base + "px) * " + ratio + "))";
  }).join(" ");
}

// CSS exposes a control's baseline through an inline formatting context.
// Measure only baseline-aligned HTML controls, leaving the live DOM and
// keyboard focus untouched. Custom components supply getBaseline in Java.
function alignBaselines(box, cells) {
  const rows = new Map();
  const probes = [];
  for (const cell of cells) {
    if (cell.anchor < 256 || cell.anchor > 2304) continue;
    const row = cell.pos[1];
    if (!rows.has(row)) rows.set(row, []);
    rows.get(row).push(cell);
    if (cell.anchor > 768 || cell.baseline >= 0 ||
        !cell.node.matches("button, input, label, span, select, textarea")) continue;
    const probe = document.createElement("div");
    probe.className = "baseline-probe";
    probe.inert = true;
    const sample = cell.node.cloneNode(true);
    sample.removeAttribute("id");
    for (const input of sample.querySelectorAll("input")) input.removeAttribute("name");
    sample.style.display = "inline-block";
    sample.style.width = cell.preferred[0] + "px";
    sample.style.height = cell.preferred[1] + "px";
    const marker = document.createElement("span");
    marker.style.display = "inline-block";
    probe.append(sample, marker);
    box.append(probe);
    probes.push({probe, cell, sample, marker});
  }
  for (const {cell, sample, marker} of probes) {
    cell.baseline = marker.getBoundingClientRect().top - sample.getBoundingClientRect().top;
  }
  for (const {probe} of probes) probe.remove();
  for (const group of rows.values()) {
    if (!group.some(cell => cell.baseline >= 0)) continue;
    let ascent = 0;
    for (const cell of group) {
      const [top, , bottom] = cell.margin;
      if (cell.anchor >= 1792) continue;
      if (cell.anchor >= 1024) ascent = Math.max(ascent, top + cell.preferred[1] + bottom);
      else if (cell.baseline >= 0) ascent = Math.max(ascent, top + cell.baseline);
    }
    for (const cell of group) {
      const [top, , bottom] = cell.margin;
      if (cell.anchor >= 1792) cell.margin[0] = ascent + top;
      else if (cell.anchor >= 1024) cell.margin[0] = ascent - cell.preferred[1] - bottom;
      else if (cell.baseline >= 0) cell.margin[0] = ascent - cell.baseline;
      else continue;
      cell.aligned = true;
    }
  }
}

function layoutGridBag(box, bag) {
  const {cells, tracks} = bag;
  const extent = placeCells(cells);
  for (let axis = 0; axis < 2; axis++) {
    extent[axis] = Math.max(extent[axis], tracks[axis].length);
  }
  const finalExtent = placeCells(cells, extent);
  // Batch geometry reads before changing the grid. Browser metrics include
  // native control padding, the selected font and explicit preferred sizes.
  for (const cell of cells) {
    const {node, pad} = cell;
    cell.preferred = [node.offsetWidth + pad[0], node.offsetHeight + pad[1]];
  }
  alignBaselines(box, cells);
  for (const cell of cells) {
    const [t, r, b, l] = cell.margin;
    const space = [l + r, t + b];
    cell.extent = cell.preferred.map((n, axis) => n + space[axis]);
    cell.minimum = cell.min.map((n, axis) => {
      if (n >= 0) return n + cell.pad[axis] + space[axis];
      const flexible = cell.fill === 1 || cell.fill === 2 + axis;
      return flexible ? cell.pad[axis] + space[axis] : cell.extent[axis];
    });
  }
  const available = [box.clientWidth, box.clientHeight];
  const template = axis => gridTracks(bag, axis, tracks[axis],
    Math.max(extent[axis], finalExtent[axis]), available[axis]);
  box.style.gridTemplateColumns = template(0);
  box.style.gridTemplateRows = template(1);
  for (const {node, pos, size, margin, anchor, fill, preferred, aligned} of cells) {
    const style = node.style;
    style.gridColumn = (pos[0] + 1) + " / span " + size[0];
    style.gridRow = (pos[1] + 1) + " / span " + size[1];
    style.margin = margin.map(n => n + "px").join(" ");
    // WEST and EAST stay physical. START, END and baseline variants follow dir.
    const horizontal = [16, 17, 18].includes(anchor) ? "left"
      : [12, 13, 14].includes(anchor) ? "right"
      : [21, 23, 25, 512, 1280, 2048].includes(anchor) ? "start"
      : [22, 24, 26, 768, 1536, 2304].includes(anchor) ? "end" : "center";
    const top = [11, 12, 18, 19, 23, 24].includes(anchor);
    const bottom = [14, 15, 16, 20, 25, 26].includes(anchor);
    const wide = fill === 1 || fill === 2;
    const tall = !aligned && (fill === 1 || fill === 3);
    style.justifySelf = wide ? "stretch" : horizontal;
    style.alignSelf = tall ? "stretch" : top || aligned ? "start" : bottom ? "end" : "center";
    style.width = wide ? "auto" : "min(" + Math.max(0, preferred[0]) + "px, 100% - " + (margin[1] + margin[3]) + "px)";
    style.height = tall ? "auto" : "min(" + Math.max(0, preferred[1]) + "px, 100% - " + (margin[0] + margin[2]) + "px)";
  }
}

// Read resolved track sizes after all parent grids have been placed. Round
// cumulative edges so fractional pixels do not accumulate across columns.
function gridGeometry(box, bag) {
  const style = getComputedStyle(box);
  const origin = [];
  const axes = [style.gridTemplateColumns, style.gridTemplateRows].map((template, axis) => {
    const lengths = template === "none" ? [] : template.split(" ");
    let edge = 0;
    const tracks = lengths.map((length, i) => {
      const start = Math.round(edge);
      edge += parseFloat(length);
      return [Math.round(edge) - start, bag.weights[axis][i] || 0];
    });
    const available = axis === 0 ? box.clientWidth : box.clientHeight;
    origin.push(Math.trunc((available - Math.round(edge)) / 2));
    return tracks;
  });
  return {origin, rtl: style.direction === "rtl", axes};
}
