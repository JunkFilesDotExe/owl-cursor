const { invoke } = window.__TAURI__.core, $ = id => document.getElementById(id); let set;
function show() { [...$("colour").children].forEach((b, i) => b.setAttribute("aria-pressed", i === set.colour)); $("size").value = Math.round(set.size * 100); $("percent").value = Math.round(set.size * 100) + "%"; $("fast").checked = set.fast; }
function change(what) { Object.assign(set, what); show(); invoke("change", { to: set }); }
[...$("colour").children].forEach((b, i) => b.onclick = () => change({ colour: i }));
$("size").oninput = e => change({ size: e.target.value / 100 }); $("fast").onchange = e => change({ fast: e.target.checked });
invoke("settings").then(s => { set = s; show(); }); setInterval(async () => $("cost").textContent = await invoke("cost"), 1000);
