// =============================================================================
// OpenRagnarock — interface web.
//
// Tout le contenu (effets, réglages, styles) vient du catalogue envoyé par Rust :
// ajouter un effet côté Rust l'ajoute automatiquement ici.
//
// Rust → JS : OR.receive({type: "state" | "meters", ...})
// JS → Rust : window.ipc.postMessage(JSON.stringify({type: ..., ...}))
// Sans `window.ipc` (ouverture dans un navigateur), on charge dev-mock.js.
// =============================================================================
"use strict";

const S = { catalog: null, settings: null, style: null, audio: null, metronome: null };
const ui = { knobs: new Map(), pedals: new Map(), segs: new Map() };
let built = false;

const OR = (window.OR = { receive });

function send(msg) {
  if (window.ipc) window.ipc.postMessage(JSON.stringify(msg));
  else mock.send(msg);
}

function receive(msg) {
  if (msg.type === "state") {
    S.catalog = msg.catalog;
    S.settings = msg.settings;
    S.style = msg.style;
    S.audio = msg.audio;
    S.metronome = msg.metronome;
    S.instrument = msg.instrument || "bass";
    applySkin(msg.skin || "fenrir", false);
    if (!built) build();
    syncAll();
  } else if (msg.type === "meters") {
    onMeters(msg);
  }
}

// ----------------------------------------------------------------- utilitaires

const $ = (id) => document.getElementById(id);
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
function h(tag, cls, html) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (html != null) e.innerHTML = html;
  return e;
}

const FX_COLORS = {
  gate: "#8fa3b3", comp: "#4aa8ff", octave: "#7a7dff", envf: "#2fd0e0", pitch: "#b76bff",
  detune: "#d983ff", drive: "#ff6a3d", thrash: "#e01b24", amp: "#ff7a3d", gamp: "#ff7a3d", boost: "#f4511e", swell: "#80cbc4", wah: "#26a69a",
  ring: "#c0ca33", vibrato: "#ab47bc", rotary: "#8d6e63", cab: "#c7854f", eq: "#9fd65a",
  crush: "#ff3d7f", chorus: "#4fe0d0", flanger: "#3db8ff", phaser: "#6fd86f", trem: "#ffc23d",
  delay: "#9b7bff", reverb: "#5c9cff",
};
const CATEGORIES = [
  ["all", "Tous"], ["dynamics", "Dynamique"], ["drive", "Saturation"], ["filter", "Filtres"],
  ["pitch", "Pitch"], ["modulation", "Modulation"], ["space", "Espace"],
];
const catLabel = (id) => (CATEGORIES.find((c) => c[0] === id) || [, ""])[1];

const fxDef = (id) => S.catalog.fx.find((f) => f.id === id);
const fxState = (id) => S.settings.fx[id];

// Mêmes conversions que `ParamSpec` côté Rust.
function norm(p, v) {
  v = clamp(v, p.min, p.max);
  return p.log ? Math.log(v / p.min) / Math.log(p.max / p.min) : (v - p.min) / (p.max - p.min);
}
function denorm(p, n) {
  n = clamp(n, 0, 1);
  const v = p.log ? p.min * Math.pow(p.max / p.min, n) : p.min + n * (p.max - p.min);
  return p.choices.length ? Math.round(v) : v;
}
function fmt(p, v) {
  if (p.choices.length) return p.choices[Math.round(v)] ?? "?";
  switch (p.unit) {
    case "%": return `${Math.round(v * 100)} %`;
    case "": return v.toFixed(1);
    case "st": return `${v >= 0 ? "+" : ""}${Math.round(v)} st`;
    default: return Math.abs(v) >= 100 ? `${Math.round(v)} ${p.unit}` : `${v.toFixed(1)} ${p.unit}`;
  }
}

// ----------------------------------------------------------- info-bulle valeur

const tip = (() => {
  const el = h("div", "value-tip");
  el.hidden = true;
  document.body.appendChild(el);
  return {
    show(target, text) {
      const r = target.getBoundingClientRect();
      el.style.left = `${r.left + r.width / 2}px`;
      el.style.top = `${r.top}px`;
      el.textContent = text;
      el.hidden = false;
    },
    hide() { el.hidden = true; },
  };
})();

// --------------------------------------------------------------------- potard

/** Potard rotatif : glisser verticalement, molette, Maj = fin, double-clic = défaut. */
function knob({ spec, value, color, cls = "", label, onChange }) {
  const el = h("div", `knob ${cls}`);
  el.style.setProperty("--c", color);
  el.innerHTML = `
    <div class="knob-dial">
      <svg class="knob-ring" viewBox="0 0 100 100">
        <circle class="track" cx="50" cy="50" r="45" pathLength="100" stroke-dasharray="75 100"/>
        <circle class="value" cx="50" cy="50" r="45" pathLength="100" stroke-dasharray="0 100"/>
      </svg>
      <div class="knob-cap"></div>
    </div>
    <div class="knob-value"></div>
    <div class="knob-name"></div>`;
  const ring = el.querySelector(".value");
  const cap = el.querySelector(".knob-cap");
  const valueEl = el.querySelector(".knob-value");
  el.querySelector(".knob-name").textContent = label ?? spec.name;
  el.title = "Glisser · molette · Maj = fin · double-clic = défaut";

  let cur = value;
  let pos = norm(spec, value); // position continue (utile pour les pas discrets)

  function render() {
    const n = norm(spec, cur);
    ring.setAttribute("stroke-dasharray", `${(75 * n).toFixed(2)} 100`);
    cap.style.transform = `rotate(${-135 + 270 * n}deg)`;
    valueEl.textContent = fmt(spec, cur);
  }
  function apply(n, emit) {
    pos = clamp(n, 0, 1);
    const v = denorm(spec, pos);
    if (v !== cur) {
      cur = v;
      render();
      if (emit) onChange(v);
    }
  }

  el.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    el.setPointerCapture(e.pointerId);
    el.classList.add("active");
    pos = norm(spec, cur);
    let lastY = e.clientY;
    tip.show(el, fmt(spec, cur));
    const move = (ev) => {
      const dy = lastY - ev.clientY;
      lastY = ev.clientY;
      apply(pos + dy / (ev.shiftKey ? 900 : 180), true);
      tip.show(el, fmt(spec, cur));
    };
    const up = () => {
      el.classList.remove("active");
      tip.hide();
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  });
  el.addEventListener("dblclick", () => {
    pos = norm(spec, spec.default);
    cur = spec.default;
    render();
    onChange(cur);
  });
  el.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      pos = norm(spec, cur);
      apply(pos - Math.sign(e.deltaY) * (e.shiftKey ? 0.004 : 0.025), true);
      tip.show(el, fmt(spec, cur));
      clearTimeout(el._tipTimer);
      el._tipTimer = setTimeout(tip.hide, 700);
    },
    { passive: false },
  );

  render();
  return {
    el,
    set(v) {
      cur = v;
      pos = norm(spec, v);
      render();
    },
  };
}

// --------------------------------------------------------------- sélecteurs

