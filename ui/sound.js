/* Музыка покоя, звук заставки и встроенные обои */
(function () {
  /* Звук синтезируется на месте, готовых записей нет */
  var ctx = null;
  function ac() { if (!ctx) { var C = window.AudioContext || window.webkitAudioContext; if (!C) return null; ctx = new C(); } if (ctx.state === 'suspended') ctx.resume(); return ctx; }
  function hz(m) { return 440 * Math.pow(2, (m - 69) / 12); }
  function reverb(c, sec) {
    var n = c.sampleRate * sec, b = c.createBuffer(2, n, c.sampleRate);
    for (var ch = 0; ch < 2; ch++) { var d = b.getChannelData(ch); for (var i = 0; i < n; i++) d[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / n, 2.6); }
    var v = c.createConvolver(); v.buffer = b; return v;
  }
  function note(c, out, m, t, at, hold, rel, vol, type) {
    [-4, 4].forEach(function (cent) {
      var o = c.createOscillator(), g = c.createGain(); o.type = type || 'sine'; o.frequency.value = hz(m); o.detune.value = cent;
      g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(vol, t + at); g.gain.setValueAtTime(vol, t + at + hold);
      g.gain.exponentialRampToValueAtTime(0.0001, t + at + hold + rel); o.connect(g); g.connect(out); o.start(t); o.stop(t + at + hold + rel + 0.1);
    });
  }
  var SETS = {
    deep: { ch: [[38, 45, 53, 57], [34, 41, 50, 57], [41, 48, 57, 60], [36, 43, 52, 55]], bell: [69, 72, 74, 77, 81], every: 5200, cut: 700 },
    dawn: { ch: [[48, 55, 64, 67], [45, 52, 60, 67], [41, 48, 57, 64], [43, 50, 59, 62]], bell: [72, 76, 79, 84, 86], every: 3000, cut: 1500 },
    rain: { ch: [[40, 47, 55, 59], [36, 43, 52, 59], [43, 50, 59, 62], [38, 45, 54, 57]], bell: [71, 74, 76, 79], every: 7000, cut: 900, rain: true }
  };
  function ambient(kind, volume) {
    var c = ac(); if (!c) return null; var s = SETS[kind] || SETS.deep;
    var master = c.createGain(), lp = c.createBiquadFilter(), rv = reverb(c, 4), wet = c.createGain();
    lp.type = 'lowpass'; lp.frequency.value = s.cut; wet.gain.value = 0.7;
    master.gain.setValueAtTime(0.0001, c.currentTime); master.gain.linearRampToValueAtTime(volume, c.currentTime + 4);
    lp.connect(master); lp.connect(rv); rv.connect(wet); wet.connect(master); master.connect(c.destination);
    var i = 0, noise = null;
    function chord() { s.ch[i % s.ch.length].forEach(function (m) { note(c, lp, m, c.currentTime + 0.05, 3.5, 3, 6, 0.045, 'triangle'); }); i++; }
    function bell() { note(c, rv, s.bell[Math.floor(Math.random() * s.bell.length)], c.currentTime + 0.05, 0.02, 0.05, 3, 0.03); }
    chord(); var t1 = setInterval(chord, 8500), t2 = setInterval(bell, s.every);
    if (s.rain) {
      var nb = c.createBuffer(1, c.sampleRate * 4, c.sampleRate), d = nb.getChannelData(0), z = 0;
      for (var k = 0; k < d.length; k++) { z = 0.96 * z + 0.04 * (Math.random() * 2 - 1); d[k] = z * 1.4 + (Math.random() > 0.9994 ? Math.random() * 0.25 : 0); }
      noise = c.createBufferSource(); noise.buffer = nb; noise.loop = true; var ng = c.createGain(); ng.gain.value = 0.35; noise.connect(ng); ng.connect(master); noise.start();
    }
    return {
      volume: function (v) { master.gain.cancelScheduledValues(c.currentTime); master.gain.setTargetAtTime(v, c.currentTime, 0.2); },
      stop: function () { clearInterval(t1); clearInterval(t2); master.gain.cancelScheduledValues(c.currentTime); master.gain.setTargetAtTime(0, c.currentTime, 0.4); setTimeout(function () { if (noise) noise.stop(); master.disconnect(); }, 2500); }
    };
  }
  function chime(kind) {
    var c = ac(); if (!c) return; var t = c.currentTime + 0.05, out = c.createGain(), rv = reverb(c, 2.5); out.gain.value = 0.7; out.connect(c.destination); out.connect(rv); rv.connect(c.destination);
    if (kind === 'line') { [64, 71, 76].forEach(function (m, i) { note(c, out, m, t + 0.5 + i * 0.22, 0.02, 0.1, 1.8, 0.06); }); return; }
    if (kind === 'wave') { [45, 52, 57, 64, 69].forEach(function (m, i) { note(c, out, m, t + i * 0.3, 0.8, 0.6, 2.2, 0.045, 'triangle'); }); return; }
    note(c, out, 33, t, 1.2, 0.2, 1.6, 0.14); [57, 64, 69, 73].forEach(function (m) { note(c, out, m, t + 1.25, 0.03, 0.4, 2.6, 0.05, 'triangle'); });
  }

  /* Звуки меню: короткие мягкие тоны, у каждого действия свой */
  var last = 0;
  function ui(kind, vol) {
    var c = ac(); if (!c || !vol) return; var t = c.currentTime + 0.005; if (kind === 'move' && t - last < 0.045) return; last = t;
    var out = c.createGain(), lp = c.createBiquadFilter(); lp.type = 'lowpass'; lp.frequency.value = kind === 'move' ? 2600 : 4200; out.gain.value = vol; lp.connect(out); out.connect(c.destination);
    function tone(f1, f2, at, len, v, type) { var o = c.createOscillator(), g = c.createGain(); o.type = type || 'sine'; o.frequency.setValueAtTime(f1, t + at); o.frequency.exponentialRampToValueAtTime(f2, t + at + len); g.gain.setValueAtTime(0.0001, t + at); g.gain.linearRampToValueAtTime(v, t + at + 0.006); g.gain.exponentialRampToValueAtTime(0.0001, t + at + len); o.connect(g); g.connect(lp); o.start(t + at); o.stop(t + at + len + 0.02); }
    if (kind === 'move') { tone(620, 560, 0, 0.07, 0.16); tone(1240, 1120, 0, 0.035, 0.05, 'triangle'); }
    else if (kind === 'ok') { tone(hz(72), hz(72), 0, 0.11, 0.17); tone(hz(79), hz(79), 0.055, 0.2, 0.17); }
    else if (kind === 'back') { tone(hz(74), hz(72), 0, 0.1, 0.15); tone(hz(67), hz(66), 0.05, 0.17, 0.15); }
    else if (kind === 'tab') { tone(hz(64), hz(71), 0, 0.16, 0.15, 'triangle'); tone(hz(83), hz(83), 0.05, 0.12, 0.05); }
    else if (kind === 'start') { [60, 67, 72, 79].forEach(function (m, i) { tone(hz(m), hz(m), i * 0.07, 0.5, 0.13); }); }
    setTimeout(function () { out.disconnect(); }, 1200);
  }

  var walls = [
    { id: 'night', name: 'Ночь', kind: 'Статичные', css: 'linear-gradient(#08080c, #08080c)' },
    { id: 'horizon', name: 'Горизонт', kind: 'Статичные', css: 'radial-gradient(120% 60% at 50% 115%, #1d4ed8 0%, #172554 38%, #08080c 72%)' },
    { id: 'ember', name: 'Угли', kind: 'Статичные', css: 'radial-gradient(90% 70% at 85% 110%, #9a3412 0%, #431407 40%, #0c0808 75%)' },
    { id: 'fjord', name: 'Фьорд', kind: 'Статичные', css: 'linear-gradient(168deg, #0b1d26 0%, #0b1d26 46%, #11313d 46.2%, #11313d 58%, #0d2630 58.2%, #0d2630 74%, #07141a 74.2%)' },
    { id: 'dunes', name: 'Дюны', kind: 'Статичные', css: 'radial-gradient(70% 45% at 20% 105%, #3b2a1a 0%, #3b2a1a 98%, transparent 100%), radial-gradient(80% 50% at 85% 112%, #573a1e 0%, #573a1e 98%, transparent 100%), linear-gradient(#0d0f18, #2b2230)' },
    { id: 'grid', name: 'Сетка', kind: 'Статичные', css: 'repeating-linear-gradient(0deg, rgba(148,163,184,.09) 0 1px, transparent 1px 48px), repeating-linear-gradient(90deg, rgba(148,163,184,.09) 0 1px, transparent 1px 48px), linear-gradient(#0a0d14, #0a0d14)' }
  ];
  window.Sound = { ambient: ambient, chime: chime, ui: ui, walls: walls };
})();
