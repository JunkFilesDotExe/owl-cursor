// The settings page. The owl (src/win/page.rs) sends what the settings are, the page draws them, and sends back what was
// changed. It keeps nothing itself, so that the window and the owl can never disagree.
"use strict";
const $ = (q, on = document) => on.querySelector(q);
const send = (...words) => window.ipc ? window.ipc.postMessage(words.join(" ")) : console.log("send", ...words);
let set = null, W = WORDS.en, tab = 0;

/// Makes an element: h("div.note#x", { onclick }, "text", child…)
function h(what, more = {}, ...kids) {
  const [, tag, rest] = what.match(/^(\w+)(.*)$/), e = document.createElement(tag);
  for (const m of rest.matchAll(/([.#])([\w-]+)/g)) m[1] === "." ? e.classList.add(m[2]) : e.id = m[2];
  for (const [k, v] of Object.entries(more)) k in e ? e[k] = v : e.setAttribute(k, v);
  e.append(...kids.filter(k => k != null)); return e;
}
const row = (name, note, ...controls) => h("div.row", {}, h("div", {}, h("b", {}, name), note && h("div.note", {}, note)), ...controls);
const toggle = (id, name, note) => row(name, note, h(`input.switch#${id}`, { type: "checkbox", ariaLabel: name, onchange: e => send(id, +e.target.checked) }));

// ---- the three pages ----
function build() {
  document.documentElement.lang = set.lang; W = WORDS[set.lang]; $("#hint").textContent = W.hint; $("#version").textContent = `Owl Cursor ${set.version}`;
  $("#meet").replaceChildren(h("div", {}, h("b", {}, W.meet), h("p", {}, W.meet_note)), h("div.choice", {}, h("button.button", { textContent: W.install, onclick: () => send("install") }), h("button.quiet", { textContent: W.just_run, onclick: () => send("just-run") })));
  $("#offer").textContent = W.offer; $("#offer").onclick = () => send("install");
  $("nav").replaceChildren(...W.tabs.map((t, i) => h("button", { role: "tab", textContent: t, onclick: () => { tab = i; show(); } })));
  swatches = [];
  const colours = h("div#colours", { role: "radiogroup", ariaLabel: W.colour }, ...W.colours.map((name, i) => {
    const c = h("canvas"); swatches.push({ canvas: c, colour: () => i, k: .95, ground: 113 }); return h("button", { role: "radio", onclick: () => send("colour", i) }, c, name);
  }));
  const size = h("input#size", { type: "range", min: 40, max: 200, step: 5, ariaLabel: W.size, oninput: e => send("size", e.target.value), onchange: () => send("save") });
  const far = h("input#distance", { type: "range", min: 0, max: 160, step: 5, ariaLabel: W.distance, oninput: e => { set.distance = +e.target.value; send("distance", set.distance); fill(); }, onchange: () => send("save") });
  const place = h("div.card#place", {}, dial(), h("div", {}, h("header", {}, h("b", {}, W.place), h("input.switch#spot", { type: "checkbox", ariaLabel: W.place, onchange: e => send("loose", +!e.target.checked) })), h("p.note#place-note"), h("header", {}, h("b", {}, W.distance), h("output#far")), far));
  const lights = set.festive && set.holidays;
  const looks = h("div.page", {},
    h("div.card", {}, colours, h("div.size", {}, h("header", {}, h("b", {}, W.size), h("output")), size)),
    h("div.card", {}, toggle("holidays", W.holidays, W.holidays_note)));
  const level = h("input#level", { type: "range", min: 0, max: 2, step: 1, ariaLabel: W.mischief, oninput: e => { set.mischief = +e.target.value; send("mischief", set.mischief); fill(); }, onchange: () => send("save") });
  const mischief = h("div.row#mischief", {}, h("div", {}, level, h("div#levels", {}, ...W.levels.map((name, i) => h("button", { textContent: name, tabIndex: -1, onclick: () => { level.value = i; level.oninput({ target: level }); send("save"); } }))), h("p.note#level-note"), h("p.note#level-out")));
  const behaviour = h("div.page", {},
    h("div.card", {}, toggle("free", W.free, W.free_note), mischief),
    place,
    h("div.card", {}, toggle("yarn", lights ? W.lights : W.yarn, lights ? W.lights_note : W.yarn_note), toggle("hide", W.hide, W.hide_note)));
  const computer = h("div.page", {},
    h("div.card", {}, toggle("auto", W.auto), h("div.row", {}, h("div", {}, h("b", {}, W.language)), h("div.pick", { role: "radiogroup", ariaLabel: W.language }, ...W.languages.map((l, i) => h("button", { role: "radio", textContent: l, onclick: () => send("language", i) }))))),
    h("div.card", {}, ...W.key_names.map((name, i) => h("div.row", {}, h("div", {}, h("b", {}, name)), keyBox(i, name))), h("div.row#keys-note", {}, h("div.note.bad", {}, W.keys_taken))),
    h("div.card", {}, toggle("check", W.check, W.check_note), h("div.row", {}, h("div#answer", {}), h("button.button#check-now", { textContent: W.check_now, onclick: () => send("check-now") }))));
  const drawing = h("div.page", {},
    h("div.card", {}, toggle("fast", W.fast, W.fast_note), toggle("smooth", W.smooth, W.smooth_note), toggle("card", W.card, W.card_note)),
    h("div.card#now", {}, h("b", {}, W.now), h("span#cost")));
  $("#pages").replaceChildren(looks, behaviour, computer, drawing); show();
}
function show() {
  [...$("nav").children].forEach((b, i) => { b.ariaSelected = i === tab; b.tabIndex = i === tab ? 0 : -1; }); [...$("#pages").children].forEach((p, i) => p.hidden = i !== tab); $("#pages").scrollTop = 0;
}
$("nav").onkeydown = e => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (d) { tab = (tab + d + 4) % 4; show(); $("nav").children[tab].focus(); } };

function fill() {
  const root = document.documentElement; root.dataset.colour = set.colour; root.classList.toggle("festive", set.festive && set.holidays);
  for (const id of ["free", "yarn", "hide", "holidays", "auto", "check", "fast", "smooth", "card"]) $("#" + id).checked = set[id];
  [...$("#colours").children].forEach((b, i) => b.ariaChecked = i === set.colour); [...$(".pick").children].forEach((b, i) => b.ariaChecked = i === set.choice);
  const s = $("#size"); if (document.activeElement !== s || !held) s.value = set.size; s.style.setProperty("--at", (s.value - 40) / 1.6 + "%"); $("output").textContent = (held ? s.value : set.size) + "%";
  const f = $("#distance"), d = $("#dial"), side = W.sides[Math.round(set.side / 45) % 8], where = set.loose ? W.place_loose : set.distance ? side : W.on_arrow; f.value = set.distance; f.style.setProperty("--at", set.distance / 1.6 + "%"); $("#far").textContent = set.distance + " px";
  const a = set.side * Math.PI / 180, r = set.distance ? 41 : 0; $("#thumb").style.translate = `${Math.sin(a) * r}px ${-Math.cos(a) * r}px`; d.ariaValueNow = set.side; d.ariaValueText = where;
  const l = $("#level"), key = set.keys[3]; $("#mischief").hidden = !set.free; l.value = set.mischief; l.style.setProperty("--at", set.mischief * 50 + "%"); l.ariaValueText = W.levels[set.mischief]; [...$("#levels").children].forEach((b, i) => b.classList.toggle("on", i === set.mischief));
  $("#level-note").textContent = W.level_notes[set.mischief]; $("#level-out").textContent = set.mischief ? (key ? W.level_out.replace("{key}", keyNames(key).map(k => k.textContent || k).join("")) : W.level_out_tray) + " " + W.level_never : "";
  // With the arrow hidden, the owl is the pointer and cannot stand beside it.
  const still = set.hide || set.loose; $("#place").classList.toggle("off", set.hide); d.classList.toggle("still", still); d.classList.toggle("any", set.loose); $("#spot").checked = !set.loose; f.disabled = $("#spot").disabled = set.hide; d.ariaDisabled = still; d.tabIndex = still ? -1 : 0; $("#place-note").textContent = set.hide ? W.place_off : set.free ? W.place_free : set.loose ? where : set.distance ? side : W.place_hint;
  document.querySelectorAll(".key").forEach((b, i) => { if (b.classList.contains("on")) return; b.replaceChildren(...keyNames(set.keys[i])); b.classList.toggle("empty", !set.keys[i]); b.nextSibling.hidden = !set.keys[i]; });
  $("#keys-note").hidden = !set.taken;
  $("#meet").hidden = !["ask", "failed"].includes(set.install); $("#meet p").textContent = set.install === "failed" ? W.failed : W.meet_note; $("#offer").hidden = set.install !== "offer";
  $("#answer").textContent = set.answer; $("#check-now").disabled = set.asking; $("#cost").textContent = set.cost;
}
/// Called by the owl with whatever is new.
window.owl = news => {
  const first = !set, was = set; set = { ...set, ...news, ...(held && was ? { side: was.side, distance: was.distance } : {}) };
  if (first || was.lang !== set.lang || (was.festive && was.holidays) !== (set.festive && set.holidays)) build();
  fill(); if (first) { $("main").hidden = false; next(); setTimeout(() => send("shown"), 80); }
  else { if (set.colour !== was.colour) trick(5); if (set.yarn && !was.yarn && set.festive && set.holidays && stage) wasm.tangle(stage.owl); }
};

// ---- a range control bent into a circle: the arrow in the middle, and the owl to move around it ----
function dial() {
  const c = h("canvas"); swatches.push({ canvas: c, colour: () => set.colour, k: .37, ground: 38 });
  const to = side => { side = (Math.round(side) + 360) % 360; if (!set.distance) { set.distance = 30; send("distance", 30); } if (side !== set.side) { set.side = side; send("side", side); } fill(); };
  const at = e => { const r = d.getBoundingClientRect(), x = e.clientX - r.x - r.width / 2, y = e.clientY - r.y - r.height / 2; if (Math.hypot(x, y) < 12) return; const a = Math.atan2(x, -y) * 180 / Math.PI, even = Math.round(a / 45) * 45; to(Math.abs(a - even) < 5 ? even : a); };
  const off = () => set.hide || set.loose;
  const d = h("div#dial", { role: "slider", tabIndex: 0, ariaLabel: W.place, ariaValueMin: 0, ariaValueMax: 359,
    onpointerdown: e => { if (off() || e.button) return; d.setPointerCapture(e.pointerId); d.classList.add("on"); at(e); }, onpointermove: e => d.classList.contains("on") && at(e),
    onlostpointercapture: () => { d.classList.remove("on"); send("save"); },
    onkeydown: e => { const by = { ArrowRight: 5, ArrowUp: 5, ArrowLeft: -5, ArrowDown: -5, PageUp: 45, PageDown: -45 }[e.key]; if (off() || !by && e.key !== "Home") return; e.preventDefault(); to(by ? (Math.round(set.side / Math.abs(by)) * Math.abs(by)) + by : 0); }, onkeyup: () => send("save") }, h("i"), h("span#thumb", {}, c));
  return d;
}

// ---- shortcuts ----
const NAMES = { 8: "Backspace", 9: "Tab", 13: "Enter", 19: "Pause", 27: "Esc", 32: "Space", 33: "Page Up", 34: "Page Down", 35: "End", 36: "Home", 37: "←", 38: "↑", 39: "→", 40: "↓", 44: "Print", 45: "Insert", 46: "Delete", 106: "Num *", 107: "Num +", 109: "Num -", 110: "Num .", 111: "Num /", 186: ";", 187: "=", 188: ",", 189: "-", 190: ".", 191: "/", 192: "`", 219: "[", 220: "\\", 221: "]", 222: "'" };
const keyName = k => k >= 112 && k <= 135 ? "F" + (k - 111) : k >= 96 && k <= 105 ? "Num " + (k - 96) : NAMES[k] || String.fromCharCode(k);
// A shortcut is one number, as Windows' own shortcut box gives it: the key, and Shift, Ctrl, Alt from bit 8 on.
const keyNames = v => v ? [2, 4, 1].filter(m => v >> 8 & m).map(m => ({ 1: "Shift", 2: "Ctrl", 4: "Alt" })[m]).concat(v & 255 ? keyName(v & 255) : []).flatMap((n, i) => i ? [" + ", h("kbd", {}, n)] : [h("kbd", {}, n)]) : [W.no_key];
function keyBox(i, name) {
  const done = () => { box.classList.remove("on"); send("listen", 0); fill(); };
  const box = h("button.key", { ariaLabel: name, onclick: () => { box.classList.add("on"); box.replaceChildren(W.press); box.nextSibling.hidden = true; send("listen", 1); box.focus(); }, onblur: () => box.classList.contains("on") && done(),
    onkeydown: e => {
      if (!box.classList.contains("on")) return; e.preventDefault(); e.stopPropagation();
      const k = e.keyCode, mods = e.shiftKey * 1 | e.ctrlKey * 2 | e.altKey * 4;
      if (k === 27 && !mods) return done(); if ((k === 8 || k === 46) && !mods) { send("key", i, 0); return done(); }
      if ([16, 17, 18, 91, 92, 93, 229].includes(k)) return box.replaceChildren(...keyNames(mods << 8), " + …");
      // A letter alone, or with Shift, would be taken away from ordinary typing.
      send("key", i, k | (mods & 6 ? mods : mods | 6) << 8); done();
    }, onkeyup: e => box.classList.contains("on") && e.preventDefault() });
  return h("span", {}, box, h("button.x", { textContent: "✕", ariaLabel: W.clear, title: W.clear, onclick: () => send("key", i, 0) }));
}

// ---- the owl ----
let wasm = null, stage = null, swatches = [], pointer = { x: 150, y: 300 }, moved = 0, last = 0, held = false, tricked = -1;
addEventListener("pointermove", e => { pointer = { x: e.clientX, y: e.clientY }; moved = 6; lively = performance.now() + 2500; }); addEventListener("pointerdown", () => held = true); addEventListener("pointerup", () => held = false);
const ready = fetch("owl.wasm").then(r => r.arrayBuffer()).then(b => WebAssembly.instantiate(b, {})).then(w => { wasm = w.instance.exports; stage = { canvas: $("#owl"), owl: wasm.stage(Date.now() >>> 0) }; });
function trick(n) { if (!stage) return; if (n === undefined) do n = Math.random() * wasm.tricks() | 0; while (n === tricked); tricked = n; lively = performance.now() + 3000; wasm.trick(stage.owl, n); }
$("#owl").onclick = () => { document.documentElement.classList.add("met"); trick(); };
$("#owl").onkeydown = e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); $("#owl").click(); } };