/** Boutons segmentés. `options` = [[valeur, libellé], ...]. */
function seg(el, options, onPick) {
  el.innerHTML = "";
  const buttons = options.map(([value, label]) => {
    const b = h("button", "", label);
    b.type = "button";
    b.addEventListener("click", (e) => {
      e.preventDefault();
      onPick(value);
    });
    el.appendChild(b);
    return [value, b];
  });
  return {
    set(v) {
      for (const [value, b] of buttons) b.classList.toggle("on", value === v);
    },
    enable(v, on) {
      for (const [value, b] of buttons) if (value === v) b.disabled = !on;
    },
  };
}

// ------------------------------------------------------------- fader vertical

function fader(el, { label, min, max, onChange }) {
  el.innerHTML = `
    <div class="fader-label">${label}</div>
    <div class="fader-body">
      <div class="fader-slot"></div>
      <div class="fader-leds">${"<i></i>".repeat(18)}</div>
      <div class="fader-thumb"></div>
    </div>
    <div class="fader-value"></div>`;
  const body = el.querySelector(".fader-body");
  const thumb = el.querySelector(".fader-thumb");
  const valueEl = el.querySelector(".fader-value");
  const leds = [...el.querySelectorAll(".fader-leds i")];
  leds.forEach((l, i) => {
    if (i >= 15) l.classList.add("r");
    else if (i >= 12) l.classList.add("w");
  });
  let cur = 0;

  function render() {
    const n = (cur - min) / (max - min);
    thumb.style.top = `${(1 - n) * 100}%`;
    valueEl.textContent = `${cur >= 0 ? "+" : ""}${cur.toFixed(1)} dB`;
  }
  function fromY(clientY) {
    const r = body.getBoundingClientRect();
    const n = clamp(1 - (clientY - r.top) / r.height, 0, 1);
    cur = Math.round((min + n * (max - min)) * 2) / 2;
    render();
    onChange(cur);
  }
  body.addEventListener("pointerdown", (e) => {
    body.setPointerCapture(e.pointerId);
    fromY(e.clientY);
    const move = (ev) => fromY(ev.clientY);
    const up = () => {
      body.removeEventListener("pointermove", move);
      body.removeEventListener("pointerup", up);
    };
    body.addEventListener("pointermove", move);
    body.addEventListener("pointerup", up);
  });
  body.addEventListener("dblclick", () => {
    cur = 0;
    render();
    onChange(cur);
  });

  return {
    set(v) {
      cur = v;
      render();
    },
    level(n) {
      const lit = Math.round(n * leds.length);
      leds.forEach((l, i) => l.classList.toggle("on", i < lit));
    },
  };
}

// =============================================================================
// Construction de l'interface (une seule fois, à partir du catalogue)
// =============================================================================

function build() {
  built = true;
  buildTopbar();
  buildTuner();
  buildMetronome();
  buildDrum();
  buildChain();
  buildFaders();
  buildAmp();
  buildBoard();
  buildSettings();
}

function setParam(fx, param, value) {
  fxState(fx).params[param] = value;
  send({ type: "set_param", fx, param, value });
  syncPreset();
}

function setEnabled(fx, enabled) {
  fxState(fx).enabled = enabled;
  send({ type: "set_enabled", fx, enabled });
  syncPedal(fx);
  syncAmp();
  syncChain();
  syncTabs();
  syncPreset();
}

// --------------------------------------------------------------------- skins

/** Les skins disponibles (le style de chacun est dans skins.css). */
const SKINS = [
  { id: "fenrir", name: "Fenrir", desc: "Cuir noir, cuivre et givre", swatch: "linear-gradient(135deg, #0b0d12 0 40%, #c7854f 40% 65%, #6fd8ff 65%)" },
  { id: "cyber", name: "Cyberpunk", desc: "Néon, lignes de balayage, glitch", swatch: "linear-gradient(135deg, #06050c 0 35%, #ff2bd6 35% 65%, #00f0ff 65%)" },
  { id: "tweed", name: "Tweed 59", desc: "Ampli vintage, ivoire et ambre", swatch: "repeating-linear-gradient(45deg, #c8a46a 0 3px, #8a6a3a 3px 6px)" },
  { id: "inferno", name: "Inferno", desc: "Blackwork : encre, os et épines", swatch: "linear-gradient(135deg, #000 0 42%, #f0ebe3 42% 47%, #000 47% 72%, #8a8a8a 72% 75%, #000 75%)" },
  { id: "insanity", name: "Insanity", desc: "Black metal : épines, chaînes, sang", swatch: "linear-gradient(160deg, #000 0 38%, #d8d1c0 38% 44%, #000 44% 70%, #7a0000 70%)" },
];

// ------------------------------------------------- formes générées pour les skins

/** Générateur pseudo-aléatoire déterministe (mêmes formes à chaque lancement). */
function rng(seed) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Potard en étoile hérissée (clip-path). */
function starClip(points, inner) {
  const pts = [];
  for (let i = 0; i < points * 2; i++) {
    const a = (i / (points * 2)) * Math.PI * 2 - Math.PI / 2;
    const r = i % 2 === 0 ? 50 : inner;
    pts.push(`${(50 + r * Math.cos(a)).toFixed(2)}% ${(50 + r * Math.sin(a)).toFixed(2)}%`);
  }
  return `polygon(${pts.join(", ")})`;
}

/** Bord supérieur déchiqueté et symétrique (silhouette de l'ampli). */
function jaggedClip(teeth, depth, seed) {
  const rand = rng(seed);
  const half = Array.from({ length: Math.ceil(teeth / 2) }, () => rand());
  const heights = half.concat([...half].reverse()).slice(0, teeth);
  const pts = [`0 ${depth}px`];
  heights.forEach((h, i) => {
    const x0 = (i / teeth) * 100;
    const x1 = ((i + 0.5) / teeth) * 100;
    pts.push(`${x0.toFixed(2)}% ${depth}px`, `${x1.toFixed(2)}% ${(depth * (1 - (0.35 + 0.65 * h))).toFixed(1)}px`);
  });
  pts.push(`100% ${depth}px`, "100% 100%", "0 100%");
  return `polygon(${pts.join(", ")})`;
}

/**
 * Logo façon black metal : lettres déchiquetées (filtre SVG) hérissées d'épines,
 * parfaitement symétrique comme les logos du genre.
 */
