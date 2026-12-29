/* Обучение при первом запуске: каждый шаг засчитывается, когда человек сам нажал нужную кнопку */
const Tour = {
  i: -1, st: {}, el: null,
  names() { const L = (curPad() || {}).layout; return L === 'ps' ? { a: '✕', b: '○', x: '□', y: '△', rt: 'R2', f: 'R3', l: 'L1', r: 'R1', v: 'Share', m: 'Options' } : L === 'nin' ? { a: 'B', b: 'A', x: 'Y', y: 'X', rt: 'ZR', f: 'R3', l: 'L', r: 'R', v: '−', m: '+' } : { a: 'A', b: 'B', x: 'X', y: 'Y', rt: 'RT', f: 'R3', l: 'LB', r: 'RB', v: 'Вид', m: 'Меню' }; },
  steps: [
    { t: 'Это JoyDock', d: (n) => `Компьютер, которым можно управлять с дивана. За минуту покажу главное, и всё сразу попробуете. Нажмите <b>${n.a}</b>, чтобы начать.`, h: () => `<div class="boot" style="background:none;height:22rem">${bootHtml('dock').replace(/^<div class="boot">|<\/div>$/g, '')}</div>`, free: true },
    { t: 'Перемещение', d: () => 'Рамка показывает, что выбрано. Двигайте её крестовиной или левым стиком. Пройдите по всем плиткам.',
      h: (s) => `<div class="tg">${[0, 1, 2, 3, 4, 5].map((k) => `<div class="tt ${(s.seen || [0]).includes(k) ? 'done' : ''} ${(s.at || 0) === k ? 'at' : ''}"></div>`).join('')}</div>`,
      dir: (s, d) => { let a = s.at || 0; const c = a % 3, r = a / 3 | 0; a = d === 'left' ? r * 3 + Math.max(0, c - 1) : d === 'right' ? r * 3 + Math.min(2, c + 1) : d === 'up' ? c : 3 + c; s.at = a; s.seen = [...new Set([...(s.seen || [0]), a])]; return s.seen.length === 6; } },
    { t: 'Выбрать и вернуться', d: (n) => `<b>${n.a}</b> выбирает, <b>${n.b}</b> возвращает назад. Нажмите обе.`, h: (s, n) => `<div class="row" style="gap:3rem">${[[0, n.a, 'Выбрать'], [1, n.b, 'Назад']].map(([k, l, t]) => `<div class="tk ${s[k] ? 'done' : ''}"><i>${l}</i>${t}</div>`).join('')}</div>`, press: (s, i) => { if (i < 2) s[i] = 1; return s[0] && s[1]; } },
    { t: 'Остров вверху экрана', d: (n) => `Здесь живёт сова Угу: музыка, загрузки, уведомления и заряд геймпада. Кнопка <b>${n.v}</b> открывает его. Попробуйте.`, h: () => `<div class="dock" style="width:28rem;height:20rem">${dock()}</div>`, press: (s, i) => { if (i === 8) { dockOpen = true; return true; } } },
    { t: 'Рабочий стол', d: (n) => `В обычных программах левый стик становится мышью, а <b>${n.rt}</b> нажимает. Наведите курсор на круг и нажмите <b>${n.rt}</b>.`,
      h: (s) => `<div class="tf"><div class="tc" style="left:${s.tx ?? 72}%;top:${s.ty ?? 30}%"></div><svg class="tp" viewBox="0 0 26 30" style="left:${s.x ?? 20}%;top:${s.y ?? 70}%"><path d="M2 2v22l6-5 4 9 4-2-4-8h8z" fill="#fff" stroke="#0f172a" stroke-width="1.5"/></svg></div>`,
      tick: (s, p, dt) => { const m = Math.hypot(p.a[0], p.a[1]); if (m < .15) return; s.x = Math.max(0, Math.min(97, (s.x ?? 20) + p.a[0] * m * dt * 60)); s.y = Math.max(0, Math.min(94, (s.y ?? 70) + p.a[1] * m * dt * 100)); const c = $('.tp', Tour.el); if (c) { c.style.left = s.x + '%'; c.style.top = s.y + '%'; } },
      press: (s, i) => { if (i !== 7 && i !== 0) return; const a = $('.tc', Tour.el).getBoundingClientRect(), b = $('.tp', Tour.el).getBoundingClientRect(); return b.left >= a.left - 8 && b.left <= a.right + 8 && b.top >= a.top - 8 && b.top <= a.bottom + 8; } },
    { t: 'Печатать с геймпада', d: (n) => `В любой программе <b>${n.x}</b> открывает клавиатуру. На ней <b>${n.x}</b> стирает, <b>${n.y}</b> ставит пробел, <b>${n.b}</b> закрывает. Нажмите <b>${n.x}</b>.`, h: (s) => `<div data-nt class="tkb ${s.up ? 'up' : ''}">${LAY[LANG].slice(0, 3).map((r) => `<div>${[...r].map((c) => `<i>${c}</i>`).join('')}</div>`).join('')}</div>`, press: (s, i) => { if (i === 2) { s.up = 1; return true; } } },
    { t: 'Оверлей поверх игры', d: (n) => `Из любой игры или программы нажмите <b>${n.v}</b> и <b>${n.m}</b> вместе либо центральную кнопку. Поверх откроется оверлей: скриншоты, запись видео, музыка и браузер. Попробуйте.`, h: (s, n) => `<div class="row" style="gap:3rem"><div class="tk ${s[8] ? 'done' : ''}"><i>${n.v}</i></div><div class="tk ${s[9] ? 'done' : ''}"><i>${n.m}</i></div></div>`, hold: (s, p) => { const c = !!s[8] !== p.b[8] || !!s[9] !== p.b[9]; s[8] = p.b[8]; s[9] = p.b[9]; if (c) Tour.demo(); return (p.b[8] && p.b[9]) || p.b[16]; } },
    { t: 'Готово!', d: (n) => `Теперь всё под рукой. Кнопки, скорость курсора, темы и музыку покоя можно поменять в настройках. Нажмите <b>${n.a}</b>, чтобы открыть библиотеку.`, h: () => `<div class="tok">${svg('M4 12.5l5.5 5.5L20 7', 120)}</div>`, free: true }
  ],
  start() { this.i = -1; this.el = document.createElement('div'); this.el.id = 'tour'; this.el.setAttribute('role', 'dialog'); this.el.setAttribute('aria-label', 'Обучение'); document.body.append(this.el); this.el.addEventListener('click', (e) => { const b = e.target.closest('button'); if (b) b.dataset.t === 'skip' ? this.end() : this.next(); e.stopPropagation(); }); this.last = performance.now(); this.loop(); this.next(); },
  loop() { const t = performance.now(), dt = Math.min(.05, (t - this.last) / 1000); this.last = t; const s = this.steps[this.i]; if (s && s.tick && !this.ok && Nav.state) s.tick(this.st, Nav.state, dt); if (this.el) requestAnimationFrame(() => this.loop()); },
  next() { dockOpen = false; if (++this.i >= this.steps.length) return this.end(); this.st = {}; this.ok = false; this.at = Date.now(); drawDock(); this.draw(); if (this.i === this.steps.length - 1 && !cnt('tour')) bump('tour'); },
  end() { if (!this.el) return; const e = this.el; this.el = null; dockOpen = false; clearTimeout(this.t); e.classList.add('out'); setTimeout(() => e.remove(), 350); if (!S.tourDone) save({ tourDone: true }); drawDock(); draw(false); },
  draw() {
    const s = this.steps[this.i], n = this.names(), last = this.i === this.steps.length - 1;
    this.el.innerHTML = `<div class="tw"><div class="tl"><div class="td">${this.steps.map((_, k) => `<i class="${k <= this.i ? 'on' : ''}"></i>`).join('')}</div><h1>${s.t}</h1><p>${s.d(n)}</p><div class="row"><button class="btn pri" data-t="next">${last ? 'Открыть JoyDock' : 'Дальше'}</button>${last ? '' : `<button class="btn" data-t="skip">Пропустить обучение (${n.y})</button>`}</div></div><div class="tr" id="td"></div></div>`; this.demo();
  },
  demo() { const d = $('#td'); if (d) d.innerHTML = this.steps[this.i].h(this.st, this.names()); },
  win() { if (this.ok) return; this.ok = true; this.demo(); $('#td').classList.add('good'); if (S.uiVibration) call('rumble', { low: .25, high: .25, ms: 120 }); this.t = setTimeout(() => this.el && this.next(), 1100); },
  button(i, d) {
    const s = this.steps[this.i]; if (this.ok || Date.now() - this.at < 250) return true;
    if (i === 'dir') { if (s.dir) { const w = s.dir(this.st, d); this.demo(); if (w) this.win(); } return true; }
    if (i === 3 && this.i < this.steps.length - 1) { this.end(); return true; }
    if (s.free) { if (i === 0 || i === 7) this.next(); return true; }
    if (s.press) { const w = s.press(this.st, i); if (!s.tick) this.demo(); if (w) this.win(); } return true;
  },
  frame(p) { const s = this.steps[this.i]; if (s && s.hold && !this.ok && Date.now() - this.at > 250 && s.hold(this.st, p)) this.win(); }
};
