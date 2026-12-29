/* 0.11: итоги года. Открываются 31 декабря и до конца января, всё рисуется на холсте, музыка сочиняется на месте */
const yearNow = (d = nowT()) => (d.getMonth() === 11 && d.getDate() === 31 ? d.getFullYear() : d.getMonth() === 0 ? d.getFullYear() - 1 : 0);
const yKey = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
/** Всё, что JoyDock знает о годе. До 0.11 время не делилось по годам, эта часть относится к 2026-му */
async function yearData(y) {
  const sec = {}, runs = {}, ys = S.years || {}, add = (id, s, n) => { sec[id] = (sec[id] || 0) + s; runs[id] = (runs[id] || 0) + n; };
  for (const [id, v] of Object.entries(ys[y] || {})) add(id, v.sec || 0, v.n || 0);
  if (y === 2026) for (const [id, v] of Object.entries(S.stats || {})) { let s = v.sec || 0, n = v.n || 0; for (const o of Object.values(ys)) if (o[id]) { s -= o[id].sec || 0; n -= o[id].n || 0; } if (s > 0) add(id, s, Math.max(0, n)); }
  const nm = (id) => games.find((g) => g.id === id), top = Object.entries(sec).filter(([id, s]) => s >= 60 && nm(id) && !nm(id).app).sort((a, b) => b[1] - a[1]).map(([id, s]) => ({ g: nm(id), s, n: runs[id] }));
  const days = Object.entries(S.days || {}).filter(([d, s]) => d.startsWith(y + '-') && s >= 60).sort(), hours = (S.hours || {})[y] || {};
  const ach = await call('year_ach', { from: Math.floor(new Date(y, 0, 1) / 1000), to: Math.floor(new Date(y + 1, 0, 1) / 1000) }).catch(() => null) || { n: 0, games: [], last: [] };
  const steam = Object.entries(sTime).map(([id, t]) => ({ g: nm('steam:' + id), s: t[0] * 60 })).filter((x) => x.g && !x.g.app && x.s >= 3600).sort((a, b) => b.s - a.s);
  const played = games.filter((g) => !g.app && (sec[g.id] || (g.last && new Date(g.last * 1000).getFullYear() === y))).length, sum = days.reduce((a, d) => a + d[1], 0) || top.reduce((a, t) => a + t.s, 0);
  return { y, top, days, hours, ach, steam, played, sum, steamSum: Object.values(sTime).reduce((a, t) => a + t[0] * 60, 0), best: [...days].sort((a, b) => b[1] - a[1])[0] };
}
/** Кто вы в этом году */
function yearWho(d) {
  const h = Object.entries(d.hours), all = h.reduce((a, x) => a + x[1], 0), night = h.filter(([k]) => +k < 6).reduce((a, x) => a + x[1], 0);
  if (all > 7200 && night / all > .35) return ['Ночная сова', 'Больше трети времени вы играли после полуночи'];
  if (d.ach.n >= 100) return ['Охотник за достижениями', 'Сто наград за год собирает не каждый'];
  if (d.best && d.best[1] >= 18000) return ['Марафонец', 'Пять часов подряд для вас разминка'];
  if (d.played >= 20) return ['Исследователь', 'Вам интересно всё и сразу'];
  if (d.top.length > 1 && d.sum && d.top[0].s / d.sum > .6) return ['Верный игрок', 'Одна любимая игра лучше десяти случайных'];
  if (d.ach.n >= 20) return ['Собиратель наград', 'Достижения сами идут к вам в руки'];
  return ['Ценитель', 'Играете понемногу, зато с удовольствием'];
}
const yh = (s) => (s >= 3600 ? [Math.round(s / 3600), 'ч'] : [Math.round(s / 60), 'мин']);