function blackMetalLogo(text, color = "#0b0b0b") {
  const n = text.length;
  const letterW = 40;
  const W = n * letterW + 120;
  const H = 150;
  const base = 96;
  const cap = 52;
  const rand = rng(666);
  const spikes = [];
  const thorn = (x, y, dx, dy, w) => {
    // Épine fine : base large, pointe effilée.
    const len = Math.hypot(dx, dy);
    const nx = (-dy / len) * w, ny = (dx / len) * w;
    return `M${(x - nx).toFixed(1)} ${(y - ny).toFixed(1)} L${(x + dx).toFixed(1)} ${(y + dy).toFixed(1)} L${(x + nx).toFixed(1)} ${(y + ny).toFixed(1)} Z`;
  };
  const left = 60;
  for (let i = 0; i < Math.ceil(n / 2); i++) {
    const cx = left + i * letterW + letterW / 2;
    // Épines vers le haut et vers le bas, plus longues au centre.
    const center = 1 - Math.abs(i + 0.5 - n / 2) / (n / 2);
    for (const side of [-1, 1]) {
      const count = 1 + Math.floor(rand() * 2);
      for (let k = 0; k < count; k++) {
        const x = cx + (rand() - 0.5) * letterW * 0.7;
        const y = side < 0 ? base - cap + 2 : base - 2;
        const len = (10 + rand() * 24) * (0.6 + center);
        const dx = (rand() - 0.5) * 16;
        spikes.push([x, y, dx, side * len, 1.6 + rand() * 1.2]);
      }
    }
  }
  // Grandes épines horizontales aux extrémités et axe central.
  spikes.push([left + 6, base - cap / 2, -54, -6, 3], [left + 6, base - 8, -38, 14, 2.2]);
  spikes.push([W / 2, base - cap, 0, -40, 3], [W / 2, base, 0, 34, 2.6]);
  const paths = [];
  for (const [x, y, dx, dy, w] of spikes) {
    paths.push(thorn(x, y, dx, dy, w));
    if (x !== W / 2) paths.push(thorn(W - x, y, -dx, dy, w)); // miroir
  }
  return `
    <svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="xMidYMid meet">
      <g fill="${color}">
        <path d="${paths.join(" ")}" filter="url(#f-rough)"/>
        <text x="${W / 2}" y="${base}" text-anchor="middle" textLength="${n * letterW}" lengthAdjust="spacingAndGlyphs"
              font-family="Georgia, 'Times New Roman', serif" font-weight="900" font-size="${cap * 1.32}"
              filter="url(#f-shred)">${text}</text>
      </g>
    </svg>`;
}

function setupSkinShapes() {
  const root = document.documentElement.style;
  root.setProperty("--star-clip", starClip(12, 36));
  root.setProperty("--amp-clip", jaggedClip(34, 26, 13));
}

function applySkin(id, persist) {
  if (!SKINS.some((s) => s.id === id)) id = "fenrir";
  document.documentElement.dataset.skin = id;
  for (const b of document.querySelectorAll(".skin-item")) b.classList.toggle("on", b.dataset.skin === id);
  if (persist) send({ type: "set_skin", id });
}

function buildSkins() {
  const list = $("skin-list");
  for (const s of SKINS) {
    const b = h("button", "skin-item", `<div class="skin-swatch"></div><div><strong>${s.name}</strong><span>${s.desc}</span></div>`);
    b.dataset.skin = s.id;
    b.querySelector(".skin-swatch").style.background = s.swatch;
    b.addEventListener("click", () => {
      applySkin(s.id, true);
      $("skin-pop").hidden = true;
    });
    list.appendChild(b);
  }
  applySkin(document.documentElement.dataset.skin, false);
  $("open-skins").addEventListener("click", (e) => {
    e.stopPropagation();
    $("skin-pop").hidden = !$("skin-pop").hidden;
  });
  document.addEventListener("click", (e) => {
    if (!e.target.closest(".skin-menu")) $("skin-pop").hidden = true;
  });
}

// ------------------------------------------------------------------ en-tête

function buildTopbar() {
  setupSkinShapes();
  setupVisualizer();
  buildSkins();
  ui.instrument = seg($("instrument"), [["bass", "BASSE"], ["guitar", "GUITARE"]], selectInstrument);
  $("prev-style").addEventListener("click", () => drum.step(-1, true));
  $("next-style").addEventListener("click", () => drum.step(1, true));
  $("preset-mod").addEventListener("click", () => S.style && selectStyle(S.style));
  $("power").addEventListener("click", togglePower);
  $("open-settings").addEventListener("click", () => ($("settings").hidden = false));
}

function togglePower() {
  if (S.audio.running) send({ type: "stop" });
  else if (S.audio.input == null || S.audio.output == null) $("settings").hidden = false;
  else send({ type: "start" });
}

function selectStyle(id) {
  const st = S.catalog.styles.find((s) => s.id === id);
  if (!st) return;
  const keep = S.settings;
  S.settings = structuredClone(st.settings);
  S.settings.input_gain_db = keep.input_gain_db;
  S.settings.output_gain_db = keep.output_gain_db;
  S.settings.oversampling = keep.oversampling;
  S.style = id;
  S.instrument = st.instrument;
  send({ type: "set_style", id });
  syncAll();
}

/** Passe de la basse à la guitare (ou l'inverse) : on charge le 1er style de l'instrument. */
function selectInstrument(instrument) {
  if (instrument === S.instrument) return;
  const first = stylesFor(instrument)[0];
  if (!first) return;
  send({ type: "set_instrument", id: instrument });
  // Rust renvoie l'état complet ; on applique déjà localement pour la réactivité.
  const keep = S.settings;
  S.settings = structuredClone(first.settings);
  S.settings.input_gain_db = keep.input_gain_db;
  S.settings.output_gain_db = keep.output_gain_db;
  S.settings.oversampling = keep.oversampling;
  S.style = first.id;
  S.instrument = instrument;
  syncAll();
}

// ---------------------------------------------------------------- accordeur

function buildTuner() {
  const g = $("tuner-ticks");
  for (let c = -50; c <= 50; c += 5) {
    const a = ((c * 1.2) * Math.PI) / 180;
    const major = c % 25 === 0;
    const r1 = major ? 68 : 73;
    const x1 = 100 + r1 * Math.sin(a), y1 = 100 - r1 * Math.cos(a);
    const x2 = 100 + 82 * Math.sin(a), y2 = 100 - 82 * Math.cos(a);
    const line = document.createElementNS("http://www.w3.org/2000/svg", "line");
    Object.entries({ x1, y1, x2, y2 }).forEach(([k, v]) => line.setAttribute(k, v.toFixed(2)));
    line.setAttribute("class", major ? "tick major" : "tick");
    g.appendChild(line);
  }
  $("tuner").classList.add("idle");
}

function updateTuner(t) {
  const el = $("tuner");
  if (!t) {
    el.classList.add("idle");
    el.classList.remove("in-tune");
    $("tuner-note").textContent = "–";
    $("tuner-oct").textContent = "";
    $("tuner-hz").textContent = S.audio?.running ? "joue une corde" : "son arrêté";
    $("tuner-needle").style.transform = "rotate(0deg)";
    return;
  }
  el.classList.remove("idle");
  el.classList.toggle("in-tune", Math.abs(t.cents) < 3);
  $("tuner-note").textContent = t.note;
  $("tuner-oct").textContent = t.octave;
  $("tuner-hz").textContent = `${t.hz.toFixed(1)} Hz · ${t.cents >= 0 ? "+" : ""}${t.cents.toFixed(0)} ct`;
  $("tuner-needle").style.transform = `rotate(${clamp(t.cents, -50, 50) * 1.2}deg)`;
}

// ---------------------------------------------------------------- métronome

const metro = { on: false, bpm: 100, volume: 0.4, taps: [], lastTick: null };

function sendMetro() {
  send({ type: "metronome", on: metro.on, bpm: metro.bpm, volume: metro.volume });
  syncMetro();
}

