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
    const c = h("canvas"); swatches.push({ canvas: c, colour: () => i, k: .88, ground: 102 }); return h("button", { role: "radio", onclick: () => send("colour", i) }, c, name);
  }));
  const size = h("input#size", { type: "range", min: 40, max: 200, step: 5, ariaLabel: W.size, oninput: e => send("size", e.target.value), onchange: () => send("save") });
  const far = h("input#distance", { type: "range", min: 0, max: 160, step: 5, ariaLabel: W.distance, oninput: e => { set.distance = +e.target.value; send("distance", set.distance); fill(); }, onchange: () => send("save") });
  const place = h("div.card#place", {}, dial(), h("div", {}, h("header", {}, h("b", {}, W.place), h("output#where")), h("p.note#place-note"), h("header", {}, h("b", {}, W.distance), h("output#far")), far));
  const lights = set.festive && set.holidays;
  const owl = h("div.page", {},
    h("div.card", {}, colours, h("div.size", {}, h("header", {}, h("b", {}, W.size), h("output")), size)),
    place,
    h("div.card", {}, toggle("yarn", lights ? W.lights : W.yarn, lights ? W.lights_note : W.yarn_note), toggle("hide", W.hide, W.hide_note), toggle("holidays", W.holidays, W.holidays_note)));
  const computer = h("div.page", {},
    h("div.card", {}, toggle("auto", W.auto), h("div.row", {}, h("div", {}, h("b", {}, W.language)), h("div.pick", { role: "radiogroup", ariaLabel: W.language }, ...W.languages.map((l, i) => h("button", { role: "radio", textContent: l, onclick: () => send("language", i) }))))),
    h("div.card", {}, ...W.key_names.map((name, i) => h("div.row", {}, h("div", {}, h("b", {}, name)), keyBox(i, name))), h("div.row#keys-note", {}, h("div.note.bad", {}, W.keys_taken))),
    h("div.card", {}, toggle("check", W.check, W.check_note), h("div.row", {}, h("div#answer", {}), h("button.button#check-now", { textContent: W.check_now, onclick: () => send("check-now") }))));
  const drawing = h("div.page", {},
    h("div.card", {}, toggle("fast", W.fast, W.fast_note), toggle("smooth", W.smooth, W.smooth_note), toggle("card", W.card, W.card_note)),
    h("div.card#now", {}, h("b", {}, W.now), h("span#cost")));
  $("#pages").replaceChildren(owl, computer, drawing); show();
}
function show() {
  [...$("nav").children].forEach((b, i) => { b.ariaSelected = i === tab; b.tabIndex = i === tab ? 0 : -1; }); [...$("#pages").children].forEach((p, i) => p.hidden = i !== tab); $("#pages").scrollTop = 0;
}
$("nav").onkeydown = e => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (d) { tab = (tab + d + 3) % 3; show(); $("nav").children[tab].focus(); } };

function fill() {
  const root = document.documentElement; root.dataset.colour = set.colour; root.classList.toggle("festive", set.festive && set.holidays);
  for (const id of ["yarn", "hide", "holidays", "auto", "check", "fast", "smooth", "card"]) $("#" + id).checked = set[id];
  [...$("#colours").children].forEach((b, i) => b.ariaChecked = i === set.colour); [...$(".pick").children].forEach((b, i) => b.ariaChecked = i === set.choice);
  const s = $("#size"); if (document.activeElement !== s || !held) s.value = set.size; s.style.setProperty("--at", (s.value - 40) / 1.6 + "%"); $("output").textContent = (held ? s.value : set.size) + "%";
  const f = $("#distance"), d = $("#dial"), side = W.sides[Math.round(set.side / 45) % 8], where = set.distance ? side : W.on_arrow; f.value = set.distance; f.style.setProperty("--at", set.distance / 1.6 + "%"); $("#far").textContent = set.distance + " px"; $("#where").textContent = where;
  const a = set.side * Math.PI / 180, r = set.distance ? 41 : 0; $("#thumb").style.translate = `${Math.sin(a) * r}px ${-Math.cos(a) * r}px`; d.ariaValueNow = set.side; d.ariaValueText = where;
  // With the arrow hidden, the owl is the pointer and cannot stand beside it.
  $("#place").classList.toggle("off", set.hide); f.disabled = set.hide; d.ariaDisabled = set.hide; d.tabIndex = set.hide ? -1 : 0; $("#place-note").textContent = set.hide ? W.place_off : W.place_hint; $("#place-note").hidden = !set.hide && !!set.distance;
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
  const off = () => set.hide;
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
window.rest = yes => { const was = away; away = yes; if (was && !yes) next(); };
function frame(t) {
  next(); if (!wasm || !set) return; const dt = Math.min((t - last) / 1000, .1); last = t; if (dt <= 0) return;
  const festive = set.festive && set.holidays, tall = $("#stage").clientHeight, zoom = Math.max($("#stage").clientWidth / 300, tall / 620);
  const k = .95 + set.size / 100 * .72, ground = tall - (640 - 504) * zoom, top = Math.max(0, Math.floor(ground - 172 * k)), low = Math.ceil(ground + 14 * k);
  // Only as much canvas as the owl can fill.
  const c = stage.canvas.style; c.top = top + "px"; c.height = low - top + "px";
  paint(stage, dt, k, ground - top, set.colour, set.hat, festive);
  // The small ones need no more than thirty pictures a second.
  if ((beat += dt) > .032) { if (tab === 0) for (const s of swatches) paint(s, beat, s.k, s.ground, s.colour(), 0, false); beat = 0; }
  if (moved) moved--;
}

// ---- the scene ----
{ let n = 9; const rnd = () => (n = n * 16807 % 2147483647) / 2147483647, svg = "http://www.w3.org/2000/svg", put = (on, tag, a) => { const e = document.createElementNS(svg, tag); for (const k in a) e.setAttribute(k, a[k]); $(on).append(e); };
  for (let i = 0; i < 46; i++) put("#stars", "circle", { cx: rnd() * 300, cy: rnd() * rnd() * 420, r: .5 + rnd() * 1.1, opacity: .35 + rnd() * .65 });
  let firs = ""; for (let i = 0; i < 13; i++) { const x = i * 25 + rnd() * 12 - 6, y = 530 - rnd() * 14, s = 14 + rnd() * 16; firs += `M${x} ${y - s * 2.6}l${s * .55} ${s}h-${s * .22}l${s * .4} ${s * .9}h-${s * .2}l${s * .4} ${s * 1.1}h-${s * 1.86}l${s * .4} -${s * 1.1}h-${s * .2}l${s * .4} -${s * .9}h-${s * .22}z`; } $("#firs").setAttribute("d", firs);
  put("#lights", "path", { d: "M-6 22 Q75 74 150 40 T306 26" }); const c = ["#ff5d73", "#ffd23c", "#4cc9f0", "#7ae582", "#ff9f43"];
  for (let i = 0; i < 13; i++) { const t = (i + .5) / 13, x = -6 + 312 * t, y = t < .5 ? (u => (1 - u) ** 2 * 22 + 2 * u * (1 - u) * 74 + u * u * 40)(t * 2) : (u => (1 - u) ** 2 * 40 + 2 * u * (1 - u) * 6 + u * u * 26)(t * 2 - 1); put("#lights", "circle", { cx: x, cy: y + 7, r: 4.5, fill: c[i % 5], class: i % 2 ? "odd" : "even" }); }
  setInterval(() => away || $("#lights").classList.toggle("on"), 700); }

document.addEventListener("contextmenu", e => e.preventDefault());
ready.finally(() => send("ready"));