function paint(s, dt, k, ground, colour, hat, snow) {
  const c = s.canvas, r = c.getBoundingClientRect(); if (!r.width) return; const d = devicePixelRatio, w = Math.round(r.width * d), hh = Math.round(r.height * d);
  if (!s.owl) s.owl = wasm.stage(7 + colour + k * 9); if (c.width !== w || c.height !== hh) { c.width = w; c.height = hh; }
  const at = wasm.draw(s.owl, dt, w, hh, w / 2, ground * d, k * d, (pointer.x - r.left) * d, (pointer.y - r.top) * d, moved, set.hour, colour, hat, +snow);
  (s.pen ||= c.getContext("2d")).putImageData(new ImageData(new Uint8ClampedArray(wasm.memory.buffer, at, w * hh * 4), w, hh), 0, 0);
}
let beat = 0, away = false, lively = 0;
/// Sixty pictures a second are plenty in here, and half of that when nobody moves the mouse or looks at this window.
/// Asked for one at a time, or a fast screen would call four times as often. A minimised window gets none.
function next() { if (!away) setTimeout(() => requestAnimationFrame(frame), performance.now() < lively && document.hasFocus() ? 11 : 28); }
window.rest = yes => { const was = away; away = yes; if (was && !yes) { sky(); next(); } };
function frame(t) {
  next(); if (!wasm || !set) return; const dt = Math.min((t - last) / 1000, .1); last = t; if (dt <= 0) return;
  const festive = set.festive && set.holidays, tall = $("#stage").clientHeight, zoom = Math.max($("#stage").clientWidth / 300, tall / 620);
  const k = .95 + set.size / 100 * .72, ground = tall - (640 - 504) * zoom, top = Math.max(0, Math.floor(ground - 172 * k)), low = Math.ceil(ground + 14 * k);
  // Only as much canvas as the owl can fill.
  const c = stage.canvas.style; c.top = top + "px"; c.height = low - top + "px";
  paint(stage, dt, k, ground - top, set.colour, set.hat, festive);
  // The small ones need no more than thirty pictures a second.
  if ((beat += dt) > .032) { if (tab < 2) for (const s of swatches) paint(s, beat, s.k, s.ground, s.colour(), 0, false); beat = 0; }
  if (moved) moved--;
}