function buildMetronome() {
  const setBpm = (v) => {
    metro.bpm = clamp(Math.round(v), 30, 300);
    sendMetro();
  };
  $("metro-minus").addEventListener("click", () => setBpm(metro.bpm - 1));
  $("metro-plus").addEventListener("click", () => setBpm(metro.bpm + 1));
  $("metro-play").addEventListener("click", () => {
    metro.on = !metro.on;
    sendMetro();
  });
  $("metro-tap").addEventListener("click", () => {
    const now = performance.now();
    metro.taps = metro.taps.filter((t) => now - t < 2500).concat(now);
    if (metro.taps.length >= 2) {
      const gaps = metro.taps.slice(1).map((t, i) => t - metro.taps[i]);
      setBpm(60000 / (gaps.reduce((a, b) => a + b) / gaps.length));
    }
  });
  const bpmEl = $("metro-bpm");
  bpmEl.addEventListener("pointerdown", (e) => {
    bpmEl.setPointerCapture(e.pointerId);
    let lastY = e.clientY;
    let acc = metro.bpm;
    const move = (ev) => {
      acc += (lastY - ev.clientY) / 3;
      lastY = ev.clientY;
      setBpm(acc);
    };
    const up = () => {
      bpmEl.removeEventListener("pointermove", move);
      bpmEl.removeEventListener("pointerup", up);
    };
    bpmEl.addEventListener("pointermove", move);
    bpmEl.addEventListener("pointerup", up);
  });
  bpmEl.addEventListener("wheel", (e) => {
    e.preventDefault();
    setBpm(metro.bpm - Math.sign(e.deltaY));
  }, { passive: false });
}

function syncMetro() {
  $("metro-bpm").textContent = metro.bpm;
  const play = $("metro-play");
  play.classList.toggle("active", metro.on);
  play.querySelector("span").textContent = metro.on ? "Stop" : "Jouer";
  play.querySelector("svg").innerHTML = metro.on ? '<path d="M7 6h4v12H7zM13 6h4v12h-4z"/>' : '<path d="M8 5v14l11-7z"/>';
}

function flashBeat(beat) {
  const dots = [...$("metro-beats").children];
  dots.forEach((d, i) => {
    d.classList.toggle("on", i === beat);
    d.classList.toggle("accent", i === 0);
  });
  clearTimeout(flashBeat.timer);
  flashBeat.timer = setTimeout(() => dots.forEach((d) => d.classList.remove("on")), 110);
}

// ------------------------------------------------------- roue des styles (tambour)

const drum = {
  pos: 0, // position continue, en « crans » (non bornée : la roue tourne à l'infini)
  step: null,
  settleTimer: null,
};

/** Styles de l'instrument joué, dans l'ordre du catalogue. */
const stylesFor = (instrument) => S.catalog.styles.filter((s) => s.instrument === instrument);

