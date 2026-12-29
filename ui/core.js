/* Связь с системной частью и управление фокусом с геймпада */
const T = window.__TAURI__, call = (c, a) => T.core.invoke(c, a), on = (e, f) => T.event.listen(e, (x) => f(x.payload)), fileUrl = (p) => T.core.convertFileSrc(p);
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => '&#' + c.charCodeAt(0) + ';');

const Nav = {
  prev: null, dir: '', rep: 0, root: () => document.body, onButton: null, onFrame: null, paused: () => false, cur: null, state: null,
  items() { return $$('button,input,[tabindex]', this.root()).filter((e) => !e.disabled && e.offsetParent !== null); },
  focus(e, scroll = true) {
    if (this.cur) this.cur.removeAttribute('data-f'); this.cur = e; if (!e) return;
    e.setAttribute('data-f', ''); if (e.type !== 'text') e.focus({ preventScroll: true }); this.spring();
    if (!scroll) return; const how = this.fast ? 'instant' : 'smooth', snap = e.closest('[data-snap]'), st = e.closest('.strip'), v = $('#view');
    if (snap && v) v.scrollTo({ top: 0, behavior: how }); else { const b = e.getBoundingClientRect(); if (this.fast || b.top < innerHeight * .1 || b.bottom > innerHeight * .88) e.scrollIntoView({ block: 'center', inline: 'nearest', behavior: how }); }
    if (st) st.scrollTo({ left: e.offsetLeft - st.clientWidth * .3, behavior: how });
  },
  /** Одна рамка на весь экран: перелетает между кнопками как на пружине */
  spring() {
    if (!this.rg) { this.rg = document.createElement('div'); this.rg.id = 'ring'; document.body.append(this.rg); addEventListener('scroll', () => this.spring(), true); addEventListener('resize', () => this.spring()); }
    this.until = performance.now() + 700; if (this.raf) return; let last = performance.now(); const still = matchMedia('(prefers-reduced-motion:reduce)').matches;
    const step = (t) => {
      const c = this.cur, on = c && c.isConnected && c.type !== 'hidden' && !(this.hide && this.hide()) && document.body.classList.contains('pad'); this.rg.style.opacity = on ? 1 : 0; let busy = t < this.until;
      if (on) {
        const b = c.getBoundingClientRect(), g = 5, to = [b.left - g, b.top - g, b.width + 2 * g, b.height + 2 * g, Math.min((parseFloat(getComputedStyle(c).borderTopLeftRadius) || 0) + g, b.height / 2 + g)]; let dt = Math.min(.032, (t - last) / 1000);
        if (!this.r || still || !this.shown) this.r = to.map((v) => [v, 0]); else for (let n = 0; n < 4; n++) this.r.forEach((q, i) => { q[1] += ((to[i] - q[0]) * 620 - q[1] * 36) * dt / 4; q[0] += q[1] * dt / 4; });
        const [x, y, w, h, R] = this.r.map((q) => q[0]); this.rg.style.cssText = `opacity:1;transform:translate(${x}px,${y}px);width:${Math.max(0, w)}px;height:${Math.max(0, h)}px;border-radius:${Math.max(0, R)}px`;
        busy = busy || this.r.some((q, i) => Math.abs(q[1]) > 3 || Math.abs(to[i] - q[0]) > .4);
      }
      this.shown = on; last = t; this.raf = busy ? requestAnimationFrame(step) : 0;
    }; this.raf = requestAnimationFrame(step);
  },
  move(d) {
    document.body.classList.add('pad'); this.moved = true;
    const l = this.items(); if (!l.length) return;
    if (!this.cur || !this.cur.isConnected || !this.root().contains(this.cur)) return this.focus(l.find((e) => e.hasAttribute('data-first')) || l[0]);
    const c = this.cur;
    if (c.type === 'range' && (d === 'left' || d === 'right')) { const s = +c.dataset.step || (c.max - c.min) / 20; c.value = +c.value + (d === 'right' ? s : -s); c.dispatchEvent(new Event('input', { bubbles: true })); if (this.onMove) this.onMove(); return; }
    const a = c.getBoundingClientRect(), hz = d === 'left' || d === 'right'; let best = null, bs = 1e9;
    for (const e of l) {
      if (e === c) continue; const b = e.getBoundingClientRect();
      const gap = d === 'left' ? a.left - b.right : d === 'right' ? b.left - a.right : d === 'up' ? a.top - b.bottom : b.top - a.bottom;
      if (gap < -4) continue;
      const over = hz ? Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) : Math.min(a.right, b.right) - Math.max(a.left, b.left);
      const side = hz ? Math.abs(b.top + b.height / 2 - a.top - a.height / 2) : Math.abs(b.left + b.width / 2 - a.left - a.width / 2);
      if (hz && over <= 0) continue; if (!hz && gap < 0 && over <= 0) continue;
      const s = Math.max(0, gap) + side * 0.35 + (over > 0 ? 0 : 60 + side); if (s < bs) { bs = s; best = e; }
    }
    if (best) { this.focus(best); if (this.onMove) this.onMove(); }
  },
  frame(p) {
    const old = this.prev; this.prev = p; this.state = p; if (this.onFrame) this.onFrame(p);
    if (this.paused()) { this.dir = ''; return; }
    const [x, y] = p.a, b = p.b, m = Math.abs(x) > Math.abs(y);
    const L = this.dir ? 0.4 : 0.6, d = b[12] || (!m && y < -L) ? 'up' : b[13] || (!m && y > L) ? 'down' : b[14] || (m && x < -L) ? 'left' : b[15] || (m && x > L) ? 'right' : '';
    if (d !== this.dir) { this.dir = d; if (d && !(this.onButton && this.onButton('dir', d))) { this.move(d); this.rep = performance.now() + 380; this.held = 0; } }
    b.forEach((v, i) => { if (v && !(old && old.b[i]) && i < 12) this.press(i); });
    const e = p.e || [], oe = (old && old.e) || []; [5, 4, 5, 4].forEach((b2, i) => { if (e[i] && !oe[i]) this.press(b2); });
  },
  press(i) { if (this.onButton && this.onButton(i)) return; if (i === 0 && this.cur && this.cur.isConnected) { if (this.cur.type === 'text' && window.openKb) window.openKb(this.cur); else { if (this.onPress) this.onPress(); this.cur.click(); } } },
  start() {
    on('pad', (p) => this.frame(p)); on('pad-reset', () => { this.prev = null; this.dir = ''; });
    setInterval(() => { if (this.dir && !this.paused() && performance.now() > this.rep) { this.fast = true; this.move(this.dir); this.fast = false; this.rep = performance.now() + Math.max(38, 120 - 9 * this.held++); } }, 30);
    addEventListener('mousemove', (e) => { if (e.movementX || e.movementY) { document.body.classList.remove('pad'); if (this.rg) this.rg.style.opacity = 0; } });
    addEventListener('focusin', (e) => { if (e.target !== this.cur && e.target.matches('button,input')) { if (this.cur) this.cur.removeAttribute('data-f'); this.cur = e.target; e.target.setAttribute('data-f', ''); } });
    addEventListener('contextmenu', (e) => e.preventDefault());
  }
};
