"use strict";
const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

/* bintang: posisi tetap (bukan acak) agar tampilan sama setiap kali dibuka */
for (let i = 0; $("#stars") && i < 90; i++) {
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
  const hidden = Math.max(0, Math.min(1, (top - h * .7) / (h * .3))) * 100;
  $("#peek").style.transform = `translateY(${hidden}%)`;
  $("#peek").style.clipPath = `inset(0 0 ${hidden}% 0)`;
}
const request = () => { if (!queued) { queued = true; requestAnimationFrame(draw); } };
if (!calm) {
  addEventListener("scroll", request, {passive: true});
  addEventListener("resize", request);
  addEventListener("pointermove", e => { if (e.pointerType !== "mouse") return; mx = e.clientX / innerWidth - .5; my = e.clientY / innerHeight - .5; request(); });
  request();
}

/* penanda pil di navbar mengikuti bagian yang sedang dibaca */
const links = $$("nav a.home, nav a.link");
const sections = links.filter(a => a.getAttribute("href").startsWith("#"));
let active = null;
function mark() {
  let current = links.find(a => a.getAttribute("aria-current")) || null;
  for (const a of sections) if ($(a.hash).getBoundingClientRect().top < innerHeight * .45) current = a;
  if (sections.length && innerHeight + scrollY >= document.body.scrollHeight - 4) current = sections.at(-1);
  current = current || links[0];
  links.forEach(a => a.classList.toggle("on", a === current));
  const blob = $("#blob");
  blob.style.opacity = 1;
  blob.style.width = current.offsetWidth + "px";
  blob.style.transform = `translateX(${current.offsetLeft}px)`;
  follow(current);
}
/* Kepala kucing pindah ke atas menu aktif, kedua tangannya memegang kiri-kanannya. */
function follow(current) {
  const head = $("#cat"), paws = [$("#paw-l"), $("#paw-r")];
  if (!head) return;
  const edge = $("nav").getBoundingClientRect().left;
  const center = current.offsetLeft + current.offsetWidth / 2;
  const inside = (x, width) => Math.max(4 - edge, Math.min(document.documentElement.clientWidth - 4 - edge - width, x));
  const left = inside(center - head.offsetWidth / 2, head.offsetWidth);
  head.style.left = left + "px";
  const width = paws[0].offsetWidth;
  const spread = Math.max(current.offsetWidth / 2 - 5, width / 2 + 1);
  paws[0].style.left = center - spread - width / 2 + "px";
  paws[1].style.left = center + spread - width / 2 + "px";
  const meong = $("#meong");
  meong.style.left = inside(left + head.offsetWidth - 8, meong.offsetWidth) + "px";
  if (active && active !== current) for (const paw of paws) { paw.classList.remove("reach"); void paw.offsetWidth; paw.classList.add("reach"); }
  active = current;
}
addEventListener("scroll", mark, {passive: true});
addEventListener("resize", mark);
addEventListener("load", mark);
document.fonts?.ready.then(mark);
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

/* daftar command: satu kategori, atau hasil pencarian dari semua kategori */
const search = $("#q");
if (search) {
  let current = "0";
  const show = () => {
    const q = search.value.trim().toLowerCase();
    let found = 0;
    for (const group of $$("[data-group]")) {
      let visible = 0;
      for (const li of group.querySelectorAll("li")) {
        li.hidden = !!q && !li.textContent.toLowerCase().includes(q);
        if (!li.hidden) visible++;
      }
      group.hidden = q ? !visible : group.dataset.group !== current;
      if (!group.hidden) found += visible;
    }
    $("#none").hidden = found > 0;
    $$("[data-cat]").forEach(b => b.setAttribute("aria-pressed", !q && b.dataset.cat === current));
  };
  $$("[data-cat]").forEach(b => b.onclick = () => { current = b.dataset.cat; search.value = ""; show(); mark(); });
  search.oninput = show;
  show();
}