function buildDrum() {
  const itemH = 52;
  const cyl = $("drum-cyl");
  // Géométrie et contenu dépendent de l'instrument : reconstruits à chaque changement.
  let styles = [];
  let items = [];
  let n = 1;
  let stepDeg = 360;
  let radius = 0;

  const mod = (a) => ((a % n) + n) % n;
  function render() {
    cyl.style.transform = `translateZ(${-radius}px) rotateX(${drum.pos * stepDeg}deg)`;
    const sel = mod(Math.round(drum.pos));
    items.forEach((it, i) => it.classList.toggle("selected", i === sel));
    $("drum-desc").textContent = styles[sel]?.description ?? "";
  }
  function settle() {
    drum.pos = Math.round(drum.pos);
    render();
    const id = styles[mod(drum.pos)].id;
    if (id !== S.style) selectStyle(id);
  }
  function goTo(i, commit) {
    const cur = mod(Math.round(drum.pos));
    let d = i - cur;
    if (d > n / 2) d -= n;
    if (d < -n / 2) d += n;
    drum.pos = Math.round(drum.pos) + d;
    render();
    if (commit) settle();
  }
  drum.rebuild = (instrument) => {
    drum.instrument = instrument;
    styles = stylesFor(instrument);
    n = Math.max(styles.length, 1);
    stepDeg = 360 / n;
    radius = itemH / 2 / Math.tan(((stepDeg / 2) * Math.PI) / 180);
    cyl.innerHTML = "";
    items = styles.map((st, i) => {
      const it = h("div", "drum-item", `<span class="swatch"></span><span>${st.name}</span>`);
      it.style.setProperty("--c", st.color);
      it.style.transform = `rotateX(${-i * stepDeg}deg) translateZ(${radius}px)`;
      it.addEventListener("click", () => {
        if (drum.dragged) return;
        goTo(i, true);
      });
      cyl.appendChild(it);
      return it;
    });
    drum.pos = 0;
    render();
    // Bandeau défilant : l'instrument et ses styles, répétés pour une boucle sans couture.
    const words = [instrument === "guitar" ? "Guitare" : "Basse", ...styles.map((s) => s.name)];
    const line = words.map((w) => `<span>${w}</span>`).join("");
    $("marquee-track").innerHTML = line + line;
  };
  drum.step = (d, commit) => {
    drum.pos = Math.round(drum.pos) + d;
    render();
    clearTimeout(drum.settleTimer);
    if (commit) drum.settleTimer = setTimeout(settle, 260);
  };
  drum.show = (id) => {
    const i = styles.findIndex((s) => s.id === id);
    if (i >= 0) goTo(i, false);
  };
  drum.rebuild(S.instrument);

  const el = $("drum");
  el.addEventListener("wheel", (e) => {
    e.preventDefault();
    const now = performance.now();
    if (now - (drum.lastWheel || 0) < 90) return;
    drum.lastWheel = now;
    drum.step(Math.sign(e.deltaY), true);
  }, { passive: false });
  el.addEventListener("pointerdown", (e) => {
    const startY = e.clientY;
    const startPos = drum.pos;
    drum.dragged = false;
    const move = (ev) => {
      const dy = ev.clientY - startY;
      if (!drum.dragged && Math.abs(dy) > 4) {
        // On ne capture le pointeur qu'une fois le glissement commencé : un simple
        // clic doit rester un clic sur le style visé.
        drum.dragged = true;
        el.setPointerCapture(ev.pointerId);
        cyl.classList.add("dragging");
      }
      if (!drum.dragged) return;
      drum.pos = startPos - dy / itemH;
      render();
    };
    const up = () => {
      cyl.classList.remove("dragging");
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      if (drum.dragged) settle();
      setTimeout(() => (drum.dragged = false), 0);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
  });
}

// -------------------------------------------------------------- chaîne du signal

function buildChain() {
  $("all-off").addEventListener("click", () => {
    for (const f of S.catalog.fx) if (fxState(f.id).enabled) setEnabled(f.id, false);
  });
  ui.quality = seg($("quality"), [[1, "1x"], [2, "2x"], [4, "4x"]], (v) => {
    S.settings.oversampling = v;
    send({ type: "set_global", key: "oversampling", value: v });
    ui.quality.set(v);
  });
}

function syncChain() {
  const flow = $("chain-flow");
  flow.innerHTML = "";
  const node = (label, color, cls = "", fx) => {
    const n = h("span", `chain-node ${cls}`, `${color ? "<i></i>" : ""}${label}`);
    if (color) n.style.setProperty("--c", color);
    if (fx) {
      n.title = "Cliquer pour couper";
      n.addEventListener("click", () => setEnabled(fx, false));
    }
    return n;
  };
  const arrow = () => h("span", "chain-arrow", "›");
  flow.appendChild(node("Entrée", null, "io"));
  let count = 0;
  for (const f of S.catalog.fx) {
    if (!fxState(f.id).enabled) continue;
    count++;
    flow.appendChild(arrow());
    flow.appendChild(node(f.name, FX_COLORS[f.id], "", f.id));
  }
  flow.appendChild(arrow());
  flow.appendChild(node("Sortie", null, "io"));
  $("chain-count").textContent = `· ${count} actif${count > 1 ? "s" : ""}`;
}

// --------------------------------------------------------------------- faders

function buildFaders() {
  ui.faderIn = fader($("fader-in"), {
    label: "IN", min: -24, max: 24,
    onChange: (v) => {
      S.settings.input_gain_db = v;
      send({ type: "set_global", key: "input_gain_db", value: v });
    },
  });
  ui.faderOut = fader($("fader-out"), {
    label: "OUT", min: -36, max: 12,
    onChange: (v) => {
      S.settings.output_gain_db = v;
      send({ type: "set_global", key: "output_gain_db", value: v });
    },
  });
}

// ------------------------------------------------------------ tête d'ampli

/** Les deux têtes d'ampli : Fenrir (basse) et Skoll (guitare). */
const AMPS = {
  bass: { fx: "amp", name: "FENRIR", sub: "BASS AMPLIFIER · MK I", cabs: [0, 1, 2] },
  guitar: { fx: "gamp", name: "SKOLL", sub: "GUITAR AMPLIFIER · MK I", cabs: [3, 4, 5] },
};
const currentAmp = () => AMPS[S.instrument] || AMPS.bass;
/** Effets affichés sur la tête d'ampli plutôt que sur le pedalboard. */
const isPedal = (f) => !["amp", "gamp", "cab"].includes(f.id);

function buildAmp() {
  const amp = $("amp");
  amp.innerHTML = `
    <div class="amp-plate">
      <div class="amp-left">
        <div class="toggle-wrap">
          <button class="toggle" id="amp-power" title="Ampli : marche / arrêt"></button>
          <div class="toggle-labels"><span>ON</span><span>OFF</span></div>
        </div>
        <div class="jewel" id="amp-jewel"></div>
        <div class="amp-logo">
          <div class="amp-name" id="amp-name">FENRIR</div>
          <div class="amp-sub" id="amp-sub">BASS AMPLIFIER · MK I</div>
        </div>
        <div class="amp-logo-bm" id="amp-logo-bm"></div>
      </div>
      <div class="amp-knobs" id="amp-knobs-amp"></div>
      <div class="amp-knobs" id="amp-knobs-gamp"></div>
      <div class="amp-right">
        <div class="amp-caption amp-channel">CANAL</div>
        <div class="seg amp-channel" id="amp-channel"></div>
        <div class="amp-caption">BAFFLE</div>
        <div class="seg" id="cab-model"></div>
        <div class="amp-caption">CAB SIM</div>
        <div class="toggle-wrap">
          <div class="amp-rune" id="amp-rune" title="Simulation de baffle : marche / arrêt">ᚠ</div>
        </div>
      </div>
    </div>`;
  $("amp-logo-bm").innerHTML = blackMetalLogo("INSANITY");
  $("amp-power").addEventListener("click", () => {
    const id = currentAmp().fx;
    setEnabled(id, !fxState(id).enabled);
  });
  $("amp-rune").addEventListener("click", () => setEnabled("cab", !fxState("cab").enabled));
  $("amp-rune").style.cursor = "pointer";

  // Potards des deux amplis (on n'affiche que ceux de l'instrument joué).
  for (const id of ["amp", "gamp"]) {
    const wrap = $(`amp-knobs-${id}`);
    for (const p of fxDef(id).params) {
      if (p.choices.length) continue; // le canal de Skoll est un sélecteur
      const k = knob({
        spec: p, value: fxState(id).params[p.id], color: "#ff7a3d", cls: "amp-knob",
        onChange: (v) => setParam(id, p.id, v),
      });
      ui.knobs.set(`${id}.${p.id}`, k);
      wrap.appendChild(k.el);
    }
  }

  const channel = fxDef("gamp").params.find((p) => p.id === "channel");
  ui.ampChannel = seg($("amp-channel"), channel.choices.map((c, i) => [i, c.toUpperCase()]), (v) => {
    setParam("gamp", "channel", v);
    ui.ampChannel.set(v);
  });
  ui.segs.set("gamp.channel", ui.ampChannel);

  ui.cabChoices = fxDef("cab").params.find((p) => p.id === "model").choices;
}

function syncAmp() {
  const a = currentAmp();
  const on = fxState(a.fx).enabled;
  $("amp").classList.toggle("off", !on);
  $("amp").dataset.instrument = S.instrument;
  $("amp-power").classList.toggle("on", on);
  $("amp-jewel").classList.toggle("on", on);
  $("amp-name").textContent = a.name;
  $("amp-sub").textContent = a.sub;
  $("amp-knobs-amp").hidden = a.fx !== "amp";
  $("amp-knobs-gamp").hidden = a.fx !== "gamp";
  for (const el of document.querySelectorAll(".amp-channel")) el.hidden = a.fx !== "gamp";

  // Baffles proposés selon l'instrument (basse : 4x10/8x10/1x15, guitare : 4x12/2x12/1x12).
  if (ui.cabFor !== S.instrument) {
    ui.cabFor = S.instrument;
    ui.cabModel = seg($("cab-model"), a.cabs.map((i) => [i, ui.cabChoices[i]]), (v) => {
      setParam("cab", "model", v);
      ui.cabModel.set(v);
    });
  }
  ui.cabModel.set(Math.round(fxState("cab").params.model));
  const cabOn = fxState("cab").enabled;
  $("amp-rune").style.opacity = cabOn ? 1 : 0.35;
  $("amp-rune").title = `Simulation de baffle : ${cabOn ? "active" : "coupée"} (cliquer pour changer)`;
}

// ------------------------------------------------------------------ pedalboard

let currentTab = "all";

function buildBoard() {
  const tabs = $("tabs");
  for (const [id, label] of CATEGORIES) {
    const b = h("button", "", `${label}<span class="count"></span>`);
    b.dataset.cat = id;
    b.addEventListener("click", () => {
      currentTab = id;
      syncTabs();
    });
    tabs.appendChild(b);
  }

  const wrap = $("pedals");
  for (const f of S.catalog.fx) {
    if (!isPedal(f)) continue; // amplis et baffle : sur la tête d’ampli
    const color = FX_COLORS[f.id] || "#888";
    const el = h("div", "pedal");
    el.style.setProperty("--c", color);
    el.dataset.cat = f.category;
    el.title = f.description;
    el.innerHTML = `
      <i class="screw tl"></i><i class="screw tr"></i><i class="screw bl"></i><i class="screw br"></i>
      <div class="pedal-led"></div>
      <div class="pedal-knobs"></div>
      <div class="pedal-plate">
        <div class="pedal-name">${f.name}</div>
        <div class="pedal-cat">${catLabel(f.category)}</div>
      </div>
      <button class="footswitch" title="Activer / couper"></button>`;

    const knobs = f.params.filter((p) => !p.choices.length);
    const grid = el.querySelector(".pedal-knobs");
    const cols = knobs.length <= 3 ? knobs.length : knobs.length === 4 ? 2 : 3;
    grid.style.setProperty("--cols", cols);
    if (knobs.length <= 3) grid.classList.add("big");
    if (knobs.length === 3) grid.classList.add("three");
    for (const p of knobs) {
      const k = knob({ spec: p, value: fxState(f.id).params[p.id], color, onChange: (v) => setParam(f.id, p.id, v) });
      ui.knobs.set(`${f.id}.${p.id}`, k);
      grid.appendChild(k.el);
    }
    for (const p of f.params.filter((p) => p.choices.length)) {
      const box = h("div", "pedal-choice");
      const segEl = h("div", "seg");
      box.appendChild(segEl);
      grid.after(box);
      const s = seg(segEl, p.choices.map((c, i) => [i, c]), (v) => {
        setParam(f.id, p.id, v);
        s.set(v);
      });
      ui.segs.set(`${f.id}.${p.id}`, s);
    }
    const toggle = () => setEnabled(f.id, !fxState(f.id).enabled);
    el.querySelector(".footswitch").addEventListener("click", toggle);
    el.querySelector(".pedal-led").addEventListener("click", toggle);
    ui.pedals.set(f.id, el);
    wrap.appendChild(el);
  }

  // Molette verticale → défilement horizontal du pedalboard (hors potards).
  $("pedals-scroll").addEventListener("wheel", (e) => {
    if (e.target.closest(".knob")) return;
    if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
      e.preventDefault();
      $("pedals-scroll").scrollLeft += e.deltaY;
    }
  }, { passive: false });
}