// ---------- музыка ----------
const YMus = {
  c: null, out: null, t: 0, st: 0, id: 0, lv: 0,
  start() { try { this.c = new AudioContext(); } catch (e) { return; } const c = this.c; this.out = c.createGain(); this.out.gain.value = 0; const cp = c.createDynamicsCompressor(); this.out.connect(cp); cp.connect(c.destination); this.rv = c.createConvolver(); const n = c.sampleRate * 2.4, b = c.createBuffer(2, n, c.sampleRate); for (let k = 0; k < 2; k++) { const d = b.getChannelData(k); for (let i = 0; i < n; i++) d[i] = (Math.random() * 2 - 1) * (1 - i / n) ** 3; } this.rv.buffer = b; const w = c.createGain(); w.gain.value = .35; this.rv.connect(w); w.connect(this.out); this.t = c.currentTime + .1; this.st = 0; this.vol(); this.id = setInterval(() => this.tick(), 60); },
  vol() { if (this.c) this.out.gain.setTargetAtTime((S.yearSnd ?? 70) / 100 * .7, this.c.currentTime, .3); },
  stop() { if (!this.c) return; clearInterval(this.id); const c = this.c; this.out.gain.setTargetAtTime(0, c.currentTime, .25); this.c = null; setTimeout(() => c.close().catch(() => {}), 1200); },
  n(m, t, len, v, type = 'triangle', wet = 0) { const c = this.c, o = c.createOscillator(), g = c.createGain(); o.type = type; o.frequency.value = 440 * 2 ** ((m - 69) / 12); g.gain.setValueAtTime(.0001, t); g.gain.linearRampToValueAtTime(v, t + .008); g.gain.exponentialRampToValueAtTime(.0001, t + len); o.connect(g); g.connect(this.out); if (wet) g.connect(this.rv); o.start(t); o.stop(t + len + .05); },
  noise(t, len, v, fr, q = 'highpass') { const c = this.c; if (!this.nb) { const b = c.createBuffer(1, c.sampleRate, c.sampleRate), d = b.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1; this.nb = b; } const s = c.createBufferSource(), f = c.createBiquadFilter(), g = c.createGain(); s.buffer = this.nb; f.type = q; f.frequency.value = fr; g.gain.setValueAtTime(v, t); g.gain.exponentialRampToValueAtTime(.0001, t + len); s.connect(f); f.connect(g); g.connect(this.out); s.start(t, Math.random() * .5, len + .05); },
  kick(t) { const c = this.c, o = c.createOscillator(), g = c.createGain(); o.frequency.setValueAtTime(140, t); o.frequency.exponentialRampToValueAtTime(42, t + .16); g.gain.setValueAtTime(.55, t); g.gain.exponentialRampToValueAtTime(.0001, t + .28); o.connect(g); g.connect(this.out); o.start(t); o.stop(t + .3); },
  // четыре аккорда по такту: ре, си минор, соль, ля. Чем дальше итоги, тем больше инструментов
  tick() {
    const c = this.c; if (!c) return; const s16 = 60 / 112 / 4, CH = [[50, 66, 69, 74], [47, 62, 66, 71], [43, 62, 67, 71], [45, 61, 64, 69]], AR = [0, 2, 3, 1, 2, 3, 2, 1, 0, 2, 3, 2, 1, 3, 2, 3];
    while (this.t < c.currentTime + .25) {
      const k = this.st % 16, h = CH[(this.st >> 4) % 4], l = this.lv, t = this.t, bar = this.st >> 4;
      if (k === 0) h.slice(1).forEach((m) => this.n(m - 12, t, 2.1, .05, 'sawtooth', 0));
      if (l >= 1 ? k % 2 === 0 : k % 4 === 0) this.n(h[1 + AR[(k + bar * 3) % 16] % 3] + 12, t, .7, .075, 'sine', 1);
      if (l >= 1 && [0, 6, 8, 14].includes(k)) this.n(h[0] - 12, t, .3, .2, 'triangle');
      if (l >= 2 && (k % 4 === 0)) this.kick(t); if (l >= 2 && k % 8 === 4) this.noise(t, .16, .16, 1500);
      if (l >= 1 && k % 4 === 2) this.noise(t, .06, .06, 7000); if (l >= 3 && k % 2 === 0) this.n(98, t, .05, .012, 'square');
      if (l >= 3 && bar % 2 && [0, 3, 6, 10, 12].includes(k)) this.n(h[1 + (k % 3)] + 24, t, .5, .04, 'sine', 1);
      this.t += s16; this.st++;
    }
  },
  hit() { if (!this.c) return; const t = this.c.currentTime; this.noise(t, .5, .1, 900, 'bandpass'); [74, 78, 81, 86].forEach((m, i) => this.n(m, t + i * .05, .9, .06, 'sine', 1)); },
  boom() { if (!this.c) return; const t = this.c.currentTime; this.kick(t); this.noise(t, .7, .09, 500, 'lowpass'); }
};

