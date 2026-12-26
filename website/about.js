"use strict";
/* Kucing yang berkeliaran di kartu profil dan mencakar nama Zyvex.
   Memakai meow() dari site.js untuk suara. */
(() => {
  const stage = document.querySelector("#stage");
  if (!stage) return;
  const walker = stage.querySelector("#walker"), body = walker.querySelector("svg");
  const marks = stage.querySelector("#scratches"), name = stage.querySelector("#name");
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const NS = "http://www.w3.org/2000/svg";
  const wait = ms => new Promise(r => setTimeout(r, ms));
  const rand = (a, b) => a + Math.random() * (b - a);
  let x = 0, facing = 1, busy = false, wanted = null, visible = true, noise;

  new IntersectionObserver(([e]) => visible = e.isIntersecting).observe(stage);

  const place = () => walker.style.transform = `translateX(${x}px)`;
  const turn = dir => { facing = dir; body.style.transform = `scaleX(${dir})`; };
  const room = () => Math.max(0, stage.clientWidth - walker.offsetWidth);
  const pose = name => walker.className = name;

  function walkTo(target, speed = 55) {
    target = Math.max(0, Math.min(room(), target));
    if (still || Math.abs(target - x) < 2) { x = target; place(); return Promise.resolve(); }
    turn(target > x ? 1 : -1);
    pose("walking");
    return new Promise(done => {
      let before = performance.now();
      const step = now => {
        const move = speed * Math.min(.05, (now - before) / 1000);
        before = now;
        x = Math.abs(target - x) <= move ? target : x + Math.sign(target - x) * move;
        place();
        if (x !== target) return requestAnimationFrame(step);
        pose("");
        done();
      };
      requestAnimationFrame(step);
    });
  }

  /* Tiga atau empat goresan runcing dan tidak rata, seperti cakar sungguhan. */
  function claw(cx, cy, dir) {
    const set = document.createElementNS(NS, "g");
    const count = Math.random() < .35 ? 4 : 3, lean = rand(.45, .75) * dir, length = rand(34, 46);
    for (let i = 0; i < count; i++) {
      const sx = cx + (i - (count - 1) / 2) * rand(7, 9.5), sy = cy - length / 2 + rand(-4, 4);
      const len = length * (i === 0 || i === count - 1 ? rand(.7, .85) : rand(.95, 1.1));
      const ex = sx + lean * len * .7, ey = sy + len;
      const mx = (sx + ex) / 2 + dir * rand(2, 6), my = (sy + ey) / 2 - rand(1, 4), w = rand(1.6, 2.8);
      // Bentuk tertutup dengan ujung lancip; tepi satunya dibuat bergerigi.
      const d = `M${sx} ${sy}Q${mx + w} ${my - w} ${ex} ${ey}L${mx - w * .2 + rand(-1, 1)} ${my + w * 1.3}L${mx - w * .8} ${my + rand(-1, 1)}Z`;
      for (const [cls, shift] of [["torn", 1.3], ["gash", 0]]) {
        const path = document.createElementNS(NS, "path");
        path.setAttribute("d", d);
        path.setAttribute("class", cls);
        if (shift) path.setAttribute("transform", `translate(${shift} ${shift * .6})`);
        path.style.animationDelay = i * 25 + "ms";
        set.append(path);
      }
    }
    marks.append(set);
    // Simpan paling banyak empat bekas; yang lama memudar.
    const all = [...marks.children].filter(g => !g.classList.contains("old"));
    for (const old of all.slice(0, -4)) { old.classList.add("old"); setTimeout(() => old.remove(), 900); }
    setTimeout(() => { set.classList.add("old"); setTimeout(() => set.remove(), 900); }, 14000);
    name.classList.remove("hit"); void name.offsetWidth; name.classList.add("hit");
  }

  /* Bunyi "srek": desis pendek yang disaring. Hanya setelah pengunjung menyentuh halaman. */
  function rasp() {
    const Audio = window.AudioContext || window.webkitAudioContext;
    if (!Audio || !navigator.userActivation?.hasBeenActive) return;
    noise = noise || new Audio();
    noise.resume();
    const buffer = noise.createBuffer(1, noise.sampleRate * .16, noise.sampleRate), data = buffer.getChannelData(0);
    for (let i = 0; i < data.length; i++) data[i] = (Math.random() * 2 - 1) * (1 - i / data.length);
    const source = noise.createBufferSource(), filter = noise.createBiquadFilter(), volume = noise.createGain();
    source.buffer = buffer;
    filter.type = "bandpass"; filter.frequency.value = 2600; filter.Q.value = .8;
    volume.gain.value = .35;
    source.connect(filter).connect(volume).connect(noise.destination);
    source.start();
  }

  async function scratch(at, loud) {
    const s = stage.getBoundingClientRect(), n = name.getBoundingClientRect();
    const target = at ?? rand(n.left - s.left + 14, n.right - s.left - 14);
    const dir = target - walker.offsetWidth / 2 > x ? 1 : -1;
    // Berhenti sedikit sebelum titik cakar supaya kaki depannya pas mengenai nama.
    await walkTo(target - walker.offsetWidth / 2 - dir * walker.offsetWidth * .34, loud ? 130 : 55);
    turn(dir);
    pose("rearing");
    await wait(still ? 0 : 260);
    pose("rearing swiping");
    const y = n.top - s.top + n.height * .55;
    for (let i = 0; i < 2; i++) {
      await wait(still ? 0 : 170);
      claw(target + rand(-6, 6) + i * dir * 9, y + rand(-5, 5), dir);
      if (loud) rasp();
      await wait(still ? 0 : 170);
    }
    pose("rearing");
    await wait(still ? 0 : 250);
    pose("");
    if (loud && typeof meow === "function") meow();
  }

  async function life() {
    x = 0; place(); pose("");
    await wait(900);
    for (let turnCount = 0; ; turnCount++) {
      if (!visible || document.hidden) { await wait(600); continue; }
      busy = true;
      if (wanted !== null) { const at = wanted; wanted = null; await scratch(at, true); }
      else if (turnCount % 3 === 0) await scratch(null, false);
      else if (!still) await walkTo(rand(0, room()));
      busy = false;
      pose(Math.random() < .5 ? "sitting" : "");
      // Jeda pendek berulang agar ketukan pengunjung cepat ditanggapi.
      for (let t = rand(900, 2600); t > 0 && wanted === null; t -= 100) await wait(100);
    }
  }

  name.addEventListener("click", e => {
    const s = stage.getBoundingClientRect(), n = name.getBoundingClientRect();
    wanted = e.clientX ? e.clientX - s.left : n.left - s.left + n.width / 2;
  });
  walker.addEventListener("click", () => { if (typeof meow === "function") meow(); });
  addEventListener("resize", () => { if (!busy) { x = Math.min(x, room()); place(); } });
  life();
})();