function syncPedal(id) {
  const el = ui.pedals.get(id);
  if (el) el.classList.toggle("on", fxState(id).enabled);
}

function syncTabs() {
  for (const b of $("tabs").children) {
    const cat = b.dataset.cat;
    b.classList.toggle("on", cat === currentTab);
    const active = S.catalog.fx.filter(
      (f) => isPedal(f) && (cat === "all" || f.category === cat) && fxState(f.id).enabled,
    ).length;
    b.querySelector(".count").textContent = active ? active : "";
  }
  for (const [id, el] of ui.pedals) {
    el.classList.toggle("hidden", currentTab !== "all" && fxDef(id).category !== currentTab);
  }
}

// --------------------------------------------------------------- réglages audio

const RATES = [44100, 48000, 96000];
const BUFFERS = [null, 64, 128, 256, 512, 1024];

function buildSettings() {
  $("close-settings").addEventListener("click", () => ($("settings").hidden = true));
  $("settings").addEventListener("click", (e) => {
    if (e.target === $("settings")) $("settings").hidden = true;
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      $("settings").hidden = true;
      $("skin-pop").hidden = true;
    }
  });
  const push = () =>
    send({
      type: "audio_config",
      input: S.audio.input,
      output: S.audio.output,
      channel: S.audio.channel,
      sample_rate: S.audio.sample_rate,
      buffer: S.audio.buffer,
    });
  $("in-device").addEventListener("change", (e) => {
    S.audio.input = +e.target.value;
    push();
  });
  $("out-device").addEventListener("change", (e) => {
    S.audio.output = +e.target.value;
    push();
  });
  ui.channel = seg($("in-channel"), [[0, "Entrée 1 (G)"], [1, "Entrée 2 (D)"]], (v) => {
    S.audio.channel = v;
    push();
    syncSettings();
  });
  ui.rate = seg($("sample-rate"), RATES.map((r) => [r, `${r / 1000} kHz`]), (v) => {
    S.audio.sample_rate = v;
    push();
    syncSettings();
  });
  ui.buffer = seg($("buffer-size"), BUFFERS.map((b) => [b, b ?? "auto"]), (v) => {
    S.audio.buffer = v;
    push();
    syncSettings();
  });
  $("refresh-devices").addEventListener("click", () => send({ type: "refresh_devices" }));
  $("modal-power").addEventListener("click", () => send({ type: S.audio.running ? "stop" : "start" }));
}

function fillSelect(sel, names, current) {
  sel.innerHTML = "";
  if (current == null) sel.appendChild(h("option", "", "— choisir —"));
  names.forEach((n, i) => {
    const o = h("option", "", "");
    o.value = i;
    o.textContent = n;
    o.selected = i === current;
    sel.appendChild(o);
  });
}

function syncSettings() {
  const a = S.audio;
  fillSelect($("in-device"), a.inputs, a.input);
  fillSelect($("out-device"), a.outputs, a.output);
  // Carte mono : un seul canal, la basse est forcément sur l'entrée 1.
  const mono = a.input_channels === 1;
  ui.channel.enable(1, !mono);
  ui.channel.set(mono ? 0 : a.channel);
  ui.rate.set(a.sample_rate);
  ui.buffer.set(a.buffer);
  const st = $("modal-status");
  st.className = "modal-status";
  if (a.error) {
    st.textContent = a.error;
    st.classList.add("err");
  } else if (a.running) {
    st.textContent = `Son en marche — ${a.status}`;
    st.classList.add("ok");
  } else {
    st.textContent = "Son arrêté.";
  }
  const p = $("modal-power");
  p.textContent = a.running ? "Arrêter" : "Démarrer";
  p.className = `pill-btn ${a.running ? "danger" : "primary"}`;
}

// =============================================================================
// Synchronisation complète (après un changement d'état côté Rust)
// =============================================================================

function syncPreset() {
  const st = S.catalog.styles.find((s) => s.id === S.style);
  $("preset-name").textContent = st ? st.name : "Personnalisé";
  const same = st && JSON.stringify(st.settings.fx) === JSON.stringify(S.settings.fx);
  $("preset-mod").hidden = !st || same;
}

function syncStatus() {
  const a = S.audio;
  const el = $("status");
  el.classList.toggle("running", a.running);
  el.classList.toggle("error", !!a.error && !a.running);
  $("status-text").textContent = a.running ? a.status : a.error ? "Erreur audio" : "Son arrêté";
  el.title = a.error || "";
  $("power").classList.toggle("on", a.running);
}