// ---------- показ ----------
const YC = [['#1b2a78', '#0a0b1e'], ['#6b2f8f', '#120a1e'], ['#8f3a2f', '#1a0a0c'], ['#1f6b5a', '#07140f'], ['#8a5a1c', '#181006'], ['#2f49c9', '#0a0d22'], ['#8f2f5a', '#1a0912'], ['#2f7d4a', '#07140b'], ['#3a2f8f', '#0c0a1e']];
const yo = (u, a = 0, b = 1) => { const x = Math.max(0, Math.min(1, (u - a) / (b - a))); return 1 - (1 - x) ** 3; }, yb = (u, a = 0, b = 1) => { const x = Math.max(0, Math.min(1, (u - a) / (b - a))); return 1 + 2.7 * (x - 1) ** 3 + 1.7 * (x - 1) ** 2; };
const Yr = {
  on: false, i: 0, u: 0, T: 0, last: 0, raf: 0, pics: {}, L: [], fw: [],
  async open(y) {
    if (this.on) return; this.on = true; await loadSTime(); const d = this.d = await yearData(y); this.L = ['intro'];
    if (d.sum >= 60 || d.steamSum) this.L.push('time'); if (d.top[0]) this.L.push('top'); if (d.top.length > 2) this.L.push('five'); if (d.steam.length > 2) this.L.push('steam'); if (d.ach.n) this.L.push('ach'); if (d.days.length) this.L.push('days'); if (Object.values(d.hours).reduce((a, b) => a + b, 0) >= 3600) this.L.push('hour'); this.L.push('who', 'end');
    const box = document.createElement('div'); box.id = 'yr'; box.innerHTML = '<canvas aria-hidden="true"></canvas><p class="sr" aria-live="polite"></p>'; document.body.append(box); document.body.classList.add('yron'); this.cv = $('canvas', box); this.g = this.cv.getContext('2d');
    const im = (k, u) => { if (!u || this.pics[k]) return; const i = new Image(); i.src = u; this.pics[k] = i; }, url = (g) => g.cover && (/^https:/.test(g.cover) ? g.cover : fileUrl(g.cover));
    [...d.top.slice(0, 5), ...d.steam.slice(0, 5)].forEach((t) => im(t.g.id, url(t.g))); d.ach.last.forEach((a) => im('a' + a.icon, a.icon));
    im('owl', 'data:image/svg+xml,' + encodeURIComponent(owl().replace('<svg ', '<svg xmlns="http://www.w3.org/2000/svg" width="480" height="480" ').replace(/<g class="lid">.*<\/g>/, '')));
    this.size(); this.snow = Array.from({ length: 90 }, () => [Math.random(), Math.random(), .3 + Math.random()]); this.i = 0; this.u = 0; this.T = 0; this.fw = []; this.done = false; this.hush = !!(music && music.playing); if (this.hush) call('media_key', { key: 'playpause' });
    YMus.start(); this.say(); this.last = performance.now(); this.raf = requestAnimationFrame((t) => this.loop(t)); if (S.yearSeen !== y) save({ yearSeen: y });
  },
  close() { if (!this.on) return; this.on = false; cancelAnimationFrame(this.raf); YMus.stop(); $('#yr')?.remove(); document.body.classList.remove('yron'); if (this.hush) call('media_key', { key: 'playpause' }); this.pics = {}; Nav.spring(); if (isTab(screen)) draw(); },
  size() { const r = Math.min(1.5, devicePixelRatio || 1); this.cv.width = innerWidth * r; this.cv.height = innerHeight * r; },
  loop(t) { if (!this.on) return; const dt = Math.min(.05, (t - this.last) / 1000); this.last = t; this.u += dt; this.T += dt; if (this.L[this.i] !== 'end' && this.u > 7) this.go(1); this.draw(); this.raf = requestAnimationFrame((t) => this.loop(t)); },
  go(n) { const i = this.i + n; if (i < 0 || i >= this.L.length) return; this.i = i; this.u = 0; YMus.lv = Math.min(3, i); YMus.hit(); this.say(); },
  say() { const p = $('#yr .sr'); if (p) p.textContent = tr({ intro: 'Ваш год в играх', time: 'Вы играли', top: 'Игра года', five: 'Пятёрка года', steam: 'За всё время в Steam', ach: 'Достижения года', days: 'Самый игровой день', hour: 'Ваше время суток', who: 'Кто вы в этом году', end: 'С Новым годом!' }[this.L[this.i]]); },
  btn(i) {
    const end = this.L[this.i] === 'end'; if (i === 1) return this.close(); if (i === 2) { save({ yearSnd: (S.yearSnd ?? 70) ? 0 : 70 }, true); return YMus.vol(); }
    if (i === 3 && end) return this.shot(); if (i === 0 || i === 5 || i === 7 || i === 15) return end ? (i === 0 ? this.close() : 0) : this.u < .5 ? 0 : this.go(1); if (i === 4 || i === 6 || i === 14) return this.go(-1);
  },
  async shot() { if (this.busy) return; this.busy = true; this.draw(); await new Promise((r) => setTimeout(r, 120)); let ok = true; await call('screenshot').catch(() => { ok = false; }); this.busy = false; this.note = ok ? 'Картинка сохранена в снимках JoyDock' : 'Картинку сохранить не удалось'; this.nT = this.T; },
  // --- рисование в координатах 1920 на 1080
  t(s, x, y, z, o = {}) { const g = this.g; g.save(); g.globalAlpha *= o.a ?? 1; g.font = `${o.w || 700} ${z}px Inter,'Segoe UI',sans-serif`; g.textAlign = o.al || 'left'; g.textBaseline = 'alphabetic'; const w = g.measureText(s).width, k = o.max && w > o.max ? o.max / w : 1; g.translate(x, y); g.scale(k * (o.s || 1), k * (o.s || 1)); g.fillStyle = o.c || '#fff'; if ('letterSpacing' in g && z > 60) g.letterSpacing = `${-z * .03}px`; g.fillText(s, 0, 0); g.restore(); return w * k; },
  rr(x, y, w, h, r) { const g = this.g; g.beginPath(); g.roundRect(x, y, w, h, r); },
  pic(id, x, y, w, h, r, name) { const g = this.g, i = this.pics[id]; g.save(); this.rr(x, y, w, h, r); g.clip(); g.fillStyle = 'rgba(255,255,255,.12)'; g.fillRect(x, y, w, h); if (i && i.complete && i.naturalWidth) { const k = Math.max(w / i.naturalWidth, h / i.naturalHeight); g.drawImage(i, x + (w - i.naturalWidth * k) / 2, y + (h - i.naturalHeight * k) / 2, i.naturalWidth * k, i.naturalHeight * k); } else if (name) this.t([...name][0], x + w / 2, y + h / 2 + h * .15, h * .42, { al: 'center' }); g.restore(); },
  owl(x, y, z, r = 0) { const i = this.pics.owl, g = this.g; if (!i || !i.complete || !i.naturalWidth) return; g.save(); g.translate(x, y - Math.abs(Math.sin(this.T * 5.9)) * z * .05); g.rotate(r); g.imageSmoothingEnabled = false; g.drawImage(i, -z / 2, -z / 2, z, z); g.restore(); },
  draw() {
    const g = this.g, W = this.cv.width, H = this.cv.height, u = this.u, T = this.T, id = this.L[this.i], c = YC[this.i % YC.length], k = Math.min(W / 1920, H / 1080);
    g.setTransform(1, 0, 0, 1, 0, 0); g.globalAlpha = 1; const bg = g.createLinearGradient(0, 0, W * .3, H); bg.addColorStop(0, c[1]); bg.addColorStop(1, '#06060c'); g.fillStyle = bg; g.fillRect(0, 0, W, H);
    for (const [ax, ay, s, n] of [[.8, .1, .75, 0], [.12, .95, .6, 2]]) { const x = W * (ax + .05 * Math.sin(T * .4 + n)), y = H * (ay + .06 * Math.cos(T * .33 + n)), r = g.createRadialGradient(x, y, 0, x, y, W * s); r.addColorStop(0, c[0]); r.addColorStop(1, c[0] + '00'); g.fillStyle = r; g.fillRect(0, 0, W, H); }
    g.fillStyle = '#fff'; for (const [x, y, z] of this.snow) { g.globalAlpha = .12 + z * .22; g.beginPath(); g.arc(((x + Math.sin(T * .5 + y * 9) * .012) % 1) * W, ((y + T * .035 * z) % 1) * H, z * 3.4 * k, 0, 7); g.fill(); } g.globalAlpha = 1;
    g.setTransform(k, 0, 0, k, (W - 1920 * k) / 2, (H - 1080 * k) / 2); g.save(); g.globalAlpha = yo(u, 0, .25); g.translate(60 * (1 - yo(u, 0, .5)), 0); this[id](g, u, this.d); g.restore();
    if (!this.busy) this.hud(g, id);
  },
  hud(g, id) {
    const n = this.L.length, w = 1500 / n; for (let i = 0; i < n; i++) { g.fillStyle = 'rgba(255,255,255,.2)'; this.rr(210 + i * w, 44, w - 10, 7, 4); g.fill(); const p = i < this.i ? 1 : i === this.i ? (id === 'end' ? 1 : Math.min(1, this.u / 7)) : 0; if (p) { g.fillStyle = '#fff'; this.rr(210 + i * w, 44, Math.max(7, (w - 10) * p), 7, 4); g.fill(); } }
    const b = id === 'end' ? [['A', 'Готово'], ['Y', 'Сохранить картинку'], ['X', 'Звук'], ['LB', 'Назад']] : [['A', 'Дальше'], ['B', 'Закрыть'], ['X', 'Звук']]; let x = 210; for (const [q, l] of b) { const z = q.length > 1 ? 58 : 42; g.strokeStyle = 'rgba(255,255,255,.5)'; g.lineWidth = 2; this.rr(x, 1006, z, 42, 21); g.stroke(); this.t(q, x + z / 2, 1035, 22, { al: 'center' }); x += z + 14; x += this.t(tr(l), x, 1036, 25, { w: 500, c: '#c9c6d2' }) + 44; }
    if (this.note && this.T - this.nT < 4) this.t(tr(this.note), 1710, 1036, 25, { al: 'right', w: 600 });
  },
  head(s, u) { this.t(tr(s), 210, 200, 52, { w: 600, c: '#cfcbe0', a: yo(u, .1, .5), max: 1500 }); },
  intro(g, u, d) { [...String(d.y)].forEach((c, i) => { const k = yb(u, .15 + i * .14, .75 + i * .14); g.save(); g.translate(560 + i * 268, 560); g.scale(Math.max(.01, k), Math.max(.01, k)); g.rotate((1 - k) * .5 + .02 * Math.sin(this.T * 2 + i)); this.t(c, 0, 130, 420, { al: 'center', w: 800 }); g.restore(); }); this.t(tr('Ваш год в играх'), 960, 850, 78, { al: 'center', a: yo(u, .9, 1.5), max: 1500 }); this.owl(960, 210, 210 * yb(u, .6, 1.1)); },
  time(g, u, d) {
    const main = d.sum >= 600 ? d.sum : d.steamSum, own = d.sum >= 600, [n, un] = yh(main); this.head(own ? 'Вы играли' : 'За всё время в Steam', u); const w = this.t(Math.round(n * yo(u, .3, 2)).toLocaleString(LOC), 200, 610, 400, { w: 800, max: 1250 }); this.t(tr(un), 240 + w, 610, 130, { c: '#cfcbe0', a: yo(u, .5, 1) });
    const f = Math.floor(main / 7200), l = [f >= 2 && tr(`Фильмов за это время: ${f.toLocaleString(LOC)}`), own && d.days[0] && tr(`JoyDock считает с ${new Date(d.days[0][0] + 'T12:00').toLocaleDateString(LOC, { day: 'numeric', month: 'long' })}`), own && d.steamSum >= 3600 && tr(`За всё время в Steam: ${Math.round(d.steamSum / 3600).toLocaleString(LOC)} ч`)].filter(Boolean);
    l.forEach((s, i) => this.t(s, 210, 760 + i * 76, 48, { w: 500, a: yo(u, 2 + i * .4, 2.6 + i * .4), max: 1500 }));
  },
  top(g, u, d) {
    const t = d.top[0], k = yb(u, .2, 1); this.head('Игра года', u); g.save(); g.translate(640, 560); g.scale(k, k); g.rotate(-.045 + .012 * Math.sin(this.T * 1.4)); g.shadowColor = 'rgba(0,0,0,.6)'; g.shadowBlur = 80; g.shadowOffsetY = 30; g.fillStyle = '#111'; this.rr(-430, -200, 860, 402, 34); g.fill(); g.shadowColor = 'transparent'; this.pic(t.g.id, -430, -200, 860, 402, 34, t.g.name); g.restore();
    this.t(t.g.name, 1140, 500, 84, { w: 800, a: yo(u, .9, 1.4), max: 600 }); this.t(tr(dur(t.s * yo(u, 1.2, 2.4))), 1140, 610, 66, { c: '#ffd27a', a: yo(u, 1.2, 1.6), max: 600 }); if (t.n) this.t(tr(`Запусков: ${t.n}`), 1140, 690, 42, { w: 500, c: '#cfcbe0', a: yo(u, 1.6, 2.1), max: 600 });
  },
  list(l, u, title) { const g = this.g; this.head(title, u); const mx = l[0].s; l.slice(0, 5).forEach((t, i) => { const a = .3 + (4 - i) * .22, k = yo(u, a, a + .6), y = 262 + i * 140; g.save(); g.globalAlpha *= k; g.translate((1 - k) * 200, 0); this.t(String(i + 1), 240, y + 80, 64, { w: 800, al: 'center', c: i ? '#8f8aa5' : '#ffd27a' }); this.pic(t.g.id, 300, y, 246, 115, 18, t.g.name); this.t(t.g.name, 586, y + 48, 42, { max: 800 }); g.fillStyle = 'rgba(255,255,255,.14)'; this.rr(586, y + 72, 850, 18, 9); g.fill(); g.fillStyle = i ? '#fff' : '#ffd27a'; this.rr(586, y + 72, Math.max(18, 850 * t.s / mx * yo(u, a + .3, a + 1.4)), 18, 9); g.fill(); this.t(tr(durW(t.s)), 1710, y + 92, 42, { al: 'right', max: 240 }); g.restore(); }); },
  five(g, u, d) { this.list(d.top, u, 'Пятёрка года'); },
  steam(g, u, d) { this.list(d.steam, u, 'За всё время в Steam'); },
  ach(g, u, d) {
    const l = d.ach.last; l.forEach((a, i) => { const x = 1000 + (i % 4) * 185, y = 250 + Math.floor(i / 4) * 200, k = yb(u, .4 + i * .09, 1 + i * .09); if (k <= .01) return; g.save(); g.translate(x + 75, y + 75 + 8 * Math.sin(this.T * 2 + i)); g.scale(k, k); this.pic('a' + a.icon, -75, -75, 150, 150, 28, a.name); g.restore(); });
    this.head('Достижения года', u); this.t(String(Math.round(d.ach.n * yo(u, .3, 1.9))), 200, 600, 340, { w: 800, max: 720 }); const b = d.ach.games[0], gm = b && games.find((x) => x.id === b.id); if (gm) { this.t(tr('Больше всего наград'), 210, 730, 42, { w: 500, c: '#cfcbe0', a: yo(u, 1.9, 2.4), max: 720 }); this.t(`${gm.name}: ${b.n}`, 210, 796, 54, { a: yo(u, 2.1, 2.6), max: 720 }); }
  },
  days(g, u, d) {
    const m = Object.fromEntries(d.days), mx = d.best[1], a = new Date(d.y, 0, 1), off = (a.getDay() + 6) % 7; this.head('Самый игровой день', u); this.t(new Date(d.best[0] + 'T12:00').toLocaleDateString(LOC, { day: 'numeric', month: 'long' }), 204, 380, 150, { w: 800, a: yo(u, .4, .9), max: 1500 }); this.t(tr(dur(d.best[1])), 210, 470, 62, { c: '#ffd27a', a: yo(u, .8, 1.3) });
    for (let i = 0; i < 366; i++) { const x = new Date(d.y, 0, 1 + i); if (x.getFullYear() !== d.y) break; const c = Math.floor((i + off) / 7), r = (i + off) % 7, v = m[yKey(x)] || 0, k = yo(u, .6 + c * .025, 1 + c * .025), hot = yKey(x) === d.best[0]; g.fillStyle = v ? `rgba(255,210,122,${.35 + .65 * v / mx})` : 'rgba(255,255,255,.09)'; const z = 22 * k * (hot ? 1.25 + .2 * Math.sin(this.T * 5) : 1); this.rr(210 + c * 28.3 + (22 - z) / 2, 590 + r * 28.3 + (22 - z) / 2, z, z, 5); g.fill(); }
    this.t(tr(`Дней с играми: ${d.days.length}`), 210, 880, 46, { w: 500, a: yo(u, 2, 2.5), max: 1500 });
  },
  hour(g, u, d) {
    const h = Array.from({ length: 24 }, (_, i) => d.hours[i] || 0), mx = Math.max(...h), p = [['ночью', 0, 6], ['утром', 6, 12], ['днём', 12, 18], ['вечером', 18, 24]].map(([n, a, b]) => [n, h.slice(a, b).reduce((x, y) => x + y, 0)]).sort((a, b) => b[1] - a[1])[0][0]; this.head('Ваше время суток', u);
    h.forEach((v, i) => { const a = i / 24 * Math.PI * 2 - Math.PI / 2, L = 40 + 190 * v / mx * yo(u, .3 + i * .04, 1.2 + i * .04); g.save(); g.translate(1360, 570); g.rotate(a); g.fillStyle = v === mx ? '#ffd27a' : v ? '#fff' : 'rgba(255,255,255,.18)'; this.rr(130, -12, L, 24, 12); g.fill(); g.restore(); if (i % 6 === 0) this.t(String(i), 1360 + Math.cos(a) * 92, 582 + Math.sin(a) * 92, 34, { al: 'center', c: '#cfcbe0' }); });
    this.t(tr('Чаще всего вы играете'), 210, 520, 56, { w: 500, c: '#cfcbe0', a: yo(u, .6, 1.1), max: 780 }); this.t(tr(p), 204, 660, 150, { w: 800, a: yo(u, .9, 1.4), max: 780 });
  },
  who(g, u, d) { const w = yearWho(d); this.head('Кто вы в этом году', u); this.owl(960, 470, 330 * yb(u, .3, .9), .06 * Math.sin(this.T * 3)); this.t(tr(w[0]), 960, 790, 130, { al: 'center', w: 800, a: yo(u, 1, 1.5), s: .8 + .2 * yb(u, 1, 1.6), max: 1600 }); this.t(tr(w[1]), 960, 880, 48, { al: 'center', w: 500, c: '#cfcbe0', a: yo(u, 1.6, 2.1), max: 1500 }); },
  end(g, u, d) {
    if (!matchMedia('(prefers-reduced-motion:reduce)').matches) { if (u > .3 && Math.random() < .045 && this.fw.length < 8) { this.fw.push([200 + Math.random() * 1520, 130 + Math.random() * 380, this.T, Math.random() * 360]); YMus.boom(); } this.fw = this.fw.filter((f) => this.T - f[2] < 1.7); for (const [x, y, t0, h] of this.fw) { const a = (this.T - t0) / 1.7; for (let i = 0; i < 34; i++) { const q = i / 34 * 6.283 + h, r = 210 * yo(a, 0, .8) * (.55 + .45 * ((i * 7) % 5) / 4); g.globalAlpha = (1 - a) * .9; g.fillStyle = `hsl(${h + (i % 3) * 25},95%,72%)`; g.beginPath(); g.arc(x + Math.cos(q) * r, y + Math.sin(q) * r + 120 * a * a, 6 * (1 - a) + 1.5, 0, 7); g.fill(); } } g.globalAlpha = yo(u, 0, .25); }
    this.t(tr('С Новым годом!'), 960, 220, 118, { al: 'center', w: 800, s: .8 + .2 * yb(u, .2, .9), max: 1500 }); g.fillStyle = 'rgba(12,11,20,.78)'; this.rr(210, 300, 1500, 620, 48); g.fill();
    const t = d.top[0] || d.steam[0]; if (t) this.pic(t.g.id, 260, 350, 700, 327, 30, t.g.name); if (t) { this.t(tr(d.top[0] ? 'Игра года' : 'За всё время в Steam'), 262, 742, 36, { w: 500, c: '#cfcbe0', max: 690 }); this.t(t.g.name, 260, 800, 54, { max: 690 }); } this.t(tr(yearWho(d)[0]), 260, 872, 42, { c: '#ffd27a', max: 690 });
    [[durW(d.sum), 'в играх'], [String(d.played), 'игр за год'], [String(d.ach.n), 'достижений'], [d.best ? durW(d.best[1]) : '—', 'самый долгий день']].forEach(([v, l], i) => { const x = 1020 + (i % 2) * 345, y = 440 + Math.floor(i / 2) * 200, a = yo(u, .6 + i * .15, 1.1 + i * .15); this.t(tr(v), x, y, 84, { w: 800, a, max: 320 }); this.t(tr(l), x, y + 54, 34, { w: 500, c: '#cfcbe0', a, max: 320 }); });
    this.owl(1110, 800, 150); this.t(`JoyDock ${d.y}`, 1215, 822, 54, { max: 460 });
  }
};
const yTile = () => { const y = yearNow(), n = nowT(); return `<button class="card tile" data-act="${y ? 'year' : 'yearno'}" data-v="${y}"><span class="ti">${svg(I.star || I.cup, 28)}</span><span><b>${`Итоги ${y || n.getFullYear()}`}</b><span class="dim">${y ? 'Ваши игры, часы и достижения с музыкой' : 'Откроются 31 декабря'}</span></span></button>`; };
Object.assign(Act, { year: (y) => Yr.open(+y || yearNow() || nowT().getFullYear()), yearno: () => toast('Откроются 31 декабря') });
/** Один раз предлагает посмотреть, когда человек в меню и ничем не занят */
function yearAsk() {
  const y = yearNow(); if (!y || S.yearSeen === y || yearAsk.y === y || Yr.on || OV || !S.tourDone || !focused || resting || modal || ikb || screen !== 'home' || document.body.classList.contains('peek') || $('.launch') || (typeof Arc !== 'undefined' && document.body.classList.contains('arcon'))) return;
  yearAsk.y = y; ask(`Итоги ${y} готовы`, [['go', 'Посмотреть', true], ['', 'Позже'], ['no', 'Больше не предлагать']], (v) => { if (v === 'go') Yr.open(y); else if (v === 'no') save({ yearSeen: y }); });
}
if (!OV) {
  setTimeout(() => setInterval(yearAsk, 4000), 6000); addEventListener('resize', () => Yr.on && Yr.size());
  addEventListener('keydown', (e) => { if (!Yr.on) return; e.preventDefault(); e.stopImmediatePropagation(); const b = { Enter: 0, ' ': 0, ArrowRight: 5, ArrowLeft: 4, Escape: 1, Backspace: 1, m: 2, M: 2, s: 3, S: 3 }[e.key]; if (b != null) Yr.btn(b); }, true);
  addEventListener('mousedown', (e) => { if (!Yr.on) return; e.preventDefault(); e.stopPropagation(); if (e.button === 2) Yr.btn(1); else if (e.clientX < innerWidth * .25) Yr.btn(4); else if (Yr.L[Yr.i] === 'end' && e.clientY > innerHeight * .9 && e.clientX < innerWidth * .45 && e.clientX > innerWidth * .2) Yr.btn(3); else Yr.btn(0); }, true);
}