// ---- the scene ----
{ let n = 9; const rnd = () => (n = n * 16807 % 2147483647) / 2147483647, svg = "http://www.w3.org/2000/svg", put = (on, tag, a) => { const e = document.createElementNS(svg, tag); for (const k in a) e.setAttribute(k, a[k]); $(on).append(e); };
  for (let i = 0; i < 46; i++) put("#stars", "circle", { cx: rnd() * 300, cy: rnd() * rnd() * 420, r: .5 + rnd() * 1.1, opacity: .35 + rnd() * .65 });
  for (let i = 0; i < 3; i++) { const e = document.createElementNS(svg, "path"); e.setAttribute("d", "M-34 8a9 9 0 0 1 4 -17a14 14 0 0 1 25 -7a17 17 0 0 1 30 6a10 10 0 0 1 9 18z"); $("#clouds").append(e); }
  let firs = ""; for (let i = 0; i < 13; i++) { const x = i * 25 + rnd() * 12 - 6, y = 530 - rnd() * 14, s = 14 + rnd() * 16; firs += `M${x} ${y - s * 2.6}l${s * .55} ${s}h-${s * .22}l${s * .4} ${s * .9}h-${s * .2}l${s * .4} ${s * 1.1}h-${s * 1.86}l${s * .4} -${s * 1.1}h-${s * .2}l${s * .4} -${s * .9}h-${s * .22}z`; } $("#firs").setAttribute("d", firs);
  put("#lights", "path", { d: "M-6 22 Q75 74 150 40 T306 26" }); const c = ["#ff5d73", "#ffd23c", "#4cc9f0", "#7ae582", "#ff9f43"];
  for (let i = 0; i < 13; i++) { const t = (i + .5) / 13, x = -6 + 312 * t, y = t < .5 ? (u => (1 - u) ** 2 * 22 + 2 * u * (1 - u) * 74 + u * u * 40)(t * 2) : (u => (1 - u) ** 2 * 40 + 2 * u * (1 - u) * 6 + u * u * 26)(t * 2 - 1); put("#lights", "circle", { cx: x, cy: y + 7, r: 4.5, fill: c[i % 5], class: i % 2 ? "odd" : "even" }); }
  setInterval(() => away || $("#lights").classList.toggle("on"), 700); }