/* kucing: elus atau ketuk supaya mengeong */
const cat = $("#cat"), bubble = $("#meong");
let audio, lastMeow = 0, stroke = 0, last = null, calmTimer, bubbleTimer;

/* Suara dibuat dengan WebAudio, jadi tidak perlu file suara. */
function meow() {
  const now = Date.now();
  if (now - lastMeow < 900) return;
  lastMeow = now;
  bubble.textContent = ["meong~", "meoong!", "miaw~", "prrr… meong"][Math.floor(Math.random() * 4)];
  bubble.classList.add("on");
  clearTimeout(bubbleTimer);
  bubbleTimer = setTimeout(() => bubble.classList.remove("on"), 1200);
  const Audio = window.AudioContext || window.webkitAudioContext;
  if (!Audio) return;
  audio = audio || new Audio();
  audio.resume();
  const t = audio.currentTime, pitch = .92 + Math.random() * .2;
  const voice = audio.createOscillator(), mouth = audio.createBiquadFilter(), volume = audio.createGain();
  voice.type = "sawtooth";
  voice.frequency.setValueAtTime(480 * pitch, t);
  voice.frequency.linearRampToValueAtTime(780 * pitch, t + .18);
  voice.frequency.exponentialRampToValueAtTime(430 * pitch, t + .65);
  mouth.type = "bandpass"; mouth.Q.value = 4;
  mouth.frequency.setValueAtTime(800, t);
  mouth.frequency.linearRampToValueAtTime(2100, t + .2);
  mouth.frequency.exponentialRampToValueAtTime(900, t + .65);
  volume.gain.setValueAtTime(.0001, t);
  volume.gain.exponentialRampToValueAtTime(.5, t + .08);
  volume.gain.setValueAtTime(.5, t + .35);
  volume.gain.exponentialRampToValueAtTime(.0001, t + .7);
  voice.connect(mouth).connect(volume).connect(audio.destination);
  voice.start(t); voice.stop(t + .72);
}
function heart(x, y) {
  const ns = "http://www.w3.org/2000/svg", svg = document.createElementNS(ns, "svg"), path = document.createElementNS(ns, "path");
  svg.setAttribute("viewBox", "0 0 24 24"); svg.setAttribute("class", "heart"); svg.setAttribute("aria-hidden", "true");
  path.setAttribute("d", "M12 21S3 15 3 8.5C3 5.5 5.2 4 7.5 4c2 0 3.500 1.2 4.500 3 1-1.8 2.500-3 4.500-3C18.800 4 21 5.500 21 8.500 21 15 12 21 12 21Z");
  svg.append(path);
  svg.style.left = x - 9 + "px"; svg.style.top = y - 9 + "px";
  document.body.append(svg);
  setTimeout(() => svg.remove(), 900);
}
if (cat) {
  let travelled = 0;
  cat.addEventListener("pointerdown", e => { last = [e.clientX, e.clientY]; travelled = 0; cat.setPointerCapture(e.pointerId); });
  cat.addEventListener("pointermove", e => {
    if (last) {
      const step = Math.hypot(e.clientX - last[0], e.clientY - last[1]);
      stroke += step; travelled += step;
    }
    last = [e.clientX, e.clientY];
    cat.classList.add("petted");
    clearTimeout(calmTimer);
    calmTimer = setTimeout(() => cat.classList.remove("petted"), 350);
    if (stroke > 70) {
      stroke = 0;
      heart(e.clientX, e.clientY - 20);
      // Mouse boleh bersuara saat dielus; di HP browser baru mengizinkan suara saat jari diangkat.
      if (e.pointerType === "mouse" && navigator.userActivation?.hasBeenActive) meow();
    }
  });
  const release = e => { if (travelled < 10) heart(e.clientX, e.clientY - 20); last = null; meow(); };
  cat.addEventListener("pointerup", release);
  cat.addEventListener("pointerleave", () => { last = null; });
  cat.addEventListener("click", e => { if (e.detail === 0) meow(); }); // keyboard
}