function syncAll() {
  for (const [key, k] of ui.knobs) {
    const [fx, p] = key.split(".");
    k.set(fxState(fx).params[p]);
  }
  for (const [key, s] of ui.segs) {
    const [fx, p] = key.split(".");
    s.set(Math.round(fxState(fx).params[p]));
  }
  for (const id of ui.pedals.keys()) syncPedal(id);
  ui.faderIn.set(S.settings.input_gain_db);
  ui.faderOut.set(S.settings.output_gain_db);
  ui.quality.set(S.settings.oversampling);
  if (drum.instrument !== S.instrument) drum.rebuild(S.instrument);
  if (S.style) drum.show(S.style);
  ui.instrument?.set(S.instrument);
  metro.on = S.metronome.on;
  metro.bpm = Math.round(S.metronome.bpm);
  metro.volume = S.metronome.volume;
  syncMetro();
  syncAmp();
  syncChain();
  syncTabs();
  syncPreset();
  syncSettings();
  syncStatus();
}

// =============================================================================
// Vu-mètres, accordeur, métronome (~30 fois par seconde)
// =============================================================================

const meters = { in: 0, out: 0 };
const toLevel = (peak) => clamp((20 * Math.log10(Math.max(peak, 1e-6)) + 60) / 60, 0, 1);

function onMeters(m) {
  meters.in = Math.max(toLevel(m.in), meters.in * 0.86);
  meters.out = Math.max(toLevel(m.out), meters.out * 0.86);
  $("mm-in").style.setProperty("--v", meters.in.toFixed(3));
  $("mm-out").style.setProperty("--v", meters.out.toFixed(3));
  ui.faderIn?.level(meters.in);
  ui.faderOut?.level(meters.out);
  // « Rage » : les skins peuvent réagir au volume joué (--rage de 0 à 1).
  // 0 sous -9 dBFS (jeu normal), 1 à -1 dBFS (grosses attaques).
  const outDb = meters.out * 60 - 60;
  const rage = clamp((outDb + 9) / 8, 0, 1);
  const root = document.documentElement;
  root.style.setProperty("--rage", rage.toFixed(3));
  root.classList.toggle("rage", rage > 0.7);
  updateTuner(m.tuner);
  if (viz.active) {
    viz.data = m.viz || null;
    viz.tuner = m.tuner;
  }
  if (m.tick !== metro.lastTick) {
    if (metro.lastTick !== null && metro.on) flashBeat(m.beat);
    metro.lastTick = m.tick;
  }
}

// =============================================================================
// Visualiseur : veille animée après une minute sans souris ni clavier
// =============================================================================

const VIZ_IDLE_MS = 60_000;
const viz = {
  active: false,
  lastActivity: performance.now(),
  shownAt: 0,
  pointerAtShow: null,
  data: null, // { bands, wave } envoyés par Rust
  tuner: null,
  bands: new Float32Array(64),
  particles: [],
  bassAvg: 0,
  raf: 0,
  colors: null,
};

function cssColor(name, fallback) {
  const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  return v || fallback;
}

/** Convertit une couleur CSS (#rgb, #rrggbb) en [r, g, b]. */
function rgbOf(color) {
  const c = document.createElement("canvas").getContext("2d");
  c.fillStyle = color;
  const hex = c.fillStyle; // normalisé en #rrggbb par le navigateur
  return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
}

function showViz() {
  if (viz.active) return;
  viz.active = true;
  viz.shownAt = performance.now();
  viz.pointerAtShow = null;
  viz.colors = {
    bg: rgbOf(cssColor("--bg", "#0b0d12")),
    a: rgbOf(cssColor("--frost", "#6fd8ff")),
    b: rgbOf(cssColor("--ember", "#ff7a3d")),
    text: cssColor("--text", "#e9edf3"),
  };
  const st = S.catalog?.styles.find((s) => s.id === S.style);
  $("viz-style").textContent = st ? st.name : "";
  const el = $("viz");
  el.hidden = false;
  requestAnimationFrame(() => el.classList.add("on"));
  send({ type: "visualizer", on: true });
  viz.raf = requestAnimationFrame(drawViz);
}

function hideViz() {
  if (!viz.active) return;
  viz.active = false;
  cancelAnimationFrame(viz.raf);
  const el = $("viz");
  el.classList.remove("on");
  setTimeout(() => {
    if (!viz.active) el.hidden = true;
  }, 700);
  viz.data = null;
  send({ type: "visualizer", on: false });
}

function setupVisualizer() {
  const activity = (e) => {
    if (viz.active) {
      // Petits tremblements de souris ignorés juste après l'apparition.
      if (e.type === "pointermove") {
        if (!viz.pointerAtShow) viz.pointerAtShow = [e.clientX, e.clientY];
        const [x, y] = viz.pointerAtShow;
        if (Math.hypot(e.clientX - x, e.clientY - y) < 12) return;
      }
      if (performance.now() - viz.shownAt < 400) return;
      hideViz();
    }
    viz.lastActivity = performance.now();
  };
  for (const ev of ["pointermove", "pointerdown", "keydown", "wheel"]) {
    window.addEventListener(ev, activity, { passive: true, capture: true });
  }
  // Touche V : lancer le visualiseur tout de suite.
  window.addEventListener("keyup", (e) => {
    if ((e.key === "v" || e.key === "V") && !e.target.closest("input, select, textarea")) showViz();
  });
  setInterval(() => {
    const busy = !$("settings").hidden;
    if (!viz.active && !busy && performance.now() - viz.lastActivity > VIZ_IDLE_MS) showViz();
  }, 1000);
}

