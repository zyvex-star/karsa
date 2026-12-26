"use strict";
const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

/* bintang: posisi tetap (bukan acak) agar tampilan sama setiap kali dibuka */
for (let i = 0; i < 90; i++) {
  const c = document.createElementNS("http://www.w3.org/2000/svg", "circle");
  c.setAttribute("cx", (i * 389) % 1200); c.setAttribute("cy", (i * 211 + i * i * 7) % 800);
  c.setAttribute("r", i % 11 === 0 ? 2.4 : 1.1); c.setAttribute("fill", i % 9 === 0 ? "#ffc21a" : "#8d84bd");
  $("#stars").append(c);
}

/* parallax: digambar sekali per frame, hanya saat ada perubahan */
let mx = 0, my = 0, queued = false;
function draw() {
  queued = false;
  const y = scrollY, h = innerHeight;
  if (y < h * 1.3) {
    for (const el of $$("[data-y]")) el.style.transform = `translate3d(${mx * (el.dataset.x || 0)}px,${y * el.dataset.y + my * (el.dataset.x || 0)}px,0)`;
    if ($("#mark")) $("#mark").style.transform = `translate3d(${mx * -10}px,${y * .12 + my * -8}px,0)`;
  }
  for (const el of $$("[data-float]")) {
    const r = el.parentElement.getBoundingClientRect();
    el.style.transform = innerWidth > 700 ? `translate3d(0,${(r.top + r.height / 2 - h / 2) * el.dataset.float}px,0)` : "";
  }
  const top = $("footer").getBoundingClientRect().top;
  $("#peek").style.transform = `translateY(${Math.max(0, Math.min(1, (top - h * .7) / (h * .3))) * 100}%)`;
}
const request = () => { if (!queued) { queued = true; requestAnimationFrame(draw); } };
if (!calm) {
  addEventListener("scroll", request, {passive: true});
  addEventListener("resize", request);
  addEventListener("pointermove", e => { if (e.pointerType !== "mouse") return; mx = e.clientX / innerWidth - .5; my = e.clientY / innerHeight - .5; request(); });
  request();
}

/* penanda pil di navbar mengikuti bagian yang sedang dibaca */
const links = $$("nav a.link");
const sections = links.filter(a => a.getAttribute("href").startsWith("#"));
function mark() {
  let current = links.find(a => a.getAttribute("aria-current")) || null;
  for (const a of sections) if ($(a.hash).getBoundingClientRect().top < innerHeight * .45) current = a;
  if (sections.length && innerHeight + scrollY >= document.body.scrollHeight - 4) current = sections.at(-1);
  links.forEach(a => a.classList.toggle("on", a === current));
  const blob = $("#blob");
  blob.style.opacity = current ? 1 : 0;
  if (current) { blob.style.width = current.offsetWidth + "px"; blob.style.transform = `translateX(${current.offsetLeft}px)`; }
}
addEventListener("scroll", mark, {passive: true});
addEventListener("resize", mark);
mark();

/* perintah instal */
const install = {
  unix: ["curl -fsSL https://raw.githubusercontent.com/zyvex-star/karsa/main/install.sh | sh", "Di macOS, Karsa dibangun dari source, jadi Rust perlu terpasang."],
  win: ["irm https://raw.githubusercontent.com/zyvex-star/karsa/main/install.ps1 | iex", "Jalankan di PowerShell, bukan Command Prompt."],
  termux: ["pkg install rust git python && curl -fsSL https://raw.githubusercontent.com/zyvex-star/karsa/main/install.sh | sh", "Di HP, Karsa dibangun dari source. Butuh beberapa menit; biarkan Termux tetap terbuka."]
};
function choose(os) {
  $("#os-cmd").textContent = install[os][0];
  $("#os-note").textContent = install[os][1];
  $$("[data-os]").forEach(b => b.setAttribute("aria-selected", b.dataset.os === os));
}
$$("[data-os]").forEach(b => b.onclick = () => choose(b.dataset.os));
if ($("#os-cmd")) choose(/Android/.test(navigator.userAgent) ? "termux" : /Windows/.test(navigator.userAgent) ? "win" : "unix");
$$("[data-copy]").forEach(b => b.onclick = async () => {
  const code = document.getElementById(b.dataset.copy);
  try { await navigator.clipboard.writeText(code.textContent); b.textContent = "Tersalin"; }
  catch { getSelection().selectAllChildren(code); b.textContent = "Tekan salin"; }
  setTimeout(() => b.textContent = "Salin", 1800);
});

/* splash: terminal mengetik sendiri, sekali per sesi */
(async () => {
  let seen = false;
  if (!$("#splash")) return;
  try { seen = sessionStorage.getItem("splash"); sessionStorage.setItem("splash", "1"); } catch {}
  if (!$("#splash") || seen || calm || location.hash) return;
  const box = $("#splash"), out = $("#typed"), caret = document.createElement("span");
  caret.className = "caret";
  let skip = false;
  $("#skip").onclick = () => skip = true;
  addEventListener("keydown", () => skip = true, {once: true});
  box.classList.add("on");
  document.body.style.overflow = "hidden";
  out.append(caret);
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  async function type(text, cls, speed) {
    const span = document.createElement("span");
    span.className = cls;
    out.insertBefore(span, caret);
    for (const ch of text) { if (skip) return; span.textContent += ch; await sleep(speed); }
  }
  await type("$ ", "g", 60);
  await type("karsa run\n\n", "", 75);
  await type(" _  __   _   ___  ___   _\n| |/ /  /_\\ | _ \\/ __| /_\\\n| ' <  / _ \\|   /\\__ \\/ _ \\\n|_|\\_\\/_/ \\_\\_|_\\|___/_/ \\_\\\n\n", "a", 4);
  for (const line of ["memuat agen", "menyiapkan command", "membuka halaman"]) {
    await type("✓ ", "g", 30);
    await type(line + "\n", "", 22);
  }
  await type("\nhalo. mau bikin apa hari ini?", "", 32);
  if (!skip) await sleep(550);
  box.classList.add("done");
  document.body.style.overflow = "";
  setTimeout(() => box.classList.remove("on"), 500);
})();