// ---- the sky goes by the clock ----
// Colours by hours from sunrise or sunset, by day above 0 and by night below. In between they are mixed.
const LOOK = ["sky-a", "sky-b", "sky-c", "hill-a", "hill-b", "bark", "bark-light", "leaf", "snow", "glow", "sun", "cloud"];
const NIGHT = "0f1030 2b2762 5a4384 29245a 161334 3a2b25 5b463a 3f6b4a c3cbe8 ffe9ae ffb27a 3a3570", DAY = "4f9fe6 93cdf2 dff1f3 8cbcae 4c8576 6a4f38 94745a 63a457 fbfdff fff6cf fff0a6 ffffff";
const MORNING = [[-1.7, NIGHT], [-.8, "2f3a80 8a6bab f0a99a 5f5a9a 332f62 453329 684f40 47744d d8ddf2 ffdcb0 ffb27a 9c7fb4"], [.15, "86aee4 fccfb4 ffecc0 9793c4 5a5c94 54402f 7d6047 5e8f5a f2f4ff fff0c4 ffc27c ffe6d8"], [1.4, "68aae8 bcdcec fdf0d2 93b0ba 527a88 604838 8a6b50 619b58 f8faff fff4cc ffe596 fffaf2"], [2.8, DAY]];
const EVENING = [[-1.7, NIGHT], [-.8, "363a80 94609c ec9478 54498c 332c60 453329 684f40 47744d d6daf0 ffd3a0 ff9c66 8a6a9e"], [.3, "7d8fd6 f0b9b0 fbe3bd 8a7fbd 594f8c 54402f 7d6047 5e8f5a f6f9ff fff4cf ffb06c ffe2d6"], [1.5, "6ba2e2 d6d3d8 fdecc8 90a2ba 537290 604838 8a6b50 619b58 f8faff fff4cc ffdf92 fff4ea"], [2.8, DAY]];
const mix = (a, b, t) => a + (b - a) * t, clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const blend = (a, b, t) => "#" + [0, 2, 4].map(i => Math.round(mix(parseInt(a.substr(i, 2), 16), parseInt(b.substr(i, 2), 16), t)).toString(16).padStart(2, "0")).join("");
/// When the sun rises and sets, in hours. Nobody is asked where they are: the time zone says whether summer time is on,
/// and by that which half of the world it is, and the rest is a middling latitude.
function daylight(at) {
  const east = m => -new Date(at.getFullYear(), m, 1).getTimezoneOffset(), jan = east(0), jul = east(6), south = jan > jul, day = (at - new Date(at.getFullYear(), 0, 1)) / 864e5;
  const long = 12.2 + (jan === jul ? 2.6 : 3.5) * Math.cos((day - (south ? 355 : 172)) / 365.25 * 2 * Math.PI), noon = 12.1 + (-at.getTimezoneOffset() > Math.min(jan, jul) ? 1 : 0);
  return { rise: noon - long / 2, set: noon + long / 2, long, south };
}
/// How far the moon is on its way from new (0) by way of full (.5) to new again.
const moonAge = at => ((at / 864e5 - 10962.76) / 29.530588853 % 1 + 1) % 1;
function sky(at = new Date()) {
  const { rise, set, long, south } = daylight(at), h = at.getHours() + at.getMinutes() / 60, day = h >= rise && h < set, late = h > (rise + set) / 2 || h < (rise + set) / 2 - 12;
  const d = day ? Math.min(h - rise, set - h) : -Math.min((rise - h + 24) % 24, (h - set + 24) % 24), keys = late ? EVENING : MORNING;
  let i = keys.findIndex(k => k[0] >= d); i = i < 0 ? keys.length - 1 : Math.max(i, 1); const [a, b] = [keys[i - 1], keys[i]], t = clamp((d - a[0]) / (b[0] - a[0]), 0, 1), from = a[1].split(" "), to = b[1].split(" "), s = $("#stage").style;
  LOOK.forEach((n, j) => s.setProperty("--" + n, blend(from[j], to[j], t))); s.setProperty("--stars", clamp(.35 - d * .6, 0, 1));
  // One after the other they go over the hills from left to right.
  const p = day ? (h - rise) / long : ((h - set + 24) % 24) / (24 - long), high = day ? 250 + clamp((long - 8.5) / 7, 0, 1) * 100 : 350, x = 26 + 248 * p, y = 482 - Math.sin(Math.PI * p) * high, put = `translate(${x.toFixed(1)} ${y.toFixed(1)})`;
  for (const id of ["#sun", "#moon", "#light"]) $(id).setAttribute("transform", put); $("#sun").style.display = day ? "" : "none"; $("#moon").style.display = day ? "none" : "";
  const age = moonAge(at), c = Math.cos(2 * Math.PI * age), bulge = c * 30, half = age < .5; // which side is lit, and how far the shadow reaches
  $("#phase").setAttribute("d", `M0 -30A30 30 0 0 ${+half} 0 30A${Math.abs(bulge).toFixed(1)} 30 0 0 ${+(half ? c < 0 : c > 0)} 0 -30Z`); if (south) $("#phase").setAttribute("transform", "scale(-1 1)");
  $("#light").style.opacity = day ? 1 : .25 + .75 * (1 - c) / 2;
  // No star shines through the dark side of the moon.
  for (const e of $("#stars").children) e.style.display = !day && Math.hypot(e.getAttribute("cx") - x, e.getAttribute("cy") - y) < 32 ? "none" : "";
  const drift = at / 6e4 * .7; [...$("#clouds").children].forEach((e, n) => e.setAttribute("transform", `translate(${(((drift * (1 + n * .3) + n * 151) % 420) - 60).toFixed(1)} ${[196, 128, 262][n]}) scale(${[1, .72, .85][n]})`)); $("#clouds").style.opacity = clamp(.28 + d * .3, .12, .8);
}
sky(); setInterval(() => away || sky(), 60000);

document.addEventListener("contextmenu", e => e.preventDefault());
ready.finally(() => send("ready"));