function drawViz(now) {
  if (!viz.active) return;
  viz.raf = requestAnimationFrame(drawViz);
  const canvas = $("viz-canvas");
  const dpr = window.devicePixelRatio || 1;
  const W = Math.round(canvas.clientWidth * dpr);
  const H = Math.round(canvas.clientHeight * dpr);
  if (canvas.width !== W || canvas.height !== H) {
    canvas.width = W;
    canvas.height = H;
  }
  const ctx = canvas.getContext("2d");
  const t = now / 1000;
  const { bg, a, b } = viz.colors;
  const n = viz.bands.length;

  // 1. Spectre lissé (montée rapide, retombée douce). Sans son : respiration lente.
  const target = viz.data?.bands;
  for (let i = 0; i < n; i++) {
    const goal = target ? target[i] ?? 0 : 0.12 + 0.08 * Math.sin(t * 0.8 + i * 0.35);
    const cur = viz.bands[i];
    viz.bands[i] = cur + (goal - cur) * (goal > cur ? 0.55 : 0.12);
  }
  const avg = (from, to) => {
    let s = 0;
    for (let i = from; i < to; i++) s += viz.bands[i];
    return s / (to - from);
  };
  const bass = avg(0, 10);
  const energy = avg(0, n);

  // 2. Fond : traînées (on n'efface pas tout, l'image précédente s'estompe).
  ctx.globalCompositeOperation = "source-over";
  ctx.fillStyle = `rgba(${bg[0]},${bg[1]},${bg[2]},0.24)`;
  ctx.fillRect(0, 0, W, H);

  const cx = W / 2;
  const cy = H / 2;
  const m = Math.min(W, H);
  const R = m * 0.16 * (1 + bass * 0.22);
  const mix = (k) => `${Math.round(a[0] + (b[0] - a[0]) * k)},${Math.round(a[1] + (b[1] - a[1]) * k)},${Math.round(a[2] + (b[2] - a[2]) * k)}`;

  // 3. Halo central qui pulse avec les basses.
  const halo = ctx.createRadialGradient(cx, cy, R * 0.2, cx, cy, R * 2.6);
  halo.addColorStop(0, `rgba(${mix(0.2)},${0.04 + bass * 0.14})`);
  halo.addColorStop(1, `rgba(${mix(0.2)},0)`);
  ctx.fillStyle = halo;
  ctx.fillRect(0, 0, W, H);

  // 4. Barres du spectre en couronne, symétriques gauche/droite, qui tournent lentement.
  const rot = t * 0.06;
  const barW = Math.max(2 * dpr, ((Math.PI * R) / n) * 0.55);
  ctx.lineCap = "round";
  ctx.lineWidth = barW;
  ctx.shadowBlur = 10 * dpr;
  for (let i = 0; i < n; i++) {
    const v = viz.bands[i];
    const len = 6 * dpr + Math.pow(v, 1.8) * m * 0.24;
    const color = `rgba(${mix(i / n)},${0.3 + v * 0.6})`;
    ctx.strokeStyle = color;
    ctx.shadowColor = color;
    for (const side of [1, -1]) {
      const ang = rot - Math.PI / 2 + side * ((i + 0.5) / n) * Math.PI;
      const c = Math.cos(ang);
      const s = Math.sin(ang);
      ctx.beginPath();
      ctx.moveTo(cx + c * (R + 4 * dpr), cy + s * (R + 4 * dpr));
      ctx.lineTo(cx + c * (R + len), cy + s * (R + len));
      ctx.stroke();
    }
  }
  ctx.shadowBlur = 0;

  // 5. Anneau et oscilloscope circulaire (forme d'onde réelle quand le son tourne).
  ctx.globalCompositeOperation = "source-over";
  ctx.lineWidth = 2 * dpr;
  ctx.strokeStyle = `rgba(${mix(0)},0.75)`;
  ctx.beginPath();
  ctx.arc(cx, cy, R, 0, Math.PI * 2);
  ctx.stroke();
  const wave = viz.data?.wave;
  const pts = 180;
  ctx.beginPath();
  for (let k = 0; k <= pts; k++) {
    const ang = (k / pts) * Math.PI * 2 - Math.PI / 2;
    const w = wave?.length ? wave[Math.floor((k / pts) * (wave.length - 1))] : 0.04 * Math.sin(k * 0.25 + t * 2);
    const r = R * 0.78 + clamp(w, -1, 1) * R * 0.32;
    const x = cx + Math.cos(ang) * r;
    const y = cy + Math.sin(ang) * r;
    if (k === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
  ctx.strokeStyle = `rgba(${mix(0.6)},${0.45 + energy * 0.5})`;
  ctx.lineWidth = 1.6 * dpr;
  ctx.stroke();

  // 6. Étincelles projetées sur les attaques de basse.
  if (bass > 0.3 && bass > viz.bassAvg * 1.25 && viz.particles.length < 400) {
    const count = Math.round(10 + bass * 30);
    for (let p = 0; p < count; p++) {
      const ang = Math.random() * Math.PI * 2;
      const speed = (2 + Math.random() * 6 * bass) * dpr;
      viz.particles.push({
        x: cx + Math.cos(ang) * R, y: cy + Math.sin(ang) * R,
        vx: Math.cos(ang) * speed, vy: Math.sin(ang) * speed,
        life: 1, k: Math.random(),
      });
    }
  }
  viz.bassAvg = viz.bassAvg * 0.94 + bass * 0.06;
  ctx.globalCompositeOperation = "lighter";
  viz.particles = viz.particles.filter((p) => p.life > 0);
  for (const p of viz.particles) {
    p.x += p.vx;
    p.y += p.vy;
    p.vx *= 0.985;
    p.vy *= 0.985;
    p.life -= 0.012;
    ctx.fillStyle = `rgba(${mix(0.5 + p.k * 0.5)},${p.life})`;
    ctx.beginPath();
    ctx.arc(p.x, p.y, (1 + p.k * 2) * dpr, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.globalCompositeOperation = "source-over";

  // 7. Note jouée au centre (accordeur).
  const tn = viz.tuner;
  $("viz-note").innerHTML = tn ? `${tn.note}<sub>${tn.octave}</sub>` : "";
}

// =============================================================================
// Mode maquette (ouverture directe dans un navigateur, sans Rust)
// =============================================================================

const mock = {
  send(msg) {
    console.debug("[maquette] →", msg);
    if (msg.type === "start") Object.assign(S.audio, { running: true, status: "48 kHz · buffer auto · ~30 ms", error: null });
    if (msg.type === "stop") S.audio.running = false;
    if (msg.type === "start" || msg.type === "stop") syncAll();
  },
  run() {
    let t = 0, tick = 0;
    setInterval(() => {
      t += 0.033;
      const playing = Math.sin(t * 1.3) > -0.3;
      if (metro.on && Math.floor(t * metro.bpm / 60) !== tick) tick = Math.floor(t * metro.bpm / 60);
      // Spectre factice : basses dominantes, attaques régulières (~ 2 par seconde).
      const hit = Math.max(0, Math.sin(t * Math.PI * 2 * 1.1)) ** 8;
      const fakeViz = viz.active && {
        bands: Array.from({ length: 64 }, (_, i) =>
          clamp(0.72 - (i / 64) * 0.5 + 0.1 * Math.sin(t * 3 + i * 0.45) + hit * (1 - i / 64) * 0.35 + 0.05 * Math.random(), 0, 1)),
        wave: Array.from({ length: 160 }, (_, k) => 0.5 * (0.4 + hit) * Math.sin(k * 0.16 + t * 9) + 0.15 * Math.sin(k * 0.47)),
      };
      receive({
        type: "meters",
        in: playing ? 0.25 + 0.15 * Math.random() : 0.01,
        out: playing ? 0.35 + 0.2 * Math.random() : 0.01,
        tuner: playing ? { note: "E", octave: 1, cents: 8 * Math.sin(t * 0.7), hz: 41.2 } : null,
        beat: tick % 4,
        tick,
        underruns: 0,
        viz: fakeViz || null,
      });
    }, 33);
  },
};

function boot() {
  if (window.ipc) {
    send({ type: "ready" });
    return;
  }
  // Paramètres d'URL du mode maquette (captures d'écran) :
  // ?skin=cyber&style=thrash&demo=1
  const params = new URLSearchParams(location.search);
  const s = document.createElement("script");
  s.src = "dev-mock.js";
  s.onload = () => {
    const state = window.OR_MOCK_STATE;
    if (params.has("skin")) state.skin = params.get("skin");
    if (params.has("demo")) Object.assign(state.audio, { running: true, status: "48 kHz · buffer auto", error: null });
    receive(state);
    if (params.has("style")) selectStyle(params.get("style"));
    mock.run();
    if (params.has("viz")) showViz();
  };
  s.onerror = () => console.warn("dev-mock.js absent : lance `openragnarock --dump-ui-mock app/ui/dev-mock.js`");
  document.head.appendChild(s);
}

boot();
