'use strict';
/* Obsidian Graphs: graphs, Warframe build tables and Sankey diagrams in code blocks.
 *   Graphs: graph-pie, graph-scale, graph-grid, graph-venn, graph-nested, graph-radar (+ old radar-chart blocks).
 *   Warframe Build Grid: warframe-build. Data and images come from wiki.warframe.com.
 *   Sankey Flow: sankey, sankeymatic. Layout engine and syntax are ported from SankeyMATIC
 *   (https://github.com/nowthis/sankeymatic, Copyright (c) 2014-2024, Steve Bogart, ISC License: see LICENSE).
 * Warframe Build Grid and Sankey Flow run as child plugins: they keep their own command ids, settings pages
 * and settings (key = part id in this plugin's data.json).
 */
const {
  Plugin, PluginSettingTab, Setting, Notice, FuzzySuggestModal, MarkdownRenderChild, MarkdownRenderer, Menu,
  EditorSuggest, Platform, setIcon, parseYaml, requestUrl, TFile,
} = require('obsidian');

// Graph core (no Obsidian API: the tests run it alone). Its DOM, value and YAML helpers are also used by the other parts.
// ==CORE START==
const OG = (() => {
  const W = 1702.8; // graph area width (mockup units)
  const H = 1290; // graph area height
  const SVGNS = 'http://www.w3.org/2000/svg';
  const TYPES = ['pie', 'scale', 'grid', 'venn', 'nested', 'radar'];
  const TYPE_NAMES = { pie: 'Pie chart', scale: 'Scale', grid: 'Grid', venn: 'Venn diagram', nested: 'Nested circles', radar: 'Radar chart' };
  // First four colors are from the mockup.
  const PIE_COLORS = ['#9fc5d5', '#d39399', '#ccd88a', '#9eda86', '#b8a6d9', '#e8b88e', '#8fd3c4', '#e3a6c9', '#a8b6e0', '#d9c68f', '#c4c4c4', '#f0a3a3'];
  // Radar shapes: first one in the text color, then theme colors (with fallbacks).
  const RADAR_COLORS = ['var(--text-normal)', 'var(--color-blue, #4e79a7)', 'var(--color-red, #e15759)', 'var(--color-green, #59a14f)', 'var(--color-orange, #f28e2b)', 'var(--color-purple, #b07aa1)', 'var(--color-yellow, #edc948)', 'var(--color-cyan, #76b7b2)'];
  const LIMITS = { segments: 12, lines: 12, cols: 10, rows: 10, venn: 4, nested: 6, stepsMin: 2, stepsMax: 15, axesMin: 3, axesMax: 12, radarStepsMax: 10, shapes: 8 };

  // Box icons, 100 x 100 box. Check and cross are traced from the mockup.
  const ICONS = {
    check: { title: 'Check mark', svg: '<polygon points="70.91,26.65 44.15,53.43 32.88,42.14 21.59,53.43 41.54,73.35 78.41,36.46"/>' },
    cross: { title: 'Cross', svg: '<polygon points="26.11,35.48 35.48,26.11 50.01,40.63 64.52,26.11 73.89,35.48 59.38,50.01 73.89,64.54 64.52,73.89 50.01,59.38 35.48,73.89 26.11,64.54 40.64,50.01"/>' },
    dot: { title: 'Dot', svg: '<circle cx="50" cy="50" r="13"/>' },
    dash: { title: 'Dash', svg: '<rect x="26" y="43.5" width="48" height="13"/>' },
  };
  const ICON_ALIASES = { check: 'check', tick: 'check', yes: 'check', '✓': 'check', '✔': 'check', cross: 'cross', x: 'cross', no: 'cross', '✗': 'cross', '✕': 'cross', dot: 'dot', circle: 'dot', dash: 'dash', minus: 'dash', '-': 'dash' };

  let uidCounter = 0;
  const uid = () => `og${Date.now().toString(36)}${++uidCounter}`;
  const cq = (v) => `${+((v / W) * 100).toFixed(4)}cqw`; // mockup units -> cqw of the graph area
  const letter = (k) => String.fromCharCode(65 + (k % 26));

  /* ---------- Values ---------- */
  const str = (v) => (v == null ? null : String(v).trim() || null);
  const num = (v) => {
    if (v == null || v === '') return null;
    const n = typeof v === 'number' ? v : parseFloat(String(v).replace(',', '.'));
    return Number.isFinite(n) ? n : null;
  };
  const COLOR_RE = /^(#[0-9a-f]{3,8}|[a-z]{3,20}|(?:rgb|hsl)a?\([\d\s.,%/+-]+\)|var\(--[a-z0-9-]+(?:,\s*#[0-9a-f]{3,8})?\))$/i;
  const color = (v) => { const s = str(v); return s && COLOR_RE.test(s) ? s : null; };
  const list = (v) => (Array.isArray(v) ? v : v == null ? [] : [v]);
  const isObj = (v) => !!v && typeof v === 'object' && !Array.isArray(v);
  const obj = (v) => (isObj(v) ? v : {});
  const clone = (o) => JSON.parse(JSON.stringify(o));
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const bitsOf = (mask) => { const out = []; for (let i = 0; mask >> i; i++) if (mask & (1 << i)) out.push(i); return out; };

  /* ---------- Colors ---------- */
  const hex2 = (n) => Math.round(clamp(n, 0, 255)).toString(16).padStart(2, '0');
  const rgbHex = (r, g, b) => `#${hex2(r)}${hex2(g)}${hex2(b)}`;
  function plainHex(c) {
    if (!c) return null;
    let m = /^#([0-9a-f])([0-9a-f])([0-9a-f])([0-9a-f])?$/i.exec(c);
    if (m) return `#${m[1]}${m[1]}${m[2]}${m[2]}${m[3]}${m[3]}`.toLowerCase();
    m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(c);
    return m ? `#${m[1].toLowerCase()}` : null;
  }
  function cssToHex(s) {
    let m = /rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)/i.exec(s || '');
    if (m) return rgbHex(+m[1], +m[2], +m[3]);
    m = /color\(srgb\s+([-\d.e]+)\s+([-\d.e]+)\s+([-\d.e]+)/i.exec(s || '');
    if (m) return rgbHex(m[1] * 255, m[2] * 255, m[3] * 255);
    return null;
  }
  // Any CSS color (also theme variables) -> #rrggbb. Needs a root element in the document.
  function toHex(c, root) {
    const p = plainHex(c);
    if (p || !c) return p;
    if (!root || !root.isConnected) return null;
    const probe = h('span', 'og-probe', root);
    probe.style.color = c;
    const out = cssToHex(getComputedStyle(probe).color);
    probe.remove();
    return out;
  }
  const rgbOf = (hex) => [1, 3, 5].map((k) => parseInt(hex.slice(k, k + 2), 16));
  function mixHex(cols) {
    const rgb = cols.map((c) => rgbOf(plainHex(c)));
    const avg = [0, 1, 2].map((k) => rgb.reduce((a, x) => a + x[k], 0) / rgb.length);
    return rgbHex(...avg);
  }
  function contrastText(c) {
    const p = plainHex(c);
    if (!p) return null;
    const lin = rgbOf(p).map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; });
    const lum = 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
    return lum > 0.36 ? '#1b1b1b' : '#f4f4f4';
  }
  const supportsMix = () => typeof CSS !== 'undefined' && !!CSS.supports && CSS.supports('color', 'color-mix(in srgb, red 50%, blue)');
  function mixCss(cols) {
    if (cols.length === 1) return cols[0];
    return `color-mix(in srgb, ${cols[0]} ${(100 / cols.length).toFixed(3)}%, ${mixCss(cols.slice(1))})`;
  }
  // Mix of several colors: hex in JS, else CSS color-mix (theme variables).
  function mixColors(cols) {
    if (cols.every((c) => plainHex(c))) return mixHex(cols);
    return supportsMix() ? mixCss(cols) : cols[0];
  }

  /* ---------- DOM ---------- */
  function h(tag, cls, parent, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    if (parent) parent.appendChild(e);
    return e;
  }
  const attrs = (e, a) => { for (const k in a) if (a[k] != null) e.setAttribute(k, a[k]); return e; };
  function svgEl(tag, a, parent) {
    const e = attrs(document.createElementNS(SVGNS, tag), a);
    if (parent) parent.appendChild(e);
    return e;
  }
  const clear = (el) => { while (el.firstChild) el.removeChild(el.firstChild); };
  const join = (a, b) => (b ? `${a} ${b}` : a);
  // Element with properties. key: data-og-key (the focus stays on it when the frame is drawn again); label: aria-label.
  function ctl(tag, cls, parent, props, key, label) {
    const e = Object.assign(h(tag, cls, parent), props);
    if (key) e.dataset.ogKey = key;
    if (label) e.setAttribute('aria-label', label);
    return e;
  }
  function iconSvg(name, parent) {
    const s = svgEl('svg', { viewBox: '0 0 100 100', class: 'og-cell-icon', 'aria-hidden': 'true' }, parent);
    s.innerHTML = ICONS[name] ? ICONS[name].svg : '';
    return s;
  }
  // Graph canvas: SVG plus an HTML label layer, both in mockup units.
  function canvas(stage, vbY, vbH) {
    const c = h('div', 'og-canvas', stage);
    c.style.aspectRatio = `${W} / ${vbH}`;
    const svg = svgEl('svg', { viewBox: `0 ${vbY} ${W} ${vbH}`, class: 'og-svg', preserveAspectRatio: 'xMidYMid meet' }, c);
    const labels = h('div', 'og-labels', c);
    // Places a label at x, y (mockup units); mw: maximum width in units.
    const at = (el, x, y, mw) => {
      el.style.left = `${((x / W) * 100).toFixed(4)}%`;
      el.style.top = `${(((y - vbY) / vbH) * 100).toFixed(4)}%`;
      if (mw != null) el.style.maxWidth = `${((Math.max(120, mw) / W) * 100).toFixed(3)}%`;
      return el;
    };
    return { c, svg, labels, at };
  }
  const emptyMsg = (stage, text) => h('div', 'og-empty', stage, text);

  /* ---------- Shape geometry (circles and ellipses) ---------- */
  const shapeAttrs = (s) => ({ cx: s.cx.toFixed(2), cy: s.cy.toFixed(2), rx: s.rx.toFixed(2), ry: s.ry.toFixed(2), transform: s.rot ? `rotate(${s.rot} ${s.cx.toFixed(2)} ${s.cy.toFixed(2)})` : null });
  // Signed distance to the shape edge (negative inside). Exact for circles, close for ellipses.
  function sdist(s, x, y) {
    const dx = x - s.cx;
    const dy = y - s.cy;
    const t = (-(s.rot || 0) * Math.PI) / 180;
    const lx = dx * Math.cos(t) - dy * Math.sin(t);
    const ly = dx * Math.sin(t) + dy * Math.cos(t);
    if (s.rx === s.ry) return Math.hypot(lx, ly) - s.rx;
    const rho = Math.hypot(lx / s.rx, ly / s.ry);
    if (rho < 1e-6) return -Math.min(s.rx, s.ry);
    const grad = Math.hypot(lx / (s.rx * s.rx), ly / (s.ry * s.ry)) / rho;
    return (rho - 1) / grad;
  }
  function bbox(shapes) {
    let x0 = Infinity; let y0 = Infinity; let x1 = -Infinity; let y1 = -Infinity;
    for (const s of shapes) {
      const t = ((s.rot || 0) * Math.PI) / 180;
      const hw = Math.hypot(s.rx * Math.cos(t), s.ry * Math.sin(t));
      const hh = Math.hypot(s.rx * Math.sin(t), s.ry * Math.cos(t));
      x0 = Math.min(x0, s.cx - hw); x1 = Math.max(x1, s.cx + hw);
      y0 = Math.min(y0, s.cy - hh); y1 = Math.max(y1, s.cy + hh);
    }
    return { x0, y0, x1, y1 };
  }
  // Label point per region: among the sampled points with (almost) the largest distance to all edges,
  // the one nearest to the region's center. keyOf(insideFlags) -> region key.
  function labelSpots(shapes, keyOf) {
    const b = bbox(shapes);
    const step = Math.max(3, Math.min(b.x1 - b.x0, b.y1 - b.y0) / 220);
    const regions = new Map();
    for (let y = b.y0 + step / 2; y < b.y1; y += step) {
      for (let x = b.x0 + step / 2; x < b.x1; x += step) {
        let clr = Infinity;
        const inside = shapes.map((s) => { const d = sdist(s, x, y); clr = Math.min(clr, Math.abs(d)); return d < 0; });
        const key = keyOf(inside);
        if (key == null) continue;
        let r = regions.get(key);
        if (!r) { r = { pts: [], sx: 0, sy: 0, max: 0 }; regions.set(key, r); }
        r.pts.push([x, y, clr]);
        r.sx += x; r.sy += y;
        r.max = Math.max(r.max, clr);
      }
    }
    const out = new Map();
    for (const [key, r] of regions) {
      const mx = r.sx / r.pts.length;
      const my = r.sy / r.pts.length;
      let best = null;
      let bestD = Infinity;
      for (const [x, y, clr] of r.pts) {
        if (clr < r.max * 0.985) continue;
        const dd = (x - mx) ** 2 + 0.3 * (y - my) ** 2; // flat ridges: stay near the region's center line
        if (dd < bestD) { bestD = dd; best = { x, y, clear: clr }; }
      }
      out.set(key, best);
    }
    return out;
  }

  /* ---------- Data: normalize ---------- */
  const notesIn = (v) => (v == null ? null : String(v).replace(/\r\n?/g, '\n').replace(/\s+$/, '') || null);
  const normalizeCommon = (o) => ({ title: str(o.title), subtitle: str(o.subtitle), notes: notesIn(o.notes) });
  const named = (x) => (isObj(x) ? str(x.name != null ? x.name : x.label) : str(x));
  const labelOf = (x) => (isObj(x) ? str(x.label != null ? x.label : x.name) : str(x));
  function normCell(x) {
    if (isObj(x)) {
      const icon = ICON_ALIASES[String(x.icon == null ? '' : x.icon).trim().toLowerCase()] || null;
      return { text: icon ? null : str(x.text), icon, color: color(x.color), fill: color(x.fill) };
    }
    if (Array.isArray(x)) return { text: null, icon: null, color: null, fill: null };
    return { text: str(x), icon: null, color: null, fill: null };
  }
  const emptyCell = () => ({ text: null, icon: null, color: null, fill: null });
  const circleOf = (x) => ({ label: labelOf(x), color: color(obj(x).color) });

  const NORMALIZE = {
    pie(o) {
      return {
        segments: list(o.segments).slice(0, LIMITS.segments).map((x) => {
          const v = num(obj(x).value);
          return { name: named(x), value: v == null ? null : Math.max(0, v), color: color(obj(x).color) };
        }),
      };
    },
    scale(o) {
      const steps = clamp(Math.round(num(o.steps) || 8), LIMITS.stepsMin, LIMITS.stepsMax);
      return {
        steps,
        lines: list(o.lines).slice(0, LIMITS.lines).map((x) => {
          x = obj(x);
          const v = num(x.value);
          return { left: str(x.left), right: str(x.right), value: v == null || v < 1 ? null : clamp(Math.round(v), 1, steps), color: color(x.color) };
        }),
      };
    },
    grid(o) {
      const cols = list(o.columns).slice(0, LIMITS.cols).map(named);
      const rows = list(o.rows).slice(0, LIMITS.rows).map(named);
      const raw = list(o.cells).slice(0, LIMITS.rows).map((r) => list(r).slice(0, LIMITS.cols));
      const n = Math.max(1, cols.length, ...raw.map((r) => r.length));
      const m = Math.max(1, rows.length, raw.length);
      while (cols.length < n) cols.push(null);
      while (rows.length < m) rows.push(null);
      const cells = [];
      for (let i = 0; i < m; i++) {
        const r = [];
        for (let j = 0; j < n; j++) r.push(raw[i] && j < raw[i].length ? normCell(raw[i][j]) : emptyCell());
        cells.push(r);
      }
      return { columns: cols, rows, cells };
    },
    venn(o) {
      const circles = list(o.circles).slice(0, LIMITS.venn).map(circleOf);
      const n = circles.length;
      const seen = new Set();
      const overlaps = [];
      for (const x0 of list(o.overlaps)) {
        const x = obj(x0);
        const sets = [...new Set(list(x.sets).map((v) => Math.round(num(v))).filter((v) => v >= 1 && v <= n))].sort((a, b) => a - b);
        const label = labelOf(x);
        const col = color(x.color);
        const key = sets.join(',');
        if (sets.length < 2 || seen.has(key) || (!label && !col)) continue;
        seen.add(key);
        overlaps.push({ sets, label, color: col });
      }
      return { circles, overlaps };
    },
    nested(o) {
      return { circles: list(o.circles).slice(0, LIMITS.nested).map(circleOf) };
    },
    radar(o) {
      const steps = clamp(Math.round(num(o.steps) || 5), LIMITS.stepsMin, LIMITS.radarStepsMax);
      const val = (v) => { const k = num(v); return k == null ? 0 : clamp(Math.round(k), 0, steps); };
      const rawAxes = list(o.axes).slice(0, LIMITS.axesMax);
      const axes = rawAxes.map(labelOf);
      const shapes = Array.isArray(o.shapes) && o.shapes.length
        ? o.shapes.slice(0, LIMITS.shapes).map((x) => ({ name: named(obj(x)), color: color(obj(x).color), values: list(obj(x).values) }))
        // One shape: older blocks keep the values in the axes (and one color for the chart).
        : [{ name: null, color: color(o.color), values: rawAxes.map((x) => (isObj(x) ? x.value : 0)) }];
      while (axes.length < LIMITS.axesMin) axes.push(`Var ${axes.length + 1}`);
      shapes.forEach((sh) => { sh.values = axes.map((_, i) => val(sh.values[i])); });
      return { steps, axes, shapes };
    },
  };
  function normalize(type, o) {
    o = obj(o);
    return Object.assign(normalizeCommon(o), NORMALIZE[type](o));
  }

  /* ---------- Data: defaults (the mockup content) ---------- */
  const DEFAULTS = {
    pie: { segments: [1, 2, 3, 4].map((k) => ({ name: `Value ${k}`, value: 25 })) },
    scale: { steps: 8, lines: [{ left: 'Value A', right: 'Value B', value: 6 }, { left: 'Value A', right: 'Value B', value: 2 }] },
    grid: { columns: ['Value A1', 'Value B1'], rows: ['Value A2', 'Value B2'], cells: [['Edit Text', { icon: 'check' }], [{ icon: 'cross' }, '']] },
    venn: { circles: [{ label: 'Value A' }, { label: 'Value B' }], overlaps: [{ sets: [1, 2], label: 'Value C' }] },
    nested: { circles: [{ label: 'Value A' }, { label: 'Value B' }] },
    radar: { steps: 5, axes: ['Var 1', 'Var 2', 'Var 3', 'Var 4', 'Var 5'], shapes: [{ values: [0, 0, 0, 0, 0] }] },
  };
  const defaults = (type) => normalize(type, clone(DEFAULTS[type]));

  /* ---------- Data: serialize (YAML) ---------- */
  const SAFE = /^[A-Za-z][A-Za-z0-9 .'&()\-/+]*$/;
  const RESERVED = /^(true|false|null|yes|no|on|off|y|n|~)$/i;
  const q = (v) => {
    if (v == null || v === '') return '';
    const s = String(v);
    return SAFE.test(s) && !RESERVED.test(s) && !/\s$/.test(s) ? s : JSON.stringify(s);
  };
  const numOut = (v) => (v == null ? '' : String(+(+v).toFixed(6)));
  const kv = (lines, indent, key, v) => lines.push(`${indent}${key}: ${v}`.replace(/\s+$/, ''));
  function flowCell(c) {
    if (!c.icon && !c.color && !c.fill) return JSON.stringify(c.text || '');
    const parts = [c.icon ? ['icon', c.icon] : c.text && ['text', c.text], c.color && ['color', c.color], c.fill && ['fill', c.fill]].filter(Boolean);
    return `{${parts.map(([k, v]) => `"${k}": ${JSON.stringify(v)}`).join(', ')}}`;
  }
  const inline = (v) => `[${v.join(', ')}]`;
  const items = (L, key, arr) => { L.push(`${key}:`); for (const v of arr) L.push(`  - ${q(v)}`.trimEnd()); };
  // A list of maps. fields: [name, write = q, onlyWhenSet]. Empty list: "key: []" (or no line with skipEmpty).
  function maps(L, key, arr, fields, skipEmpty) {
    if (!arr.length) { if (!skipEmpty) L.push(`${key}: []`); return; }
    L.push(`${key}:`);
    for (const x of arr) fields.forEach(([f, out = q, opt], k) => { if (!opt || x[f]) kv(L, k ? '    ' : '  - ', f, out(x[f])); });
  }
  const CIRCLE_FIELDS = [['label'], ['color', q, true]];
  const SERIALIZE = {
    pie: (d, L) => maps(L, 'segments', d.segments, [['name'], ['value', numOut], ['color', q, true]]),
    scale(d, L) {
      L.push(`steps: ${d.steps}`);
      maps(L, 'lines', d.lines, [['left'], ['right'], ['value', numOut], ['color', q, true]]);
    },
    grid(d, L) {
      items(L, 'columns', d.columns);
      items(L, 'rows', d.rows);
      L.push('cells:');
      for (const r of d.cells) L.push(`  - [${r.map(flowCell).join(', ')}]`);
    },
    venn(d, L) {
      maps(L, 'circles', d.circles, CIRCLE_FIELDS);
      maps(L, 'overlaps', d.overlaps.filter((x) => x.label || x.color), [['sets', inline], ['label', q, true], ['color', q, true]], true);
    },
    nested: (d, L) => maps(L, 'circles', d.circles, CIRCLE_FIELDS),
    radar(d, L) {
      L.push(`steps: ${d.steps}`);
      items(L, 'axes', d.axes);
      maps(L, 'shapes', d.shapes, [['name'], ['color', q, true], ['values', (v) => inline(v.map(numOut))]]);
    },
  };
  // Notes as a YAML block ("|2-" when the first line starts with a space).
  function notesOut(L, notes) {
    if (!notes) return;
    const nl = String(notes).split('\n');
    L.push(/^\s/.test(nl.find((l) => l.trim()) || '') ? 'notes: |2-' : 'notes: |-');
    for (const l of nl) L.push(l.trim() ? `  ${l}` : '');
  }
  function serialize(type, d) {
    const L = [];
    kv(L, '', 'title', q(d.title));
    kv(L, '', 'subtitle', q(d.subtitle));
    SERIALIZE[type](d, L);
    notesOut(L, d.notes);
    return L.join('\n');
  }

  /* ---------- Editor panel parts ---------- */
  function section(el, title) {
    const s = h('div', 'og-ed-section', el);
    h('div', 'og-ed-title', s, title);
    return s;
  }
  const edRow = (sec, cls) => h('div', join('og-ed-row', cls), sec);
  function textField(parent, key, value, placeholder, onInput, o = {}) {
    const e = ctl('input', join('og-input', o.cls), parent, { type: o.type || 'text' }, key, o.label);
    for (const k of ['min', 'max', 'step']) if (o[k] != null) e[k] = String(o[k]);
    Object.assign(e, { value: value == null ? '' : String(value), placeholder: placeholder || '', spellcheck: false });
    e.addEventListener('input', () => onInput(e.value));
    return e;
  }
  function iconButton(parent, g, key, label, icon, glyph, onClick, cls) {
    const b = ctl('button', join('og-icon-btn', cls), parent, { type: 'button', title: label }, key, label);
    if (g.icon) g.icon(b, icon); else b.textContent = glyph;
    b.addEventListener('click', (ev) => { ev.preventDefault(); onClick(ev); });
    return b;
  }
  function addButton(parent, g, key, label, disabled, onClick) {
    const b = ctl('button', 'og-add-btn', parent, { type: 'button', disabled: !!disabled }, key);
    const ic = h('span', 'og-add-icon', b);
    if (g.icon) g.icon(ic, 'plus'); else ic.textContent = '+';
    h('span', '', b, label);
    if (disabled) b.title = 'Maximum reached';
    b.addEventListener('click', (ev) => { ev.preventDefault(); if (!b.disabled) onClick(); });
    return b;
  }
  // Color swatch + "theme color" reset button. get() -> custom color or null; def() -> color shown when not custom.
  function colorField(parent, g, key, get, def, set) {
    const wrap = h('span', 'og-color', parent);
    const inp = ctl('input', 'og-swatch', wrap, { type: 'color', title: 'Color' }, key, 'Color');
    const reset = iconButton(wrap, g, `${key}-reset`, 'Use theme color', 'rotate-ccw', '↺', () => { set(null); sync(); inp.focus({ preventScroll: true }); }, 'og-reset');
    const sync = () => {
      const c = get();
      const hx = toHex(c || def(), g.frame);
      if (hx && document.activeElement !== inp) inp.value = hx;
      reset.hidden = !c;
      wrap.classList.toggle('is-custom', !!c);
    };
    inp.addEventListener('pointerdown', sync);
    inp.addEventListener('input', () => { set(inp.value); reset.hidden = false; wrap.classList.add('is-custom'); });
    g.onChange(sync);
    g.later(sync);
    sync();
    return { inp, sync };
  }
  const deleteButton = (parent, g, key, label, onClick, disabled) => Object.assign(iconButton(parent, g, key, label, 'trash-2', '×', onClick, 'og-del'), { disabled: !!disabled });
  // Focus after a delete: the row that takes the place of row i (or the Add button when no row is left).
  const nextKey = (pre, i, n, field) => (n > 1 ? `${pre}-${Math.min(i, n - 2)}-${field}` : `${pre}-add`);
  // "Steps" section (scale, radar). cut(dd): makes the values fit the new number of steps.
  function stepsSection(el, d, g, max, text, cut) {
    const r = edRow(section(el, 'Steps'));
    textField(r, 'steps', d.steps, '', (v) => {
      const k = Math.round(num(v));
      if (Number.isFinite(k)) g.update((dd) => { dd.steps = clamp(k, LIMITS.stepsMin, max); cut(dd); });
    }, { type: 'number', min: LIMITS.stepsMin, max, step: 1, cls: 'og-num', label: 'Number of steps' });
    h('span', 'og-muted', r, `${text} (${LIMITS.stepsMin} to ${max}).`);
  }
  // Delete item i; the next items without a color keep the color that they show now.
  const spliceKeepColors = (arr, i, colors) => {
    arr.forEach((x, k) => { if (k > i && !x.color) x.color = colors[k % colors.length]; });
    arr.splice(i, 1);
  };
  const hint = (el, text) => h('div', 'og-hint', el, text);

  /* ---------- Pie chart (3D) ---------- */
  function roundPercents(vals) {
    const total = vals.reduce((a, b) => a + b, 0);
    if (total <= 0) return vals.map(() => 0);
    const raw = vals.map((v) => (v / total) * 100);
    const out = raw.map((r) => Math.floor(r));
    let rest = 100 - out.reduce((a, b) => a + b, 0);
    const order = raw.map((r, i) => [r - Math.floor(r), i]).filter(([, i]) => vals[i] > 0).sort((a, b) => b[0] - a[0]);
    for (let k = 0; k < order.length && rest > 0; k++, rest--) out[order[k][1]]++;
    return out;
  }
  const pieColor = (d, i) => d.segments[i].color || PIE_COLORS[i % PIE_COLORS.length];
  const pieVals = (d) => d.segments.map((s) => Math.max(0, s.value || 0));

  const pie = {
    render(stage, d, g) {
      if (!d.segments.length) return emptyMsg(stage, g.editing ? 'No segments. Use "Add segment" below.' : 'No segments. Click Edit to add one.');
      const cx = W / 2; const cy = 620; const rx = 399; const ry = 121; const depth = 158.8;
      const vals = pieVals(d);
      const total = vals.reduce((a, b) => a + b, 0);
      const pcts = roundPercents(vals);
      const P = (a, k = 1, dy = 0) => { const r = (a * Math.PI) / 180; return [cx + rx * k * Math.cos(r), cy + ry * k * Math.sin(r) + dy]; };
      const f = (p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`;

      // Slices start at 9 o'clock and go clockwise (as in the mockup: 1 top left, 2 top right, 3 bottom right, 4 bottom left).
      const slices = [];
      let a = 180;
      vals.forEach((v, i) => {
        if (v <= 0 || total <= 0) return;
        const a2 = a + (v / total) * 360;
        slices.push({ i, a1: a, a2 });
        a = a2;
      });

      // Labels: top half -> leader goes up and out, bottom half -> straight out to the side.
      const GAP = 104;
      const items = slices.map((s) => {
        const m = (s.a1 + s.a2) / 2;
        const r = (m * Math.PI) / 180;
        const sin = Math.sin(r);
        const cos = Math.cos(r);
        const upper = sin < -1e-6;
        const side = cos < -1e-6 ? -1 : 1;
        const A = upper ? P(m, 1) : P(m, 0.7);
        return { s, side, upper, A, y: upper ? A[1] - 1.5 * ry * Math.abs(sin) : A[1] };
      });
      for (const side of [-1, 1]) {
        const arr = items.filter((x) => x.side === side).sort((p, q2) => p.y - q2.y);
        for (let k = 1; k < arr.length; k++) arr[k].y = Math.max(arr[k].y, arr[k - 1].y + GAP);
      }
      for (const it of items) {
        const ex = it.A[0] + it.side * Math.abs(it.A[1] - it.y);
        it.E = [ex, it.y];
        it.endX = cx + it.side * Math.max(it.upper ? rx : rx + 50, Math.abs(ex - cx) + 30);
      }
      const top = Math.min(0, ...items.map((x) => x.y - 70));
      const bottom = Math.max(H, cy + ry + depth + 40, ...items.map((x) => x.y + 90));
      const { svg, labels, at } = canvas(stage, top, bottom - top);

      const defs = svgEl('defs', {}, svg);
      const gid = uid();
      const lg = svgEl('linearGradient', { id: gid, x1: 0, x2: 1, y1: 0, y2: 0 }, defs);
      [[0, 0.38], [0.15, 0.3], [0.3, 0.24], [0.5, 0.17], [0.7, 0.24], [0.85, 0.3], [1, 0.38]]
        .forEach(([o, op]) => svgEl('stop', { offset: o, 'stop-color': '#000', 'stop-opacity': op }, lg));
      const band = `M ${f(P(360))} A ${rx} ${ry} 0 0 1 ${f(P(540))} L ${f(P(540, 1, depth))} A ${rx} ${ry} 0 0 0 ${f(P(360, 1, depth))} Z`;

      if (total <= 0) {
        svgEl('path', { d: band, class: 'og-pie-neutral-side' }, svg);
        svgEl('ellipse', { cx, cy, rx, ry, class: 'og-pie-neutral' }, svg);
        at(h('div', 'og-region-label og-faint', labels, 'All values are 0'), cx, cy);
        return;
      }
      const paint = (el, c) => { el.style.fill = c; el.style.stroke = c; };
      // Side walls (front half only: angles 360..540)
      for (const s of slices) {
        const s1 = Math.max(s.a1, 360);
        const s2 = Math.min(s.a2, 540);
        if (s2 <= s1) continue;
        paint(svgEl('path', { d: `M ${f(P(s1))} A ${rx} ${ry} 0 0 1 ${f(P(s2))} L ${f(P(s2, 1, depth))} A ${rx} ${ry} 0 0 0 ${f(P(s1, 1, depth))} Z`, class: 'og-pie-side' }, svg), pieColor(d, s.i));
      }
      svgEl('path', { d: band, fill: `url(#${gid})`, class: 'og-pie-shade' }, svg);
      // Top face
      for (const s of slices) {
        paint(s.a2 - s.a1 >= 359.999 ? svgEl('ellipse', { cx, cy, rx, ry, class: 'og-pie-top' }, svg)
          : svgEl('path', { d: `M ${cx} ${cy} L ${f(P(s.a1))} A ${rx} ${ry} 0 ${s.a2 - s.a1 > 180 ? 1 : 0} 1 ${f(P(s.a2))} Z`, class: 'og-pie-top' }, svg), pieColor(d, s.i));
      }
      // Leaders and labels
      for (const it of items) {
        svgEl('polyline', { points: `${f(it.A)} ${f(it.E)} ${f([it.endX, it.y])}`, class: 'og-leader' }, svg);
        const seg = d.segments[it.s.i];
        const el = h('div', `og-pie-label ${it.side < 0 ? 'is-left' : 'is-right'}`, labels);
        if (seg.name) h('div', 'og-pie-name', el, seg.name);
        h('div', 'og-pie-pct', el, `${pcts[it.s.i]}%`);
        const x = it.endX + it.side * 12;
        at(el, x, it.y, it.side < 0 ? x - 10 : W - x - 10);
        el.title = `${seg.name || 'Segment'}: ${seg.value == null ? 0 : seg.value} (${pcts[it.s.i]}%)`;
      }
    },
    editor(el, d, g) {
      const sec = section(el, 'Segments');
      const pctEls = [];
      d.segments.forEach((s, i) => {
        const r = edRow(sec);
        colorField(r, g, `seg-${i}-color`, () => d.segments[i].color, () => PIE_COLORS[i % PIE_COLORS.length], (v) => g.update((dd) => { dd.segments[i].color = v; }));
        textField(r, `seg-${i}-name`, s.name, 'Name', (v) => g.update((dd) => { dd.segments[i].name = str(v); }), { label: 'Segment name' });
        textField(r, `seg-${i}-value`, s.value, 'Value', (v) => g.update((dd) => { const n = num(v); dd.segments[i].value = n == null ? null : Math.max(0, n); }), { type: 'number', min: 0, step: 'any', cls: 'og-num', label: 'Segment value' });
        pctEls.push(h('span', 'og-pct', r));
        deleteButton(r, g, `seg-${i}-del`, 'Delete segment', () => g.update((dd) => spliceKeepColors(dd.segments, i, PIE_COLORS),
          { editor: true, focus: nextKey('seg', i, d.segments.length, 'name') }));
      });
      const refresh = (dd) => { const p = roundPercents(pieVals(dd)); pctEls.forEach((e, i) => { e.textContent = `${p[i]}%`; }); };
      refresh(d);
      g.onChange(refresh);
      const n = d.segments.length;
      addButton(sec, g, 'seg-add', 'Add segment', n >= LIMITS.segments, () => g.update((dd) => {
        const vals = pieVals(dd);
        const avg = vals.length ? Math.round(vals.reduce((a2, b) => a2 + b, 0) / vals.length) : 25;
        dd.segments.push({ name: `Value ${n + 1}`, value: avg || 25, color: null });
      }, { editor: true, focus: `seg-${n}-name` }));
      hint(el, 'Values can be any numbers. The chart shows each value as a percent of the total.');
    },
  };

  /* ---------- Scale (steps between two values) ---------- */
  const scale = {
    render(stage, d, g) {
      if (!d.lines.length) return emptyMsg(stage, g.editing ? 'No lines. Use "Add line" below.' : 'No lines. Click Edit to add one.');
      const s = d.steps;
      const sp = s <= 8 ? 111 : 777 / (s - 1);
      const r = Math.min(27.55, sp * 0.31);
      const span = (s - 1) * sp;
      const x0 = W / 2 - span / 2;
      const gap = 180;
      const block = (d.lines.length - 1) * gap;
      const vbH = Math.max(H, block + 400);
      const y0 = (vbH === H ? 577 : vbH / 2) - block / 2; // 577: line center in the mockup
      const { svg, labels, at } = canvas(stage, 0, vbH);
      d.lines.forEach((ln, li) => {
        const y = y0 + li * gap;
        const grp = svgEl('g', { class: 'og-scale-line' }, svg);
        grp.style.color = ln.color || 'var(--text-normal)';
        for (let k = 0; k < s - 1; k++) svgEl('line', { x1: x0 + k * sp + r, x2: x0 + (k + 1) * sp - r, y1: y, y2: y, class: 'og-step-link' }, grp);
        for (let k = 0; k < s; k++) {
          const on = ln.value === k + 1;
          const c = svgEl('circle', { cx: x0 + k * sp, cy: y, r, class: `og-step${on ? ' is-on' : ''}` }, grp);
          if (g.editing) {
            attrs(c, { role: 'button', 'aria-label': `Step ${k + 1} of ${s}` });
            svgEl('title', {}, c).textContent = on ? `Step ${k + 1} (click to clear)` : `Step ${k + 1}`;
            c.addEventListener('click', () => g.update((dd) => { const L = dd.lines[li]; L.value = L.value === k + 1 ? null : k + 1; }));
          }
        }
        const lx = x0 - r - 66;
        const rx2 = x0 + span + r + 66;
        if (ln.left) at(h('div', 'og-scale-label is-left', labels, ln.left), lx, y, lx - 10);
        if (ln.right) at(h('div', 'og-scale-label is-right', labels, ln.right), rx2, y, W - rx2 - 10);
      });
    },
    editor(el, d, g) {
      stepsSection(el, d, g, LIMITS.stepsMax, 'Number of circles on each line', (dd) => dd.lines.forEach((L) => { if (L.value != null) L.value = Math.min(L.value, dd.steps); }));
      const sec = section(el, 'Lines');
      d.lines.forEach((ln, i) => {
        const r = edRow(sec);
        colorField(r, g, `line-${i}-color`, () => d.lines[i].color, () => 'var(--text-normal)', (v) => g.update((dd) => { dd.lines[i].color = v; }));
        textField(r, `line-${i}-left`, ln.left, 'Left value', (v) => g.update((dd) => { dd.lines[i].left = str(v); }), { label: 'Left value name' });
        textField(r, `line-${i}-right`, ln.right, 'Right value', (v) => g.update((dd) => { dd.lines[i].right = str(v); }), { label: 'Right value name' });
        deleteButton(r, g, `line-${i}-del`, 'Delete line', () => g.update((dd) => { dd.lines.splice(i, 1); }, { editor: true, focus: nextKey('line', i, d.lines.length, 'left') }));
      });
      const n = d.lines.length;
      addButton(sec, g, 'line-add', 'Add line', n >= LIMITS.lines, () => g.update((dd) => {
        dd.lines.push({ left: 'Value A', right: 'Value B', value: null, color: null });
      }, { editor: true, focus: `line-${n}-left` }));
      hint(el, 'Click a circle in the graph to select it. Click it again to clear it.');
    },
  };

  /* ---------- Grid (boxes with text or icons) ---------- */
  function cellMenu(ev, d, g, i, j, anchor) {
    const c = d.cells[i][j];
    const set = (fn, focusText) => g.update((dd) => fn(dd.cells[i][j]), { focus: focusText ? `cell-${i}-${j}` : `cell-${i}-${j}-menu` });
    const items = [
      { title: 'Text', icon: 'type', checked: !c.icon, onClick: () => set((x) => { x.icon = null; }, true) },
    ];
    for (const [k, v] of Object.entries(ICONS)) items.push({ title: v.title, icon: { check: 'check', cross: 'x', dot: 'circle', dash: 'minus' }[k], checked: c.icon === k, onClick: () => set((x) => { x.icon = k; x.text = null; }) });
    items.push({ separator: true });
    items.push({ title: 'Clear box', icon: 'eraser', onClick: () => set((x) => { x.icon = null; x.text = null; }, true) });
    items.push({ separator: true });
    items.push({ title: 'Text or icon color…', icon: 'palette', onClick: () => g.pickColor(c.color || (c.fill ? contrastText(c.fill) : 'var(--text-normal)'), (v) => g.update((dd) => { dd.cells[i][j].color = v; }), anchor) });
    items.push({ title: 'Box color…', icon: 'paint-bucket', onClick: () => g.pickColor(c.fill || 'var(--og-bg)', (v) => g.update((dd) => { dd.cells[i][j].fill = v; }), anchor) });
    if (c.color || c.fill) items.push({ title: 'Use theme colors', icon: 'rotate-ccw', onClick: () => set((x) => { x.color = null; x.fill = null; }) });
    g.menu(ev, items);
  }
  const grid = {
    render(stage, d, g) {
      const n = d.columns.length;
      const m = d.rows.length;
      const S = Math.min(417, 1150 / n, 1050 / m);
      const box = h('div', 'og-grid', stage);
      box.style.gridTemplateColumns = `minmax(0, 1fr) repeat(${n}, ${cq(S)}) minmax(0, 1fr)`;
      box.style.gridTemplateRows = `auto repeat(${m}, ${cq(S)})`;
      box.style.setProperty('--og-cell-fs', cq(Math.min(48, S * 0.115)));
      box.style.setProperty('--og-cell-r', cq(12));
      box.style.marginBottom = cq(46); // the mockup grid sits a little above the center
      const place = (e, row, col) => { e.style.gridRow = String(row); e.style.gridColumn = String(col); return e; };
      d.columns.forEach((name, j) => place(h('div', 'og-grid-colhead', box, name || ''), 1, j + 2));
      d.rows.forEach((name, i) => place(h('div', 'og-grid-rowhead', box, name || ''), i + 2, 1));
      d.cells.forEach((row, i) => row.forEach((c, j) => {
        const edge = [i > 0 && 'has-top', j > 0 && 'has-left', !i && !j && 'is-tl', !i && j === n - 1 && 'is-tr', i === m - 1 && !j && 'is-bl', i === m - 1 && j === n - 1 && 'is-br'];
        const cell = place(h('div', ['og-grid-cell', ...edge.filter(Boolean)].join(' '), box), i + 2, j + 2);
        if (c.fill) cell.style.background = c.fill;
        const fg = c.color || (c.fill ? contrastText(c.fill) : null);
        if (fg) cell.style.color = fg;
        const where = `${d.rows[i] || `Row ${i + 1}`} / ${d.columns[j] || `Column ${j + 1}`}`;
        if (!g.editing) {
          if (c.icon) iconSvg(c.icon, cell);
          else if (c.text) h('div', 'og-cell-text', cell, c.text);
          return;
        }
        cell.classList.add('is-editing');
        if (c.icon) {
          iconSvg(c.icon, cell);
          cell.title = `${where}: click to change`;
          cell.addEventListener('click', (ev) => { if (!ev.target.closest('.og-cell-menu')) cellMenu(ev, d, g, i, j, cell); });
        } else {
          const inp = ctl('input', 'og-cell-input', cell, { type: 'text', value: c.text || '', spellcheck: false }, `cell-${i}-${j}`, `Text for ${where}`);
          inp.addEventListener('input', () => g.update((dd) => { dd.cells[i][j].text = str(inp.value); }, { graph: false }));
        }
        iconButton(cell, g, `cell-${i}-${j}-menu`, 'Box options: text, icon, colors', 'more-horizontal', '⋯', (ev) => cellMenu(ev, d, g, i, j, cell), 'og-cell-menu').tabIndex = 0;
      }));
      place(h('div', 'og-grid-box', box), `2 / ${m + 2}`, `2 / ${n + 2}`);
    },
    editor(el, d, g) {
      const lists = h('div', 'og-ed-cols', el);
      const part = (noun, key, field, max, onAdd, onDel) => {
        const sec = section(lists, `${noun}s`);
        const names = d[field];
        names.forEach((name, k) => {
          const r = edRow(sec);
          textField(r, `${key}-${k}`, name, `${noun} ${k + 1}`, (v) => g.update((dd) => { dd[field][k] = str(v); }), { label: `${noun} name` });
          deleteButton(r, g, `${key}-${k}-del`, `Delete ${noun.toLowerCase()}`, () => g.update((dd) => onDel(dd, k),
            { editor: true, focus: `${key}-${Math.min(k, names.length - 2)}` }), names.length <= 1);
        });
        addButton(sec, g, `${key}-add`, `Add ${noun.toLowerCase()}`, names.length >= max, () => g.update(onAdd, { editor: true, focus: `${key}-${names.length}` }));
      };
      part('Column', 'col', 'columns', LIMITS.cols,
        (dd) => { dd.columns.push(`Value ${letter(dd.columns.length)}1`); dd.cells.forEach((r) => r.push(emptyCell())); },
        (dd, k) => { dd.columns.splice(k, 1); dd.cells.forEach((r) => r.splice(k, 1)); });
      part('Row', 'row', 'rows', LIMITS.rows,
        (dd) => { dd.rows.push(`Value ${letter(dd.rows.length)}2`); dd.cells.push(dd.columns.map(() => emptyCell())); },
        (dd, k) => { dd.rows.splice(k, 1); dd.cells.splice(k, 1); });
      hint(el, 'Type in a box to change its text. Use the ⋯ button in a box (or click an icon) to set an icon or colors.');
    },
  };

  /* ---------- Venn diagram ---------- */
  function vennShapes(n) {
    const cx = W / 2;
    const cy = H / 2;
    const C = (x, y, r) => ({ cx: x, cy: y, rx: r, ry: r, rot: 0 });
    if (n === 1) return [C(cx, cy, 363)];
    if (n === 2) return [C(cx - 231, cy, 363), C(cx + 231, cy, 363)];
    if (n === 3) {
      const r = 300; const dd = 360; const ht = (dd * Math.sqrt(3)) / 2; const off = -ht / 6;
      return [C(cx - dd / 2, cy - ht / 3 + off, r), C(cx + dd / 2, cy - ht / 3 + off, r), C(cx, cy + (2 * ht) / 3 + off, r)];
    }
    // 4 sets: four ellipses (layout as in pyvenn's venn4), fitted to the graph area.
    const raw = [[0.35, 0.6, 40], [0.45, 0.5, 40], [0.544, 0.5, -40], [0.644, 0.6, -40]].map(([x, y, rot]) => ({ cx: x, cy: y, rx: 0.36, ry: 0.225, rot }));
    const b = bbox(raw);
    const s = Math.min(1180 / (b.x1 - b.x0), 1090 / (b.y1 - b.y0));
    const mx = (b.x0 + b.x1) / 2;
    const my = (b.y0 + b.y1) / 2;
    return raw.map((e) => ({ cx: cx + (e.cx - mx) * s, cy: cy + (e.cy - my) * s, rx: e.rx * s, ry: e.ry * s, rot: e.rot }));
  }
  const vennSpotCache = new Map();
  const maskKey = (mask) => bitsOf(mask).map((i) => i + 1).join(',');
  const findOverlap = (d, mask) => d.overlaps.find((x) => x.sets.join(',') === maskKey(mask));
  const circleName = (d, i) => d.circles[i].label || `Circle ${letter(i)}`;
  function vennRegionColor(d, mask) {
    const idx = bitsOf(mask);
    if (idx.length === 1) return { fill: d.circles[idx[0]].color || 'var(--og-fill)', custom: d.circles[idx[0]].color };
    const ov = findOverlap(d, mask);
    if (ov && ov.color) return { fill: ov.color, custom: ov.color };
    if (idx.every((i) => !d.circles[i].color)) return { fill: 'var(--og-bg)', custom: null };
    const mixed = mixColors(idx.map((i) => d.circles[i].color || 'var(--og-fill)'));
    return { fill: mixed, custom: plainHex(mixed) };
  }
  function allMasks(n) {
    const out = [];
    for (let mask = 1; mask < 1 << n; mask++) out.push(mask);
    return out.sort((a, b) => bitsOf(a).length - bitsOf(b).length || a - b);
  }
  const venn = {
    render(stage, d, g) {
      const n = d.circles.length;
      if (!n) return emptyMsg(stage, g.editing ? 'No circles. Use "Add circle" below.' : 'No circles. Click Edit to add one.');
      const shapes = vennShapes(n);
      const { svg, labels, at } = canvas(stage, 0, H);
      const defs = svgEl('defs', {}, svg);
      const id = uid();
      const made = new Set();
      const clipId = (mask) => `${id}-c${mask}`;
      const makeClip = (mask) => {
        if (made.has(mask)) return;
        made.add(mask);
        const i = bitsOf(mask)[0];
        const rest = mask & ~(1 << i);
        if (rest) makeClip(rest);
        const cp = svgEl('clipPath', { id: clipId(mask), 'clip-path': rest ? `url(#${clipId(rest)})` : null }, defs);
        svgEl('ellipse', shapeAttrs(shapes[i]), cp);
      };
      for (const mask of allMasks(n)) {
        const idx = bitsOf(mask);
        const i = idx[0];
        const rest = mask & ~(1 << i);
        if (rest) makeClip(rest);
        // The clip is on a group, so it uses the unrotated space (an ellipse's own rotation would also rotate the clip).
        const grp = rest ? svgEl('g', { 'clip-path': `url(#${clipId(rest)})` }, svg) : svg;
        const e = svgEl('ellipse', Object.assign(shapeAttrs(shapes[i]), { class: idx.length > 1 ? 'og-venn-overlap' : 'og-venn-fill' }), grp);
        e.style.fill = vennRegionColor(d, mask).fill;
      }
      shapes.forEach((s) => svgEl('ellipse', Object.assign(shapeAttrs(s), { class: 'og-venn-stroke' }), svg));
      if (!vennSpotCache.has(n)) vennSpotCache.set(n, labelSpots(shapes, (inside) => { let m = 0; inside.forEach((v, i) => { if (v) m |= 1 << i; }); return m || null; }));
      const spots = vennSpotCache.get(n); // the layout depends only on the number of circles
      for (const [mask, p] of spots) {
        const idx = bitsOf(mask);
        const ov = idx.length > 1 ? findOverlap(d, mask) : null;
        const text = idx.length === 1 ? d.circles[idx[0]].label : ov && ov.label;
        if (!text) continue;
        const e = at(h('div', 'og-region-label', labels, text), p.x, p.y, Math.min(600, Math.max(230, p.clear * 2.2)));
        const fg = contrastText(vennRegionColor(d, mask).custom);
        if (fg) e.style.color = fg;
      }
    },
    editor(el, d, g) {
      const n = d.circles.length;
      const sec = section(el, 'Circles');
      d.circles.forEach((c, i) => {
        const r = edRow(sec);
        colorField(r, g, `circle-${i}-color`, () => d.circles[i].color, () => 'var(--og-fill)', (v) => g.update((dd) => { dd.circles[i].color = v; }));
        textField(r, `circle-${i}-label`, c.label, 'Label', (v) => g.update((dd) => { dd.circles[i].label = str(v); }), { label: 'Circle label' });
        deleteButton(r, g, `circle-${i}-del`, 'Delete circle', () => g.update((dd) => {
          dd.circles.splice(i, 1);
          dd.overlaps = dd.overlaps.filter((x) => !x.sets.includes(i + 1)).map((x) => Object.assign(x, { sets: x.sets.map((v) => (v > i + 1 ? v - 1 : v)) }));
        }, { editor: true, focus: nextKey('circle', i, n, 'label') }));
      });
      addButton(sec, g, 'circle-add', 'Add circle', n >= LIMITS.venn, () => g.update((dd) => {
        const used = new Set([...dd.circles.map((x) => x.label), ...dd.overlaps.map((x) => x.label)]);
        let k = 0;
        while (used.has(`Value ${letter(k)}`) && k < 26) k++;
        dd.circles.push({ label: `Value ${letter(k)}`, color: null });
      }, { editor: true, focus: `circle-${n}-label` }));
      if (n >= 2) {
        const os = section(el, 'Overlaps');
        allMasks(n).filter((mask) => bitsOf(mask).length > 1).forEach((mask) => {
          const key = maskKey(mask);
          const r = edRow(os);
          const get = (dd) => findOverlap(dd, mask);
          const put = (dd, field, v) => {
            let ov = get(dd);
            if (!ov) { ov = { sets: key.split(',').map(Number), label: null, color: null }; dd.overlaps.push(ov); }
            ov[field] = v;
          };
          colorField(r, g, `ov-${key}-color`, () => { const o = get(d); return o ? o.color : null; }, () => vennRegionColor(Object.assign({}, d, { overlaps: d.overlaps.filter((x) => x.sets.join(',') !== key) }), mask).fill,
            (v) => g.update((dd) => put(dd, 'color', v)));
          const o = get(d);
          textField(r, `ov-${key}-label`, o && o.label, 'Label (optional)', (v) => g.update((dd) => put(dd, 'label', str(v))), { label: 'Overlap label' });
          h('span', 'og-caption', r, bitsOf(mask).map((i) => circleName(d, i)).join(' + '));
        });
      }
      if (n >= 4) hint(el, 'With 4 sets the circles become ellipses, so that every overlap has its own area.');
    },
  };

  /* ---------- Nested circles ---------- */
  function nestedShapes(n) {
    const R = 361;
    const cx = W / 2;
    const bottom = H / 2 + R;
    const k = n > 1 ? Math.min(0.346, 0.75 / (n - 1)) : 0;
    const out = [];
    for (let i = 0; i < n; i++) {
      const r = R * (1 - i * k);
      out.push({ cx, cy: bottom - 4 * i - r, rx: r, ry: r, rot: 0 });
    }
    return out;
  }
  const nestedDefault = (i) => (i % 2 === 0 ? 'var(--og-fill)' : 'var(--og-fill-2)');
  const nestedFill = (d, i) => d.circles[i].color || nestedDefault(i);
  const nested = {
    render(stage, d, g) {
      const n = d.circles.length;
      if (!n) return emptyMsg(stage, g.editing ? 'No circles. Use "Add circle" below.' : 'No circles. Click Edit to add one.');
      const shapes = nestedShapes(n);
      const { svg, labels, at } = canvas(stage, 0, H);
      shapes.forEach((s, i) => {
        const e = svgEl('ellipse', Object.assign(shapeAttrs(s), { class: 'og-venn-fill' }), svg);
        e.style.fill = nestedFill(d, i);
        svgEl('ellipse', Object.assign(shapeAttrs(s), { class: 'og-venn-stroke' }), svg);
      });
      // Ring labels: centered in the top band of each ring; the inner circle's label in its center.
      shapes.forEach((s, i) => {
        const text = d.circles[i].label;
        if (!text) return;
        const next = shapes[i + 1];
        const y = next ? (s.cy - s.ry + (next.cy - next.ry)) / 2 : s.cy;
        const chord = 2 * Math.sqrt(Math.max(0, s.rx * s.rx - (y - s.cy) ** 2));
        const e = at(h('div', 'og-region-label', labels, text), s.cx, y, Math.min(600, chord * 0.8));
        const fg = contrastText(d.circles[i].color);
        if (fg) e.style.color = fg;
      });
    },
    editor(el, d, g) {
      const n = d.circles.length;
      const sec = section(el, 'Circles (outer to inner)');
      d.circles.forEach((c, i) => {
        const r = edRow(sec);
        colorField(r, g, `circle-${i}-color`, () => d.circles[i].color, () => nestedDefault(i), (v) => g.update((dd) => { dd.circles[i].color = v; }));
        textField(r, `circle-${i}-label`, c.label, 'Label', (v) => g.update((dd) => { dd.circles[i].label = str(v); }), { label: 'Circle label' });
        deleteButton(r, g, `circle-${i}-del`, 'Delete circle', () => g.update((dd) => { dd.circles.splice(i, 1); }, { editor: true, focus: nextKey('circle', i, n, 'label') }));
      });
      addButton(sec, g, 'circle-add', 'Add circle', n >= LIMITS.nested, () => g.update((dd) => {
        dd.circles.push({ label: `Value ${letter(dd.circles.length)}`, color: null });
      }, { editor: true, focus: `circle-${n}-label` }));
      hint(el, 'Each new circle goes inside the last one.');
    },
  };

  /* ---------- Radar chart (values on axes around a center; one or more shapes) ---------- */
  const radarColor = (d, k) => d.shapes[k].color || RADAR_COLORS[k % RADAR_COLORS.length];
  const shapeName = (d, k) => d.shapes[k].name || `Shape ${k + 1}`;
  const activeShape = (d, g) => clamp(g.state.radarShape || 0, 0, d.shapes.length - 1);
  const selectShape = (g, k, focus) => { g.state.radarShape = k; g.update(() => {}, { editor: true, focus }); };
  const radar = {
    render(stage, d, g) {
      const n = d.axes.length;
      const steps = d.steps;
      const cx = W / 2;
      const cy = H / 2;
      const R = 450;
      const multi = d.shapes.length > 1;
      const act = activeShape(d, g);
      const { svg, labels, at } = canvas(stage, 0, H);
      const ang = (i) => -Math.PI / 2 + (i * 2 * Math.PI) / n;
      const pt = (i, r) => [cx + r * Math.cos(ang(i)), cy + r * Math.sin(ang(i))];
      const f = (p) => `${p[0].toFixed(2)},${p[1].toFixed(2)}`;
      const ring = (r) => Array.from({ length: n }, (_, i) => f(pt(i, r))).join(' ');
      for (let st = 1; st <= steps; st++) svgEl('polygon', { points: ring((st / steps) * R), class: `og-radar-ring${st === steps ? ' is-outer' : ''}` }, svg);
      for (let i = 0; i < n; i++) {
        const e = pt(i, R);
        svgEl('line', { x1: cx, y1: cy, x2: e[0].toFixed(2), y2: e[1].toFixed(2), class: 'og-radar-axis' }, svg);
      }
      // Step numbers along the first axis
      for (let st = 1; st <= steps; st++) {
        const p = pt(0, (st / steps) * R);
        at(h('div', 'og-radar-num', labels, String(st)), p[0] + 20, p[1]);
      }
      // Shapes: semi-transparent fills, so overlapping areas show all shapes. In edit mode the selected shape is on top.
      const order = d.shapes.map((_, k) => k);
      if (g.editing) { order.splice(act, 1); order.push(act); }
      for (const k of order) {
        const sh = d.shapes[k];
        const grp = svgEl('g', { class: `og-radar-data${multi ? ' is-multi' : ''}${g.editing && k !== act ? ' is-dim' : ''}` }, svg);
        grp.style.color = radarColor(d, k);
        svgEl('polygon', { points: sh.values.map((v, i) => f(pt(i, (v / steps) * R))).join(' '), class: 'og-radar-shape' }, grp);
        if (g.editing && k === act) continue; // the edit dots show these values
        sh.values.forEach((v, i) => {
          if (v > 0) { const p = pt(i, (v / steps) * R); svgEl('circle', { cx: p[0], cy: p[1], r: 14, class: 'og-radar-vertex' }, grp); }
        });
      }
      if (g.editing) {
        // A dot for each step of the selected shape. Click = set the value (again = 0). Right-click = 0.
        const grp = svgEl('g', { class: 'og-radar-data og-radar-edit' }, svg);
        grp.style.color = radarColor(d, act);
        const vals = d.shapes[act].values;
        d.axes.forEach((label, i) => {
          for (let st = 1; st <= steps; st++) {
            const p = pt(i, (st / steps) * R);
            const on = vals[i] === st;
            const name = `${label || `Variable ${i + 1}`}: ${st}`;
            const hit = svgEl('circle', { cx: p[0], cy: p[1], r: Math.min(34, (R / steps) * 0.48), class: 'og-radar-hit', role: 'button', 'aria-label': name }, grp);
            svgEl('title', {}, hit).textContent = `${multi ? `${shapeName(d, act)}, ` : ''}${name}${on ? ' (click to set 0)' : ''}`;
            svgEl('circle', { cx: p[0], cy: p[1], r: on ? 17 : 11, class: `og-radar-dot${on ? ' is-on' : ''}` }, grp);
            hit.addEventListener('click', () => g.update((dd) => { const V = dd.shapes[act].values; V[i] = V[i] === st ? 0 : st; }));
            hit.addEventListener('contextmenu', (ev) => { ev.preventDefault(); g.update((dd) => { dd.shapes[act].values[i] = 0; }); });
          }
        });
      }
      d.axes.forEach((label, i) => {
        if (!label) return;
        const c = Math.cos(ang(i));
        const sn = Math.sin(ang(i));
        const p = pt(i, R + 58);
        const tx = Math.abs(c) < 0.2 ? -50 : c > 0 ? 0 : -100;
        const ty = Math.abs(sn) < 0.2 ? -50 : sn > 0 ? 0 : -100;
        const e = h('div', 'og-radar-label', labels, label);
        e.style.transform = `translate(${tx}%, ${ty}%)`;
        e.style.textAlign = tx === 0 ? 'left' : tx === -100 ? 'right' : 'center';
        at(e, p[0], p[1], tx === -50 ? 520 : tx === 0 ? W - p[0] - 10 : p[0] - 10);
        e.title = `${label}: ${d.shapes.map((sh, k) => `${multi ? `${shapeName(d, k)} ` : ''}${sh.values[i]}`).join(', ')} / ${steps}`;
      });
      // Legend (two or more shapes). In edit mode a click selects the shape.
      if (multi) {
        const lg = h('div', `og-radar-legend${g.editing ? ' is-editing' : ''}`, labels);
        at(lg, cx, H - 42);
        d.shapes.forEach((sh, k) => {
          const it = h(g.editing ? 'button' : 'span', join('og-radar-key', g.editing && k === act && 'is-active'), lg);
          if (g.editing) {
            Object.assign(it, { type: 'button', title: `Edit ${shapeName(d, k)}` }).dataset.ogKey = `legend-${k}`;
            it.addEventListener('click', () => selectShape(g, k, `legend-${k}`));
          }
          const sw = h('span', 'og-radar-swatch', it);
          sw.style.color = radarColor(d, k);
          h('span', '', it, shapeName(d, k));
        });
      }
    },
    editor(el, d, g) {
      const act = activeShape(d, g);
      stepsSection(el, d, g, LIMITS.radarStepsMax, 'Rings on the chart', (dd) => dd.shapes.forEach((sh) => { sh.values = sh.values.map((x) => Math.min(x, dd.steps)); }));
      const ss = section(el, 'Shapes');
      const m = d.shapes.length;
      d.shapes.forEach((sh, k) => {
        const r = edRow(ss, k === act ? 'is-active' : '');
        const pick = ctl('button', join('og-pick', k === act && 'is-active'), r, {
          type: 'button', title: k === act ? 'This shape is selected: the dots and values below change it' : 'Select this shape to change its values',
        }, `shape-${k}-pick`);
        pick.setAttribute('aria-pressed', String(k === act));
        pick.addEventListener('click', () => selectShape(g, k, `shape-${k}-pick`));
        colorField(r, g, `shape-${k}-color`, () => d.shapes[k].color, () => RADAR_COLORS[k % RADAR_COLORS.length], (v) => g.update((dd) => { dd.shapes[k].color = v; }));
        textField(r, `shape-${k}-name`, sh.name, `Shape ${k + 1}`, (v) => g.update((dd) => { dd.shapes[k].name = str(v); }), { label: 'Shape name' });
        deleteButton(r, g, `shape-${k}-del`, 'Delete shape', () => g.update((dd) => {
          spliceKeepColors(dd.shapes, k, RADAR_COLORS);
          if (g.state.radarShape >= dd.shapes.length || g.state.radarShape > k) g.state.radarShape = Math.max(0, (g.state.radarShape || 0) - 1);
        }, { editor: true, focus: nextKey('shape', k, m, 'name') }), m <= 1);
      });
      addButton(ss, g, 'shape-add', 'Add shape', m >= LIMITS.shapes, () => {
        g.state.radarShape = m;
        g.update((dd) => { dd.shapes.push({ name: `Shape ${m + 1}`, color: null, values: dd.axes.map(() => 0) }); }, { editor: true, focus: `shape-${m}-name` });
      });

      const sec = section(el, m > 1 ? `Variables (values of ${shapeName(d, act)})` : 'Variables');
      const valueInputs = [];
      const n = d.axes.length;
      d.axes.forEach((label, i) => {
        const r = edRow(sec);
        textField(r, `axis-${i}-label`, label, `Variable ${i + 1}`, (v) => g.update((dd) => { dd.axes[i] = str(v); }), { label: 'Variable name' });
        valueInputs.push(textField(r, `axis-${i}-value`, d.shapes[act].values[i], '0', (v) => {
          const k = num(v);
          g.update((dd) => { dd.shapes[act].values[i] = k == null ? 0 : clamp(Math.round(k), 0, dd.steps); });
        }, { type: 'number', min: 0, max: d.steps, step: 1, cls: 'og-num', label: 'Value' }));
        deleteButton(r, g, `axis-${i}-del`, 'Delete variable', () => g.update((dd) => {
          dd.axes.splice(i, 1);
          dd.shapes.forEach((sh) => sh.values.splice(i, 1));
        }, { editor: true, focus: nextKey('axis', i, n, 'label') }), n <= LIMITS.axesMin);
      });
      // Values set by a click on the chart show here too.
      g.onChange((dd) => valueInputs.forEach((inp, i) => {
        inp.max = String(dd.steps);
        const sh = dd.shapes[act];
        if (document.activeElement !== inp && sh && sh.values[i] != null) inp.value = String(sh.values[i]);
      }));
      addButton(sec, g, 'axis-add', 'Add variable', n >= LIMITS.axesMax, () => g.update((dd) => {
        dd.axes.push(`Var ${dd.axes.length + 1}`);
        dd.shapes.forEach((sh) => sh.values.push(0));
      }, { editor: true, focus: `axis-${n}-label` }));
      hint(el, `${m > 1 ? 'Select a shape, then click' : 'Click'} a dot on an axis to set its value. Click it again (or right-click) to set 0. ${LIMITS.axesMin} to ${LIMITS.axesMax} variables, up to ${LIMITS.shapes} shapes.`);
    },
  };

  const IMPL = { pie, scale, grid, venn, nested, radar };

  /* ---------- Frame: title, subtitle, Edit and Notes buttons, graph or notes ---------- */
  const isPopup = (el) => !!(el && el.closest && el.closest('.menu, .modal-container, .suggestion-container'));
  function renderFrame(root, type, data, opts = {}) {
    clear(root);
    const T = IMPL[type];
    let saved = clone(data);
    let savedJson = JSON.stringify(saved);
    let draft = clone(data);
    let editing = !!opts.editing;
    let pane = opts.pane === 'notes' ? 'notes' : 'graph';
    let listeners = [];
    let menuOpen = false; // a menu of this frame is open: Esc closes the menu, it does not cancel the edits
    let menuClosedAt = 0;
    const state = {}; // editor state kept while this frame lives (e.g. the selected radar shape)

    const frame = h('div', `og-frame og-type-${type}`, root);
    frame.tabIndex = -1; // clicks on non-focusable parts keep the focus in the frame
    const inner = h('div', 'og-frame-inner', frame);
    const head = h('div', 'og-head', inner);
    const titles = h('div', 'og-titles', head);
    const field = (cls, key, placeholder) => {
      const e = ctl('input', `${cls} og-field`, titles, { type: 'text', value: draft[key] || '', placeholder, spellcheck: false });
      e.addEventListener('input', () => { draft[key] = str(e.value); });
      return e;
    };
    const title = field('og-title', 'title', 'Title');
    const subtitle = field('og-subtitle', 'subtitle', 'Subtitle');
    const tools = h('div', 'og-tools', head);
    const btn = (label, cls) => Object.assign(h('button', `og-btn ${cls}`, tools, label), { type: 'button' });
    const editBtn = btn('Edit', 'og-btn-edit');
    const notesBtn = btn('Notes', 'og-btn-notes');
    const panes = h('div', 'og-panes', inner);
    const graphPane = h('div', 'og-pane og-pane-graph', panes);
    const stage = h('div', `og-stage og-stage-${type}`, graphPane);
    const editorEl = h('div', 'og-editor', graphPane);
    const notesPane = h('div', 'og-pane og-pane-notes', panes);
    const notesBox = h('div', 'og-notes', notesPane);
    const colorProxy = attrs(ctl('input', 'og-color-proxy', frame, { type: 'color', tabIndex: -1 }), { 'aria-hidden': 'true' });

    const g = {
      frame,
      state,
      icon: opts.icon || null,
      get editing() { return editing; },
      update(fn, o = {}) {
        fn(draft);
        if (o.graph !== false) renderGraph(o.focus);
        if (o.editor) renderEditor(o.focus);
        else listeners.forEach((f) => f(draft));
      },
      onChange(fn) { listeners.push(fn); },
      later(fn) { (typeof requestAnimationFrame === 'function' ? requestAnimationFrame : setTimeout)(fn); },
      menu(ev, items) {
        if (!opts.menu) return;
        menuOpen = true;
        opts.menu(ev, items, () => { menuOpen = false; menuClosedAt = Date.now(); });
      },
      pickColor(initial, onPick, anchor) {
        const hx = toHex(initial, frame);
        colorProxy.value = hx || '#808080';
        if (anchor && anchor.getBoundingClientRect) {
          const a = anchor.getBoundingClientRect();
          const f = frame.getBoundingClientRect();
          colorProxy.style.left = `${a.left - f.left + a.width / 2}px`;
          colorProxy.style.top = `${a.top - f.top + a.height / 2}px`;
        }
        colorProxy.oninput = () => onPick(colorProxy.value);
        colorProxy.onchange = () => onPick(colorProxy.value);
        try { if (colorProxy.showPicker) colorProxy.showPicker(); else colorProxy.click(); } catch (e) { colorProxy.click(); }
      },
    };

    // Rebuild part of the frame and keep the focus on the same control (data-og-key).
    const rebuild = (container, build, focusKey) => {
      const active = document.activeElement;
      const had = !!active && container.contains(active);
      const key = focusKey || (had && active.dataset ? active.dataset.ogKey : null);
      let sel = null;
      if (!focusKey && had && active.tagName === 'INPUT') { try { sel = [active.selectionStart, active.selectionEnd]; } catch (e) { sel = null; } }
      build();
      if (!key && !had) return;
      const t = key ? container.querySelector(`[data-og-key="${String(key).replace(/["\\]/g, '\\$&')}"]`) : null;
      if (t && !t.disabled) {
        t.focus({ preventScroll: true });
        if (sel && sel[0] != null) { try { t.setSelectionRange(sel[0], sel[1]); } catch (e) { /* number input */ } }
      } else if (had || focusKey) frame.focus({ preventScroll: true });
    };
    function renderGraph(focusKey) {
      rebuild(stage, () => {
        clear(stage);
        stage.classList.toggle('is-editing', editing);
        try { T.render(stage, draft, g); } catch (e) { h('div', 'og-error', stage, `Graph error: ${(e && e.message) || e}`); }
      }, focusKey);
    }
    function renderEditor(focusKey) {
      rebuild(editorEl, () => {
        listeners = [];
        clear(editorEl);
        editorEl.hidden = !(editing && pane === 'graph');
        if (!editorEl.hidden) T.editor(editorEl, draft, g);
      }, focusKey);
    }
    const isDirty = () => JSON.stringify(draft) !== savedJson;
    function commit() {
      if (!isDirty()) return false;
      saved = clone(draft);
      savedJson = JSON.stringify(saved);
      if (opts.onSave) opts.onSave(clone(saved));
      return true;
    }

    // Notes: rendered Markdown; Edit (or a click) shows the Markdown text.
    let notesInput = null;
    const grow = () => { if (notesInput) { notesInput.style.height = 'auto'; notesInput.style.height = `${notesInput.scrollHeight}px`; } };
    function renderNotes(focus) {
      notesInput = null;
      clear(notesBox);
      notesBox.classList.toggle('is-editing', editing);
      if (pane === 'notes' && stage.offsetHeight) notesPane.style.minHeight = `${stage.offsetHeight}px`;
      if (editing) {
        notesInput = ctl('textarea', 'og-notes-input', notesBox, { value: draft.notes || '', placeholder: 'Notes (Markdown)', spellcheck: true }, 'notes');
        notesInput.addEventListener('input', () => { draft.notes = notesInput.value.replace(/\s+$/, '') || null; grow(); });
        g.later(grow);
        if (focus) notesInput.focus({ preventScroll: true });
        return;
      }
      if (!draft.notes) h('div', 'og-notes-empty', notesBox, 'No notes yet. Click here or click Edit to add notes.');
      else if (opts.renderMarkdown) opts.renderMarkdown(draft.notes, notesBox);
      else h('div', 'og-notes-text', notesBox, draft.notes);
    }
    notesBox.addEventListener('click', (ev) => {
      if (editing) return;
      if (ev.target.closest('a, input, button, label, .internal-link, .external-link, .tag')) return;
      const s = typeof window !== 'undefined' && window.getSelection ? window.getSelection() : null;
      if (s && !s.isCollapsed && notesBox.contains(s.anchorNode)) return; // the user selects text
      setEditing(true, true);
    });

    const press = (b, on, title) => { b.classList.toggle('is-active', on); b.setAttribute('aria-pressed', String(on)); b.title = title; };
    function refreshUi(focusNotes) {
      press(editBtn, editing, editing ? 'Stop editing and save' : pane === 'notes' ? 'Edit the notes' : 'Edit the graph');
      press(notesBtn, pane === 'notes', pane === 'notes' ? 'Show the graph' : 'Show the notes');
      frame.classList.toggle('is-editing', editing);
      graphPane.hidden = pane !== 'graph';
      notesPane.hidden = pane !== 'notes';
      renderGraph();
      renderEditor();
      renderNotes(focusNotes);
    }
    const tellUi = () => { if (opts.onUi) opts.onUi({ editing, pane }); };
    function setEditing(on, focusNotes) {
      if (editing === on) return;
      editing = on;
      tellUi();
      refreshUi(focusNotes);
      if (!on) { frame.focus({ preventScroll: true }); commit(); }
    }
    function cancel() {
      draft = clone(saved);
      title.value = draft.title || '';
      subtitle.value = draft.subtitle || '';
      editing = false;
      tellUi();
      refreshUi();
      frame.focus({ preventScroll: true });
    }
    editBtn.addEventListener('click', () => setEditing(!editing, pane === 'notes'));
    notesBtn.addEventListener('click', () => {
      if (pane === 'graph' && stage.offsetHeight) notesPane.style.minHeight = `${stage.offsetHeight}px`;
      pane = pane === 'notes' ? 'graph' : 'notes';
      tellUi();
      refreshUi(editing && pane === 'notes');
    });

    frame.addEventListener('keydown', (ev) => {
      const t = ev.target;
      const isField = !!t.matches && t.matches('input, textarea, select');
      if (isField && !ev.ctrlKey && !ev.metaKey) ev.stopPropagation();
      if (ev.key === 'Escape' && (ev.defaultPrevented || menuOpen || Date.now() - menuClosedAt < 400 || document.querySelector('.menu'))) return; // Esc for a menu
      if (ev.key === 'Escape' && (isField || editing)) { ev.preventDefault(); ev.stopPropagation(); cancel(); return; }
      if (ev.key === 'Enter' && t.tagName === 'TEXTAREA' && (ev.ctrlKey || ev.metaKey)) { ev.preventDefault(); ev.stopPropagation(); setEditing(false); return; }
      if (ev.key === 'Enter' && t.tagName === 'INPUT' && t.type !== 'color') {
        ev.preventDefault();
        frame.focus({ preventScroll: true });
        if (!editing) commit();
      }
    });
    // Save when the focus leaves the frame (not for menus or the color picker).
    frame.addEventListener('focusout', (ev) => {
      const to = ev.relatedTarget;
      if (to && (frame.contains(to) || isPopup(to))) return;
      setTimeout(() => {
        if (typeof document.hasFocus === 'function' && !document.hasFocus()) return;
        const a = document.activeElement;
        if (a && a !== document.body && (frame.contains(a) || isPopup(a))) return;
        commit();
      }, 0);
    });
    if (opts.onFocus) frame.addEventListener('focusin', opts.onFocus);

    refreshUi();
    return {
      frame,
      commit,
      isDirty,
      // Draw the graph again (for example after a theme or settings change). Unsaved edits stay.
      refresh() { renderGraph(); listeners.forEach((f) => f(draft)); },
      // Pointer down somewhere in the app: save when it is outside this frame.
      outside(ev) {
        const t = ev && ev.target;
        if (!t || frame.contains(t) || isPopup(t) || !isDirty()) return;
        commit();
      },
    };
  }

  return {
    TYPES, TYPE_NAMES, normalize, serialize, defaults, renderFrame,
    // Sankey Flow adds its graph type to this frame: impl = { render(stage, data, g), editor(el, data, g) }.
    registerType: (name, impl) => { IMPL[name] = impl; },
    // Shared with the other parts
    h, svgEl, attrs, ctl, clear, str, list, clamp, clone, q, kv, notesIn, notesOut,
    section, edRow, textField, iconButton, addButton, colorField, deleteButton, hint,
  };
})();
// ==CORE END==

/* ---------- Obsidian side, shared by the parts ---------- */
const { h, svgEl, attrs, clamp } = OG;
const VIEWS = new Set(); // code blocks on screen (all parts)
const UI = new Map(); // edit mode and pane per block (sourcePath:line), kept while Obsidian runs
const icon = (el, name) => setIcon(el, name);

// Menu from items: { title, icon, checked, disabled, warning, label, onClick } or { separator: true }.
function showMenu(ev, items, onHide) {
  const m = new Menu();
  if (onHide && m.onHide) m.onHide(onHide);
  for (const it of items) {
    if (it.separator) { m.addSeparator(); continue; }
    m.addItem((item) => {
      item.setTitle(it.title);
      if (it.label) { if (item.setIsLabel) item.setIsLabel(true); else item.setDisabled(true); }
      if (it.icon) item.setIcon(it.icon);
      if (it.checked != null && item.setChecked) item.setChecked(it.checked);
      if (it.disabled) item.setDisabled(true);
      if (it.warning && item.setWarning) item.setWarning(true);
      if (it.onClick) item.onClick(() => it.onClick());
    });
  }
  if (ev && (ev.clientX || ev.clientY)) m.showAtPosition({ x: ev.clientX, y: ev.clientY });
  else if (ev && ev.target && ev.target.getBoundingClientRect) { const r = ev.target.getBoundingClientRect(); m.showAtPosition({ x: r.left, y: r.bottom }); }
  else m.showAtPosition({ x: 100, y: 100 });
}

// Settings page of a part (this.plugin = the part).
class PartSettingTab extends PluginSettingTab {
  constructor(app, plugin) { super(app, plugin); this.plugin = plugin; }
}

// One code block on screen. Subclasses set this.api (frame: commit, outside, refresh) in render().
class BlockView extends MarkdownRenderChild {
  constructor(plugin, el, source, ctx) {
    super(el);
    Object.assign(this, { plugin, app: plugin.app, source, ctx, lineStart: null, api: null });
  }
  onload() { VIEWS.add(this); this.render(); }
  onunload() {
    VIEWS.delete(this);
    if (this.api) this.api.commit(); // save edits when the note closes or the block is drawn again
  }
  line() {
    try { const info = this.ctx.getSectionInfo(this.containerEl); if (info) this.lineStart = info.lineStart; } catch (e) { /* not in a note */ }
    return this.lineStart;
  }
  uiKey() { return `${this.ctx.sourcePath}:${this.line() == null ? '?' : this.lineStart}`; }
  outside(ev) { if (this.api && this.api.outside) this.api.outside(ev); }
  refresh() { if (this.api && this.api.refresh) this.api.refresh(); }
  error(cls, text) { this.containerEl.empty(); this.containerEl.createDiv({ cls, text }); }
  // Notes: Markdown; [[links]] open the linked note (Ctrl/Cmd: new tab).
  markdown(md, el) {
    try {
      const p = MarkdownRenderer.render ? MarkdownRenderer.render(this.app, md, el, this.ctx.sourcePath, this) : MarkdownRenderer.renderMarkdown(md, el, this.ctx.sourcePath, this);
      if (p && p.catch) p.catch(() => { el.textContent = md; });
    } catch (e) { el.textContent = md; }
    if (el.ogLinks) return;
    el.ogLinks = true;
    el.addEventListener('click', (ev) => {
      const a = ev.target.closest && ev.target.closest('a.internal-link');
      if (!a) return;
      ev.preventDefault();
      const href = a.getAttribute('data-href') || a.getAttribute('href');
      if (href) this.app.workspace.openLinkText(href, this.ctx.sourcePath, ev.ctrlKey || ev.metaKey);
    });
  }
  // Puts new lines into this code block (also in callouts and lists). langs: names the fence may have; rename: new name.
  async writeBody(body, langs, rename) {
    const start = this.line();
    const name = langs[0];
    const file = this.app.vault.getAbstractFileByPath(this.ctx.sourcePath);
    if (start == null || !(file instanceof TFile)) { new Notice(`${name}: cannot find this block in the note.`); return; }
    let ok = true;
    await this.app.vault.process(file, (text) => {
      const lines = text.split('\n');
      const open = /^(\s*(?:>\s?)*)(`{3,}|~{3,})\s*([\w-]+)/.exec(lines[start] || '');
      if (!open || !langs.includes(open[3])) { ok = false; return text; }
      const close = new RegExp(`^\\s*(?:>\\s?)*${open[2][0]}{${open[2].length},}\\s*$`);
      let end = start + 1;
      while (end < lines.length && !close.test(lines[end])) end++;
      if (end >= lines.length) { ok = false; return text; }
      lines.splice(start + 1, end - start - 1, ...body.map((l) => open[1] + l));
      if (rename && open[3] !== rename) lines[start] = lines[start].replace(open[3], rename);
      return lines.join('\n');
    });
    if (!ok) new Notice(`${name}: the note changed. Try again.`);
  }
}

/* ---------- Graphs part ---------- */
// Old "Radar Chart Generator" blocks (JSON). They render here and become graph-radar blocks at the first save.
const LEGACY_RADAR = 'radar-chart';
const LEGACY_HINT = 'Click a dot to set a value · click a label to rename it · right-click an axis to reset it to 0';

// Frame options of a view (graphs and Sankey Flow): edit mode and pane are kept per block.
function frameOpts(view) {
  const ui = UI.get(view.uiKey()) || {};
  return {
    editing: ui.editing,
    pane: ui.pane,
    icon,
    menu: showMenu,
    onUi: (s) => UI.set(view.uiKey(), s),
    onSave: (d) => view.save(d),
    onFocus: () => view.line(),
    renderMarkdown: (md, el) => view.markdown(md, el),
  };
}

class GraphView extends BlockView {
  constructor(plugin, type, el, source, ctx, legacy) {
    super(plugin, el, source, ctx);
    this.type = type;
    this.lang = legacy ? LEGACY_RADAR : `graph-${type}`;
  }
  render() {
    let obj;
    try {
      obj = this.source.trim() ? parseYaml(this.source) : {};
    } catch (e) {
      this.error('og-error', `${this.lang}: YAML error. ${(e && e.message) || e}`);
      return;
    }
    if (this.lang === LEGACY_RADAR && obj && typeof obj === 'object' && obj.subtitle == null) {
      const desc = typeof obj.description === 'string' ? obj.description.trim() : '';
      if (desc && desc !== LEGACY_HINT) obj.subtitle = desc; // the old description line becomes the subtitle
    }
    this.api = OG.renderFrame(this.containerEl, this.type, OG.normalize(this.type, obj), frameOpts(this));
  }
  save(data) {
    const lang = `graph-${this.type}`;
    return this.writeBody(OG.serialize(this.type, data).split('\n'), [this.lang, lang], lang);
  }
}

/* ---------- "/" commands ---------- */
const SLASH_ITEMS = [
  { type: 'pie', name: 'Pie chart', desc: '3D pie with labels and percents', icon: 'pie-chart', words: 'pie chart graph percent 3d' },
  { type: 'scale', name: 'Scale', desc: 'Lines of steps between two values', icon: 'sliders-horizontal', words: 'scale steps slider rating line graph' },
  { type: 'grid', name: 'Grid', desc: 'Boxes with text, check marks or crosses', icon: 'layout-grid', words: 'grid table matrix boxes check cross compare graph' },
  { type: 'venn', name: 'Venn diagram', desc: 'Overlapping circles (up to 4)', icon: 'blend', words: 'venn diagram circles overlap sets graph' },
  { type: 'nested', name: 'Nested circles', desc: 'Circles inside circles', icon: 'circle-dot', words: 'nested circles inside euler rings graph' },
  { type: 'radar', name: 'Radar chart', desc: 'Values on 3 to 12 axes around a center', icon: 'radar', words: 'radar chart spider web kiviat star axes graph' },
  { type: 'sankey', name: 'Sankey diagram', desc: 'Flows between nodes (SankeyMATIC text)', icon: 'workflow', words: 'sankey flow flows diagram budget money sankeymatic graph' },
];
// Blocks that are not YAML graphs (Sankey Flow part).
const OTHER_BLOCKS = { sankey: '```sankey\nSource [100] Target\n```' };
function slashMatches(query) {
  const q = String(query || '').toLowerCase().replace(/[-_]/g, ' ').trim();
  if (!q) return SLASH_ITEMS.slice();
  return SLASH_ITEMS.filter((it) => `${it.name} ${it.words} ${it.type}`.toLowerCase().split(/\s+/).some((w) => w.startsWith(q))
    || it.name.toLowerCase().startsWith(q));
}
// Puts a new graph block at the cursor (or in place of `from`..`to`), on lines of its own.
function insertGraph(editor, type, from, to) {
  const start = from || editor.getCursor('from');
  const end = to || editor.getCursor('to');
  const before = editor.getLine(start.line).slice(0, start.ch);
  const block = OTHER_BLOCKS[type] || `\`\`\`graph-${type}\n${OG.serialize(type, OG.defaults(type))}\n\`\`\``;
  const text = `${before.trim() ? '\n' : ''}${block}\n`; // text after the cursor moves below the block
  editor.replaceRange(text, start, end);
  editor.setCursor({ line: start.line + text.split('\n').length - 1, ch: 0 });
}
// Type "/" at the start of a line or after a space, then a graph name (for example "/pie" or "/venn").
class GraphSlashSuggest extends EditorSuggest {
  constructor(app) {
    super(app);
    this.limit = SLASH_ITEMS.length;
    if (this.setInstructions) {
      this.setInstructions([{ command: '↑↓', purpose: 'to move' }, { command: '↵', purpose: 'to insert graph' }, { command: 'esc', purpose: 'to close' }]);
    }
  }
  onTrigger(cursor, editor) {
    const line = editor.getLine(cursor.line).slice(0, cursor.ch);
    const m = /(?:^|\s)\/([A-Za-z-]*)$/.exec(line);
    if (!m || !slashMatches(m[1]).length) return null;
    return { start: { line: cursor.line, ch: cursor.ch - m[1].length - 1 }, end: cursor, query: m[1] };
  }
  getSuggestions(context) { return slashMatches(context.query); }
  renderSuggestion(item, el) {
    el.addClass('og-slash-item');
    icon(el.createDiv({ cls: 'og-slash-icon' }), item.icon);
    const text = el.createDiv({ cls: 'og-slash-text' });
    text.createDiv({ cls: 'og-slash-name', text: item.name });
    text.createDiv({ cls: 'og-slash-desc', text: item.desc });
  }
  selectSuggestion(item) {
    const ctx = this.context;
    if (!ctx) return;
    insertGraph(ctx.editor, item.type, ctx.start, ctx.end);
    this.close();
  }
}

class GraphsPart extends Plugin {
  async onload() {
    for (const type of OG.TYPES) {
      this.registerMarkdownCodeBlockProcessor(`graph-${type}`, (source, el, ctx) => { ctx.addChild(new GraphView(this, type, el, source, ctx)); });
      this.addCommand({
        id: `insert-${type}`,
        name: `Insert ${type === 'venn' ? 'Venn diagram' : OG.TYPE_NAMES[type].toLowerCase()}`,
        editorCallback: (editor) => insertGraph(editor, type),
      });
    }
    // Old "Radar Chart Generator" blocks. Fails (and is skipped) while that plugin is still on.
    try {
      this.registerMarkdownCodeBlockProcessor(LEGACY_RADAR, (source, el, ctx) => { ctx.addChild(new GraphView(this, 'radar', el, source, ctx, true)); });
    } catch (e) {
      console.warn('Obsidian Graphs: "radar-chart" blocks are handled by another plugin. Turn off "Radar Chart Generator" to show them here.', e);
    }
    this.registerEditorSuggest(new GraphSlashSuggest(this.app)); // "/" menu in the editor: /pie, /scale, /grid ...
    // Save open edits when the user clicks outside a graph or chart (all parts).
    this.registerDomEvent(document, 'pointerdown', (ev) => { for (const v of VIEWS) v.outside(ev); }, true);
  }
}
/* ---------- Warframe Build Grid part: data, build, table and frame (no Obsidian API) ---------- */
const WFB = (() => {
  const { h, clear, ctl, clone, str, list, q, kv, notesIn, notesOut } = OG;
  const WIKI = 'https://wiki.warframe.com';
  const SOURCES = {
    mods: '/w/Module:Mods/data?action=raw',
    arcanes: '/w/Module:Arcane/data?action=raw',
    abilities: '/w/Module:Ability/data?action=raw',
    warframes: '/w/Module:Warframes/data?action=raw',
    shards: '/w/Archon_Shard?action=raw',
    // weapon tables: only used to sort weapon-specific augments into Primary / Secondary / Melee ...
    wPrimary: '/w/Module:Weapons/data/primary?action=raw',
    wSecondary: '/w/Module:Weapons/data/secondary?action=raw',
    wMelee: '/w/Module:Weapons/data/melee?action=raw',
    wArchwing: '/w/Module:Weapons/data/archwing?action=raw',
    wCompanion: '/w/Module:Weapons/data/companion?action=raw',
  };
  const DATA_VERSION = 4;
  const SHARD_COLORS = ['Crimson', 'Amber', 'Azure', 'Topaz', 'Violet', 'Emerald'];
  const EMPTY_ICONS = { AURA: 'IconAura(xWhite).png', EXILUS: 'Exilus(xWhite).png', ARCANE: 'IconArcane(xWhite).png', SHARD: 'ArchonShard.png' };
  const EMPTY_MOD_ICON = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 52 256 152\" aria-hidden=\"true\"><g transform=\"translate(-702.907 -531.135)\"><path d=\"M958.9 663.1 L958.9 691.1 L952.9 684.1 C951.7 679.7 948.1 676.6 946.9 672.1 L945.9 672.1 L945.9 671.1 L944.9 671.1 L944.9 670.1 L940.9 670.1 C941.1 662.8 939.8 653.8 941.5 646.7 C942 644.4 945 643.6 945.4 641.3 C946.7 633.5 946 625 946.3 617.1 C946.7 609.8 948.1 602.6 947.8 595.1 C914.4 595.3 880.7 594 847.3 595.6 C844.4 595.8 844.2 599.7 841.5 600.5 C835.8 602.1 827.5 600.8 821.6 600.6 C817.9 600.5 817.7 595.8 814.5 595.6 C795.9 594.6 777 595.4 758.3 595.4 C743.7 595.3 728.5 594.1 713.9 595.2 C714.3 609.4 713.5 624.4 715.4 638.5 C715.9 641.7 719.6 642.1 720.3 644.7 C722.2 652.2 720.9 662.4 720.9 670.1 L717.9 670.2 C718.3 682 717.3 694.6 731.8 698.4 C736.1 699.6 741.8 698.6 746.3 698.6 C756.1 698.6 766.5 699.7 776.3 698.6 C779.2 698.2 781.8 695.6 784.8 694.9 C790.8 693.6 798.1 694.6 804.3 694.6 C807.9 694.6 809.4 698.2 812.8 698.6 C824.1 700 836.4 698.7 847.8 698.6 C851.1 698.6 852.5 695.5 855.4 694.8 C861 693.3 869.8 694.2 875.6 694.7 C879.4 695 881.9 698 885.3 698.5 C891.3 699.5 924.3 699.7 929.8 698.5 C944.2 695.4 943.6 682.4 943.9 671.1 L944.9 671.1 L944.9 672.1 L945.9 672.1 C946.5 676.7 948.8 681.6 952.9 684.1 C953.3 685.9 953.6 687.4 952.9 689.1 L951.9 689.1 C948.4 710.2 932.6 711.4 914.9 712.1 L914.9 713.1 C920.8 713.1 928.1 713.8 933.8 712.5 C941.3 710.7 953.6 701.5 954.3 693.2 C954.3 691.8 953.3 690.4 952.9 689.1 C954.1 689.9 956.5 691 957.1 692.3 C960.6 699.4 945 711.1 939.8 713.7 C935.1 716.1 929.4 714.7 924.9 716.9 C918 720.4 912.8 727.3 906.1 731.2 C903.7 732.6 873.5 732.4 868.9 732 L868.8 730.1 L793 730.1 L792.9 732 C788.3 732.4 758.1 732.6 755.7 731.2 C749.1 727.3 743.8 720.4 736.9 716.9 C732.4 714.7 726.8 716.1 722 713.7 C716.8 711.1 701.3 699.4 704.7 692.3 C705.3 691 707.7 689.9 708.9 689.1 C708.6 690.4 707.5 691.8 707.6 693.2 C708.2 701.5 720.5 710.7 728 712.5 C733.7 713.8 741 713.1 746.9 713.1 L746.9 712.1 C729.2 711.4 713.4 710.2 709.9 689.1 L708.9 689.1 C708.2 687.4 708.5 685.9 708.9 684.1 C711.7 682.4 713.4 679.4 713.9 676.2 C711.3 677.9 709.7 681.2 708.9 684.1 L702.9 691.1 L702.9 663.1 C704.1 662.4 705.7 661.3 706.2 659.9 C708 655.2 706.1 639.3 704.9 634.1 L706.9 634.1 C707.4 636 708.1 637.1 709.9 638.1 C710 630.6 710 622.9 709.4 615.5 C709.3 613.8 707.8 613 707.5 611.5 C706.8 607.8 706.6 593.5 709.3 591.3 C711.5 589.5 754.3 590.1 760.7 590 C769.5 589.9 779.5 591 788.2 589.6 C791.3 589 793.5 585.7 796.9 585.6 C811.3 585.5 825.6 586.6 840.2 586.6 C848.5 586.6 856.4 585.2 864.8 585.7 C868 585.8 870.1 588.9 873.2 589.5 C880.5 590.9 889 589.8 896.4 589.9 C903.3 590 950.7 589.6 952.9 591.7 C955.1 593.7 955 608.2 954.3 611.5 C954 613.1 952.5 613.8 952.4 615.5 C951.8 623.9 951.6 632.7 952 641.1 L955.9 639.1 C956 644.4 954.7 660.5 958.9 663.1 Z M797.9 701.1 C799.4 700.8 800.1 700.5 800.9 699.1 L801.9 699.1 L801.9 698.1 L800.9 698.1 L800.9 699.1 C799.4 699.5 798.7 699.8 797.9 701.1 C793.8 702.2 790.6 705.9 786.6 706.5 C780.2 707.6 766.9 707.7 760.6 706.6 C758.9 706.2 758.2 704.3 756.5 703.8 C752.9 702.7 747.6 703.1 743.9 703.2 C743 706.5 741.1 706.6 738 706.6 C723.1 706.6 721.6 700.5 715.5 688.7 C715 687.7 714 687.5 713 687.2 L712.7 683.1 C707.6 686.4 720.9 704 725 706.2 C727.1 707.3 729.8 709.1 732.2 709.5 C737.7 710.5 780.9 710.7 785.9 709.5 C789.7 708.6 795.8 704.4 797.9 701.1 Z M863.9 701.1 C863.1 699.8 862.4 699.5 860.9 699.1 L860.9 698.1 L859.9 698.1 L859.9 699.1 L860.9 699.1 C861.7 700.5 862.4 700.8 863.9 701.1 C866 704.4 872.1 708.6 875.9 709.5 C881.2 710.7 888 709.6 893.4 709.6 C905.1 709.6 917.8 711.1 929.4 709.6 C931.3 709.3 933.3 707.9 935 707.1 C941.5 703.8 952.1 690.4 949.8 683.1 C948.4 683.8 948.9 685.8 948.8 687.2 C947.8 687.5 946.8 687.7 946.3 688.7 C940.2 700.5 938.7 706.6 923.8 706.6 C920.7 706.6 918.9 706.5 917.9 703.2 C914.2 703.1 908.9 702.7 905.3 703.8 C903.7 704.3 903 706.2 901.2 706.6 C894.9 707.7 881.6 707.6 875.3 706.5 C871.2 705.9 868 702.2 863.9 701.1 Z M810.9 701.1 C812.5 703.4 849.2 703.4 850.9 701.2 Z M762.9 711.1 L762.9 713.1 L775.9 713.1 C773.8 710.2 766.3 711.3 762.9 711.1 Z M789.9 714.1 C777.9 715.3 766.1 715.9 753.9 716.1 L753.9 717.1 L749.9 715.1 L749.9 714.1 L748.9 714.1 L748.9 713.1 L747.9 713.1 L747.9 714.1 L748.9 714.1 L748.9 715.1 L749.9 715.1 L749.9 716.1 L744.9 716.1 L744.9 717.1 L740.9 716.2 C742.8 719.1 754 727.7 757.4 728.5 C764.9 730.4 783.1 729 791.8 729.1 L791.9 727.2 L869.9 727.2 L870 729.1 C878.7 729 896.9 730.4 904.4 728.5 C907.8 727.7 919 719.1 920.9 716.2 L916.9 717.1 L916.9 716.1 L911.9 716.1 L911.9 715.1 L912.9 715.1 L912.9 714.1 L913.9 714.1 L913.9 713.1 L912.9 713.1 L912.9 714.1 L911.9 714.1 L911.9 715.1 L907.9 717.1 L907.9 716.1 C895.7 715.9 883.9 715.3 871.9 714.1 C873.7 708.4 858.3 709.6 855.1 709.6 L804.2 709.6 C801.1 709.6 788.2 708.5 789.9 714.1 Z M885.9 713.1 L898.9 713.1 L898.9 711.1 C895.5 711.3 888 710.2 885.9 713.1 Z\"/><rect x=\"789.907\" y=\"714.135\" width=\"82\" height=\"1\"/><path d=\"M762.9 723.1 L756.9 720.1 L756.9 719.1 C759.3 718.1 761.2 717.5 763.8 718.1 Z\"/><path d=\"M773.7 719.3 C774.9 716.7 780.6 718 779.2 720.9 C778.4 722.5 772.3 722.2 773.7 719.3 Z\"/><circle cx=\"792.242\" cy=\"719.924\" r=\"2.747\"/><path d=\"M804.7 719.3 C805.9 716.7 811.6 718 810.2 720.9 C809.4 722.5 803.3 722.2 804.7 719.3 Z\"/><path d=\"M820.5 721.6 L819.9 718.1 C826.6 717.1 829.8 721.6 820.5 721.6 Z\"/><path d=\"M841.9 718.1 L841.3 721.6 C832 721.6 835.2 717.1 841.9 718.1 Z\"/><path d=\"M851.7 719.3 C852.9 716.7 858.6 718 857.2 720.9 C856.4 722.5 850.3 722.2 851.7 719.3 Z\"/><rect x=\"866.138\" y=\"717.951\" width=\"7.288\" height=\"4.265\"/><path d=\"M882.7 719.3 C883.9 716.7 889.6 718 888.2 720.9 C887.4 722.5 881.3 722.2 882.7 719.3 Z\"/><path d=\"M904.9 719.1 L904.9 720.1 L898.9 723.1 L898 718.1 C900.6 717.5 902.5 718.1 904.9 719.1 Z\"/><rect x=\"765.907\" y=\"725.135\" width=\"12\" height=\"1\"/><rect x=\"883.907\" y=\"725.135\" width=\"12\" height=\"1\"/><path d=\"M812.9 600.6 L816.9 605.6 L845 605.6 C846.2 603.6 847.3 602.3 848.9 600.6 L942.4 600.6 C942.4 606.3 941.7 635.2 940.2 638.9 C939.4 640.9 936.8 642.7 935.4 644.1 L934.9 675.1 L938.9 675.1 C938.5 682 938.1 688.6 931 692.1 C927.6 693.7 891.6 693.3 886.4 692.6 C883.7 692.2 881.7 689.9 879 689.7 C868.8 688.9 858.2 689.6 847.9 689.6 L844.9 692.6 L816.9 692.6 L813.9 689.6 C803.6 689.6 793 688.9 782.8 689.7 C780 689.9 778 692.3 775.2 692.6 C769.5 693.2 734 693.8 730.6 692 C723.7 688.2 723.3 682.1 722.9 675.1 L726.9 675.1 L726.9 641.8 L721.4 638.3 C720.9 625.7 719.4 613.1 719.4 600.6 Z\"/></g></svg>";

  // Used when the Archon Shard page cannot be parsed. Values in parentheses are Tauforged.
  const FALLBACK_SHARDS = Object.entries({
    Crimson: ['+25% (+37.5%) Melee Critical Damage', '+25% (+37.5%) Primary Status Chance', '+25% (+37.5%) Secondary Critical Chance',
      '+10% (+15%) Ability Strength', '+10% (+15%) Ability Duration'],
    Amber: ['+30% (+45%) Maximum Energy is filled on Spawn', '+100% (+150%) Effectiveness on Health Orbs', '+50% (+75%) Effectiveness on Energy Orbs',
      '+25% (+37.5%) Casting Speed', '+15% (+22.5%) Parkour Velocity'],
    Azure: ['+150 (+225) Max Health', '+150 (+225) Shield Capacity', '+50 (+75) Energy Max', '+150 (+225) Armor', '+5 (+7.5) Health/s Regenerated'],
    Topaz: ['Gain 1 (2) Max Health per enemy killed with Blast Damage. Max 300 (450) Health.', 'Regenerate +5 (+7.5) Shield when you kill an enemy with Blast Damage.',
      'Increase Secondary Critical Chance by 1% (1.5%) every time you kill an enemy affected by Heat Status. Max 50% (75%).',
      'Gain +10% (+15%) Ability Damage on enemies affected by Radiation Status.'],
    Violet: ['Gain +10% (+15%) Ability Damage on enemies affected by Electricity Status.',
      'Gain +30% (+45%) Primary Electricity Damage. Gain an additional +10% (+15%) per Crimson, Azure, or Violet Archon Shard equipped. Electricity will combine with Mods.',
      'Gain +25% (+37.5%) Melee Critical Damage. When Max Energy is over 500, the damage boost doubles.',
      'Health pickups give +20% (+30%) Energy. Energy pickups give +20% (+30%) Health.'],
    Emerald: ['Toxin Status Effects deal +30% (+45%) more damage.', 'Recover +2 (+3) Health each time enemies are damaged by a Toxin Status Effect.',
      'Gain +10% (+15%) Ability Damage on enemies affected by Corrosion Status.', 'Increase max stacks of Corrosion Status by +2 (+3).'],
  }).flatMap(([color, buffs]) => buffs.map((buff) => ({ color, buff })));

  const imageUrl = (file) => (file ? `${WIKI}/images/${encodeURIComponent(String(file).replace(/ /g, '_'))}` : '');

  /* ---------- Lua table reader (data modules are plain table constructors) ---------- */
  const LUA_ESC = { n: '\n', r: '\r', t: '\t', '\n': '\n' };
  function parseLua(src) {
    let i = 0;
    const n = src.length;
    const isWs = (c) => c === ' ' || c === '\t' || c === '\n' || c === '\r' || c === '\f' || c === '\v';
    const isIdStart = (c) => (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || c === '_';
    const isId = (c) => isIdStart(c) || (c >= '0' && c <= '9');
    const longLevel = () => {
      const m = /^\[(=*)\[/.exec(src.substr(i, 16));
      return m ? m[1].length : -1;
    };
    const readLong = (level) => {
      const close = ']' + '='.repeat(level) + ']';
      const start = i + level + 2;
      const end = src.indexOf(close, start);
      const out = src.slice(start, end < 0 ? n : end);
      i = end < 0 ? n : end + close.length;
      return out.replace(/^\r?\n/, '');
    };
    const skip = () => {
      for (;;) {
        while (i < n && isWs(src[i])) i++;
        if (src[i] === '-' && src[i + 1] === '-') {
          i += 2;
          if (src[i] === '[') {
            const lv = longLevel();
            if (lv >= 0) { readLong(lv); continue; }
          }
          const e = src.indexOf('\n', i);
          i = e < 0 ? n : e + 1;
          continue;
        }
        return;
      }
    };
    const readString = (q) => {
      i++;
      let out = '';
      while (i < n) {
        const c = src[i];
        if (c === q) { i++; return out; }
        if (c === '\\') {
          const d = src[i + 1];
          i += 2;
          if (LUA_ESC[d]) out += LUA_ESC[d];
          else if (d === 'z') { while (i < n && isWs(src[i])) i++; }
          else if (d === 'x') { out += String.fromCharCode(parseInt(src.substr(i, 2), 16)); i += 2; }
          else if (d === 'u') {
            const e = src.indexOf('}', i);
            out += String.fromCodePoint(parseInt(src.slice(i + 1, e), 16));
            i = e + 1;
          } else if (d >= '0' && d <= '9') {
            let k = d;
            while (k.length < 3 && src[i] >= '0' && src[i] <= '9') k += src[i++];
            out += String.fromCharCode(Number(k));
          } else if ('abfv'.includes(d)) { /* control chars: drop */ }
          else out += d;
          continue;
        }
        out += c;
        i++;
      }
      return out;
    };
    const skipExpr = () => {
      let depth = 0;
      while (i < n) {
        skip();
        const c = src[i];
        if (c === '"' || c === "'") { readString(c); continue; }
        if (c === '[' && longLevel() >= 0) { readLong(longLevel()); continue; }
        if (c === '{' || c === '(' || c === '[') depth++;
        else if (c === '}' || c === ')' || c === ']') { if (depth === 0) return; depth--; }
        else if ((c === ',' || c === ';') && depth === 0) return;
        i++;
      }
    };
    const value = () => {
      skip();
      const c = src[i];
      let v;
      if (c === '{') v = table();
      else if (c === '"' || c === "'") v = readString(c);
      else if (c === '[' && longLevel() >= 0) v = readLong(longLevel());
      else if ((c >= '0' && c <= '9') || ((c === '-' || c === '.') && /[0-9.]/.test(src[i + 1] || ''))) {
        const m = /^-?(?:0[xX][0-9a-fA-F]+|\d*\.?\d+(?:[eE][+-]?\d+)?)/.exec(src.substr(i, 48));
        if (!m) { skipExpr(); return undefined; }
        i += m[0].length;
        v = Number(m[0]);
      } else if (isIdStart(c)) {
        const s = i;
        while (i < n && isId(src[i])) i++;
        const w = src.slice(s, i);
        if (w === 'true') v = true;
        else if (w === 'false') v = false;
        else if (w === 'nil') v = null;
        else { skipExpr(); return undefined; }
      } else { skipExpr(); return undefined; }
      skip();
      while (src[i] === '.' && src[i + 1] === '.') {
        i += 2;
        const r = value();
        if (typeof v === 'string' && typeof r === 'string') v += r;
        skip();
      }
      return v;
    };
    const table = () => {
      i++;
      const arr = [];
      const obj = {};
      let keyed = false;
      for (;;) {
        skip();
        if (i >= n) break;
        if (src[i] === '}') { i++; break; }
        let key;
        if (src[i] === '[' && longLevel() < 0) {
          i++;
          key = value();
          skip(); if (src[i] === ']') i++;
          skip(); if (src[i] === '=') i++;
        } else if (isIdStart(src[i])) {
          let j = i;
          while (j < n && isId(src[j])) j++;
          let k = j;
          while (k < n && isWs(src[k])) k++;
          if (src[k] === '=' && src[k + 1] !== '=') { key = src.slice(i, j); i = k + 1; }
        }
        const v = value();
        if (key !== undefined) {
          keyed = true;
          if (v !== undefined && v !== null) obj[key] = v;
        } else if (v !== undefined) arr.push(v);
        skip();
        if (src[i] === ',' || src[i] === ';') i++;
        else if (src[i] !== '}') { skipExpr(); if (src[i] === ',' || src[i] === ';') i++; }
      }
      if (!keyed) return arr;
      arr.forEach((v, k) => { obj[k + 1] = v; });
      return obj;
    };
    while (i < n) {
      skip();
      if (src[i] === '{') return table();
      if (src[i] === '"' || src[i] === "'") { readString(src[i]); continue; }
      i++;
    }
    return null;
  }

  /* ---------- Text cleanup ---------- */
  const cleanDesc = (s) => String(s == null ? '' : s)
    .replace(/\r\n?/g, '\n')
    .replace(/<\/?[A-Z][A-Z0-9_]*>/g, '')
    .replace(/[ \t]+/g, ' ')
    .trim();

  const cleanWiki = (s) => String(s)
    .replace(/\[\[(?:File|Image):[^\]]*\]\]/gi, '')
    .replace(/\[\[[^\]|]*\|([^\]]*)\]\]/g, '$1')
    .replace(/\[\[([^\]]*)\]\]/g, '$1')
    .replace(/\{\{[^{}|]*\|([^{}|]*)(?:\|[^{}]*)?\}\}/g, '$1')
    .replace(/\{\{[^{}]*\}\}/g, '')
    .replace(/'{2,}/g, '')
    .replace(/<[^>]+>/g, '')
    .replace(/\s+/g, ' ')
    .trim();

  /* ---------- Archon Shards ---------- */
  function parseShards(text) {
    const out = [];
    if (typeof text === 'string') {
      for (const color of SHARD_COLORS) {
        const key = `${color.toLowerCase()}_archon_shard_buffs`;
        const a = text.indexOf(`<section begin="${key}"`);
        const b = text.indexOf(`<section end="${key}"`);
        if (a < 0 || b < 0) continue;
        for (const row of text.slice(a, b).split(/\n\|-/)) {
          const line = row.split('\n').find((l) => /^\|\s*\S/.test(l) && !/^\|-/.test(l) && !/rowspan/i.test(l));
          if (!line) continue;
          const buff = cleanWiki(line.replace(/^\|\s*/, ''));
          if (buff) out.push({ color, buff });
        }
      }
    }
    return out.length >= 20 ? out : FALLBACK_SHARDS.slice();
  }
  const NUM_PAIR = /([+-]?\d+(?:\.\d+)?%?)\s*\(\s*([+-]?\d+(?:\.\d+)?%?)\s*\)/g;
  const shardText = (buff, tau) => buff.replace(NUM_PAIR, (_, a, b) => (tau ? b : a));
  const shardImage = (color, tau) => `${tau ? 'Tauforged' : ''}${color}ArchonShard.png`;
  const shardString = (color, buff, tau) => `${tau ? 'Tauforged ' : ''}${color}: ${shardText(buff, tau)}`;
  // Display names in the table (wiki names stay in the note).
  const SHARD_NAMES = { Crimson: 'Red', Amber: 'Yellow', Azure: 'Blue', Topaz: 'Orange', Violet: 'Purple', Emerald: 'Green' };
  const SHARD_ALIASES = { red: 'Crimson', yellow: 'Amber', blue: 'Azure', orange: 'Topaz', purple: 'Violet', green: 'Emerald' };
  const SHARD_RE = /^\s*(tauforged\s+)?(crimson|amber|azure|topaz|violet|emerald|red|yellow|blue|orange|purple|green)\s*:\s*(.*)$/i;
  function parseShard(str) {
    const m = SHARD_RE.exec(str || '');
    if (!m) return null;
    const w = m[2].toLowerCase();
    const color = SHARD_ALIASES[w] || w[0].toUpperCase() + w.slice(1);
    return { tau: !!m[1], color, text: m[3].trim() };
  }
  const shardSizeClass = (text) => (text.length <= 34 ? 'is-s' : text.length <= 70 ? 'is-m' : text.length <= 120 ? 'is-l' : 'is-xl');
  const ORDINALS = ['1st', '2nd', '3rd', '4th'];

  /* ---------- Mod categories ---------- */
  const MOD_CATEGORIES = ['Warframe', 'Aura', 'Primary', 'Secondary', 'Melee', 'Stance', 'Companion', 'Archwing', 'Arch-Gun', 'Arch-Melee',
    'Necramech', 'K-Drive', 'Parazon', 'Railjack', 'Riven', 'Antique', 'Tome', 'PvP', 'Other'];
  const MELEE_CLASSES = ['Claws', 'Daggers', 'Dual Daggers', 'Dual Swords', 'Fists', 'Glaives', 'Hammers', 'Heavy Blade', 'Machetes', 'Nikanas',
    'Polearms', 'Scythes', 'Sparring', 'Staves', 'Sword And Shield', 'Swords', 'Tonfas', 'Whips', 'Warfans', 'Gunblade', 'Rapiers', 'Nunchaku',
    'Blade And Whip', 'Heavy Scythe', 'Dual Nikanas', 'Two-Handed Nikana', 'Assault Saw'];
  const TYPE_CATEGORY = {
    Warframe: 'Warframe', Aura: 'Aura',
    Rifle: 'Primary', Shotgun: 'Primary', Sniper: 'Primary', Bow: 'Primary', 'Assault Rifle': 'Primary', Primary: 'Primary', 'Rifle (No AoE)': 'Primary', 'Flux Rifle': 'Primary',
    Pistol: 'Secondary', 'Pistol (No AoE)': 'Secondary', Thrown: 'Secondary', '{Pistol}': 'Secondary',
    Melee: 'Melee', 'Thrown Melee': 'Melee',
    Archwing: 'Archwing', Archgun: 'Arch-Gun', Archmelee: 'Arch-Melee', Necramech: 'Necramech', 'K-Drive': 'K-Drive', Parazon: 'Parazon',
    Plexus: 'Railjack', Antique: 'Antique', Tome: 'Tome',
    Companion: 'Companion', Sentinel: 'Companion', Robotic: 'Companion', Beast: 'Companion', Kavat: 'Companion', Kubrow: 'Companion', MOA: 'Companion',
    Hound: 'Companion', Predasite: 'Companion', Vulpaphyla: 'Companion', 'Kubrow Claws': 'Companion', 'Helminth Charger': 'Companion', Claws: 'Companion',
  };
  for (const c of MELEE_CLASSES) if (!TYPE_CATEGORY[c]) TYPE_CATEGORY[c] = 'Melee';
  const SLOT_CATEGORY = { Primary: 'Primary', Secondary: 'Secondary', Melee: 'Melee', Archgun: 'Arch-Gun', 'Archgun (Atmosphere)': 'Arch-Gun', Archmelee: 'Arch-Melee', Robotic: 'Companion', Beast: 'Companion', Hound: 'Companion' };

  // Arcane categories (from the arcane's Type), in picker order.
  const ARCANE_CATEGORIES = ['Warframe', 'Primary', 'Secondary', 'Melee', 'Operator', 'Amp', 'Kitgun', 'Zaw', 'Tektolyst Artifacts', 'Other'];
  const ARCANE_TYPE_CATEGORY = { Bow: 'Primary', Shotgun: 'Primary', Rifle: 'Primary', Sniper: 'Primary', Pistol: 'Secondary' };
  const arcaneCategory = (type) => {
    const t = String(type || '');
    if (ARCANE_TYPE_CATEGORY[t]) return ARCANE_TYPE_CATEGORY[t];
    return t || 'Other';
  };

  // Weapon name -> Slot, read from the top-level entries of a Module:Weapons/data/* page.
  function weaponSlots(text) {
    const out = {};
    if (typeof text !== 'string') return out;
    const re = /^\t(?:\["((?:[^"\\]|\\.)+)"\]|\['([^']+)'\]|([A-Za-z_]\w*))\s*=\s*\{/gm;
    const starts = [];
    let m;
    while ((m = re.exec(text))) starts.push([m.index, m[1] || m[2] || m[3]]);
    starts.forEach(([i, name], k) => {
      const part = text.slice(i, k + 1 < starts.length ? starts[k + 1][0] : text.length);
      const slot = /\n\t\tSlot\s*=\s*"([^"]+)"/.exec(part);
      if (slot) out[name] = slot[1];
    });
    return out;
  }

  // Category from the mod's internal path, Type, and (for weapon augments) the weapon's slot.
  function modCategory(m, frameSet, slots) {
    const p = String(m.InternalName || '');
    const t = String(m.Type || '');
    if (/\/Randomized\//.test(p)) return 'Riven';
    if (/\/PvPMods\//.test(p)) return 'PvP';
    if (/^\/Lotus\/Weapons\/.*MeleeTrees/i.test(p)) return 'Stance';
    if (/\/Types\/Friendly\/|\/Upgrades\/Mods\/(Sentinel|Pets)\//.test(p)) return 'Companion';
    if (/^\/Lotus\/Weapons\//.test(p) && MELEE_CLASSES.includes(t)) return 'Stance';
    if (m.IsAbilityAugment === true && /^\/Lotus\/Powersuits\//.test(p)) return 'Warframe';
    if (frameSet.has(t)) return 'Warframe';
    if (TYPE_CATEGORY[t]) return TYPE_CATEGORY[t];
    if (/^Railjack/.test(t)) return 'Railjack';
    const slot = slots[t] || slots[t.split('/')[0]];
    if (slot && SLOT_CATEGORY[slot]) return SLOT_CATEGORY[slot];
    if (/\/Upgrades\/Mods\/(Rifle|Shotgun|Bows?)\//.test(p)) return 'Primary';
    if (/\/Upgrades\/Mods\/Pistol\//.test(p)) return 'Secondary';
    if (/\/Upgrades\/Mods\/Melee\//.test(p)) return 'Melee';
    if (/^\/Lotus\/Types\//.test(p)) return 'Companion';
    if (/^\/Lotus\/Weapons\//.test(p)) return 'Stance';
    return 'Other';
  }

  /* ---------- Data model ---------- */
  function buildData(raw) {
    const entries = (key, table) => Object.values((parseLua(raw[key]) || {})[table] || {}).filter((x) => x && x.Name);
    const frames = [];
    const frameSet = new Set();
    for (const w of entries('warframes', 'Warframes')) {
      if (w._IgnoreEntry) continue;
      frames.push({ name: w.Name, abilities: Array.isArray(w.Abilities) ? w.Abilities.filter((x) => typeof x === 'string') : [], image: w.Portrait || w.Image || '' });
      frameSet.add(w.Name);
      frameSet.add(w.Name.replace(/ Prime$/, ''));
    }
    const slots = Object.assign({}, ...['wPrimary', 'wSecondary', 'wMelee', 'wArchwing', 'wCompanion'].map((k) => weaponSlots(raw[k])));
    const mods = entries('mods', 'Mods').filter((m) => !m._IgnoreEntry && m.Image && m.Type !== 'Mod').map((m) => {
      const cat = modCategory(m, frameSet, slots);
      return {
        cat, name: m.Name, image: m.Image, icon: m.Icon || '', polarity: m.Polarity || '', rarity: m.Rarity || '', type: m.Type, desc: cleanDesc(m.Description),
        aura: cat === 'Aura', exilus: m.IsExilus === true, augment: m.IsAbilityAugment === true, waug: m.IsWeaponAugment === true, pvp: cat === 'PvP',
        // companion postures go in the aura slot, like stances
        posture: cat === 'Companion' && (/\/Stances?\//i.test(String(m.InternalName || '')) || /\bPosture$/i.test(m.Name)),
      };
    });
    const arcanes = entries('arcanes', 'Arcanes').filter((a) => !a._IgnoreEntry)
      .map((a) => ({ name: a.Name, cat: arcaneCategory(a.Type), type: a.Type || '', image: a.Image || '', icon: a.Icon || '', rarity: a.Rarity || '', desc: cleanDesc(a.Description) }));
    const abilities = entries('abilities', 'Ability').filter((a) => frameSet.has(a.Powersuit) || a.Powersuit === 'Helminth').map((a) => ({
      name: a.Name, icon: a.Icon || '', frame: a.Powersuit, key: typeof a.Key === 'number' ? a.Key : null,
      subsumable: a.Subsumable === true || a.Powersuit === 'Helminth', desc: cleanDesc(a.Description),
    }));
    const byName = (x, y) => x.name.localeCompare(y.name);
    return {
      version: DATA_VERSION,
      mods: mods.sort(byName),
      arcanes: arcanes.sort(byName),
      abilities: abilities.sort((x, y) => x.frame.localeCompare(y.frame) || (x.key || 9) - (y.key || 9)),
      frames: frames.sort(byName),
      shards: parseShards(raw.shards),
    };
  }


  function indexData(d) {
    const map = (arr) => new Map(arr.slice().reverse().map((x) => [x.name.toLowerCase(), x])); // the first one of a name wins
    return { data: d, mods: map(d.mods), arcanes: map(d.arcanes), abilities: map(d.abilities), frames: map(d.frames) };
  }
  const find = (map, name) => (map && name ? map.get(String(name).toLowerCase()) || null : null);

  /* ---------- Build (code block contents) ---------- */
  const SIZES = { arcanes: 2, mods: 8, abilities: 4, shards: 5 };
  const STATS = [
    ['health', 'Health'], ['shield', 'Shield'], ['armor', 'Armor'], ['energy', 'Energy'], ['sprint', 'Sprint Speed'],
    ['strength', 'Ability Strength'], ['duration', 'Ability Duration'], ['efficiency', 'Ability Efficiency'], ['range', 'Ability Range'],
  ];
  const STAT_KEYS = STATS.map(([k]) => k);
  const PANES = [['build', 'Build'], ['stats', 'Stats & Notes']];
  // Grid sections that can be hidden. Height = height in cqw of the group, gap = space below it.
  const SECTIONS = [
    ['top', 'Aura, Exilus & Arcanes'],
    ['mods', 'Mods'],
    ['abilities', 'Abilities'],
    ['shards', 'Archon Shards'],
  ];
  const SECTION_KEYS = SECTIONS.map(([k]) => k);
  const SECTION_SIZE = {
    top: ['var(--wfb-row) + 2 * var(--wfb-lw)', '2.63cqw'],
    mods: ['2 * var(--wfb-row) + 3 * var(--wfb-lw)', '3.46cqw'],
    abilities: ['17.24cqw', '2.63cqw'],
    shards: ['15.39cqw', '0cqw'],
  };
  const LISTS = ['arcanes', 'mods', 'abilities', 'shards'];
  function normalizeBuild(o) {
    o = o && typeof o === 'object' ? o : {};
    const stats = {};
    const so = o.stats && typeof o.stats === 'object' ? o.stats : {};
    for (const k of STAT_KEYS) { const v = str(so[k]); if (v) stats[k] = v; }
    const hidden = list(o.hidden).map((x) => String(x).trim().toLowerCase());
    const b = { title: str(o.title), hidden: SECTION_KEYS.filter((k) => hidden.includes(k)) };
    for (const k of ['subtitle', 'warframe', 'aura', 'exilus']) b[k] = str(o[k]);
    for (const k of LISTS) b[k] = Array.from({ length: SIZES[k] }, (_, i) => str(list(o[k])[i]));
    return Object.assign(b, { stats, notes: notesIn(o.notes) });
  }
  function serializeBuild(b) {
    const L = [];
    for (const k of ['title', 'subtitle', 'warframe', 'aura', 'exilus']) kv(L, '', k, q(b[k]));
    for (const k of LISTS) {
      L.push(`${k}:`);
      for (const v of b[k]) L.push(`  - ${q(v)}`.trimEnd());
    }
    if (b.hidden && b.hidden.length) L.push('hidden:', ...b.hidden.map((k) => `  - ${k}`));
    const stats = STAT_KEYS.filter((k) => b.stats && b.stats[k]);
    if (stats.length) L.push('stats:', ...stats.map((k) => `  ${k}: ${q(b.stats[k])}`));
    notesOut(L, b.notes);
    return L.join('\n');
  }
  function toggleSection(build, key) {
    const b = clone(build);
    b.hidden = SECTION_KEYS.filter((k) => (k === key) !== b.hidden.includes(k));
    return b;
  }
  // Height of the visible build table, as a CSS calc() (used by the Stats & Notes pane).
  function buildHeight(build) {
    const shown = SECTION_KEYS.filter((k) => !(build.hidden || []).includes(k));
    if (!shown.length) return '0px';
    const parts = shown.map((k, i) => (i < shown.length - 1 ? `${SECTION_SIZE[k][0]} + ${SECTION_SIZE[k][1]}` : SECTION_SIZE[k][0]));
    return `calc(${parts.join(' + ')})`;
  }
  function applyFields(build, f) {
    const b = clone(build);
    b.title = f.title || null;
    b.subtitle = f.subtitle || null;
    b.stats = {};
    for (const k of STAT_KEYS) if (f.stats && f.stats[k]) b.stats[k] = f.stats[k];
    b.notes = f.notes || null;
    return b;
  }
  function applyChoice(build, ref, value) {
    const b = clone(build);
    if (ref.i == null) b[ref.slot] = value;
    else b[ref.slot][ref.i] = value;
    if (ref.slot === 'abilities' && b.abilities.every((x) => !x)) b.warframe = null;
    return b;
  }

  // The build's Warframe: `warframe:` when it owns one of the abilities, else the frame
  // that owns most abilities in the build (an ability in its own slot breaks ties).
  const ownsAbility = (frame, name) => frame.abilities.some((x) => x.toLowerCase() === String(name).toLowerCase());
  function buildFrame(build, idx) {
    if (!idx) return null;
    const named = find(idx.frames, build.warframe);
    if (named && build.abilities.some((n) => n && ownsAbility(named, n))) return named;
    const score = new Map();
    build.abilities.forEach((n, i) => {
      const a = find(idx.abilities, n);
      if (!a || a.frame === 'Helminth') return;
      score.set(a.frame, (score.get(a.frame) || 0) + 10 + (a.key === i + 1 ? 1 : 0));
    });
    let best = null;
    let top = 0;
    for (const [frame, v] of score) if (v > top) { top = v; best = frame; }
    return find(idx.frames, best) || named;
  }

  const RARITY_ORDER = { common: 0, uncommon: 1, rare: 2, legendary: 3 };
  const rarityRank = (x) => RARITY_ORDER[String(x.rarity || '').toLowerCase()] ?? 4;
  const byRarityThenName = (x, y) => rarityRank(x) - rarityRank(y) || x.name.localeCompare(y.name);

  /* ---------- Picker choices ---------- */
  const modTypeNote = (m) => {
    if (m.augment || m.waug) return `${m.type} augment`;
    if (m.cat === 'Stance') return `${m.type} stance`;
    if (m.cat === 'Companion' && m.type !== 'Companion') return m.type;
    if (m.cat === 'Primary' && /^(Shotgun|Sniper|Bow)$/.test(m.type)) return m.type;
    return '';
  };
  const catRank = (x) => { const i = MOD_CATEGORIES.indexOf(x.cat); return i < 0 ? MOD_CATEGORIES.length : i; };
  const dots = (parts) => parts.filter(Boolean).join(' · ');
  const modChoice = (m) => ({ cat: m.cat, value: m.name, title: m.name, sub: dots([m.rarity, modTypeNote(m), m.polarity, m.exilus ? 'Exilus' : '']), image: m.icon || m.image });
  function choicesFor(ref, build, idx) {
    const d = idx.data;
    const mods = d.mods.slice().sort((x, y) => catRank(x) - catRank(y) || byRarityThenName(x, y));
    switch (ref.slot) {
      case 'aura': return mods.filter((m) => m.aura || m.cat === 'Stance' || m.posture).map(modChoice);
      case 'exilus': return mods.filter((m) => m.exilus).map(modChoice);
      case 'mods': return mods.filter((m) => !m.aura).map(modChoice);
      case 'arcanes': {
        const rank = (a) => { const i = ARCANE_CATEGORIES.indexOf(a.cat); return i < 0 ? ARCANE_CATEGORIES.length - 1 : i; };
        return d.arcanes.slice().sort((x, y) => rank(x) - rank(y) || byRarityThenName(x, y))
          .map((a) => ({ cat: a.cat, value: a.name, title: a.name, sub: dots([a.rarity, a.type && a.type !== a.cat ? a.type : '']), image: a.icon || a.image }));
      }
      case 'abilities': {
        const frame = buildFrame(build, idx);
        const own = frame ? frame.abilities.map((x) => x.toLowerCase()) : [];
        const rank = (a) => (own[ref.i] === a.name.toLowerCase() ? 0 : own.includes(a.name.toLowerCase()) ? 1 : a.subsumable ? 2 : 3);
        return d.abilities.slice().sort((x, y) => rank(x) - rank(y)).map((a) => ({
          value: a.name, title: a.name, sub: dots([a.frame, a.key ? `Ability ${a.key}` : '', a.subsumable && a.frame !== 'Helminth' ? 'Helminth' : '']), image: a.icon, mono: true,
        }));
      }
      case 'shards': return d.shards.flatMap((s) => [false, true].map((tau) => ({
        value: shardString(s.color, s.buff, tau), title: shardText(s.buff, tau), sub: `${tau ? 'Tauforged ' : ''}${SHARD_NAMES[s.color]} · ${s.color}`, image: shardImage(s.color, tau),
      })));
      default: return [];
    }
  }
  // Category buttons for the mod pickers: [[category, count], ...] in MOD_CATEGORIES order.
  function pickerCategories(ref, items) {
    if (!['mods', 'exilus', 'aura', 'arcanes'].includes(ref.slot)) return null;
    const order = ref.slot === 'arcanes' ? ARCANE_CATEGORIES : MOD_CATEGORIES;
    const count = new Map();
    for (const it of items) if (it.cat) count.set(it.cat, (count.get(it.cat) || 0) + 1);
    const list = order.filter((c) => count.has(c)).map((c) => [c, count.get(c)]);
    for (const [c, n] of count) if (!order.includes(c)) list.push([c, n]);
    return { list, initial: 'All' };
  }
  const PLACEHOLDERS = { aura: 'Aura, stance or posture mod…', exilus: 'Exilus mod…', mods: 'Mod…', arcanes: 'Arcane…', abilities: 'Ability…', shards: 'Archon Shard buff…' };
  const placeholderFor = (ref) => PLACEHOLDERS[ref.slot] || 'Search…';

  /* ---------- Rendering ---------- */
  // Image source: the plugin sets a resolver (local copy or download); else the wiki URL.
  let resolveImage = null;
  const setImageResolver = (fn) => { resolveImage = fn; };
  function pic(file, cls, parent, alt) {
    const e = Object.assign(h('img', cls, parent), { alt: alt || '', draggable: false, decoding: 'async', referrerPolicy: 'no-referrer' });
    e.addEventListener('error', () => e.classList.add('wfb-broken'));
    if (!resolveImage) { e.src = imageUrl(file); return e; }
    const fail = () => e.dispatchEvent(new Event('error'));
    resolveImage(file, 'full').then((url) => { if (url) e.src = url; else fail(); }, fail);
    return e;
  }

  // Every image the plugin can show: file -> Set of kinds ('full' for the table, 'thumb' for pickers).
  function imageFiles(d) {
    const out = new Map();
    const add = (file, kind) => { if (file) (out.get(file) || out.set(file, new Set()).get(file)).add(kind); };
    for (const m of d.mods || []) { add(m.image, 'full'); add(m.icon || m.image, 'thumb'); }
    for (const a of d.arcanes || []) { add(a.image, 'full'); add(a.icon || a.image, 'thumb'); }
    for (const a of d.abilities || []) { add(a.icon, 'full'); add(a.icon, 'thumb'); }
    for (const color of SHARD_COLORS) for (const tau of [false, true]) { add(shardImage(color, tau), 'full'); add(shardImage(color, tau), 'thumb'); }
    for (const f of Object.values(EMPTY_ICONS)) add(f, 'full');
    return out;
  }

  // opts: onPick(ref), onClear(ref), status. ref = { slot, i }.
  function renderBuild(root, build, idx, opts) {
    clear(root);
    root.classList.add('wfb');
    const cell = (parent, ref, kind, filled) => {
      const c = h('div', `wfb-cell wfb-${kind} ${filled ? 'is-filled' : 'is-empty'}`, parent);
      c.tabIndex = 0;
      c.setAttribute('role', 'button');
      c.addEventListener('click', () => opts.onPick(ref));
      c.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); opts.onPick(ref); }
        if ((e.key === 'Delete' || e.key === 'Backspace') && filled) { e.preventDefault(); opts.onClear(ref); }
      });
      if (filled) {
        const x = Object.assign(h('button', 'wfb-clear', c, '×'), { type: 'button', title: 'Clear slot' });
        x.addEventListener('click', (e) => { e.stopPropagation(); opts.onClear(ref); });
      }
      return c;
    };
    // Empty slots show the slot icon (text label if the icon does not load). ABILITY stays text.
    const emptyLabel = (c, label) => {
      const icon = EMPTY_ICONS[label];
      if (!icon) return h('div', 'wfb-empty-label', c, label);
      const name = label[0] + label.slice(1).toLowerCase();
      c.title = name;
      c.setAttribute('aria-label', name);
      const e = pic(icon, `wfb-empty-slot-icon wfb-empty-${label.toLowerCase()}${label === 'SHARD' ? '' : ' wfb-mono'}`, c, name);
      e.addEventListener('error', () => { if (e.parentNode) e.replaceWith(h('div', 'wfb-empty-label', null, label)); });
      return e;
    };
    const missing = (c, name) => {
      const m = h('div', 'wfb-missing', c);
      h('div', 'wfb-name', m, name);
      h('div', idx ? 'wfb-sub wfb-warn' : 'wfb-sub', m, idx ? 'Not found in wiki data' : 'Loading wiki data…');
      c.title = name;
    };

    const frame = buildFrame(build, idx);
    const modCell = (parent, ref, name, kind, label) => {
      const c = cell(parent, ref, kind, !!name);
      if (!name) {
        if (label) emptyLabel(c, label);
        else h('div', 'wfb-empty-icon', c).innerHTML = EMPTY_MOD_ICON;
        return;
      }
      const mod = find(idx && idx.mods, name);
      if (!mod) return missing(c, name);
      const body = h('div', 'wfb-body', c);
      pic(mod.image, 'wfb-card', body, mod.name);
      c.title = `${mod.name}\n${mod.desc}`;
    };
    const arcaneCell = (parent, ref, name) => {
      const c = cell(parent, ref, 'arcane', !!name);
      if (!name) return emptyLabel(c, 'ARCANE');
      const a = find(idx && idx.arcanes, name);
      if (!a) return missing(c, name);
      const body = h('div', 'wfb-body wfb-arcane-body', c);
      pic(a.image, 'wfb-arcane-img', body, a.name);
      h('div', 'wfb-arcane-name', body, a.name);
      h('div', 'wfb-arcane-desc', body, a.desc);
      c.title = `${a.name} (${a.rarity})\n${a.desc}`;
    };
    const abilityCell = (parent, ref, name) => {
      const c = cell(parent, ref, 'ability', !!name);
      if (!name) return emptyLabel(c, 'ABILITY');
      const a = find(idx && idx.abilities, name);
      if (!a) return missing(c, name);
      const body = h('div', 'wfb-body wfb-ability-body', c);
      pic(a.icon, 'wfb-ability-icon wfb-mono', body, a.name);
      h('div', 'wfb-ability-name', body, a.name);
      const own = a.frame !== 'Helminth' && (!frame || ownsAbility(frame, a.name));
      const key = a.key || ref.i + 1;
      h('div', 'wfb-ability-sub', body, own ? `${ORDINALS[key - 1] || `${key}th`} Ability` : 'Helminth');
      c.title = `${a.name} (${a.frame})\n${a.desc}`;
    };
    const shardCell = (parent, ref, str) => {
      const c = cell(parent, ref, 'shard', !!str);
      if (!str) return emptyLabel(c, 'SHARD');
      const s = parseShard(str);
      if (!s) return missing(c, str);
      c.classList.add(`wfb-shard-${s.color.toLowerCase()}`);
      pic(shardImage(s.color, s.tau), 'wfb-shard-img', c, `${s.color} Archon Shard`);
      h('div', 'wfb-shard-head', c, `${s.tau ? 'Tauforged ' : ''}${SHARD_NAMES[s.color]}`);
      const body = h('div', 'wfb-shard-body', c);
      h('div', `wfb-shard-text ${shardSizeClass(s.text)}`, body, s.text);
      c.title = `${s.tau ? 'Tauforged ' : ''}${s.color} Archon Shard\n${s.text}`;
    };

    const hidden = build.hidden || [];
    const groups = [];
    const group = (key, fill) => {
      if (hidden.includes(key)) return;
      groups.push(h('div', `wfb-group wfb-${key}`, root));
      fill(groups[groups.length - 1]);
    };
    group('top', (g) => {
      modCell(g, { slot: 'aura' }, build.aura, 'aura', 'AURA');
      modCell(g, { slot: 'exilus' }, build.exilus, 'exilus', 'EXILUS');
      build.arcanes.forEach((v, i) => arcaneCell(g, { slot: 'arcanes', i }, v));
    });
    group('mods', (g) => build.mods.forEach((v, i) => modCell(g, { slot: 'mods', i }, v, 'mod')));
    group('abilities', (g) => build.abilities.forEach((v, i) => abilityCell(g, { slot: 'abilities', i }, v)));
    group('shards', (g) => build.shards.forEach((v, i) => shardCell(g, { slot: 'shards', i }, v)));
    if (groups.length) groups[groups.length - 1].classList.add('is-last');
    else h('div', 'wfb-all-hidden', root, 'All sections are hidden. Use the ⋯ button to show them.');

    if (opts.status) h('div', 'wfb-status', root, opts.status);
  }

  /* ---------- Frame: title, subtitle, pane buttons, panes ---------- */
  function renderFrame(root, build, idx, opts) {
    clear(root);
    const frame = h('div', 'wfb-frame', root);
    const inner = h('div', 'wfb-frame-inner', frame);
    const fields = [];
    const field = (parent, cls, value, placeholder) => {
      const e = ctl('input', `${cls} wfb-field`, parent, { type: 'text', value: value || '', placeholder, spellcheck: false });
      e.dataset.saved = e.value;
      e.addEventListener('keydown', (ev) => {
        if (!ev.ctrlKey && !ev.metaKey) ev.stopPropagation();
        if (ev.key === 'Enter') { ev.preventDefault(); e.blur(); }
        if (ev.key === 'Escape') { ev.preventDefault(); e.value = e.dataset.saved; e.blur(); }
      });
      fields.push(e);
      return e;
    };

    const head = h('div', 'wfb-frame-head', inner);
    const titles = h('div', 'wfb-titles', head);
    const title = field(titles, 'wfb-title', build.title, 'Build title');
    const subtitle = field(titles, 'wfb-subtitle', build.subtitle, 'Subtitle');
    const tools = h('div', 'wfb-head-tools', head);
    const tabs = h('div', 'wfb-tabs', tools);
    tabs.setAttribute('role', 'tablist');
    const panes = h('div', 'wfb-panes', inner);
    const paneEls = {};
    const tabEls = {};
    const show = (key, notify) => {
      for (const [k] of PANES) {
        paneEls[k].hidden = k !== key;
        tabEls[k].classList.toggle('is-active', k === key);
        tabEls[k].setAttribute('aria-selected', String(k === key));
      }
      if (notify) opts.onPane(key);
    };
    for (const [key, label] of PANES) {
      tabEls[key] = Object.assign(h('button', 'wfb-tab', tabs, label), { type: 'button' });
      tabEls[key].setAttribute('role', 'tab');
      tabEls[key].addEventListener('click', () => show(key, true));
      paneEls[key] = h('div', `wfb-pane wfb-pane-${key}`, panes);
    }
    const more = ctl('button', 'wfb-more', tools, { type: 'button' }, null, 'Show or hide sections');
    opts.icon(more, 'more-horizontal');
    more.addEventListener('click', (ev) => opts.onSectionsMenu(ev));

    renderBuild(h('div', '', paneEls.build), build, idx, opts);

    // Stats & Notes
    const st = h('div', 'wfb-stats', paneEls.stats);
    st.style.minHeight = buildHeight(build);
    const statInputs = {};
    [STATS.slice(0, 5), STATS.slice(5)].forEach((group, gi) => {
      const row = h('div', `wfb-group wfb-stat-row wfb-stat-row-${gi + 1}`, st);
      for (const [key, label] of group) {
        const c = h('label', 'wfb-cell wfb-stat', row);
        h('div', 'wfb-stat-label', c, label);
        statInputs[key] = field(c, 'wfb-stat-value', build.stats[key], '–');
      }
    });
    const notesCell = h('div', 'wfb-cell wfb-notes', h('div', 'wfb-group wfb-notes-group', st));
    h('div', 'wfb-stat-label', notesCell, 'Notes');
    const notesBody = h('div', 'wfb-notes-body', notesCell);
    let notes = build.notes || '';
    let editor = null;
    const showNotes = () => {
      editor = null;
      clear(notesBody);
      notesBody.classList.remove('is-editing');
      if (notes) opts.renderMarkdown(notes, notesBody);
      else h('div', 'wfb-notes-empty', notesBody, 'Click to add notes.');
    };
    notesBody.addEventListener('click', (ev) => {
      if (editor || ev.target.closest('a, input, button, .internal-link, .external-link')) return;
      clear(notesBody);
      notesBody.classList.add('is-editing');
      editor = ctl('textarea', 'wfb-notes-input', notesBody, { value: notes, placeholder: 'Notes (Markdown)' });
      editor.addEventListener('keydown', (e) => {
        if (!e.ctrlKey && !e.metaKey) e.stopPropagation();
        if (e.key === 'Escape') { e.preventDefault(); editor.value = notes; editor.blur(); }
        if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); editor.blur(); }
      });
      editor.addEventListener('blur', () => {
        notes = editor.value.replace(/\s+$/, '');
        setTimeout(showNotes, 0); // after focusout reaches the frame
      });
      editor.focus();
    });
    showNotes();

    // Save when focus leaves the frame, or on Enter.
    const values = () => {
      const stats = {};
      for (const k of STAT_KEYS) { const v = statInputs[k].value.trim(); if (v) stats[k] = v; }
      return { title: title.value.trim() || null, subtitle: subtitle.value.trim() || null, stats, notes: (editor ? editor.value.replace(/\s+$/, '') : notes) || null };
    };
    let saved = JSON.stringify(values());
    const commit = () => {
      const v = values();
      const j = JSON.stringify(v);
      if (j === saved) return;
      saved = j;
      fields.forEach((e) => { e.dataset.saved = e.value; });
      opts.onFields(v);
    };
    frame.addEventListener('focusout', (ev) => { if (!ev.relatedTarget || !frame.contains(ev.relatedTarget)) commit(); });
    frame.addEventListener('focusin', opts.onFocus);
    show(PANES.some(([k]) => k === opts.pane) ? opts.pane : 'build', false);
    return { commit };
  }

  return {
    WIKI, SOURCES, DATA_VERSION, imageUrl, buildData, indexData, setImageResolver, imageFiles, SECTIONS, toggleSection,
    normalizeBuild, serializeBuild, applyChoice, applyFields, choicesFor, pickerCategories, placeholderFor, renderFrame,
  };
})();

/* ---------- Warframe Build Grid part: Obsidian side ---------- */
const WFB_DEFAULTS = { maxAgeDays: 7 };
const CACHE_FILE = 'wiki-cache.json';

// Offline images: IndexedDB in Obsidian's app storage (not in the vault).
const IMG_DB = 'warframe-build-grid';
const IMG_STORE = 'images';
const IMG_MAX = { full: 512, thumb: 96 }; // longest side in px
const MIME = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', svg: 'image/svg+xml' };

// Save again as WebP (smaller); keep the original when that is not smaller or not possible.
async function recodeImage(buf, type, maxSide) {
  const original = new Blob([buf], { type });
  if (!/^image\/(png|jpeg|webp)$/.test(type) || typeof createImageBitmap !== 'function') return original;
  try {
    const bmp = await createImageBitmap(original);
    const scale = Math.min(1, maxSide / Math.max(bmp.width, bmp.height));
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(bmp.width * scale));
    canvas.height = Math.max(1, Math.round(bmp.height * scale));
    canvas.getContext('2d').drawImage(bmp, 0, 0, canvas.width, canvas.height);
    if (bmp.close) bmp.close();
    const out = await new Promise((r) => canvas.toBlob(r, 'image/webp', 0.88));
    return out && out.type === 'image/webp' && out.size < original.size ? out : original;
  } catch (e) {
    return original;
  }
}

class ImageStore {
  constructor() {
    // urls: key -> object URL (this session); jobs: key -> pending Promise<url>; queue: downloads that wait.
    Object.assign(this, { urls: new Map(), jobs: new Map(), queue: [], active: 0, maxActive: 6, dbPromise: null, busy: false });
  }
  db() {
    return this.dbPromise || (this.dbPromise = new Promise((resolve, reject) => {
      const req = indexedDB.open(IMG_DB, 1);
      req.onupgradeneeded = () => req.result.createObjectStore(IMG_STORE);
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    }));
  }
  async request(mode, fn) {
    const db = await this.db();
    return new Promise((resolve, reject) => {
      const tx = db.transaction(IMG_STORE, mode);
      const req = fn(tx.objectStore(IMG_STORE));
      tx.oncomplete = () => resolve(req ? req.result : undefined);
      tx.onerror = tx.onabort = () => reject(tx.error);
    });
  }
  get(key) { return this.request('readonly', (st) => st.get(key)).catch(() => null); }
  put(key, blob) { return this.request('readwrite', (st) => st.put(blob, key)).catch(() => undefined); }
  keys() { return this.request('readonly', (st) => st.getAllKeys()).catch(() => []); }
  count() { return this.request('readonly', (st) => st.count()).catch(() => 0); }
  async clear() {
    await this.request('readwrite', (st) => st.clear()).catch(() => undefined);
    this.revokeAll();
  }
  revokeAll() {
    for (const u of this.urls.values()) URL.revokeObjectURL(u);
    this.urls.clear();
  }
  limit(fn) {
    return new Promise((resolve) => {
      const run = async () => {
        this.active++;
        try { resolve(await fn()); } catch (e) { resolve(null); } finally {
          this.active--;
          const next = this.queue.shift();
          if (next) next();
        }
      };
      if (this.active < this.maxActive) run();
      else this.queue.push(run);
    });
  }
  // Download one wiki file once and store it in each kind. Returns { kind: Blob } or null.
  fetchAndStore(file, kinds) {
    return this.limit(async () => {
      if (typeof navigator !== 'undefined' && navigator.onLine === false) return null;
      const res = await requestUrl({ url: WFB.imageUrl(file), throw: false });
      if (!res || res.status !== 200 || !res.arrayBuffer) return null;
      const header = res.headers ? res.headers['content-type'] || res.headers['Content-Type'] : '';
      const type = (header || '').split(';')[0].trim() || MIME[String(file).split('.').pop().toLowerCase()] || 'application/octet-stream';
      const out = {};
      for (const kind of kinds) {
        out[kind] = await recodeImage(res.arrayBuffer, type, IMG_MAX[kind] || 512);
        await this.put(`${kind}:${file}`, out[kind]);
      }
      return out;
    });
  }
  // Object URL for a file: local copy first, else download it (and keep it). null when not available.
  url(file, kind = 'full') {
    if (!file) return Promise.resolve(null);
    const key = `${kind}:${file}`;
    if (this.urls.has(key)) return Promise.resolve(this.urls.get(key));
    if (this.jobs.has(key)) return this.jobs.get(key);
    const job = (async () => {
      const blob = (await this.get(key)) || ((await this.fetchAndStore(file, [kind])) || {})[kind];
      if (!blob) return null;
      const u = URL.createObjectURL(blob);
      this.urls.set(key, u);
      return u;
    })().finally(() => this.jobs.delete(key));
    this.jobs.set(key, job);
    return job;
  }
  // Store every image of the current wiki data. Skips images that are already stored.
  async downloadAll(data, onProgress) {
    const have = new Set(await this.keys());
    const todo = [];
    for (const [file, kinds] of WFB.imageFiles(data)) {
      const need = [...kinds].filter((k) => !have.has(`${k}:${file}`));
      if (need.length) todo.push([file, need]);
    }
    let done = 0;
    let failed = 0;
    onProgress(0, todo.length, 0);
    await Promise.all(todo.map(([file, kinds]) => this.fetchAndStore(file, kinds).then((ok) => {
      if (!ok) failed++;
      onProgress(++done, todo.length, failed);
    })));
    return { total: todo.length, failed };
  }
}

class PickModal extends FuzzySuggestModal {
  // cats: { list: [[category, count]], initial } adds category buttons and group headers.
  constructor(app, items, placeholder, onPick, cats, images) {
    super(app);
    Object.assign(this, { images, observer: null, allItems: items, onPick, cats, category: cats ? cats.initial : 'All', limit: 2000, query: '', lastCat: null });
    this.setPlaceholder(placeholder);
    this.modalEl.addClass('wfb-modal');
  }
  onOpen() {
    super.onOpen();
    if (typeof IntersectionObserver === 'function') {
      this.observer = new IntersectionObserver((entries) => {
        for (const en of entries) {
          if (!en.isIntersecting) continue;
          this.observer.unobserve(en.target);
          this.loadThumb(en.target);
        }
      }, { root: this.resultContainerEl, rootMargin: '300px 0px' });
    }
    if (!this.cats) return;
    const bar = h('div', 'wfb-chips');
    this.resultContainerEl.before(bar);
    const chips = [];
    const add = (name, count) => {
      const b = Object.assign(h('button', 'wfb-chip', bar, name), { type: 'button' });
      h('span', 'wfb-chip-count', b, String(count));
      b.classList.toggle('is-active', name === this.category);
      b.addEventListener('mousedown', (e) => e.preventDefault()); // keep focus in the search field
      b.addEventListener('click', () => {
        this.category = name;
        chips.forEach((c) => c.classList.toggle('is-active', c.dataset.cat === name));
        this.inputEl.dispatchEvent(new Event('input'));
        this.inputEl.focus();
      });
      b.dataset.cat = name;
      chips.push(b);
    };
    add('All', this.allItems.filter((i) => i.cat).length);
    for (const [name, count] of this.cats.list) add(name, count);
  }
  onClose() {
    if (this.observer) this.observer.disconnect();
    this.observer = null;
    if (super.onClose) super.onClose();
  }
  loadThumb(img) {
    if (img.dataset.file) this.images.url(img.dataset.file, 'thumb').then((u) => { if (u) img.src = u; else img.classList.add('is-missing'); });
  }
  getItems() {
    if (!this.cats || this.category === 'All') return this.allItems;
    return this.allItems.filter((i) => i.value === null || i.cat === this.category);
  }
  getItemText(item) { return `${item.title} ${item.sub || ''}`; }
  getSuggestions(query) {
    this.query = query || '';
    this.lastCat = null;
    return super.getSuggestions(query);
  }
  renderSuggestion(match, el) {
    const item = match.item;
    const browsingAll = this.cats && this.category === 'All';
    if (browsingAll && !this.query.trim() && item.cat && item.cat !== this.lastCat) el.before(h('div', 'wfb-suggest-group', null, item.cat));
    if (item.cat) this.lastCat = item.cat;
    el.addClass('wfb-suggest');
    if (item.image) {
      const img = Object.assign(el.createEl('img', { cls: item.mono ? 'wfb-suggest-img is-mono' : 'wfb-suggest-img' }), { decoding: 'async', referrerPolicy: 'no-referrer' });
      img.dataset.file = item.image;
      if (this.observer) this.observer.observe(img);
      else this.loadThumb(img);
    } else el.createDiv({ cls: 'wfb-suggest-img is-blank' });
    const t = el.createDiv({ cls: 'wfb-suggest-text' });
    t.createDiv({ cls: 'wfb-suggest-title', text: item.title });
    const sub = browsingAll && this.query.trim() && item.cat ? [item.cat, item.sub].filter(Boolean).join(' · ') : item.sub;
    if (sub) t.createDiv({ cls: 'wfb-suggest-sub', text: sub });
  }
  onChooseItem(item) { this.onPick(item); }
}

class BuildView extends BlockView {
  render() {
    let obj;
    try {
      obj = this.source.trim() ? parseYaml(this.source) : {};
    } catch (e) {
      this.error('wfb-error', `warframe-build: YAML error. ${e.message || e}`);
      return;
    }
    const p = this.plugin;
    this.build = WFB.normalizeBuild(obj);
    this.api = WFB.renderFrame(this.containerEl, this.build, p.idx, {
      onPick: (ref) => this.pick(ref),
      onClear: (ref) => this.save(WFB.applyChoice(this.build, ref, null)),
      status: p.idx ? null : p.loadError ? `Wiki data not available: ${p.loadError}` : 'Loading wiki data…',
      pane: UI.get(this.uiKey()),
      onPane: (key) => UI.set(this.uiKey(), key),
      onFocus: () => this.line(),
      onFields: (f) => this.save(WFB.applyFields(this.build, f)),
      icon,
      onSectionsMenu: (ev) => {
        this.line();
        showMenu(ev, [{ title: 'Sections', label: true }, ...WFB.SECTIONS.map(([key, title]) => ({
          title, checked: !this.build.hidden.includes(key), onClick: () => this.save(WFB.toggleSection(this.build, key)),
        }))]);
      },
      renderMarkdown: (md, el) => this.markdown(md, el),
    });
  }
  pick(ref) {
    const p = this.plugin;
    this.line();
    if (!p.idx) { new Notice('Warframe wiki data is not loaded yet.'); return; }
    let items = WFB.choicesFor(ref, this.build, p.idx);
    const current = ref.i == null ? this.build[ref.slot] : this.build[ref.slot][ref.i];
    const cats = WFB.pickerCategories(ref, items);
    if (current) items = [{ value: null, title: 'Empty slot', sub: `Remove: ${current}` }, ...items];
    new PickModal(p.app, items, WFB.placeholderFor(ref), (item) => this.save(WFB.applyChoice(this.build, ref, item.value)), cats, p.images).open();
  }
  save(build) {
    this.build = build; // later saves from this view start from here
    return this.writeBody(WFB.serializeBuild(build).split('\n'), ['warframe-build']);
  }
}

class WfbSettingTab extends PartSettingTab {
  display() {
    const { containerEl, plugin } = this;
    containerEl.empty();
    new Setting(containerEl)
      .setName('Refresh interval (days)')
      .setDesc('Get new data from wiki.warframe.com when the local copy is older than this.')
      .addText((t) => t.setValue(String(plugin.settings.maxAgeDays)).onChange(async (v) => {
        const n = Number(v);
        if (Number.isFinite(n) && n > 0) { plugin.settings.maxAgeDays = n; await plugin.saveData(plugin.settings); }
      }));
    const c = plugin.cache;
    new Setting(containerEl)
      .setName('Wiki data')
      .setDesc(c ? `Last update: ${new Date(c.fetched).toLocaleString()}. ${c.mods.length} mods, ${c.arcanes.length} arcanes, ${c.abilities.length} abilities, ${c.shards.length} shard buffs.` : 'No data yet.')
      .addButton((b) => b.setButtonText('Refresh now').onClick(async () => { await plugin.refresh(true); this.display(); }));
    const offline = new Setting(containerEl)
      .setName('Offline images')
      .setDesc('Images are kept in Obsidian\'s app storage on this device, not in the vault. Each image you see is kept. "Download all" gets every image (about 3,700 files, about 500 MB download, about 70 MB stored).')
      .addButton((b) => b.setButtonText('Download all').setCta().onClick(() => plugin.downloadImages()))
      .addButton((b) => b.setButtonText('Delete stored images').onClick(async () => {
        await plugin.images.clear();
        new Notice('Stored Warframe images deleted.');
        this.display();
      }));
    plugin.images.count().then((n) => offline.descEl.createDiv({ text: `Stored now: ${n} images.` }));
  }
}

class WarframePart extends Plugin {
  async onload() {
    Object.assign(this, { cache: null, idx: null, loadError: null, images: new ImageStore() });
    this.settings = Object.assign({}, WFB_DEFAULTS, await this.loadData());
    WFB.setImageResolver((file, kind) => this.images.url(file, kind));
    this.registerMarkdownCodeBlockProcessor('warframe-build', (source, el, ctx) => { ctx.addChild(new BuildView(this, el, source, ctx)); });
    this.addCommand({
      id: 'insert-build',
      name: 'Insert build table',
      editorCallback: (editor) => editor.replaceSelection('```warframe-build\n' + WFB.serializeBuild(WFB.normalizeBuild({})) + '\n```\n'),
    });
    this.addCommand({ id: 'refresh-wiki-data', name: 'Refresh wiki data', callback: () => this.refresh(true) });
    this.addCommand({ id: 'download-images', name: 'Download all images for offline use', callback: () => this.downloadImages() });
    this.addSettingTab(new WfbSettingTab(this.app, this));
    this.app.workspace.onLayoutReady(() => this.init());
  }
  onunload() {
    WFB.setImageResolver(null);
    this.images.revokeAll();
  }
  views() { return [...VIEWS].filter((v) => v instanceof BuildView); }
  async downloadImages() {
    if (!this.idx) { new Notice('Warframe wiki data is not loaded yet.'); return; }
    if (this.images.busy) { new Notice('The image download is already running.'); return; }
    this.images.busy = true;
    const notice = new Notice('Warframe images: checking…', 0);
    try {
      const r = await this.images.downloadAll(this.idx.data, (done, total, failed) => {
        if (done % 20 === 0 || done === total) notice.setMessage(`Warframe images: ${done} / ${total}${failed ? ` (${failed} failed)` : ''}`);
      });
      notice.hide();
      if (!r.total) new Notice('All Warframe images are already stored on this device.');
      else new Notice(`Warframe images stored: ${r.total - r.failed} of ${r.total}.${r.failed ? ' Run "Download all" again to retry the failed images.' : ''}`, 8000);
    } catch (e) {
      notice.hide();
      new Notice(`Warframe image download stopped: ${(e && e.message) || e}`);
    } finally {
      this.images.busy = false;
    }
  }
  cachePath() { return `${this.manifest.dir}/${CACHE_FILE}`; }
  async init() {
    try {
      const adapter = this.app.vault.adapter;
      if (await adapter.exists(this.cachePath())) {
        const c = JSON.parse(await adapter.read(this.cachePath()));
        if (c && c.version === WFB.DATA_VERSION && Array.isArray(c.mods)) this.setData(c);
      }
    } catch (e) {
      console.warn('[warframe-build] cache read failed', e);
    }
    const age = this.cache ? Date.now() - this.cache.fetched : Infinity;
    if (age > this.settings.maxAgeDays * 86400000) await this.refresh(false);
  }
  setData(c) {
    Object.assign(this, { cache: c, idx: WFB.indexData(c), loadError: null });
    this.views().forEach((v) => v.render());
  }
  async refresh(manual) {
    if (this.refreshing) return;
    this.refreshing = true;
    const notice = manual ? new Notice('Getting Warframe wiki data…', 0) : null;
    try {
      const keys = Object.keys(WFB.SOURCES);
      const texts = await Promise.all(keys.map((k) => requestUrl({ url: WFB.WIKI + WFB.SOURCES[k] }).then((r) => r.text)));
      const data = WFB.buildData(Object.fromEntries(keys.map((k, i) => [k, texts[i]])));
      if (!data.mods.length || !data.abilities.length) throw new Error('the wiki data has an unexpected format');
      data.fetched = Date.now();
      await this.app.vault.adapter.write(this.cachePath(), JSON.stringify(data));
      this.setData(data);
      if (manual) new Notice(`Warframe wiki data updated: ${data.mods.length} mods, ${data.arcanes.length} arcanes, ${data.abilities.length} abilities.`);
    } catch (e) {
      console.error('[warframe-build] refresh failed', e);
      this.loadError = (e && e.message) || String(e);
      if (!this.idx) this.views().forEach((v) => v.render());
      if (manual) new Notice(`Warframe wiki data update failed: ${this.loadError}`);
    } finally {
      if (notice) notice.hide();
      this.refreshing = false;
    }
  }
}

/* ---------- Sankey Flow part: syntax, calculated amounts, layout (ports of SankeyMATIC), text edits ---------- */
const SK = (() => {
  /* ---------- 1. Constants and small helpers ---------- */
  const IN = 13, OUT = 17, BEFORE = 19, AFTER = 23;
  const SYM_REMAINDER = '*', SYM_MISSING = '?';
  const LANGS = ['sankey', 'sankeymatic'];
  // Plugin defaults. A line in a code block overrides the value for that chart.
  const DEFAULT_SETTINGS = {
    height: 500,            // size h
    maxWidth: 500,          // size w (0 = note width)
    curvature: 0.1,         // flow curvature
    flowColor: '#999999',   // flow color
    nodeColor: '#888888',   // node color
    flowOpacity: 0.45,      // flow opacity
    nodeSpacing: 100,       // node spacing
    labelSize: 10,          // labelname size
    valuePosition: 'after', // labelvalue position
    layoutOrder: 'exact',   // layout order
  };
  // Help panel: [section, [[code or null, text], ...]]
  const HELP = [
    ['Mouse and touch (Edit mode)', [[null, 'Click a flow or a number: change the amount (in the edit panel).'],
      [null, 'Right-click a flow (long press on a phone): amount, color, delete.'], [null, 'Right-click a node: color.']]],
    ['Flows', [['Wages [1500] Budget', 'A flow of 1500 from Wages to Budget.'], ['Budget [*] Savings', 'The amount that is left in Budget.'],
      ['Salary [?] Budget', 'The amount that Budget needs (its outgoing total minus its other incoming flows).'],
      ['Budget [450] Taxes #e15759', 'A flow with its own color.']]],
    ['Nodes', [[':Budget #4e79a7', 'Node color.'], [':Budget #4e79a7 <<', 'Flows into the node get the node color. >> = flows out of the node.'],
      ['-Budget- [100] Food', 'Name between - and - in a flow line: the label of that node is not shown.'],
      ['Gross\\nProfit [100] Tax', '\\n in a name: the label shows on two lines.']]],
    ['Title and notes', [['// title: text', 'Title of the chart (the title field at the top).'], ['// subtitle: text', 'Subtitle of the chart.'],
      ['// note: text', 'Note line. It shows in the Notes view (Markdown).'], ['// text', 'Comment. It is not shown.']]],
    ['Size', [['size h 300', 'Height in pixels.'], ['size w 600', 'Maximum width in pixels.']]],
    ['Layout', [['layout order exact', 'Use the order of the lines. Default: automatic.'],
      ['layout justifyorigins y', 'Put all start nodes in the first column.'], ['layout justifyends y', 'Put all end nodes in the last column.'],
      ['layout reversegraph y', 'Flows go from right to left.'],
      ['layout attachincompletesto leading', 'Where flows attach on a node that is not balanced: leading, trailing or nearest.']]],
    ['Flow look', [['flow curvature 0.5', '0.1 = straight, 0.9 = most curved.'], ['flow opacity 0.45', '0 = not visible, 1 = solid.'],
      ['flow color #999999', 'Default flow color for this chart.']]],
    ['Node look', [['node w 9', 'Node width in pixels.'], ['node h 50', 'Node height, 0 to 100.'],
      ['node spacing 85', 'Space between nodes, 0 to 100.'], ['node color #888888', 'Default node color for this chart.'],
      ['node opacity 1', '0 = not visible, 1 = solid.'], ['node border 2', 'Border width in pixels.']]],
    ['Labels', [['labels hide y', 'Hide all labels.'], ['labelname size 16', 'Text size in pixels.'],
      ['labelname weight 700', 'Bold names. 100 to 700.'], ['labelvalue appears n', 'Hide the numbers. Use right-click to change an amount.'],
      ['labelvalue position after', 'Place of the number: below, above, before or after the name.'],
      ['labels highlight 0', 'Label background, 0 to 1.'],
      ['labelposition autoalign 1', 'Labels of middle nodes: -1 = before, 0 = on the node, 1 = after.'],
      ['labels magnify 130', 'Bigger labels for bigger nodes. 50 to 150, 100 = same size.']]],
    ['Numbers', [["value prefix '$'", 'Text before each number.'], ["value suffix ' kg'", 'Text after each number.'],
      ["value format '.,'", "Number marks: 1.000,5. Others: ',.' ' .' ' ,' 'X.' 'X,' (X = no thousands mark)."],
      ['labelvalue fullprecision n', 'Remove the 0s at the end of decimals.']]],
  ];
  // All SankeyMATIC settings: name -> [type, default, allowed]. Lines with these names are read as settings
  // (so pasted SankeyMATIC files work). Only some of them change the drawing here.
  // notes_position and notes_w ("notes width"): lines of older Sankey Flow versions (no warning for them).
  const SKM_SETTINGS = new Map([
    ['size_w', ['whole', 600, [40]]], ['size_h', ['whole', 600, [40]]],
    ['margin_l', ['contained', 12, [0]]], ['margin_r', ['contained', 12, [0]]], ['margin_t', ['contained', 18, [0]]], ['margin_b', ['contained', 20, [0]]],
    ['bg_color', ['color', '#ffffff', []]], ['bg_transparent', ['yn', false, []]],
    ['node_w', ['contained', 9, [0]]], ['node_h', ['half', 50, [0, 100]]], ['node_spacing', ['half', 85, [0, 100]]], ['node_border', ['contained', 0, [0]]],
    ['node_theme', ['radio', 'none', ['a', 'b', 'c', 'd', 'none']]], ['node_color', ['color', '#888888', []]], ['node_opacity', ['decimal', 1.0, []]],
    ['flow_curvature', ['decimal', 0.5, []]], ['flow_inheritfrom', ['radio', 'none', ['source', 'target', 'outside-in', 'none']]],
    ['flow_color', ['color', '#999999', []]], ['flow_opacity', ['decimal', 0.45, []]],
    ['layout_order', ['radio', 'automatic', ['automatic', 'exact']]], ['layout_justifyorigins', ['yn', false, []]], ['layout_justifyends', ['yn', false, []]],
    ['layout_reversegraph', ['yn', false, []]], ['layout_attachincompletesto', ['radio', 'nearest', ['leading', 'nearest', 'trailing']]],
    ['labels_color', ['color', '#000000', []]], ['labels_hide', ['yn', false, []]], ['labels_highlight', ['decimal', 0.75, []]],
    ['labels_fontface', ['radio', 'sans-serif', ['monospace', 'sans-serif', 'serif']]], ['labels_linespacing', ['decimal', 0.15, []]],
    ['labels_relativesize', ['whole', 100, [50, 150]]], ['labels_magnify', ['whole', 100, [50, 150]]],
    ['labelname_appears', ['yn', true, []]], ['labelname_size', ['half', 16, [6]]], ['labelname_weight', ['whole', 400, [100, 700]]],
    ['labelvalue_appears', ['yn', true, []]], ['labelvalue_fullprecision', ['yn', true, []]],
    ['labelvalue_position', ['radio', 'below', ['above', 'before', 'after', 'below']]], ['labelvalue_weight', ['whole', 400, [100, 700]]],
    ['labelposition_autoalign', ['integer', 0, [-1, 1]]], ['labelposition_scheme', ['radio', 'auto', ['auto', 'per_stage']]],
    ['labelposition_first', ['radio', 'before', ['before', 'after']]], ['labelposition_breakpoint', ['breakpoint', 9999, [2]]],
    ['value_format', ['list', ',.', [',.', '.,', ' .', ' ,', 'X.', 'X,']]], ['value_prefix', ['text', '', []]], ['value_suffix', ['text', '', []]],
    ['themeoffset_a', ['whole', 9, [0, 9]]], ['themeoffset_b', ['whole', 0, [0, 9]]], ['themeoffset_c', ['whole', 0, [0, 7]]], ['themeoffset_d', ['whole', 0, [0, 11]]],
    ['meta_mentionsankeymatic', ['yn', true, []]], ['meta_listimbalances', ['yn', true, []]],
    ['internal_iterations', ['whole', 25, [0, 50]]], ['internal_revealshadows', ['yn', false, []]],
    ['notes_position', ['radio', 'right', ['below', 'left', 'right']]], ['notes_w', ['whole', 0, [0, 10000]]],
  ]);
  const RE = {
    comment: /^(?:'|\/\/)/,
    note: /^\/\/\s*note:\s?(.*)$/i,
    settingsValue: /^((?:\w+\s*){1,2}) (#?[\w.-]+)$/,
    settingsText: /^((?:\w+\s*){1,2}) '(.*)'$/,
    move: /^move (.+) (-?\d(?:.\d+)?), (-?\d(?:.\d+)?)$/,
    nodeLoose: /^:(.+) #([a-f0-9]{0,6})?(\.\d{1,4})?\s*(<<|>>)?\s*(<<|>>)?$/i,
    nodeStrict: /^node\s+([^ .]+)$/i,
    attribute: /^\.([a-z]+)\s+(.+)$/i,
    flow: /^(.+)\[([\d\s.+-]+|\*|\?|)\](.+)$/,
    targetSuffix: /^(.+)\s+(#\S+)$/,
    colorOpacity: /^#([a-f0-9]{3,6})?(\.\d{1,4})?$/i,
    bareColor: /^(?:[a-f0-9]{3}|[a-f0-9]{6})$/i,
    hexColor: /^#(?:[a-f0-9]{3}|[a-f0-9]{6})$/i,
  };
  const isNumeric = (n) => !Number.isNaN(n - parseFloat(n));
  const ep = (n) => Math.round(n * 100) / 100;
  /* eslint-disable no-self-compare */
  const sumBy = (list, fn) => list.reduce((s, x) => { const v = +fn(x); return v === v ? s + v : s; }, 0);
  // Smallest (sign 1) or largest (sign -1) value of fn(x); null and NaN do not count.
  const extremeBy = (sign) => (list, fn) => {
    let m;
    for (const x of list) { const v = fn(x); if (v != null && v === v && (m === undefined || sign * (v - m) < 0)) m = v; }
    return m;
  };
  /* eslint-enable no-self-compare */
  const minBy = extremeBy(1);
  const maxBy = extremeBy(-1);
  // #abc, abc, #aabbcc or aabbcc -> #aabbcc. Other text stays the same.
  function expandHex(c) {
    const m = c && /^#?([a-f0-9]{3}|[a-f0-9]{6})$/i.exec(c);
    return m ? `#${m[1].length === 3 ? m[1].replace(/./g, '$&$&') : m[1]}`.toLowerCase() : c;
  }
  // Same as d3.rgb(c).darker(k) for hex colors. Other colors stay the same.
  function darker(c, k) {
    const hx = expandHex(c);
    if (!/^#[a-f0-9]{6}$/.test(hx || '')) return c;
    const f = Math.pow(0.7, k);
    return `#${[1, 3, 5].map((i) => clamp(Math.round(parseInt(hx.slice(i, i + 2), 16) * f), 0, 255).toString(16).padStart(2, '0')).join('')}`;
  }
  function unquote(s) {
    const t = s.trim();
    const m = /^"(.*)"$/.exec(t) || /^'(.*)'$/.exec(t);
    return m ? m[1].replace(/""/g, '"').replace(/''/g, "'") : t;
  }

  /* ---------- 2. Parser (SankeyMATIC input syntax) ---------- */
  function validateSetting(def, hVal) {
    const [type, , allow] = def;
    switch (type) {
      case 'yn':
        return /^(?:y|yes|n|no)/i.test(hVal) ? [true, /^(?:y|yes)/i.test(hVal)] : [false];
      case 'radio':
      case 'list':
        return allow.includes(hVal) ? [true, hVal] : [false];
      case 'color':
        return RE.hexColor.test(hVal) || RE.bareColor.test(hVal) ? [true, expandHex(hVal)] : [false];
      case 'text':
        return [true, hVal.replace(/''/g, "'")];
      case 'decimal':
        return /^\d(?:.\d+)?$/.test(hVal) && +hVal >= 0 && +hVal <= 1 ? [true, +hVal] : [false];
      default: {
        const re = type === 'half' ? /^\d+(?:\.5)?$/ : type === 'integer' ? /^-?\d+$/ : /^\d+$/;
        if (!re.test(hVal)) return [false];
        const v = Number(hVal);
        if (allow && typeof allow[0] === 'number' && v < allow[0]) return [false];
        if (allow && typeof allow[1] === 'number' && v > allow[1]) return [false];
        return [true, v];
      }
    }
  }
  function parseNodeName(raw) {
    const m = /^-(.*)-$/.exec(raw);
    return m ? { name: m[1], hide: true } : { name: raw, hide: false };
  }
  // Split the target part of a flow line into name, color and opacity.
  function splitTarget(targetPlus) {
    let name = targetPlus.trim();
    let color = null, opacity = null;
    const s = RE.targetSuffix.exec(name);
    if (s) {
      const co = RE.colorOpacity.exec(s[2]);
      if (co) {
        name = s[1].trim();
        if (co[1]) color = expandHex('#' + co[1]);
        if (co[2]) opacity = co[2];
      }
    }
    return { name, color, opacity };
  }
  function parseSource(source) {
    const lines = String(source).split('\n');
    const notes = lines.map((raw) => RE.note.exec(raw.trim())).filter(Boolean).map((m) => m[1]);
    const res = { lines, flows: [], nodes: new Map(), settings: {}, settingLines: new Map(), moves: new Map(), warnings: [], maxDecimals: 0, notes };
    const warn = (i, text) => res.warnings.push({ line: i, text });
    const settingRows = new Set();
    let group = '';
    // Pass 1: settings and moves.
    lines.forEach((raw, i) => {
      const line = raw.trim();
      const mv = RE.move.exec(line);
      if (mv) {
        settingRows.add(i);
        res.moves.set(mv[1], [Number(mv[2]), Number(mv[3])]);
        return;
      }
      const sp = RE.settingsValue.exec(line) || RE.settingsText.exec(line);
      if (!sp) return;
      let origName = sp[1].trim();
      let name = origName.replace(/\s+/g, '_');
      if (name === 'node') return;
      settingRows.add(i);
      ['width', 'height', 'left', 'right', 'top', 'bottom']
        .filter((l) => name.endsWith(l))
        .forEach((l) => { name = name.replace(l, l[0]); });
      if (!SKM_SETTINGS.has(name) && !name.includes('_') && group) {
        name = `${group}_${name}`;
        origName = `${group} ${origName}`;
      }
      group = name.split('_')[0];
      const def = SKM_SETTINGS.get(name);
      if (!def) { warn(i, 'Not a flow, node or setting'); return; }
      const [ok, val] = validateSetting(def, sp[2]);
      if (!ok) { warn(i, `Value not valid for "${origName}"`); return; }
      res.settings[name] = val;
      res.settingLines.set(name, i);
    });
    // Pass 2: nodes, flows, attributes.
    const pendingFlows = [];
    let current = null;
    function setUpNode(rawName, row) {
      const { name, hide } = parseNodeName(rawName);
      const n = res.nodes.get(name);
      if (!n) return res.nodes.set(name, { name, hide, sourceRow: row, color: null, opacity: null, colorLine: null, displayName: null, paint: [] }).get(name);
      if (n.sourceRow > row) n.sourceRow = row;
      n.hide = n.hide || hide;
      return n;
    }
    lines.forEach((raw, i) => {
      if (settingRows.has(i)) return;
      const line = raw.trim();
      if (line === '' || RE.comment.test(line)) return;
      let m = RE.nodeLoose.exec(line);
      if (m) {
        const n = setUpNode(m[1].trim(), i);
        n.color = m[2] ? expandHex('#' + m[2]) : null;
        n.opacity = m[3] || null;
        n.paint = [m[4], m[5]].filter(Boolean);
        n.colorLine = { line: i, kind: 'loose' };
        current = n;
        return;
      }
      m = RE.nodeStrict.exec(line);
      if (m) { current = setUpNode(m[1].trim(), i); return; }
      m = RE.flow.exec(line);
      if (m) {
        current = null;
        const amount = m[2].replace(/\s/g, '');
        if (amount === '') return; // Empty amount: skipped, same as SankeyMATIC.
        const calc = amount === SYM_REMAINDER || amount === SYM_MISSING;
        if (!calc && !isNumeric(amount)) { warn(i, 'The amount must be a number, * or ?'); return; }
        if (Number(amount) < 0) { warn(i, 'The amount must not be negative'); return; }
        const t = splitTarget(m[3]);
        pendingFlows.push({
          index: pendingFlows.length, line: i, sourceRaw: m[1].trim(), targetRaw: t.name, amount, operation: calc ? amount : null, color: t.color, opacity: t.opacity,
        });
        if (!calc) res.maxDecimals = Math.max(res.maxDecimals, (amount.split('.')[1] || '').length);
        return;
      }
      m = RE.attribute.exec(line);
      if (m) {
        if (!current) { warn(i, 'Attribute line without a node line before it'); return; }
        const attr = m[1].toLowerCase(), val = m[2];
        if (attr === 'label') current.displayName = unquote(val);
        else if (attr === 'color') {
          current.color = expandHex(String(val).trim());
          current.colorLine = { line: i, kind: 'attr' };
        } else if (attr === 'paint') {
          const p = val.trim().toLowerCase();
          current.paint = p === 'all' ? ['<<', '>>'] : p === 'before' ? ['<<'] : p === 'after' ? ['>>'] : [];
        } else warn(i, `Attribute "${attr}" is not valid for nodes`);
        return;
      }
      warn(i, 'Not a flow, node or setting');
    });
    pendingFlows.forEach((f) => {
      f.sourceName = setUpNode(f.sourceRaw, f.line).name;
      f.targetName = setUpNode(f.targetRaw, f.line + 0.5).name;
      res.flows.push(f);
    });
    return res;
  }

  /* ---------- 3. Calculated amounts ([*] and [?]) - port of SankeyMATIC ---------- */
  function resolveCalculated(flows) {
    const isCalc = (v) => v === SYM_REMAINDER || v === SYM_MISSING;
    const keys = {
      [SYM_REMAINDER]: { leaving: ['source', OUT], arriving: ['target', IN] },
      [SYM_MISSING]: { leaving: ['target', IN], arriving: ['source', OUT] },
    };
    const queue = new Set(flows.filter((f) => f.operation));
    if (!queue.size) return;
    flows.forEach((f) => {
      [f.source, f.target].forEach((n) => {
        if (!n.unknowns) n.unknowns = { [IN]: new Set(), [OUT]: new Set() };
      });
    });
    const involved = new Set();
    queue.forEach((f) => {
      const k = keys[f.operation];
      f[k.leaving[0]].unknowns[k.leaving[1]].add(f);
      involved.add(f[k.leaving[0]].name);
      f[k.arriving[0]].unknowns[k.arriving[1]].add(f);
      involved.add(f[k.arriving[0]].name);
    });
    flows.forEach((f) => {
      if (!f.source.terminates) f.source.terminates = { [IN]: true, [OUT]: true };
      if (!f.target.terminates) f.target.terminates = { [IN]: true, [OUT]: true };
      f.source.terminates[OUT] = f.source.terminates[OUT] && !involved.has(f.source.name);
      f.target.terminates[IN] = f.target.terminates[IN] && !involved.has(f.target.name);
    });
    const parentUnknowns = new Map();
    function resolve(ef) {
      const k = keys[ef.operation], parentN = ef[k.leaving[0]];
      let parentTotal = 0, siblingTotal = 0;
      flows.filter((af) => !isCalc(af.value) && [af[k.arriving[0]].name, af[k.leaving[0]].name].includes(parentN.name)).forEach((af) => {
        if (parentN.name === af[k.arriving[0]].name) parentTotal += Number(af.value);
        else siblingTotal += Number(af.value);
      });
      ef.value = Math.max(0, parentTotal - siblingTotal);
      ef[k.leaving[0]].unknowns[k.leaving[1]].delete(ef);
      ef[k.arriving[0]].unknowns[k.arriving[1]].delete(ef);
      queue.delete(ef);
    }
    while (queue.size) {
      parentUnknowns.clear();
      queue.forEach((f) => {
        const k = keys[f.operation], parentN = f[k.leaving[0]];
        if (f.terminalAdj === undefined) f.terminalAdj = parentN.terminates[k.arriving[1]] || f[k.arriving[0]].terminates[k.leaving[1]] ? 0.5 : 0;
        parentUnknowns.set(f, parentN.unknowns[IN].size + parentN.unknowns[OUT].size + f.terminalAdj);
      });
      const sorted = Array.from(queue).sort((a, b) => parentUnknowns.get(a) - parentUnknowns.get(b) || a.sourceRow - b.sourceRow);
      if (parentUnknowns.get(sorted[0]) === 1) sorted.filter((f) => parentUnknowns.get(f) === 1).forEach(resolve);
      else resolve(sorted[0]);
    }
  }

  /* ---------- 4. Layout engine - port of SankeyMATIC's sankey.js (ISC License) ---------- */
  // Puts the nodes in stages (o: rightJustifyEndpoints, leftJustifyOrigins). Shadow nodes and flows are added to the arrays.
  // layout(p) then gives places: p = { size, nodeWidth, nodeHeightFactor, nodeSpacingFactor, autoLayout, attach, iterations }.
  function createSankey(nodes, flows, { rightJustifyEndpoints, leftJustifyOrigins }) {
    const SOURCES = 2, TARGETS = 3, TOP = 5, BOTTOM = 7, NEAREST = 11;
    let nodeWidth, nodeHeightFactor, nodeSpacingFactor, size, autoLayout, attachIncompletesTo = NEAREST,
      stagesArr = [], maximumNodeSpacing = 0, actualNodeSpacing = 0, maxStage = -1;
    function valueSum(list) { return sumBy(list, (d) => d.value); }
    function divide(a, b) { return a / (b || Number.MIN_VALUE); }
    function yCenter(n) { return n.y + n.dy / 2; }
    function yBottom(n) { return n.y + n.dy; }
    function sourceTop(f) { return f.source.y + f.sy; }
    function targetTop(f) { return f.target.y + f.ty; }
    function sourceCenter(f) { return f.source.y + f.sy + (f.dy / 2); }
    function targetCenter(f) { return f.target.y + f.ty + (f.dy / 2); }
    function sourceBottom(f) { return f.source.y + f.sy + f.dy; }
    function targetBottom(f) { return f.target.y + f.ty + f.dy; }
    function leastY(list) { return minBy(list, (n) => n.y); }
    function greatestY(list) { return maxBy(list, (n) => yBottom(n)); }
    function bySourceOrder(a, b) { return a.sourceRow - b.sourceRow; }
    function byTopEdges(a, b) { return a.y - b.y; }
    function connectFlowsToNodes() {
      nodes.forEach((n) => {
        n.flows = { [IN]: [], [OUT]: [] };
        n.isAShadow = false;
      });
      flows.forEach((f) => {
        if (typeof f.source === 'number') f.source = nodes[f.source];
        if (typeof f.target === 'number') f.target = nodes[f.target];
        f.source.flows[OUT].push(f);
        f.target.flows[IN].push(f);
        f.useForVisiblePlacing = true;
        f.isAShadow = false;
        f.hasAShadow = false;
      });
    }
    function computeNodeValues() {
      nodes.forEach((n) => {
        n.total = { [IN]: valueSum(n.flows[IN]), [OUT]: valueSum(n.flows[OUT]) };
        n.value = Math.max(n.total[IN], n.total[OUT], Number.MIN_VALUE);
      });
    }
    function allFlowStats(nodeList) {
      function flowSetStats(which) {
        const flowList = nodeList.map((n) => n.flows[which]).flat().filter((f) => f.weightedValue > 0);
        if (flowList.length === 0) return { value: 0, sources: { weight: 0 }, targets: { weight: 0 } };
        return {
          value: sumBy(flowList, (f) => f.weightedValue),
          sources: { weight: sumBy(flowList, (f) => sourceCenter(f) * f.weightedValue), maxSourceStage: maxBy(flowList, (f) => f.source.stage) },
          targets: { weight: sumBy(flowList, (f) => targetCenter(f) * f.weightedValue), minTargetStage: minBy(flowList, (f) => f.target.stage) },
        };
      }
      return { [IN]: flowSetStats(IN), [OUT]: flowSetStats(OUT) };
    }
    function placeFlowsInsideNodes(nodeList) {
      function sortFlows(n, placing) {
        const dir = placing === TARGETS ? IN : OUT, fStats = allFlowStats([n]), flowsToSort = n.flows[dir], totalFlowValue = n.total[dir],
          totalFlowWeight = (dir === IN ? fStats[IN].sources : fStats[OUT].targets).weight,
          flowsRemaining = new Set(flowsToSort.map((f) => f.index)),
          totalFlowSpan = sumBy(flowsToSort.filter((f) => !f.isAShadow || n.isAShadow), (f) => f.dy),
          flowPosition = totalFlowValue < n.value
            && (attachIncompletesTo === BOTTOM || (attachIncompletesTo === NEAREST && divide(totalFlowWeight, totalFlowValue) > yCenter(n))) ? BOTTOM : TOP,
          bounds = flowPosition === TOP ? { upper: n.y, lower: n.y + totalFlowSpan } : { upper: yBottom(n) - totalFlowSpan, lower: yBottom(n) };
        function placeFlow(f, newTopY) {
          if (!flowsRemaining.has(f.index)) return;
          if (placing === TARGETS) f.ty = newTopY - f.target.y;
          else f.sy = newTopY - f.source.y;
          flowsRemaining.delete(f.index);
        }
        function placeFlowAt(edge, fIndex) {
          const f = flows[fIndex];
          let newY = 0;
          if (edge === TOP) {
            newY = bounds.upper;
            if (f.useForVisiblePlacing || n.isAShadow) bounds.upper += f.dy;
          } else {
            newY = bounds.lower - f.dy;
            if (f.useForVisiblePlacing || n.isAShadow) bounds.lower = newY;
          }
          placeFlow(f, newY);
          if (f.useForVisiblePlacing && f.isAShadow) placeFlow(flows[f.shadowOf], newY);
        }
        const slopeData = {
          [TOP * TARGETS]: { f: (f) => (bounds.upper - sourceTop(f)) / f.dx, dir: -1 },
          [TOP * SOURCES]: { f: (f) => (targetTop(f) - bounds.upper) / f.dx, dir: 1 },
          [BOTTOM * TARGETS]: { f: (f) => (bounds.lower - sourceBottom(f)) / f.dx, dir: 1 },
          [BOTTOM * SOURCES]: { f: (f) => (targetBottom(f) - bounds.lower) / f.dx, dir: -1 },
        };
        function placeUnhappiestFlowAt(edge) {
          if (!flowsRemaining.size) return;
          const sKey = edge * placing, slopeOf = slopeData[sKey].f;
          const flowIndex = Array.from(flowsRemaining).filter((i) => !flows[i].hasAShadow).sort((a, b) => (
            (autoLayout ? (slopeData[sKey].dir * (slopeOf(flows[a]) - slopeOf(flows[b])) || flows[a].dx - flows[b].dx) : 0)
            || flows[a].sourceRow - flows[b].sourceRow))[0];
          if (flowIndex !== undefined) placeFlowAt(edge, flowIndex);
        }
        let guard = flowsRemaining.size + 2;
        while (flowsRemaining.size > 1 && guard > 0) {
          guard -= 1;
          placeUnhappiestFlowAt(TOP);
          if (autoLayout) placeUnhappiestFlowAt(BOTTOM);
        }
        flowsRemaining.forEach((i) => placeFlowAt(TOP, i));
      }
      flows.forEach((f) => { f.dx = Math.abs(f.target.x - f.source.x) || Number.MIN_VALUE; });
      const flowBatches = [
        ...nodeList.filter((n) => n.flows[IN].length).map((n) => ({ i: n.index, len: n.flows[IN].length, placing: TARGETS })),
        ...nodeList.filter((n) => n.flows[OUT].length).map((n) => ({ i: n.index, len: n.flows[OUT].length, placing: SOURCES })),
      ];
      flowBatches.sort((a, b) => a.len - b.len).forEach((b) => { sortFlows(nodes[b.i], b.placing); });
    }
    function assignNodesToStages() {
      const nodesToCheckAgain = new Set();
      function updateNode(n) {
        n.stage = maxStage;
        n.flows[OUT].forEach((f) => { nodesToCheckAgain.add(f.target); });
      }
      let nodesToPlace = nodes;
      while (nodesToPlace.length && maxStage < nodes.length - 1) {
        maxStage += 1;
        nodesToPlace.forEach((n) => updateNode(n));
        nodesToPlace = Array.from(nodesToCheckAgain);
        nodesToCheckAgain.clear();
      }
      nodes.filter((n) => n.flows[OUT].length).slice().sort((a, b) => b.stage - a.stage).forEach((n) => {
        const maxNewStage = minBy(n.flows[OUT], (f) => f.target.stage) - 1;
        if (n.stage < maxNewStage) n.stage = maxNewStage;
      });
      function setStageWhenNoFlows(direction, newStage) {
        nodes.filter((n) => !n.flows[direction].length).forEach((n) => { n.stage = newStage; });
      }
      if (leftJustifyOrigins) setStageWhenNoFlows(IN, 0);
      if (rightJustifyEndpoints) setStageWhenNoFlows(OUT, maxStage);
      flows.forEach((f) => { f.ds = f.target.stage - f.source.stage; });
      const shadowNodeNames = new Map();
      flows.filter((f) => Math.abs(f.ds) > 1).forEach((f) => {
        const nodesForThisFlow = [f.source];
        for (let i = 1; i < f.ds; i += 1) {
          const shadowStage = f.source.stage + i, newNodeName = `sh_${f.source.index}_${f.target.index}_s${shadowStage}`, fVal = Number(f.value);
          let shadowNode;
          if (shadowNodeNames.has(newNodeName)) {
            shadowNode = nodes[shadowNodeNames.get(newNodeName)];
            shadowNode.value += fVal;
            shadowNode.total[IN] += fVal;
            shadowNode.total[OUT] += fVal;
          } else {
            shadowNode = {
              index: nodes.length, stage: shadowStage, name: newNodeName, sourceRow: f.sourceRow, isAShadow: true,
              flows: { [IN]: [], [OUT]: [] }, total: { [IN]: fVal, [OUT]: fVal }, value: fVal,
            };
            nodes.push(shadowNode);
            shadowNodeNames.set(newNodeName, shadowNode.index);
          }
          nodesForThisFlow.push(shadowNode);
        }
        nodesForThisFlow.push(f.target);
        for (let i = 1; i < nodesForThisFlow.length; i += 1) {
          const sourceNode = nodesForThisFlow[i - 1], targetNode = nodesForThisFlow[i];
          const newFlow = {
            ...f, source: sourceNode, target: targetNode, index: flows.length, shadowOf: f.index, isAShadow: true, hasAShadow: false,
            sourceRow: Number(f.sourceRow) + i / (f.ds + 1), useForVisiblePlacing: sourceNode.stage === f.source.stage || targetNode.stage === f.target.stage,
          };
          flows.push(newFlow);
          newFlow.source.flows[OUT].push(newFlow);
          newFlow.target.flows[IN].push(newFlow);
        }
        f.useForVisiblePlacing = false;
        f.hasAShadow = true;
      });
    }
    function updateStagesArray() {
      const groups = new Map();
      nodes.forEach((n) => {
        if (!groups.has(n.stage)) groups.set(n.stage, []);
        groups.get(n.stage).push(n);
      });
      stagesArr = Array.from(groups.entries()).sort((a, b) => a[0] - b[0]).map((d) => d[1].sort(bySourceOrder));
    }
    function placeNodes(iterations) {
      function nodeSetStats(nodeList) {
        const weight = sumBy(nodeList, (n) => yCenter(n) * n.value), value = valueSum(nodeList);
        return { stage: nodeList[0].stage, weight, value, center: divide(weight, value) };
      }
      function initializeNodePositions() {
        const greatestNodeCount = maxBy(stagesArr, (s) => s.length);
        let ky = 0;
        if (greatestNodeCount === 1) {
          maximumNodeSpacing = 0; actualNodeSpacing = 0;
          ky = nodeHeightFactor * minBy(stagesArr, (s) => divide(size.h, valueSum(s)));
        } else {
          const allAvailablePadding = Math.max(2, size.h - greatestNodeCount);
          maximumNodeSpacing = ((1 - nodeHeightFactor) * allAvailablePadding) / (greatestNodeCount - 1);
          actualNodeSpacing = maximumNodeSpacing * nodeSpacingFactor;
          ky = minBy(stagesArr, (s) => divide(size.h - (s.length - 1) * maximumNodeSpacing, valueSum(s)));
        }
        if (ky === Infinity || !(ky >= 0)) ky = 1;
        flows.forEach((f) => {
          f.dy = f.value * ky;
          f.weightedValue = f.hasAShadow ? 0 : f.value;
        });
        nodes.forEach((n) => { n.dy = Math.max(n.value * ky, Number.MIN_VALUE); });
        let targetY;
        stagesArr.forEach((s, stageIndex) => {
          const stageSize = (valueSum(s) * ky) + (actualNodeSpacing * (s.length - 1));
          targetY = size.h / 2;
          const allFlowsIn = s.map((n) => n.flows[IN]).flat();
          if (allFlowsIn.length > 0) {
            const uniqueSourceNodes = new Set(allFlowsIn.map((f) => f.source).filter((n) => n.stage >= stageIndex - 1));
            if (uniqueSourceNodes.size) targetY = nodeSetStats(Array.from(uniqueSourceNodes)).center;
          }
          let nextNodePos = Math.max(0, Math.min(targetY - (stageSize / 2), size.h - stageSize));
          s.forEach((n) => {
            n.y = nextNodePos;
            nextNodePos = yBottom(n) + actualNodeSpacing;
          });
        });
        const widthPerStage = maxStage > 0 ? (size.w - nodeWidth) / maxStage : 0;
        nodes.forEach((n) => { n.x = widthPerStage * n.stage; n.dx = nodeWidth; });
        nodes.forEach((n) => {
          let sy = 0, ty = 0;
          n.flows[OUT].forEach((f) => {
            if (f.isAShadow && !n.isAShadow) f.sy = flows[f.shadowOf].sy;
            else { f.sy = sy; sy += f.dy; }
          });
          n.flows[IN].forEach((f) => {
            if (f.isAShadow && !n.isAShadow) f.ty = flows[f.shadowOf].ty;
            else { f.ty = ty; ty += f.dy; }
          });
        });
      }
      function findNodeGroupOffset(nodeList) {
        const fStats = allFlowStats(nodeList), totalIn = fStats[IN].value, totalOut = fStats[OUT].value;
        if (totalIn === 0 && totalOut === 0) return 0;
        const nStats = nodeSetStats(nodeList),
          projectedSourceCenter = divide(nStats.weight - fStats[IN].targets.weight + fStats[IN].sources.weight, nStats.value),
          projectedTargetCenter = divide(nStats.weight - fStats[OUT].sources.weight + fStats[OUT].targets.weight, nStats.value);
        let goalY = 0;
        if (totalOut === 0) goalY = projectedSourceCenter;
        else if (totalIn === 0) goalY = projectedTargetCenter;
        else {
          const startStage = fStats[IN].sources.maxSourceStage, endStage = fStats[OUT].targets.minTargetStage, stageDistance = endStage - startStage,
            slopeBetweenCenters = stageDistance !== 0 ? (projectedTargetCenter - projectedSourceCenter) / stageDistance : 0;
          goalY = projectedSourceCenter + (nStats.stage - startStage) * slopeBetweenCenters;
        }
        const off = goalY - nStats.center;
        return Number.isFinite(off) ? off : 0;
      }
      function updateStageCentering(s) {
        function enforceValidNodePositions() {
          let yPos = 0;
          s.forEach((n) => {
            if (n.y < yPos) n.y = yPos;
            yPos = yBottom(n) + actualNodeSpacing;
          });
          yPos = size.h;
          s.slice().reverse().forEach((n) => {
            if (yBottom(n) > yPos) n.y = yPos - n.dy;
            yPos = n.y - actualNodeSpacing;
          });
        }
        const nodesAreAdjacent = (n1, n2) => (n2.y - actualNodeSpacing - yBottom(n1)) < 0.1;
        function centerNeighborGroups() {
          const neighborGroups = [];
          s.forEach((n, i) => {
            if (i > 0 && nodesAreAdjacent(s[i - 1], n)) neighborGroups[neighborGroups.length - 1].push(n);
            else neighborGroups.push([n]);
          });
          neighborGroups.filter((g) => g.length > 1).forEach((g) => {
            const yOffset = findNodeGroupOffset(g);
            g.forEach((n) => { n.y += yOffset; });
          });
        }
        s.sort(autoLayout ? byTopEdges : bySourceOrder);
        enforceValidNodePositions();
        for (let k = 0; k < 2; k += 1) { centerNeighborGroups(); enforceValidNodePositions(); }
      }
      function processStages(stageList, factor) {
        stageList.forEach((s) => {
          s.forEach((n) => { n.y += findNodeGroupOffset([n]) * factor; });
          updateStageCentering(s);
          placeFlowsInsideNodes(s);
        });
        placeFlowsInsideNodes(nodes);
      }
      function reCenterDiagram() {
        const minY = leastY(nodes), yH = greatestY(nodes) - minY;
        if (yH < size.h) {
          const yOffset = (size.h / 2) - (minY + (yH / 2));
          nodes.forEach((n) => { n.y += yOffset; });
        }
      }
      initializeNodePositions();
      stagesArr.forEach((s) => { updateStageCentering(s); });
      placeFlowsInsideNodes(nodes);
      let alpha = 1, counter = 0;
      while (counter < iterations) {
        counter += 1;
        alpha *= 0.99;
        processStages(stagesArr, alpha);
        processStages(stagesArr.slice().reverse(), alpha);
        reCenterDiagram();
      }
      nodes.forEach((n) => { n.origPos = { x: n.x, y: n.y }; });
    }
    connectFlowsToNodes();
    computeNodeValues();
    assignNodesToStages();
    updateStagesArray();
    return {
      stages: () => stagesArr,
      layout(p) {
        ({ size, nodeWidth, nodeHeightFactor, nodeSpacingFactor, autoLayout } = p);
        attachIncompletesTo = { leading: TOP, trailing: BOTTOM }[String(p.attach).toLowerCase()] || NEAREST;
        updateStagesArray();
        placeNodes(p.iterations);
      },
      relayout: () => placeFlowsInsideNodes(nodes),
    };
  }

  /* ---------- 5. Diagram model: config, labels, sizes, paths ---------- */
  function makeConfig(blockSettings, pluginSettings) {
    const cfg = {};
    SKM_SETTINGS.forEach((def, name) => { cfg[name] = def[1]; });
    const ps = Object.assign({}, DEFAULT_SETTINGS, pluginSettings || {});
    const num = (v, lo, hi, d) => (Number.isFinite(Number(v)) ? clamp(Number(v), lo, hi) : d);
    cfg.size_h = num(ps.height, 40, 10000, 500);
    const maxW = num(ps.maxWidth, 0, 10000, 0);
    if (maxW >= 40) cfg.size_w = maxW;
    cfg.flow_curvature = num(ps.curvature, 0.1, 0.9, 0.5);
    cfg.flow_color = expandHex(ps.flowColor);
    cfg.node_color = expandHex(ps.nodeColor);
    cfg.flow_opacity = num(ps.flowOpacity, 0, 1, 0.45);
    cfg.node_spacing = num(ps.nodeSpacing, 0, 100, 85);
    cfg.labelname_size = num(ps.labelSize, 6, 100, 16);
    if (['above', 'before', 'after', 'below'].includes(ps.valuePosition)) cfg.labelvalue_position = ps.valuePosition;
    if (['automatic', 'exact'].includes(ps.layoutOrder)) cfg.layout_order = ps.layoutOrder;
    Object.assign(cfg, blockSettings || {});
    cfg.hasWidth = !!(blockSettings && 'size_w' in blockSettings) || maxW >= 40;
    return cfg;
  }
  function makeNumberStyle(cfg, maxDecimals) {
    const fmt = String(cfg.value_format || ',.');
    const g = fmt[0], d = fmt[1] || '.';
    return {
      group: g === 'X' ? '' : g,
      decimal: d,
      decimals: maxDecimals,
      trim: !cfg.labelvalue_fullprecision,
      prefix: cfg.value_prefix || '',
      suffix: cfg.value_suffix || '',
    };
  }
  function formatNumber(v, st) {
    let s = Number(v).toFixed(Math.min(20, st.decimals));
    if (st.trim && s.includes('.')) s = s.replace(/\.?0+$/, '');
    const neg = s.startsWith('-');
    if (neg) s = s.slice(1);
    const [i, f] = s.split('.');
    const grouped = i.replace(/\B(?=(\d{3})+(?!\d))/g, st.group);
    return `${st.prefix}${neg ? '-' : ''}${grouped}${f !== undefined ? st.decimal + f : ''}${st.suffix}`;
  }
  // Read typed text as an amount. Returns the text to put in [ ], or null.
  function normalizeAmount(text, st) {
    let s = String(text).trim();
    if (s === SYM_REMAINDER || s === SYM_MISSING) return s;
    if (st && st.prefix && s.startsWith(st.prefix)) s = s.slice(st.prefix.length);
    if (st && st.suffix && s.endsWith(st.suffix)) s = s.slice(0, -st.suffix.length);
    s = s.replace(/^[$€£¥₹]/, '').replace(/[$€£¥₹]$/, '');
    s = s.replace(/\s/g, '');
    if (st && st.group && st.group.trim()) s = s.split(st.group).join('');
    if (st && st.decimal && st.decimal !== '.') s = s.replace(st.decimal, '.');
    if (!/^(?:\d+\.?\d*|\.\d+)$/.test(s)) return null;
    if (s.endsWith('.')) s = s.slice(0, -1);
    return s;
  }
  function flatPath(f) {
    const sx = f.source.x + f.source.dx, tx = f.target.x, syTop = f.source.y + f.sy, tyBot = f.target.y + f.ty + f.dy;
    return {
      d: `M${ep(sx)} ${ep(syTop)}v${ep(f.dy)}L${ep(tx)} ${ep(tyBot)}v${ep(-f.dy)}z`,
      hit: `M${ep(sx)} ${ep(syTop + f.dy / 2)}L${ep(tx)} ${ep(tyBot - f.dy / 2)}`,
      renderAs: 'flat',
    };
  }
  function curvedPath(f, curvature) {
    const syC = f.source.y + f.sy + f.dy / 2, tyC = f.target.y + f.ty + f.dy / 2, sEnd = f.source.x + f.source.dx, tStart = f.target.x;
    if (Math.abs(syC - tyC) < 2 || Math.abs(tStart - sEnd) < 12) return flatPath(f);
    const xcp1 = sEnd + (tStart - sEnd) * curvature, xcp2 = sEnd + (tStart - sEnd) * (1 - curvature);
    const d = `M${ep(sEnd)} ${ep(syC)}C${ep(xcp1)} ${ep(syC)} ${ep(xcp2)} ${ep(tyC)} ${ep(tStart)} ${ep(tyC)}`;
    return { d, hit: d, renderAs: 'curved' };
  }
  // measure(text, sizePx, weight) -> width in px
  function buildDiagram(parsed, cfg, measure, width) {
    const reversed = !!cfg.layout_reversegraph;
    const nodeByName = new Map();
    const gNodes = [];
    // Only nodes which touch a flow are drawn.
    const used = new Set();
    parsed.flows.forEach((f) => { used.add(f.sourceName); used.add(f.targetName); });
    Array.from(parsed.nodes.values()).filter((n) => used.has(n.name)).sort((a, b) => a.sourceRow - b.sourceRow).forEach((pn) => {
      const paintL = pn.paint.includes('<<'), paintR = pn.paint.includes('>>');
      const gn = {
        index: gNodes.length, name: pn.name, displayName: pn.displayName, hideLabel: pn.hide, sourceRow: pn.sourceRow, ownColor: pn.color, ownOpacity: pn.opacity,
        paint: { [BEFORE]: reversed ? paintR : paintL, [AFTER]: reversed ? paintL : paintR },
      };
      gNodes.push(gn);
      nodeByName.set(pn.name, gn);
    });
    const gFlows = parsed.flows.map((pf, i) => {
      let source = nodeByName.get(pf.sourceName), target = nodeByName.get(pf.targetName);
      let op = pf.operation;
      if (reversed) {
        [source, target] = [target, source];
        if (op) op = op === SYM_REMAINDER ? SYM_MISSING : SYM_REMAINDER;
      }
      return { index: i, line: pf.line, sourceRow: pf.line, operation: op, value: op ? op : pf.amount, ownColor: pf.color, ownOpacity: pf.opacity, source, target, parsed: pf };
    });
    resolveCalculated(gFlows);
    gFlows.forEach((f) => { f.value = Number(f.value); });
    const W = Math.max(40, Math.floor(cfg.hasWidth ? Math.min(width, cfg.size_w) : width));
    const H = Math.max(40, cfg.size_h);
    const st = makeNumberStyle(cfg, parsed.maxDecimals);
    const fmt = (v) => formatNumber(v, st);
    if (!gFlows.length) {
      return { empty: true, width: W, height: H, fmt, nodes: [], flows: [] };
    }
    const sk = createSankey(gNodes, gFlows, { rightJustifyEndpoints: !!cfg.layout_justifyends, leftJustifyOrigins: !!cfg.layout_justifyorigins });
    let stagesArr = sk.stages();
    // ---- Labels (port of getLabelPieces / labelAnchor) ----
    const baseSize = cfg.labelname_size;
    const margin = cfg.node_border / 2 + 0.4 * baseSize;
    const pad = { inner: 0.25 * baseSize, outer: 0.25 * baseSize, top: 0.08 * baseSize, bot: 0.08 * baseSize, marginAfter: margin, marginBefore: margin };
    const realNodes = gNodes.filter((n) => !n.isAShadow);
    const values = realNodes.map((n) => n.value);
    const minVal = Math.min(...values), maxVal = Math.max(...values);
    const nodeScale = (v) => (minVal === maxVal ? 1 : (v - minVal) / (maxVal - minVal));
    function labelPieces(n, mag) {
      const overall = cfg.labelname_size * mag, rel = (cfg.labels_relativesize - 100) / 100, nameSize = overall * (1 - rel),
        valueSize = overall * (1 + rel),
        displayName = n.displayName != null ? n.displayName : n.name,
        nameParts = displayName === '' ? [] : String(displayName).split('\\n'),
        nameObjs = nameParts.map((part, i) => ({
          txt: part || ' ', weight: cfg.labelname_weight, size: nameSize, kind: 'name',
          newLine: i > 0 || (cfg.labelvalue_appears && cfg.labelvalue_position === 'above'),
        })),
        valObj = {
          txt: fmt(n.value), weight: cfg.labelvalue_weight, size: valueSize, kind: 'value',
          newLine: cfg.labelname_appears && cfg.labelvalue_position === 'below',
        };
      if (!cfg.labelvalue_appears) return nameObjs;
      if (!cfg.labelname_appears) return [valObj];
      switch (cfg.labelvalue_position) {
        case 'before': valObj.txt += ' '; return [valObj, ...nameObjs];
        case 'above': return [valObj, ...nameObjs];
        case 'after':
          if (nameObjs.length) nameObjs[nameObjs.length - 1].txt += ': ';
          return [...nameObjs, valObj];
        default: return [...nameObjs, valObj];
      }
    }
    function labelAnchor(n) {
      if (cfg.labelposition_scheme === 'per_stage') {
        const bp = cfg.labelposition_breakpoint - 1, anchorAtEnd = cfg.labelposition_first === 'before' ? n.stage < bp : n.stage >= bp;
        return anchorAtEnd ? 'end' : 'start';
      }
      if (!n.flows[IN].length) return 'end';
      if (!n.flows[OUT].length) return 'start';
      if (cfg.labelposition_autoalign === -1) return 'end';
      if (cfg.labelposition_autoalign === 1) return 'start';
      return 'middle';
    }
    function measureLabel(pieces) {
      const lines = [];
      pieces.forEach((p, i) => {
        if (i === 0 || p.newLine) lines.push({ pieces: [], w: 0, size: 0 });
        const ln = lines[lines.length - 1];
        p.w = measure(p.txt, p.size, p.weight);
        ln.pieces.push(p);
        ln.w += p.w;
        ln.size = Math.max(ln.size, p.size);
      });
      // Line centers relative to the label top (same spacing as SankeyMATIC):
      let y = lines[0].size * 0.575;
      lines.forEach((ln, i) => {
        if (i > 0) {
          const prev = lines[i - 1];
          y += (0.95 + cfg.labels_linespacing) * ((prev.size + ln.size * 3) / 4);
        }
        ln.cy = y;
      });
      const last = lines[lines.length - 1];
      return { lines, w: Math.max(...lines.map((l) => l.w)), h: last.cy + last.size * 0.575 };
    }
    if (!cfg.labels_hide && (cfg.labelname_appears || cfg.labelvalue_appears)) {
      realNodes.filter((n) => !n.hideLabel).forEach((n) => {
        const totalRange = (Math.abs(cfg.labels_magnify - 100) * 2) / 100, nFactor = nodeScale(n.value),
          nAbs = cfg.labels_magnify >= 100 ? nFactor : 1 - nFactor,
          posInRange = nAbs * totalRange - totalRange / 2,
          mag = cfg.labels_magnify === 100 ? 1 : 1 + posInRange;
        const pieces = labelPieces(n, mag);
        if (!pieces.length) return;
        n.label = { anchor: labelAnchor(n), bb: measureLabel(pieces) };
      });
    }
    function maxLabelWidth(stage, before) {
      let mw = 0;
      stage.filter((n) => n.label && !n.isAShadow).forEach((n) => {
        mw = Math.max(mw, n.label.bb.w + (before ? pad.marginBefore : pad.marginAfter) + pad.outer);
      });
      return mw;
    }
    // ---- Diagram size (port of setUpDiagramSize) ----
    const graphW = W - cfg.margin_l - cfg.margin_r, graphH = Math.max(10, H - cfg.margin_t - cfg.margin_b), lastStage = stagesArr.length - 1,
      labelsBeforeFirst = stagesArr[0].filter((n) => n.label && n.label.anchor === 'end'),
      labelsAfterLast = stagesArr[lastStage].filter((n) => n.label && n.label.anchor === 'start'),
      leadingW = labelsBeforeFirst.length ? maxLabelWidth(stagesArr[0], true) : cfg.node_border / 2,
      trailingW = labelsAfterLast.length ? maxLabelWidth(stagesArr[lastStage], false) : cfg.node_border / 2,
      idealW = graphW - leadingW - trailingW,
      minimumW = (stagesArr.length * cfg.node_w) + (lastStage * (cfg.node_border + 5)),
      finalW = Math.max(idealW, minimumW),
      leadingShare = leadingW + trailingW > 0 ? leadingW / (leadingW + trailingW) : 0.5,
      leadingCut = idealW < minimumW ? (idealW - minimumW) * leadingShare : 0;
    const graph = { w: finalW, h: graphH, offsetX: cfg.margin_l + leadingW + leadingCut, offsetY: cfg.margin_t };
    // ---- Width with sufficient room for the flows (used on mobile) ----
    // Gap between two stages = the labels in the gap, or a minimum flow length.
    function gapExtent(stage, side) {
      let e = 0;
      stage.forEach((n) => {
        if (!n.label || n.isAShadow) return;
        const a = n.label.anchor, w = n.label.bb.w;
        if (a === 'middle') e = Math.max(e, w / 2 + pad.inner - cfg.node_w / 2);
        else if (side === 'right' && a === 'start') e = Math.max(e, pad.marginAfter + w + pad.inner);
        else if (side === 'left' && a === 'end') e = Math.max(e, pad.marginBefore + w + pad.inner);
      });
      return e;
    }
    let roomyGap = lastStage > 0 ? Math.max(48, 4 * baseSize) : 0;
    for (let s = 0; s < lastStage; s += 1) {
      roomyGap = Math.max(roomyGap,
        gapExtent(stagesArr[s], 'right') + gapExtent(stagesArr[s + 1], 'left') + 2 * pad.inner);
    }
    const minWidth = Math.ceil(W - idealW + lastStage * (cfg.node_w + roomyGap) + cfg.node_w);
    sk.layout({
      size: { w: graph.w, h: graph.h }, nodeWidth: +cfg.node_w, nodeHeightFactor: cfg.node_h / 100, nodeSpacingFactor: cfg.node_spacing / 100,
      autoLayout: cfg.layout_order === 'automatic', attach: cfg.layout_attachincompletesto, iterations: cfg.internal_iterations,
    });
    stagesArr = sk.stages();
    // ---- Remembered moves ("move Name x, y" lines) ----
    let moved = false;
    realNodes.forEach((n) => {
      const mv = parsed.moves.get(n.name);
      if (!mv || (mv[0] === 0 && mv[1] === 0)) return;
      const availW = graph.w - n.dx, availH = graph.h - n.dy;
      n.x = clamp(n.origPos.x + availW * mv[0] * (reversed ? -1 : 1), 0, Math.max(0, availW));
      n.y = clamp(n.origPos.y + availH * mv[1], 0, Math.max(0, availH));
      moved = true;
    });
    if (moved) sk.relayout();
    // ---- Colors and output records ----
    const flat = cfg.flow_curvature <= 0.1;
    const outNodes = realNodes.map((n) => {
      const color = n.ownColor || cfg.node_color;
      n.color = color;
      const rec = {
        index: n.index, name: n.name, label: null, x: n.x, y: n.y, w: n.dx, h: n.dy, color,
        opacity: n.ownOpacity ? Number(n.ownOpacity) : cfg.node_opacity, border: cfg.node_border, borderColor: darker(color, 2), value: n.value,
        tip: `${String(n.displayName != null ? n.displayName : n.name).replace(/\\n/g, ' ')}:\n${fmt(n.value)}`,
        flowRefs: [],
      };
      if (n.label) {
        const a = n.label.anchor;
        const lx = a === 'start' ? n.x + n.dx + pad.marginAfter : a === 'end' ? n.x - pad.marginBefore : n.x + n.dx / 2;
        const top = n.y + n.dy / 2 - n.label.bb.h / 2;
        const left = a === 'start' ? lx : a === 'end' ? lx - n.label.bb.w : lx - n.label.bb.w / 2;
        rec.label = {
          anchor: a, x: lx, top,
          lines: n.label.bb.lines.map((ln) => ({
            cy: top + ln.cy,
            pieces: ln.pieces.map((p) => ({ txt: p.txt, size: p.size, weight: p.weight, kind: p.kind })),
          })),
          bg: {
            x: left - pad.inner, y: top - pad.top,
            w: n.label.bb.w + pad.inner * 2, h: n.label.bb.h + pad.top + pad.bot,
            opacity: cfg.labels_highlight,
          },
        };
      }
      return rec;
    });
    const recByIndex = new Map(outNodes.map((r) => [r.index, r]));
    const realFlows = gFlows.filter((f) => !f.isAShadow);
    const outFlows = realFlows.map((f) => {
      let color = f.ownColor;
      if (!color && f.source.paint[AFTER]) color = f.source.color;
      if (!color && f.target.paint[BEFORE]) color = f.target.color;
      if (!color) color = cfg.flow_color;
      const p = flat ? flatPath(f) : curvedPath(f, cfg.flow_curvature);
      const opacity = f.ownOpacity ? Number(f.ownOpacity) : cfg.flow_opacity;
      const pf = f.parsed;
      const rec = {
        index: f.index, line: f.line, d: p.d, hit: p.hit, renderAs: p.renderAs, color, ownColor: pf.color, opacity, dy: f.dy,
        strokeWidth: p.renderAs === 'curved' ? Math.max(1, f.dy) : 0.5, value: f.value, sourceName: pf.sourceName, targetName: pf.targetName,
        tip: `${pf.sourceName} → ${pf.targetName}: ${fmt(f.value)}`,
      };
      const sr = recByIndex.get(f.source.index), tr = recByIndex.get(f.target.index);
      if (sr) sr.flowRefs.push({ flow: f.index, dir: OUT });
      if (tr) tr.flowRefs.push({ flow: f.index, dir: IN });
      return rec;
    });
    // Shadows first, then big to small (small flows are drawn on top).
    outFlows.sort((a, b) => b.dy - a.dy);
    return {
      empty: false, width: W, height: H, minWidth, offsetX: graph.offsetX, offsetY: graph.offsetY,
      nodes: outNodes, flows: outFlows, fmt,
    };
  }

  /* ---------- 6. Text edits of the block source (pure functions; null = not possible) ---------- */
  const lead = (l) => l.match(/^\s*/)[0];
  const colorSuffix = (color, opacity) => (color ? ` ${color}${opacity || ''}` : opacity ? ` #${opacity}` : '');
  const lastContentLine = (parsed) => Math.max(-1, ...parsed.flows.map((f) => f.line), ...[...parsed.nodes.values()].filter((n) => n.colorLine).map((n) => n.colorLine.line));
  const withLines = (source, fn) => { const lines = source.split('\n'); return fn(lines) === false ? null : lines.join('\n'); };
  function flowLineParts(source, i) {
    const raw = source.split('\n')[i];
    const m = raw == null ? null : RE.flow.exec(raw.trim());
    if (!m) return null;
    const t = splitTarget(m[3]);
    return { from: m[1].trim(), amount: m[2].replace(/\s/g, ''), to: t.name, color: t.color, opacity: t.opacity };
  }
  // Change the source name, amount and/or target name of one flow line.
  const setFlowParts = (source, i, parts) => withLines(source, (lines) => {
    const p = flowLineParts(source, i);
    if (!p) return false;
    lines[i] = `${lead(lines[i])}${parts.from ?? p.from} [${parts.amount ?? p.amount}] ${parts.to ?? p.to}${colorSuffix(p.color, p.opacity)}`;
  });
  const setFlowColor = (source, i, color) => withLines(source, (lines) => {
    const m = lines[i] == null ? null : RE.flow.exec(lines[i].trim());
    if (!m) return false;
    const t = splitTarget(m[3]);
    lines[i] = `${lead(lines[i])}${m[1]}[${m[2]}]${lead(m[3])}${t.name}${colorSuffix(color, t.opacity)}`;
  });
  const deleteLine = (source, i) => withLines(source, (lines) => (i < 0 || i >= lines.length ? false : void lines.splice(i, 1)));
  function addFlow(source, from, amount, to) {
    const newLine = `${from} [${amount}] ${to}`;
    if (source.trim() === '') return newLine;
    const parsed = parseSource(source);
    return withLines(source, (lines) => {
      // After the last flow line. With no flows: after the last node line, else before the first setting line.
      let at = parsed.flows.length ? Math.max(...parsed.flows.map((f) => f.line)) : lastContentLine(parsed);
      if (at < 0) {
        at = Math.min(...parsed.settingLines.values(), lines.length) - 1;
        while (at >= 0 && lines[at].trim() === '') at -= 1;
      }
      lines.splice(at + 1, 0, newLine);
    });
  }
  function setNodeColor(source, name, color) {
    const parsed = parseSource(source);
    const node = parsed.nodes.get(name);
    if (!node) return null;
    const cl = node.colorLine;
    if (!cl && !color) return source;
    return withLines(source, (lines) => {
      if (!cl) { lines.splice(lastContentLine(parsed) + 1, 0, `:${name} ${color}`); return; }
      if (cl.kind === 'attr') { if (color) lines[cl.line] = `${lead(lines[cl.line])}.color ${color}`; else lines.splice(cl.line, 1); return; }
      const m = RE.nodeLoose.exec(lines[cl.line].trim());
      if (!m) return false;
      const opacity = m[3] || '';
      const paint = [m[4], m[5]].filter(Boolean).join(' ');
      if (!color && !opacity && !paint) lines.splice(cl.line, 1);
      else lines[cl.line] = `${lead(lines[cl.line])}:${m[1]} #${color ? color.replace('#', '') : ''}${opacity}${paint ? ' ' + paint : ''}`;
    });
  }
  // Notes are '// note: text' lines (comments for SankeyMATIC). New note lines go where the first old note line was, else at the end.
  function setNotes(source, text) {
    const clean = String(text).replace(/\s+$/, '');
    const noteLines = clean === '' ? [] : clean.split('\n').map((t) => (t.trim() ? `// note: ${t.replace(/\s+$/, '')}` : '// note:'));
    const lines = source.split('\n');
    const idx = lines.map((l, i) => (RE.note.test(l.trim()) ? i : -1)).filter((i) => i >= 0);
    if (!idx.length && !noteLines.length) return source;
    if (!idx.length && source.trim() === '') return noteLines.join('\n');
    let at = idx.length ? idx[0] : lines.length;
    for (let k = idx.length - 1; k >= 0; k -= 1) lines.splice(idx[k], 1);
    if (!idx.length) while (at > 0 && lines[at - 1].trim() === '') at -= 1;
    lines.splice(at, 0, ...noteLines);
    return lines.join('\n');
  }
  // Set a setting line ('flow opacity 0.6'): change the line of that setting, or add one at the end.
  function setSettingLine(source, name, valueText) {
    const text = `${name.replace(/_/g, ' ')} ${valueText}`;
    const idx = parseSource(source).settingLines.get(name);
    if (idx === undefined && source.trim() === '') return text;
    return withLines(source, (lines) => {
      if (idx !== undefined) { lines[idx] = lead(lines[idx]) + text; return; }
      let at = lines.length;
      while (at > 0 && lines[at - 1].trim() === '') at -= 1;
      lines.splice(at, 0, text);
    });
  }
  // Take the lines of a setting away (the chart then uses the plugin default).
  function removeSettingLine(source, name) {
    let s = source;
    for (let k = 0, idx; k < 20 && (idx = parseSource(s).settingLines.get(name)) !== undefined; k += 1) s = deleteLine(s, idx);
    return s;
  }
  // Check a node name typed by the user. Returns an error text or null.
  function nodeNameProblem(name, isTarget) {
    const n = name.trim();
    if (!n) return 'Type a name.';
    if (/[[\]]/.test(n)) return 'The name must not contain [ or ].';
    if (/^(?::|\/\/|'|\.)/.test(n)) return 'The name must not start with : // \' or .';
    const s = isTarget && RE.targetSuffix.exec(n);
    return s && RE.colorOpacity.test(s[2]) ? 'The name must not end with a #code.' : null;
  }
  // Title, subtitle and notes are comment lines: '// title: text', '// subtitle: text' (first lines), '// note: text'.
  const META_RE = /^\/\/\s*(title|subtitle):\s?(.*)$/i;
  function splitMeta(source) {
    const meta = { title: null, subtitle: null };
    const body = [];
    String(source).split('\n').forEach((l) => {
      const m = META_RE.exec(l.trim());
      if (!m) body.push(l);
      else if (meta[m[1].toLowerCase()] == null) meta[m[1].toLowerCase()] = m[2].trim() || null;
    });
    while (body.length && body[0].trim() === '' && (meta.title || meta.subtitle)) body.shift();
    const text = body.join('\n');
    return { title: meta.title, subtitle: meta.subtitle, notes: parseSource(text).notes.join('\n').replace(/\s+$/, '') || null, body: text };
  }
  function joinMeta(d) {
    const body = setNotes(d.body, d.notes || '');
    const head = [d.title && `// title: ${d.title}`, d.subtitle && `// subtitle: ${d.subtitle}`].filter(Boolean).join('\n');
    if (!head) return body;
    return body.trim() ? `${head}\n${body}` : head;
  }

  /* ---------- 7. Find a sankey code block in note text ---------- */
  function findBlocks(text) {
    const lines = text.split('\n');
    const blocks = [];
    for (let i = 0; i < lines.length; i += 1) {
      const m = /^((?:[ \t]*>)*[ \t]*)(`{3,}|~{3,})[ \t]*([^\s`]*)(.*)$/.exec(lines[i].replace(/\r$/, ''));
      if (!m) continue;
      const [, prefix, fence, lang] = m;
      const closeRe = new RegExp(`^[ \\t]*\\${fence[0]}{${fence.length},}[ \\t]*$`);
      const prefixBare = prefix.replace(/[ \t]+$/, '');
      const strip = (l) => {
        const x = l.replace(/\r$/, '');
        if (x.startsWith(prefix)) return x.slice(prefix.length);
        if (prefixBare && x.startsWith(prefixBare)) return x.slice(prefixBare.length).replace(/^[ \t]/, '');
        return x.replace(/^(?:[ \t]*>)*[ \t]?/, '');
      };
      let j = i + 1; // the closing fence
      while (j < lines.length && !closeRe.test(strip(lines[j]))) j += 1;
      if (LANGS.includes(lang)) blocks.push({ open: i, close: j, prefix, content: lines.slice(i + 1, j).map(strip).join('\n'), lines });
      i = j;
    }
    return blocks;
  }
  const normalizeForCompare = (s) => String(s).split('\n').map((l) => l.replace(/\s+$/, '')).join('\n').replace(/\n+$/, '');
  function locateBlock(text, source, hintLine) {
    const want = normalizeForCompare(source);
    const matches = findBlocks(text).filter((b) => normalizeForCompare(b.content) === want);
    if (hintLine == null || matches.length < 2) return matches[0] || null;
    return matches.sort((a, b) => Math.abs(a.open - hintLine) - Math.abs(b.open - hintLine))[0];
  }
  const blockBody = (block, newSource) => (newSource === '' ? [] : newSource.split('\n').map((l) => (l === '' ? block.prefix.replace(/[ \t]+$/, '') : block.prefix + l)));
  function spliceBlock(text, block, newSource) {
    const lines = text.split(/\r?\n/);
    lines.splice(block.open + 1, block.close - block.open - 1, ...blockBody(block, newSource));
    return lines.join(text.includes('\r\n') ? '\r\n' : '\n');
  }
  return {
    LANGS, DEFAULT_SETTINGS, HELP, ep, parseSource, buildDiagram, makeConfig, makeNumberStyle, normalizeAmount, nodeNameProblem, locateBlock, blockBody, spliceBlock,
    normalizeForCompare, flowLineParts, setFlowParts, setFlowColor, deleteLine, addFlow, setNodeColor, setSettingLine, removeSettingLine, splitMeta, joinMeta,
  };
})();
/* ---------- Sankey Flow part: Obsidian side (charts are drawn in the frame of the graphs) ---------- */
const { section, edRow, textField, iconButton, addButton, colorField, deleteButton, hint, ctl } = OG;
const { ep } = SK;
const VALUE_POSITIONS = [['after', 'After the name'], ['before', 'Before the name'], ['below', 'Below the name'], ['above', 'Above the name']];

// Chart options in the edit panel: [setting, label, kind, extra]. Kinds: int, range, yn, select, color, text.
const CHART_OPTIONS = [
  ['Size', [['size_h', 'Height (px)', 'int', { min: 40, max: 10000 }], ['size_w', 'Maximum width (px)', 'int', { min: 40, max: 10000, empty: 'Note width' }]]],
  ['Layout', [
    ['layout_order', 'Order', 'select', [['automatic', 'Automatic'], ['exact', 'Order of the lines']]],
    ['layout_justifyorigins', 'Start nodes in the first column', 'yn'], ['layout_justifyends', 'End nodes in the last column', 'yn'],
    ['layout_reversegraph', 'Right to left', 'yn'],
    ['layout_attachincompletesto', 'Flows on unbalanced nodes', 'select', [['nearest', 'Nearest'], ['leading', 'Leading'], ['trailing', 'Trailing']]],
  ]],
  ['Flows', [
    ['flow_curvature', 'Curviness', 'range', { min: 0.1, max: 0.9, step: 0.04, text: (v) => (v <= 0.1 ? 'straight' : v.toFixed(2)) }],
    ['flow_opacity', 'Opacity', 'range', { min: 0, max: 1, step: 0.05 }], ['flow_color', 'Default color', 'color'],
  ]],
  ['Nodes', [
    ['node_color', 'Default color', 'color'], ['node_w', 'Width (px)', 'int', { min: 0, max: 200 }], ['node_h', 'Height', 'range', { min: 0, max: 100, step: 1 }],
    ['node_spacing', 'Spacing', 'range', { min: 0, max: 100, step: 1 }], ['node_opacity', 'Opacity', 'range', { min: 0, max: 1, step: 0.05 }],
    ['node_border', 'Border (px)', 'int', { min: 0, max: 20 }],
  ]],
  ['Labels', [
    ['labels_hide', 'Hide labels', 'yn'], ['labelname_size', 'Text size (px)', 'int', { min: 6, max: 100 }],
    ['labelname_weight', 'Names', 'select', [['400', 'Normal'], ['700', 'Bold']]], ['labelvalue_appears', 'Show numbers', 'yn'],
    ['labelvalue_position', 'Number position', 'select', VALUE_POSITIONS], ['labels_highlight', 'Label background', 'range', { min: 0, max: 1, step: 0.05 }],
    ['labels_magnify', 'Bigger labels for big nodes', 'range', { min: 50, max: 150, step: 5 }],
    ['labelposition_autoalign', 'Labels of middle nodes', 'select', [['-1', 'Before the node'], ['0', 'On the node'], ['1', 'After the node']]],
  ]],
  ['Numbers', [
    ['value_prefix', 'Text before', 'text', { placeholder: 'for example $' }], ['value_suffix', 'Text after', 'text', { placeholder: 'for example  kg' }],
    ['value_format', 'Format', 'select', [[',.', '1,000.5'], ['.,', '1.000,5'], [' .', '1 000.5'], [' ,', '1 000,5'], ['X.', '1000.5'], ['X,', '1000,5']]],
    ['labelvalue_fullprecision', 'Keep 0s at the end of decimals', 'yn'],
  ]],
];

function optionValueText(kind, v) {
  if (kind === 'yn') return v ? 'y' : 'n';
  // Text and values like ',.' need quotes (a setting line without quotes takes only letters, digits, . - and #).
  if (kind === 'text' || (kind === 'select' && !/^#?[\w.-]+$/.test(String(v)))) return `'${String(v).replace(/'/g, "''")}'`;
  if (kind === 'range') return String(Math.round(Number(v) * 100) / 100);
  return String(v);
}

const isMobileDoc = (doc) => !!((Platform && Platform.isMobile) || (doc.body && doc.body.classList.contains('is-mobile')));
function fontFor(root, face) {
  const v = face === 'monospace' ? 'var(--font-monospace)' : face === 'serif' ? 'serif' : 'var(--font-interface)';
  if (v === 'serif') return { css: v, canvas: 'serif' };
  const probe = h('span', null, root);
  Object.assign(probe.style, { fontFamily: v, position: 'absolute', visibility: 'hidden' });
  const fam = (root.ownerDocument.defaultView || window).getComputedStyle(probe).fontFamily || 'sans-serif';
  probe.remove();
  return { css: v, canvas: fam };
}
let measureCtx = null;
function measurer(doc, family) {
  if (!measureCtx) { try { measureCtx = doc.createElement('canvas').getContext('2d'); } catch (e) { measureCtx = null; } }
  return (txt, size, weight) => {
    if (!measureCtx) return txt.length * size * 0.55;
    measureCtx.font = `${weight} ${size}px ${family}`;
    return measureCtx.measureText(txt).width;
  };
}

function drawDiagram(canvas, d, fontCss) {
  const svg = svgEl('svg', { width: d.width, height: d.height, viewBox: `0 0 ${d.width} ${d.height}`, class: 'sankey-flow-svg', role: 'img' }, canvas);
  svg.style.fontFamily = fontCss;
  const main = svgEl('g', { transform: `translate(${ep(d.offsetX)},${ep(d.offsetY)})` }, svg);
  const [flowsG, nodesG, labelsG] = ['links', 'nodes', 'labels'].map((k) => svgEl('g', { class: `sankey-flow-${k}` }, main));
  d.flows.forEach((f) => {
    const g = svgEl('g', { class: 'sankey-flow-link', 'data-flow': f.index, 'data-key': `f${f.index}` }, flowsG);
    g.style.setProperty('--sf-op', String(f.opacity));
    g.style.setProperty('--sf-op-hover', String(0.5 + f.opacity / 2));
    const p = svgEl('path', { class: 'sankey-flow-path', d: f.d, fill: f.renderAs === 'curved' ? 'none' : f.color, stroke: f.color, 'stroke-width': ep(f.strokeWidth) }, g);
    p.style.opacity = 'var(--sf-op)';
    if (f.dy < 8) svgEl('path', { class: 'sankey-flow-hit', d: f.hit, fill: 'none', stroke: 'transparent', 'stroke-width': 8 }, g);
    svgEl('title', null, g).textContent = f.tip;
  });
  d.nodes.forEach((n) => {
    const r = svgEl('rect', {
      class: 'sankey-flow-node', 'data-node': n.index, 'data-key': `n${n.index}`,
      x: ep(n.x), y: ep(n.y), width: ep(n.w), height: ep(Math.max(n.h, 0.5)), fill: n.color, 'fill-opacity': n.opacity,
    }, nodesG);
    if (n.border > 0) attrs(r, { stroke: n.borderColor, 'stroke-width': n.border });
    svgEl('title', null, r).textContent = n.tip;
  });
  d.nodes.filter((n) => n.label).forEach((n) => {
    const L = n.label;
    const g = svgEl('g', { class: 'sankey-flow-label', 'data-node': n.index }, labelsG);
    if (L.bg.opacity > 0) svgEl('rect', { class: 'sankey-flow-label-bg', x: ep(L.bg.x), y: ep(L.bg.y), width: ep(L.bg.w), height: ep(L.bg.h), rx: 3, 'fill-opacity': L.bg.opacity }, g);
    L.lines.forEach((ln) => {
      const t = svgEl('text', { x: ep(L.x), y: ep(ln.cy), 'text-anchor': L.anchor, 'dominant-baseline': 'central' }, g);
      ln.pieces.forEach((p) => {
        const ts = Object.assign(svgEl('tspan', { 'font-size': `${ep(p.size)}px`, 'font-weight': p.weight }, t), { textContent: p.txt });
        if (p.kind === 'value') attrs(ts, { class: 'sankey-flow-value', 'data-value-node': n.index, 'data-key': `v${n.index}` });
      });
    });
  });
  return svg;
}

function drawMessages(root, parsed) {
  const w = parsed.warnings;
  if (!w.length) return;
  const box = h('div', 'sankey-flow-msg', root);
  w.slice(0, 5).forEach((x) => h('div', null, box, `Line ${x.line + 1}: ${x.text}`));
  if (w.length > 5) h('div', null, box, `${w.length - 5} more lines not read.`);
}

// Draw again when the width of the graph area changes.
function watchWidth(stage, g) {
  stage.sfWidth = Math.floor(stage.clientWidth);
  if (stage.sfObserver) return;
  const win = stage.ownerDocument.defaultView || window;
  const RO = win.ResizeObserver || (typeof ResizeObserver !== 'undefined' ? ResizeObserver : null);
  if (!RO) return;
  stage.sfObserver = new RO(() => {
    const w = Math.floor(stage.clientWidth);
    if (w > 0 && w !== stage.sfWidth) {
      stage.sfWidth = w;
      win.requestAnimationFrame(() => { if (stage.isConnected) g.update(() => {}); });
    }
  });
  stage.sfObserver.observe(stage);
}

function copyText(text) {
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(() => new Notice(`Copied: ${text}`, 2000), () => new Notice('Copy failed.'));
      return;
    }
  } catch (e) { /* no clipboard */ }
  new Notice('Copy failed.');
}

// Changes the block text with fn(body) -> new body (null: no change).
const edit = (g, fn, o) => g.update((dd) => { const next = fn(dd.body); if (next != null) dd.body = next; }, o);

// The "sankey" graph type for the frame.
function makeSankeyType(plugin) {
  const config = (body) => {
    const parsed = SK.parseSource(body);
    return { parsed, cfg: SK.makeConfig(parsed.settings, plugin.settings) };
  };
  const focusFlow = (g, line, field) => {
    const el = g.frame.querySelector(`[data-og-key="flow-${line}-${field || 'amount'}"]`);
    if (!el) return;
    el.focus({ preventScroll: true });
    if (el.scrollIntoView) el.scrollIntoView({ block: 'nearest' });
    if (el.select) el.select();
  };

  // Edit mode: click a flow or a number = change the amount (in the edit panel);
  // right-click (long press on a phone) a flow or a node = color, delete.
  function wireEdit(root, d, parsed, g) {
    const flowOf = (i) => d.flows.find((f) => f.index === i);
    const nodeOf = (i) => d.nodes.find((n) => n.index === i);
    let lpTimer = null, lpStart = null, lpFired = 0;
    const cancelLp = () => { if (lpTimer) { clearTimeout(lpTimer); lpTimer = null; } };
    const flowMenu = (ev, f, anchor) => g.menu(ev, [
      { title: `${f.sourceName} → ${f.targetName}: ${d.fmt(f.value)}`, disabled: true },
      { separator: true },
      { title: 'Change amount', icon: 'pencil', onClick: () => focusFlow(g, f.line) },
      { title: 'Color…', icon: 'palette', onClick: () => g.pickColor(f.ownColor || f.color, (c) => edit(g, (b) => SK.setFlowColor(b, f.line, c)), anchor) },
      ...(f.ownColor ? [{ title: 'Default color', icon: 'rotate-ccw', onClick: () => edit(g, (b) => SK.setFlowColor(b, f.line, null), { editor: true }) }] : []),
      { separator: true },
      { title: 'Delete flow', icon: 'trash-2', warning: true, onClick: () => edit(g, (b) => SK.deleteLine(b, f.line), { editor: true }) },
    ]);
    const nodeMenu = (ev, n, anchor) => {
      const pn = parsed.nodes.get(n.name);
      g.menu(ev, [
        { title: `${n.name}: ${d.fmt(n.value)}`, disabled: true },
        { separator: true },
        { title: 'Color…', icon: 'palette', onClick: () => g.pickColor((pn && pn.color) || n.color, (c) => edit(g, (b) => SK.setNodeColor(b, n.name, c)), anchor) },
        ...(pn && pn.color ? [{ title: 'Default color', icon: 'rotate-ccw', onClick: () => edit(g, (b) => SK.setNodeColor(b, n.name, null), { editor: true }) }] : []),
      ]);
    };
    const openMenu = (t, ev) => {
      if (t.hasAttribute('data-flow')) { const f = flowOf(Number(t.getAttribute('data-flow'))); if (f) flowMenu(ev, f, t); return; }
      const n = nodeOf(Number(t.getAttribute('data-node')));
      if (n) nodeMenu(ev, n, t);
    };
    const target = (e, sel) => e.target.closest && e.target.closest(sel);

    root.addEventListener('click', (e) => {
      if (Date.now() - lpFired < 700) { e.preventDefault(); return; }
      const v = target(e, '[data-value-node]');
      if (v) {
        const n = nodeOf(Number(v.getAttribute('data-value-node')));
        if (!n) return;
        const refs = n.flowRefs.map((r) => flowOf(r.flow)).filter(Boolean).sort((a, b) => a.line - b.line);
        if (refs.length === 1) { focusFlow(g, refs[0].line); return; }
        g.menu(e, refs.map((f) => {
          const incoming = f.targetName === n.name;
          return { title: `${incoming ? `From ${f.sourceName}` : `To ${f.targetName}`}: ${d.fmt(f.value)}`, icon: incoming ? 'arrow-right-to-line' : 'arrow-right-from-line', onClick: () => focusFlow(g, f.line) };
        }));
        return;
      }
      const fl = target(e, '[data-flow]');
      const f = fl && flowOf(Number(fl.getAttribute('data-flow')));
      if (f) focusFlow(g, f.line);
    });
    root.addEventListener('contextmenu', (e) => {
      const t = target(e, '[data-flow],[data-node]');
      if (!t) return;
      e.preventDefault();
      e.stopPropagation();
      cancelLp();
      if (Date.now() - lpFired < 1000) return;
      lpFired = Date.now();
      openMenu(t, e);
    });
    root.addEventListener('pointerdown', (e) => {
      const t = e.pointerType !== 'mouse' && target(e, '[data-flow],[data-node]');
      if (!t) return;
      cancelLp();
      lpStart = { x: e.clientX, y: e.clientY };
      lpTimer = setTimeout(() => { lpTimer = null; lpFired = Date.now(); openMenu(t, { clientX: lpStart.x, clientY: lpStart.y, target: t }); }, 500);
    });
    root.addEventListener('pointermove', (e) => { if (lpTimer && lpStart && Math.hypot(e.clientX - lpStart.x, e.clientY - lpStart.y) > 10) cancelLp(); });
    root.addEventListener('pointerup', cancelLp);
    root.addEventListener('touchend', (e) => { if (Date.now() - lpFired < 700 && e.cancelable) e.preventDefault(); }, { passive: false });
  }

  return {
    render(stage, data, g) {
      const doc = stage.ownerDocument;
      watchWidth(stage, g);
      const root = h('div', `sankey-flow${g.editing ? ' is-editing' : ''}`, stage);
      // Keep clicks away from the editor (Live Preview).
      ['mousedown', 'pointerdown', 'mouseup', 'dblclick'].forEach((t) => root.addEventListener(t, (e) => e.stopPropagation()));
      const width = Math.floor(stage.clientWidth);
      if (!width) return; // not visible yet: the width watcher draws it
      const { parsed, cfg } = config(data.body);
      const font = fontFor(root, cfg.labels_fontface);
      const measure = measurer(doc, font.canvas);
      let d, wide = false;
      try {
        d = SK.buildDiagram(parsed, cfg, measure, width);
        // Phone, narrow screen: make the chart wider (it scrolls sideways).
        if (!d.empty && d.minWidth > d.width && isMobileDoc(doc)) {
          const dw = SK.buildDiagram(parsed, cfg, measure, d.minWidth);
          if (dw.width > d.width) { d = dw; wide = true; }
        }
      } catch (err) {
        console.error('Sankey Flow: render failed', err);
        h('div', 'sankey-flow-empty', root, 'Cannot draw this diagram. See the console for details.');
        return;
      }
      root.classList.toggle('is-wide', wide);
      const canvas = h('div', 'sankey-flow-canvas', root);
      if (d.empty) h('div', 'sankey-flow-empty', canvas, g.editing ? 'No flows. Use "Add flow" below.' : 'No flows. Click Edit to add one.');
      else {
        drawDiagram(canvas, d, font.css);
        if (g.editing) wireEdit(root, d, parsed, g);
      }
      drawMessages(root, parsed);
    },

    editor(el, data, g) {
      const { parsed, cfg } = config(data.body);
      const numberStyle = SK.makeNumberStyle(cfg, parsed.maxDecimals);
      const base = SK.makeConfig({}, plugin.settings); // plugin defaults (no lines in the block)
      const listId = `sankey-flow-names-${Math.random().toString(36).slice(2)}`;
      const names = (body) => Array.from(SK.parseSource(body).nodes.keys());

      // ----- Flows -----
      const fs = section(el, 'Flows');
      const dl = h('datalist', null, fs);
      dl.id = listId;
      const fillNames = (list) => { dl.textContent = ''; list.forEach((n) => { h('option', null, dl).value = n; }); };
      fillNames(names(data.body));
      const flows = parsed.flows.slice().sort((a, b) => a.line - b.line);
      if (flows.length) {
        const head = edRow(fs, 'sankey-flow-ed-head');
        ['From', 'Amount', 'To'].forEach((t) => h('span', `sankey-flow-ed-col sankey-flow-ed-${t.toLowerCase()}`, head, t));
      }
      const nameInput = (row, f, key, value, isTarget) => {
        const inp = textField(row, `flow-${f.line}-${key}`, value, isTarget ? 'To' : 'From', (v) => {
          const problem = SK.nodeNameProblem(v, isTarget);
          inp.classList.toggle('is-invalid', !!problem);
          inp.title = problem || '';
          if (!problem) edit(g, (b) => SK.setFlowParts(b, f.line, { [key]: v.trim() }));
        }, { cls: 'sankey-flow-ed-name', label: isTarget ? 'To node' : 'From node' });
        inp.setAttribute('list', listId);
      };
      flows.forEach((f) => {
        const r = edRow(fs, 'sankey-flow-ed-flow');
        nameInput(r, f, 'from', f.sourceRaw, false);
        const amt = textField(r, `flow-${f.line}-amount`, f.amount, '100', (v) => {
          const a = SK.normalizeAmount(v, numberStyle);
          amt.classList.toggle('is-invalid', a === null);
          amt.title = a === null ? 'Type a number, * (what is left) or ? (what is needed)' : '';
          if (a !== null) edit(g, (b) => SK.setFlowParts(b, f.line, { amount: a }));
        }, { cls: 'og-num sankey-flow-ed-amount', label: 'Amount' });
        amt.setAttribute('inputmode', 'decimal');
        nameInput(r, f, 'to', f.targetRaw, true);
        colorField(r, g, `flow-${f.line}-color`, () => { const p = SK.flowLineParts(data.body, f.line); return p ? p.color : null; }, () => cfg.flow_color,
          (v) => edit(g, (b) => SK.setFlowColor(b, f.line, v)));
        deleteButton(r, g, `flow-${f.line}-del`, 'Delete flow', () => {
          const rest = flows.filter((x) => x !== f);
          const nextFocus = rest.length ? rest[Math.min(flows.indexOf(f), rest.length - 1)] : null;
          edit(g, (b) => SK.deleteLine(b, f.line), { editor: true, focus: nextFocus ? `flow-${nextFocus.line > f.line ? nextFocus.line - 1 : nextFocus.line}-from` : 'flow-add' });
        });
      });
      addButton(fs, g, 'flow-add', 'Add flow', false, () => {
        const used = new Set(names(data.body));
        let k = 1;
        let to = 'New node';
        while (used.has(to)) { k += 1; to = `New node ${k}`; }
        const next = SK.addFlow(data.body, flows.length ? flows[flows.length - 1].sourceRaw : 'Source', '100', to);
        g.update((dd) => { dd.body = next; }, { editor: true, focus: `flow-${Math.max(...SK.parseSource(next).flows.map((x) => x.line))}-to` });
      });

      // ----- Nodes -----
      const nodeBox = h('div', 'sankey-flow-ed-nodes', section(el, 'Nodes'));
      let nodeNames = '';
      const drawNodes = (body) => {
        const list = names(body);
        nodeNames = list.join('\n');
        nodeBox.textContent = '';
        if (!list.length) { hint(nodeBox, 'Nodes come from the flows.'); return; }
        list.forEach((name) => {
          const r = edRow(nodeBox, 'sankey-flow-ed-node');
          colorField(r, g, `node-${name}-color`, () => { const n = SK.parseSource(data.body).nodes.get(name); return n ? n.color : null; }, () => cfg.node_color,
            // Taking a color line away moves the lines below it: then build the panel again.
            (v) => edit(g, (b) => SK.setNodeColor(b, name, v), v == null ? { editor: true, focus: `node-${name}-color` } : {}));
          h('span', 'sankey-flow-ed-node-name', r, name);
        });
      };
      drawNodes(data.body);
      g.onChange((dd) => {
        const list = names(dd.body);
        if (list.join('\n') === nodeNames) return;
        fillNames(list);
        if (!nodeBox.contains(document.activeElement)) drawNodes(dd.body);
      });

      // ----- Chart options -----
      const cols = h('div', 'og-ed-cols sankey-flow-ed-options', el);
      const resets = [];
      CHART_OPTIONS.forEach(([title, opts]) => {
        const sec = section(cols, title);
        opts.forEach(([name, label, kind, extra]) => {
          const key = `opt-${name}`;
          const r = edRow(sec, 'sankey-flow-ed-opt');
          h('span', 'sankey-flow-ed-label', r, label);
          const write = (valueText) => edit(g, (b) => SK.setSettingLine(b, name, valueText));
          const cur = cfg[name];
          if (kind === 'color') {
            colorField(r, g, key, () => SK.parseSource(data.body).settings[name] || null, () => base[name],
              (v) => edit(g, (b) => (v ? SK.setSettingLine(b, name, v) : SK.removeSettingLine(b, name))));
            return;
          }
          let control;
          if (kind === 'int') {
            control = textField(r, key, name === 'size_w' && !cfg.hasWidth ? '' : cur, (extra && extra.empty) || '', (v) => {
              const n = Number(v);
              const ok = v.trim() !== '' && Number.isInteger(n) && n >= extra.min && n <= extra.max;
              control.classList.toggle('is-invalid', v.trim() !== '' && !ok);
              if (ok) write(String(n));
            }, { type: 'number', min: extra.min, max: extra.max, step: 1, cls: 'og-num', label });
          } else if (kind === 'range') {
            control = ctl('input', 'sankey-flow-ed-range', r, { type: 'range', min: String(extra.min), max: String(extra.max), step: String(extra.step), value: String(cur) }, key, label);
            const out = h('span', 'sankey-flow-ed-value', r);
            const show = (v) => { out.textContent = extra.text ? extra.text(v) : String(Math.round(v * 100) / 100); };
            show(Number(cur));
            control.addEventListener('input', () => { const v = Number(control.value); show(v); write(optionValueText('range', v)); });
          } else if (kind === 'yn') {
            control = ctl('input', 'sankey-flow-ed-check', r, { type: 'checkbox', checked: !!cur }, key, label);
            control.addEventListener('change', () => write(optionValueText('yn', control.checked)));
          } else if (kind === 'select') {
            control = ctl('select', 'dropdown sankey-flow-ed-select', r, {}, key, label);
            extra.forEach(([v, t]) => { h('option', null, control, t).value = v; });
            control.value = String(cur);
            control.addEventListener('change', () => write(optionValueText('select', control.value)));
          } else if (kind === 'text') {
            textField(r, key, cur, (extra && extra.placeholder) || '', (v) => {
              edit(g, (b) => (v === '' ? SK.removeSettingLine(b, name) : SK.setSettingLine(b, name, optionValueText('text', v))));
            }, { cls: 'sankey-flow-ed-text', label });
          }
          const reset = iconButton(r, g, `${key}-reset`, 'Use the default', 'rotate-ccw', '↺', () => edit(g, (b) => SK.removeSettingLine(b, name), { editor: true, focus: key }), 'og-reset');
          reset.hidden = !(name in parsed.settings);
          resets.push([name, reset]);
        });
      });
      g.onChange((dd) => {
        const st = SK.parseSource(dd.body).settings;
        resets.forEach(([name, b]) => { b.hidden = !(name in st); });
      });

      hint(el, 'Edit mode: click a flow or a number in the chart to change its amount. Right-click a flow or a node (long press on a phone) for its color, or to delete a flow. The options above change only this chart; the defaults for all charts are in the plugin settings.');

      // ----- Code block syntax (help) -----
      const det = h('details', 'sankey-flow-help', el);
      h('summary', 'sankey-flow-help-title', det, 'Code block syntax');
      h('div', 'sankey-flow-help-hint', det, 'You can also type these lines in the code block. Click a line to copy it.');
      SK.HELP.forEach(([title, rows]) => {
        h('div', 'sankey-flow-help-section', det, title);
        const table = h('div', 'sankey-flow-help-rows', det);
        rows.forEach(([code, text]) => {
          const row = h('div', 'sankey-flow-help-row', table);
          if (code) {
            const c = Object.assign(h('code', 'sankey-flow-help-code', row, code), { title: 'Copy' });
            c.addEventListener('click', () => copyText(code));
          } else row.classList.add('is-text');
          h('div', 'sankey-flow-help-text', row, text);
        });
      });
    },
  };
}

// One sankey code block. The block text is found again by its content (and line), so edits work while it moves.
class SankeyView extends BlockView {
  constructor(plugin, el, source, ctx) {
    super(plugin, el, source, ctx);
    this.writeQueue = Promise.resolve();
  }
  onunload() {
    super.onunload();
    const stage = this.api && this.api.frame.querySelector('.og-stage');
    if (stage && stage.sfObserver) stage.sfObserver.disconnect();
  }
  render() { this.api = OG.renderFrame(this.containerEl, 'sankey', SK.splitMeta(this.source), frameOpts(this)); }
  save(d) {
    const next = SK.joinMeta(d);
    this.writeQueue = this.writeQueue.then(async () => {
      if (SK.normalizeForCompare(next) === SK.normalizeForCompare(this.source)) return false;
      const ok = await this.plugin.replaceBlock(this.ctx.sourcePath, this.source, next, this.line(), this.containerEl);
      if (ok) this.source = next;
      return ok;
    }).catch(() => false);
    return this.writeQueue;
  }
}

class SankeySettingTab extends PartSettingTab {
  display() {
    const { containerEl, plugin } = this;
    const s = plugin.settings;
    const save = () => plugin.saveSettings();
    const row = (name, desc) => new Setting(containerEl).setName(name).setDesc(desc);
    const heading = (name) => { const st = new Setting(containerEl).setName(name); if (st.setHeading) st.setHeading(); };
    const number = (name, desc, key, min, max) => row(name, desc).addText((t) => {
      if (t.inputEl) Object.assign(t.inputEl, { type: 'number', min: String(min), max: String(max) });
      t.setValue(String(s[key])).onChange((v) => {
        const n = parseInt(v, 10);
        if (n >= min && n <= max) { s[key] = n; save(); }
      });
    });
    const choice = (name, desc, key, options) => row(name, desc).addDropdown((d) => {
      options.forEach(([v, label]) => d.addOption(v, label));
      d.setValue(s[key]).onChange((v) => { s[key] = v; save(); });
    });
    const slider = (name, desc, key, min, max, step) => row(name, desc).addSlider((sl) => sl.setLimits(min, max, step).setValue(s[key]).setDynamicTooltip()
      .onChange((v) => { s[key] = Math.round(v * 100) / 100; save(); }));
    const color = (name, desc, key) => row(name, desc).addColorPicker((c) => c.setValue(s[key]).onChange((v) => { s[key] = v; save(); }));

    containerEl.textContent = '';
    containerEl.createEl('p', { cls: 'setting-item-description', text: 'Defaults for all charts. The Edit panel of a chart (or a line in its code block, for example "size h 300") changes only that chart.' });
    heading('Chart');
    number('Height', 'Height in pixels. Line: "size h".', 'height', 40, 10000);
    number('Maximum width', 'Maximum width in pixels. 0 = width of the note. Line: "size w".', 'maxWidth', 0, 10000);
    choice('Layout order', 'Exact = use the order of the lines. Line: "layout order".', 'layoutOrder', [['exact', 'Exact'], ['automatic', 'Automatic']]);
    heading('Flows');
    slider('Curviness', '0.1 = straight flows. Line: "flow curvature".', 'curvature', 0.1, 0.9, 0.04);
    color('Flow color', 'Color of flows that have no color of their own. Line: "flow color".', 'flowColor');
    slider('Flow opacity', '0 = not visible, 1 = solid. Line: "flow opacity".', 'flowOpacity', 0, 1, 0.05);
    heading('Nodes');
    color('Node color', 'Color of nodes that have no color of their own. Line: "node color".', 'nodeColor');
    slider('Node spacing', 'Space between nodes, 0 to 100. Line: "node spacing".', 'nodeSpacing', 0, 100, 1);
    heading('Labels');
    number('Label size', 'Text size of the labels in pixels. Line: "labelname size".', 'labelSize', 6, 100);
    choice('Number position', 'Place of the number. Line: "labelvalue position".', 'valuePosition', VALUE_POSITIONS);
    row('Reset', 'Set all values on this page back to the defaults.').addButton((b) => b.setButtonText('Reset').onClick(() => {
      Object.assign(s, SK.DEFAULT_SETTINGS);
      save();
      this.display();
    }));
  }
}

class SankeyPart extends Plugin {
  async onload() {
    this.settings = Object.assign({}, SK.DEFAULT_SETTINGS, (await this.loadData()) || {});
    OG.registerType('sankey', makeSankeyType(this));
    for (const lang of SK.LANGS) this.registerMarkdownCodeBlockProcessor(lang, (source, el, ctx) => { ctx.addChild(new SankeyView(this, el, source, ctx)); });
    this.addSettingTab(new SankeySettingTab(this.app, this));
    this.addCommand({ id: 'insert-diagram', name: 'Insert diagram', editorCallback: (editor) => editor.replaceSelection('```sankey\nSource [100] Target\n```\n') });
    this.registerEvent(this.app.workspace.on('css-change', () => this.rerenderAll()));
  }
  async saveSettings() {
    await this.saveData(this.settings);
    this.rerenderAll();
  }
  rerenderAll() { for (const v of VIEWS) if (v instanceof SankeyView) v.refresh(); }
  findEditorView(file, el) {
    const views = this.app.workspace.getLeavesOfType('markdown').map((l) => l.view)
      .filter((v) => v && v.file && v.file.path === file.path && typeof v.getMode === 'function' && v.getMode() === 'source' && v.editor);
    return views.find((v) => v.containerEl && el && v.containerEl.contains(el)) || views[0] || null;
  }
  // Replace the text of one sankey block in a note: in the open editor (keeps undo), else in the file. Returns true on success.
  async replaceBlock(sourcePath, oldSource, newSource, hintLine, el) {
    const file = sourcePath ? this.app.vault.getAbstractFileByPath(sourcePath) : null;
    if (!(file instanceof TFile) || file.extension !== 'md') {
      new Notice('Sankey Flow: edits work only in Markdown notes.');
      return false;
    }
    const view = this.findEditorView(file, el);
    let ok = false;
    if (view) {
      const block = SK.locateBlock(view.editor.getValue(), oldSource, hintLine);
      if (block) {
        const body = SK.blockBody(block, newSource);
        view.editor.replaceRange(`\n${body.join('\n')}${body.length ? '\n' : ''}`, { line: block.open, ch: block.lines[block.open].length }, { line: block.close, ch: 0 });
        ok = true;
      }
    } else {
      await this.app.vault.process(file, (text) => {
        const block = SK.locateBlock(text, oldSource, hintLine);
        if (!block) return text;
        ok = true;
        return SK.spliceBlock(text, block, newSource);
      });
    }
    if (!ok) new Notice('Sankey Flow: the diagram text changed. Try again.');
    return ok;
  }
}

/* ---------- The plugin: the graphs part, plus Warframe Build Grid and Sankey Flow as child plugins ---------- */
const PARTS = [
  { id: 'warframe-build-grid', name: 'Warframe Build Grid', version: '0.8.0', Cls: WarframePart },
  { id: 'sankey-flow', name: 'Sankey Flow', version: '1.2.0', Cls: SankeyPart },
];
const copyJson = (v) => (v == null ? null : OG.clone(v));

module.exports = class ObsidianGraphsPlugin extends GraphsPart {
  async onload() {
    await super.onload();
    this.store = Object.assign({}, await this.loadData()); // part settings: key = part id
    this.parts = [];
    const enabled = this.app.plugins && this.app.plugins.enabledPlugins;
    for (const def of PARTS) {
      if (enabled && enabled.has && enabled.has(def.id)) {
        new Notice(`Obsidian Graphs: "${def.name}" is still on as a separate plugin, so its copy in Obsidian Graphs stays off. Turn off "${def.name}" in Settings → Community plugins, then turn Obsidian Graphs off and on.`, 20000);
        continue;
      }
      // A child plugin with its own id and name: commands, hotkeys and settings pages stay the same as in the old plugin.
      const part = new def.Cls(this.app, Object.assign({}, this.manifest, { id: def.id, name: def.name, version: def.version }));
      part.loadData = async () => copyJson(this.store[def.id]);
      part.saveData = async (data) => { this.store[def.id] = copyJson(data); await this.saveData(this.store); };
      const onload = part.onload.bind(part);
      part.onload = () => Promise.resolve().then(onload).catch((e) => {
        console.error(`[obsidian-graphs] ${def.name} failed to start`, e);
        new Notice(`Obsidian Graphs: ${def.name} failed to start. ${(e && e.message) || e}`);
      });
      this.parts.push(part);
      this.addChild(part); // loads it now; unloads with this plugin
    }
  }
};
