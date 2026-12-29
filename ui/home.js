/* Главные экраны: вкладки, крупная карточка, остров с питомцем, компания, активность */
const I = {
  chat: 'M4 5h16v11H11l-5 4v-4H4zM8 9h8M8 12h5',
  pad: 'M7 6h10a5 5 0 014.8 3.7l1 4.6A3 3 0 0117.5 17l-2-2h-7l-2 2a3 3 0 01-5.3-2.7l1-4.6A5 5 0 017 6zM8 9v4M6 11h4M16 11h.01', ear: 'M4 15v-3a8 8 0 0116 0v3M4 14h3v6H5a1 1 0 01-1-1zM20 14h-3v6h2a1 1 0 001-1z', dev: 'M12 3l5 5-10 8M7 8l10 8-5 5V3',
  cursor: 'M5 3l14 8-6 1.5L10 19z', kb: 'M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M8 14h8', snd: 'M4 9v6h4l5 4V5L8 9zM16.5 9a4 4 0 010 6M19 6.5a8 8 0 010 11', img: 'M4 5h16v14H4zM4 16l5-5 4 4 2-2 5 5M15 9h.01', pow: 'M12 3v8M6.3 6.8a8 8 0 1011.4 0', back: 'M14 5l-7 7 7 7'
};
Object.assign(I, {
  home: 'M4 11l8-7 8 7v9h-5v-6H9v6H4z', grid: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z', shop: 'M4 9l1.5-5h13L20 9M4 9v11h16V9M4 9a2.7 2.7 0 005.3 0 2.7 2.7 0 005.4 0A2.7 2.7 0 0020 9M9 20v-6h6v6', down: 'M12 4v11M7 11l5 5 5-5M5 20h14', chart: 'M5 20v-7M12 20V4M19 20v-11', gear: 'M4 7h10M18 7h2M4 17h2M10 17h10M14 7a2 2 0 104 0 2 2 0 00-4 0M6 17a2 2 0 104 0 2 2 0 00-4 0',
  play: 'M8 5l11 7-11 7z', heart: 'M12 20s-7.5-4.6-7.5-10A4.3 4.3 0 0112 7.5 4.3 4.3 0 0119.5 10c0 5.4-7.5 10-7.5 10z', more: 'M5 12h.01M12 12h.01M19 12h.01', globe: 'M12 3a9 9 0 100 18 9 9 0 000-18zM3.5 9.5h17M3.5 14.5h17M12 3c-5 5.5-5 12.500 0 18M12 3c5 5.5 5 12.500 0 18', live: 'M12 12h.01M8.500 8.500a5 5 0 000 7M15.500 8.500a5 5 0 010 7M5.500 5.500a9 9 0 000 13M18.500 5.500a9 9 0 010 13', party: 'M9 11a3 3 0 100-6 3 3 0 000 6zM3.500 19a5.500 5.500 0 0111 0M16 5.300a3 3 0 010 5.400M17.500 13.800a5.500 5.500 0 013 5.200', x: 'M6 6l12 12M18 6L6 18', dice: 'M5 5h14v14H5zM9 9h.01M15 15h.01M12 12h.01M15 9h.01M9 15h.01', cup: 'M8 4h8v6a4 4 0 01-8 0zM8 6H4.500c0 3 1.500 4.500 3.700 4.800M16 6h3.500c0 3-1.500 4.500-3.700 4.800M12 14v4M8.500 20h7', search: 'M10.500 5a5.500 5.500 0 100 11 5.500 5.500 0 000-11zM15 15l5 5', prev: 'M18 6l-8 6 8 6zM6 6v12', next: 'M6 6l8 6-8 6zM18 6v12', pause: 'M8 5v14M16 5v14'
});
const TABS = [['home', 'Главная', 'home'], ['games', 'Игры', 'pad'], ['apps', 'Приложения', 'grid'], ['store', 'Магазин', 'shop'], ['downloads', 'Загрузки', 'down'], ['activity', 'Активность', 'chart'], ['settings', 'Настройки', 'gear']];
let dsc = {}, browsers = [], live = [], dls = null, music = null, local = {}, partyN = 0, partyBusy = false, item = null, say_ = [], feed = [], act = 'all';
const K = () => Tour.names(), isTab = (s) => TABS.some((t) => t[0] === s);
const plural = (n, a, b, c) => !['ru', 'uk', 'pl'].includes(LANG) ? (n === 1 ? a : c) : n % 10 === 1 && n % 100 !== 11 ? a : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 12 || n % 100 > 14) ? b : c;
const dur = (s) => { const h = Math.floor(s / 3600), m = Math.round(s % 3600 / 60); return h ? `${h} ч${m ? ` ${m} мин` : ''}` : `${m} мин`; };
const gib = (b) => (b / 2 ** 30).toFixed(1).replace('.', ',') + ' ГБ';
const ibtn = (a, icon, label, v = '', cls = '') => `<button class="btn ico2 ${cls}" data-act="${a}" data-v="${esc(v)}" aria-label="${esc(label)}">${svg(I[icon], 22)}</button>`;
const bump = (k) => { save({ counts: { [k]: ((S.counts || {})[k] || 0) + 1 } }); checkAch(); };

// ---------- питомец Угу: пиксельная сова ----------
const OWL = ['..b......b..', '.bbb....bbb.', '.bbbbbbbbbb.', 'bbwwwbbwwwbb', 'bbwkwbbwkwbb', 'bbwwwyywwwbb', 'bbbbbyybbbbb', 'bdbbllllbbdb', 'bddllllllddb', '.dbllllllbd.', '..bbbbbbbb..', '...yy..yy...'];
const OC = { b: '#93a5ff', d: '#6c7fe0', w: '#fff', k: '#10131f', y: '#ffb454', l: '#cfd7ff' };
const owl = (mood = '') => `<svg class="owl ${mood}" viewBox="0 0 12 12" shape-rendering="crispEdges" aria-hidden="true">${OWL.map((r, y) => [...r].map((c, x) => (OC[c] ? `<rect x="${x}" y="${y}" width="1.03" height="1.03" fill="${OC[c]}"/>` : '')).join('')).join('')}<g class="lid"><rect x="2" y="3" width="3" height="3" fill="#93a5ff"/><rect x="7" y="3" width="3" height="3" fill="#93a5ff"/><rect x="2" y="5" width="3" height=".5" fill="#6c7fe0"/><rect x="7" y="5" width="3" height=".5" fill="#6c7fe0"/></g></svg>`;

// ---------- остров ----------
function say(text, warn) { feed.unshift({ text, at: clock() }); feed.length = Math.min(feed.length, 6); say_.push({ text, warn }); if (say_.length === 1) sayNext(); }
function sayNext() { drawDock(); setTimeout(() => { say_.shift(); if (say_.length) sayNext(); else drawDock(); }, 5200); }
const dl = () => (dls || []).find((d) => d.active);
function dock() {
  const m = say_[0], d = dl(), l = devList(), mid = m ? `<span class="bub ${m.warn ? 'w' : ''}">${esc(m.text)}</span>` : music && music.playing ? `<span class="mus">${music.cover ? `<img src="${esc(music.cover)}" alt="">` : ''}<span class="cut">${esc(music.title)}</span><i class="eq"><u></u><u></u><u></u></i></span>` : d ? `<span class="mus"><span class="cut">${esc(d.name)}</span><b class="num">${dv(d, 'pc')}</b><span class="dim num">${dv(d, 'speed')}</span></span>` : '';
  return `<div class="dockbox ${dockOpen ? 'open' : ''} ${mid ? 'wide' : ''}"><button class="dockbtn" data-act="dock" data-v="" aria-expanded="${dockOpen}" aria-label="Остров: музыка, загрузки, уведомления и заряд">${owl(m ? 'hop' : music && music.playing ? 'bop' : '')}<b class="num" data-clock>${clock()}</b>${dockOpen ? '<span class="dim">Угу на связи</span>' : mid}</button>
  ${dockOpen ? `<div class="dockin">${music ? `<div class="mcard">${music.cover ? `<img src="${esc(music.cover)}" alt="">` : `<span class="noc">${svg(I.snd, 28)}</span>`}<div><b class="cut">${esc(music.title)}</b><span class="dim cut">${esc(music.artist)}</span></div><div class="row">${ibtn('mk', 'prev', 'Прошлая песня', 'mediaprev')}${ibtn('mk', music.playing ? 'pause' : 'play', music.playing ? 'Пауза' : 'Играть', 'playpause', 'pri')}${ibtn('mk', 'next', 'Следующая песня', 'medianext')}</div></div>` : ''}
  ${(dls || []).map((x) => `<div class="dev"><span class="ic">${svg(I.down)}</span><b class="cut">${esc(x.name)}</b><span class="pc num">${dv(x, 'pc')}</span><span class="dim">${dv(x, 'st')}${x.active ? ` · ${dv(x, 'speed')} · ${dv(x, 'eta')}` : ''}</span><span class="bar">${dbar(x)}</span></div>`).join('')}
  ${dsc.call ? `<div class="dev"><span class="ic">${svg(I.ear)}</span><b class="cut">${esc(dsc.call.name) || 'Звонок в Discord'}</b><span class="pc num">${dsc.call.people.length}</span><span class="dim cut" data-nt>${dsc.call.people.map((p) => esc(p.name)).join(', ')}</span></div>` : ''}
  ${l.map((x) => `<div class="dev"><span class="ic">${svg(x.icon)}</span><b class="cut">${esc(x.name)}</b><span class="pc num ${x.low ? 'low' : ''}">${x.percent != null ? x.percent + '%' : '—'}</span><span class="dim">${x.charging ? 'Заряжается' : x.low ? 'Пора зарядить' : x.percent == null ? 'Устройство не сообщает заряд' : 'Без провода'}</span><span class="bar"><i class="${x.low ? 'lowb' : ''}" style="width:${x.percent || 0}%"></i></span></div>`).join('')}
  ${feed.length ? `<div class="feed">${feed.map((f) => `<div><span class="dim num">${f.at}</span> ${esc(f.text)}</div>`).join('')}</div>` : ''}${!music && !l.length && !feed.length && !(dls || []).length && !dsc.call ? '<div class="dim">Пока тихо. Здесь появятся музыка, загрузки, уведомления и заряд беспроводных устройств.</div>' : ''}</div>` : ''}</div>`;
}
let dockHtml = '';
function drawDock() {
  const e = $('#isl'), h = quiet(dock().replace(/(data-clock>)[^<]*/, '$1')); if (!e || h === dockHtml) return; dockHtml = h; const f = Nav.cur && e.contains(Nav.cur) && keyOf(Nav.cur);
  // коробку не пересоздаём: так ширина меняется плавно
  const t = document.createElement('div'); t.innerHTML = dock(); const n = t.firstElementChild, o = e.firstElementChild; if (o) { o.className = n.className; o.innerHTML = n.innerHTML; } else e.append(n);
  if (f && dockOpen) Nav.focus($$('button', e).find((b) => keyOf(b) === f) || $('.dockbtn', e)); const b = $('#bat'); if (b) b.innerHTML = bats();
}
const bats = () => { const l = devList().slice(0, 2); return l.map((d) => `<span class="pill num ${d.low ? 'low' : ''}" title="${esc(d.name)}">${svg(d.icon, 19)}${d.percent != null ? d.percent + '%' : '—'}</span>`).join('') || (devs.pads.length ? `<span class="pill">${svg(I.pad, 19)}По проводу</span>` : ''); };
async function pollDsc() { if (!focused) return; const d = await call('discord_state').catch(() => null); if (!d) return; const o = dsc; dsc = d; drawDock(); if (screen === 'discord' && !modal && JSON.stringify([o.id, o.link, o.voice, o.user, o.call]) !== JSON.stringify([d.id, d.link, d.voice, d.user, d.call])) draw(); }
async function pollLive() {
  if (!focused) return; const m = await call('media', { known: music ? music.key : '' }).catch(() => null); if (m && m.key && music && m.key === music.key && !m.cover) m.cover = music.cover; music = m && m.key ? m : null; drawDock();
}
let dlT = 0, dlShape = '', dlSeen = new Set();
const dlPc = (d) => Math.min(100, d.done / d.total * 100), PHASE = { down: 'Загружается', prep: 'Готовит место на диске', check: 'Проверяет файлы', install: 'Устанавливается' };
const mbs = (b) => (b / 1e6).toFixed(b < 1e7 ? 1 : 0).replace('.', ',') + ' МБ/с', mbit = (b) => (b * 8 / 1e6).toFixed(b < 125e4 ? 1 : 0).replace('.', ',') + ' Мбит/с';
/** Живые числа загрузки. Меняются на месте, поэтому полоска едет плавно, а выбор не сбивается */
const DLV = {
  pc: (d) => dlPc(d).toFixed(dlPc(d) < 99.95 && d.total > 5e9 ? 1 : 0).replace('.', ',') + '%', size: (d) => `${gib(d.done)} из ${gib(d.total)}`, st: (d) => d.active ? PHASE[d.phase] || PHASE.down : d.paused ? 'На паузе' : 'Ждёт или на паузе',
  speed: (d) => d.active && d.phase === 'down' ? mbs(d.speed) : '—', net: (d) => d.active && d.phase === 'down' ? mbit(d.speed) : '', eta: (d) => !d.active ? '—' : d.phase !== 'down' ? 'Почти готово' : d.eta == null ? 'Считаю…' : d.eta < 60 ? 'Меньше минуты' : dur(d.eta),
  at: (d) => d.active && d.phase === 'down' && d.eta != null ? `~${new Date(+nowT() + d.eta * 1000).toLocaleTimeString(LOC, { hour: '2-digit', minute: '2-digit' })}` : '—'
};
const dv = (d, k, cls = '') => `<span class="${cls}" data-dl="${d.id}" data-k="${k}">${DLV[k](d)}</span>`, dbar = (d) => `<i data-dl="${d.id}" data-k="bar" class="${d.active ? 'go2' : ''}" style="width:${dlPc(d)}%"></i>`;
function paintDl() { for (const e of $$('[data-dl]')) { const d = (dls || []).find((x) => x.id === e.dataset.dl); if (!d) continue; const k = e.dataset.k; if (k === 'bar') e.style.width = dlPc(d) + '%'; else { const v = DLV[k](d); if (e.dataset.v !== v) { e.dataset.v = v; e.textContent = v; } } } }
const quiet = (h) => h.replace(/(data-dl="[^"]*" data-k="bar"[^>]*?) style="[^"]*"/g, '$1').replace(/(data-dl="[^"]*" data-k="\w+">)[^<]*/g, '$1');
const artOf = (d) => { const g = games.find((x) => x.id === 'steam:' + d.id); return [d.art, g && g.cover, `https://cdn.cloudflare.steamstatic.com/steam/apps/${d.id}/header.jpg`].filter(Boolean).map((p) => /^https:/.test(p) ? p : fileUrl(p)); };
/** Картинка игры на весь экран, пока открыт раздел загрузок */
function dlBg() {
  const d = screen === 'downloads' && !OV && (dl() || (dls || [])[0]); let e = $('#dlbg'); if (!e) { e = document.createElement('div'); e.id = 'dlbg'; $('#wall').after(e); }
  const id = d ? d.id : ''; e.classList.toggle('on', !!d); if (!d || e.dataset.id === id) return; e.dataset.id = id; const l = artOf(d), im = new Image(); im.alt = '';
  const next = () => { const u = l.shift(); if (u) im.src = u; else im.remove(); }; im.onerror = next; im.onload = () => { im.className = im.naturalWidth / im.naturalHeight < 2.5 ? 'soft' : ''; }; e.replaceChildren(im); next();
}
async function pollDl() {
  clearTimeout(dlT); dlT = setTimeout(pollDl, screen === 'downloads' || dl() ? 1000 : 4000);
  if (!focused) return; const n = await call('downloads').catch(() => null); if (!n) return; const old = dls || []; dls = n;
  const gone = old.filter((o) => o.active && !n.some((x) => x.id === o.id)), fresh = n.filter((x) => !dlSeen.has(x.id) && !games.some((g) => g.id === 'steam:' + x.id && g.installed !== false)); n.forEach((x) => dlSeen.add(x.id));
  if (gone.length || fresh.length) Promise.resolve(Load.home()).then(() => gone.forEach((o) => { const g = games.find((x) => x.id === 'steam:' + o.id); if (g && g.ready) say(`Загрузка завершена: ${o.name}`); }));
  drawDock(); const shape = n.map((d) => [d.id, d.active, d.phase, d.paused].join()).join('|'); if (shape !== dlShape) { dlShape = shape; if (screen === 'downloads' && !modal) draw(); else if (['games', 'home', 'fav'].includes(screen)) refresh(); } dlBg(); paintDl();
}

// ---------- карточки ----------
const minOf = (g) => ((S.stats || {})[g.id] || {}).sec || 0, isRun = (id) => live.some((r) => r.id === id);
const gameItem = (g) => ({ k: 'game', id: g.id, name: g.name, chip: isRun(g.id) ? 'Запущена в фоне' : g.shop || SRC[g.source], img: g.cover && (/^https:/.test(g.cover) ? g.cover : fileUrl(g.cover)), exe: g.exe, off: !g.ready, get: g.installed === false, run: isRun(g.id),
  text: isRun(g.id) ? 'Игра свёрнута и ждёт вас. Вернитесь в неё или закройте, чтобы освободить память.' : g.installed === false ? 'Игра есть в вашей библиотеке, но не установлена на этот компьютер.' : !g.ready ? 'Игра ещё не докачана.' : [minOf(g) >= 60 && `В игре ${dur(minOf(g))}`, g.last ? `Последний запуск: ${ago(g.last).toLowerCase()}` : 'Ещё не запускали', maxP(g) > 1 && `До ${maxP(g)} игроков за одним ПК`].filter(Boolean).join(' · ') });
const appItem = (a, br) => ({ k: 'app', id: a.id, name: a.name, chip: br ? (a.main ? 'Браузер по умолчанию' : 'Браузер') : 'Приложение', icon: a.id, file: a.file, text: br ? 'Сайты, поиск и почта. Левый стик ведёт курсор, клавиатура открывается с геймпада.' : 'Откроется поверх JoyDock. Вернуться можно в любой момент.' });
const FIX = { youtube: { k: 'video', id: 'youtube', name: 'YouTube', chip: 'Видеосервис', glyph: 'play', tint: '#c4302b', text: 'Ролики, клипы и прямые трансляции на весь экран.' }, twitch: { k: 'video', id: 'twitch', name: 'Twitch', chip: 'Видеосервис', glyph: 'live', tint: '#7c3aed', text: 'Стримы на весь экран.' }, both: { k: 'video', id: 'both', name: 'YouTube и Twitch', chip: 'Видеосервис', glyph: 'grid', tint: '#9333ea', text: 'Два сервиса рядом на одном экране.' } };
const WE = { 2: 'двое', 3: 'трое', 4: 'четверо', 5: 'пятеро', 6: 'шестеро', 7: 'семеро', 8: 'восьмеро' };
const padN = () => devs.pads.filter((p) => !p.unknown).length;
const partyItem = () => ({ k: 'party', id: 'party', name: `Вас ${WE[Math.min(8, padN())]}`, chip: 'Компания', glyph: 'party', tint: '#0f9f8f', text: 'Покажу игры, где хватит места всем, или выберу случайную.' });
const allApps = () => (S.extraApps || []).map((p) => ({ name: p.split(/[\\/]/).pop().replace(/\.[^.]+$/, ''), id: p, file: true, own: true })).concat(apps || []);
function find(key) { const i = key.indexOf('|'), k = key.slice(0, i), id = key.slice(i + 1); if (k === 'game') { const g = games.find((x) => x.id === id); return g && gameItem(g); } if (k === 'video') return FIX[id]; if (k === 'party') return partyItem(); const b = browsers.find((x) => x.id === id); if (b) return appItem(b, true); const a = allApps().find((x) => x.id === id); return a && appItem(a); }
const ikey = (t) => t.k + '|' + t.id;
const pic = (t) => t.img ? `<img src="${esc(t.img)}" alt="" loading="lazy">` : t.glyph ? `<span class="gl">${svg(I[t.glyph], 56)}</span>` : t.icon || t.exe ? `<span class="gl" data-icon="${esc(t.icon || t.exe)}" data-file="${t.exe || t.file ? 1 : ''}" data-size="256">${esc(letters(t.name))}</span>` : `<span class="gl">${esc(letters(t.name))}</span>`;
let fresh_ = ''; const isFav = (t) => !!(S.fav || {})[ikey(t)], dlOf = (t) => t.k === 'game' && (dls || []).find((d) => 'steam:' + d.id === t.id);
const tile = (t, first) => `<button class="tl2 ${t.get ? 'get' : t.off ? 'off' : ''}" data-act="item" data-v="${esc(ikey(t))}" ${first ? 'data-first' : ''} style="${t.tint ? `--t:${t.tint}` : ''}">${pic(t)}${dlOf(t) ? `<span class="dlp num">${dv(dlOf(t), 'pc')}</span><span class="dlbar">${dbar(dlOf(t))}</span>` : t.get ? `<span class="dlb">${svg(I.down, 20)}</span>` : ''}${isFav(t) ? `<span class="fvb ${fresh_ === ikey(t) ? 'pop' : ''}">${svg(I.heart, 18)}</span>` : ''}<span class="nm">${t.run ? '<i class="onl"></i>' : ''}<span class="cut">${esc(t.name)}</span></span></button>`;
const row = (title, list, sub = '') => list.length ? `<section class="sec"><h2>${title}${sub ? ` <span class="dim">${sub}</span>` : ''}</h2><div class="strip">${list.map((t) => tile(t)).join('')}</div></section>` : '';
const bar = () => `<header class="hd"><b class="brand">JoyDock</b>${right()}</header><nav class="tabs" aria-label="Разделы"><kbd>${K().l || 'LB'}</kbd>${TABS.map(([v, l, i]) => `<button class="tab ${v === screen ? 'on' : ''}" data-act="tab" data-v="${v}" ${v === screen ? 'aria-current="page"' : ''}>${svg(I[i], 20)}${l}</button>`).join('')}<kbd>${K().r || 'RB'}</kbd></nav>`;
const foot = (l) => hints(l.map(([k, t]) => [K()[k] || k, t]));
const HF = [['a', 'Выбрать'], ['b', 'Назад'], ['x', 'Действия'], ['f', 'В избранное'], ['y', 'Поиск'], ['v', 'Остров'], ['m', 'Выход']];

function heroHtml(t) {
  const fav = !!(S.fav || {})[ikey(t)];
  return `<span class="chip">${esc(t.chip)}</span><h1>${esc(t.name)}</h1><p>${esc(t.text)}</p><div class="row">${t.run ? `<button class="btn main" data-act="resume" data-v="${esc(t.id)}">${svg(I.play, 20)}Продолжить</button><button class="btn" data-act="closeg" data-v="${esc(t.id)}">${svg(I.x, 20)}Закрыть</button>` : `<button class="btn main" data-act="item" data-v="${esc(ikey(t))}" data-hero>${svg(I[t.k === 'party' ? 'party' : t.get ? 'down' : 'play'], 20)}${t.get ? 'Установить' : t.k === 'game' ? 'Играть' : t.k === 'party' ? 'Выбрать игру' : 'Запустить'}</button>`}${t.k === 'party' ? '' : ibtn('fav', 'heart', fav ? 'Убрать из избранного' : 'В избранное', ikey(t), fav ? 'isfav' : '') + ibtn('menu', 'more', 'Действия', ikey(t))}</div>`;
}
function hero(t, now) {
  if (!t) return; const h = $('#hero'), same = item && ikey(item) === ikey(t); item = t; if (!h) return; const html = heroHtml(t); if (h.dataset.h === html) return; h.dataset.h = html; h.innerHTML = html; if (!same && !now) { h.classList.remove('sw2'); void h.offsetWidth; h.classList.add('sw2'); } tint(t); paintW();
}
const hue = (s) => { let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) % 360; return `hsl(${h} 55% 38%)`; }, tints = {};
/** Цвет фона берётся из обложки: самый насыщенный оттенок */
async function tint(t) {
  const k = ikey(t), put = (c) => { tints[k] = c; if (item && ikey(item) === k) document.documentElement.style.setProperty('--amb', c); };
  if (tints[k] || t.tint) return put(tints[k] || t.tint); put(hue(t.name)); let src = t.img; if (!src && (t.icon || t.exe)) src = await (iconCache[(t.icon || t.exe) + '256'] ||= call('icon', { id: t.icon || t.exe, file: !!(t.exe || t.file), size: 256 }).catch(() => null)); if (!src) return;
  const im = new Image(); im.crossOrigin = 'anonymous'; im.onload = () => { try {
    const c = document.createElement('canvas'); c.width = c.height = 16; const x = c.getContext('2d'); x.drawImage(im, 0, 0, 16, 16); const d = x.getImageData(0, 0, 16, 16).data; let R = 0, G = 0, B = 0, W = 1e-6;
    for (let i = 0; i < d.length; i += 4) { const mx = Math.max(d[i], d[i + 1], d[i + 2]), mn = Math.min(d[i], d[i + 1], d[i + 2]), w = (mx - mn) ** 2 / 255 * d[i + 3] / 255 + .02; R += d[i] * w; G += d[i + 1] * w; B += d[i + 2] * w; W += w; }
    const m = Math.max(R, G, B) / W, f = 165 / Math.max(m, 60); put(`rgb(${[R, G, B].map((v) => Math.min(255, Math.round(v / W * f))).join(' ')})`); } catch (e) {} }; im.src = src;
}

// ---------- компания ----------
const norm = (s) => s.toLowerCase().replace(/[™®©]/g, '').replace(/[^\p{L}\d]+/gu, ' ').trim();
// Сколько человек помещается за одним компьютером
const MAXP = { 'it takes two': 2, 'split fiction': 2, 'a way out': 2, 'unravel two': 2, cuphead: 2, 'overcooked': 4, 'overcooked 2': 4, 'overcooked all you can eat': 4, 'castle crashers': 4, 'rayman legends': 4, 'rayman origins': 4, 'moving out': 4, 'moving out 2': 4, 'gang beasts': 4, 'human fall flat': 2, 'towerfall ascension': 4, broforce: 4, 'ultimate chicken horse': 4, nidhogg: 2, 'nidhogg 2': 2, 'rocket league': 4, 'street fighter 6': 2, 'tekken 7': 2, 'tekken 8': 2, 'mortal kombat 11': 2, 'mortal kombat 1': 2, 'portal 2': 2, 'baldur s gate 3': 2, 'enter the gungeon': 2, 'streets of rage 4': 4, 'teenage mutant ninja turtles shredder s revenge': 6, 'spelunky 2': 4, 'lovers in a dangerous spacetime': 4, 'boomerang fu': 6, 'pummel party': 8, 'stick fight the game': 4, plateup: 4, 'unrailed': 4, 'stardew valley': 4 };
const maxP = (g) => { const o = (S.players || {})[g.id]; if (o) return o; const n = norm(g.name); return MAXP[n] || (n.startsWith('lego ') ? 2 : 0); };
const sharedUnknown = (g) => !maxP(g) && local[g.id.replace('steam:', '')] === true;
const partyList = (n) => { const r = games.filter((g) => g.ready && !g.app); return [r.filter((g) => maxP(g) >= n), r.filter(sharedUnknown)]; };

// ---------- достижения ----------
const total = () => Object.values(S.stats || {}).reduce((a, s) => a + (s.sec || 0), 0), cnt = (k) => (S.counts || {})[k] || 0;
const ACH = [['first', 'Поехали', 'Запустите первую игру', () => cnt('launch'), 1], ['ten', 'Разогрев', 'Запустите игры 10 раз', () => cnt('launch'), 10], ['hour', 'Час прошёл незаметно', 'Проведите в играх час', () => total() / 3600, 1], ['day', 'Целые сутки', 'Проведите в играх 24 часа', () => total() / 3600, 24], ['long', 'Марафон', '3 часа игр за один день', () => Math.max(0, ...Object.values(S.days || {})) / 3600, 3], ['five', 'На любой вкус', 'Поиграйте в 5 разных игр', () => Object.keys(S.stats || {}).length, 5], ['owl', 'Ночная сова', 'Запустите игру после полуночи. Угу одобряет', () => cnt('night'), 1], ['duo', 'Плечом к плечу', 'Подключите 2 геймпада и запустите игру из «Компании»', () => cnt('party'), 1], ['four', 'Полный диван', 'То же самое, но вчетвером', () => cnt('party4'), 1], ['rand', 'Пусть решит случай', 'Сыграйте в случайную игру', () => cnt('random'), 1], ['fav', 'Любимчики', 'Добавьте в избранное 3 карточки', () => Object.values(S.fav || {}).filter(Boolean).length, 3], ['back', 'Сейчас вернусь', 'Продолжите игру из фона', () => cnt('resume'), 1], ['web', 'Сёрфинг с дивана', 'Откройте браузер из JoyDock', () => cnt('web'), 1], ['style', 'Свой стиль', 'Поменяйте обои', () => +(S.wall !== 'night'), 1], ['tour', 'Отличник', 'Дойдите до конца обучения', () => cnt('tour'), 1], ['shelf', 'Полка трещит', 'Соберите 50 игр в библиотеке', () => games.length, 50]];
function checkAch() { for (const [id, name, , f, goal] of ACH) if (!(S.ach || {})[id] && f() >= goal) { save({ ach: { [id]: Math.floor(Date.now() / 1000) } }); say(`Достижение: ${name}`); } }

// ---------- экраны ----------
const New = {
  home() {
    const run_ = live.map((r) => games.find((g) => g.id === r.id)).filter(Boolean), rec = games.filter((g) => g.last && g.ready && !isRun(g.id)).sort((a, b) => b.last - a.last).slice(0, 6);
    const list = [...run_.map(gameItem), ...(padN() > 1 ? [partyItem()] : []), ...rec.map(gameItem), ...(browsers[0] ? [appItem(browsers[0], true)] : []), FIX.youtube, FIX.twitch];
    const fav = Object.entries(S.fav || {}).filter((f) => f[1]).map((f) => find(f[0])).filter(Boolean), t = (item && find(ikey(item)) && !(item.k === 'party' && padN() < 2) && find(ikey(item))) || list[0]; item = t; setTimeout(() => tint(t));
    const d = new Date(), h = d.getHours();
    return `<div class="page tabp"><div class="first" data-snap>${bar()}<div class="hw"><div class="hero" id="hero">${heroHtml(t)}</div>${wgHtml()}</div><section class="sec"><h2>Продолжить <span class="dim">${h < 5 ? 'Доброй ночи' : h < 12 ? 'Доброе утро' : h < 18 ? 'Добрый день' : 'Добрый вечер'} · ${d.toLocaleDateString(LOC, { weekday: 'long', day: 'numeric', month: 'long' })}</span></h2><div class="strip">${list.map((x, i) => tile(x, i === 0)).join('')}</div></section></div>
    ${row('Избранное', fav)}${row('Браузеры', browsers.map((b) => appItem(b, true)))}${row('Видео', Object.values(FIX))}<div class="row">${btn('tab', 'Все игры', 'games')}${btn('go', 'Скриншоты и видео', 'gallery')}${btn('go', 'Музыка', 'music')}${btn('tab', 'Все приложения', 'apps')}</div></div>${foot(HF)}`;
  },
  games() {
    const l = games.filter((g) => src === 'all' || (src === 'inst' ? g.installed !== false : g.source === src)), have = l.filter((g) => g.installed !== false).length;
    return `<div class="page tabp">${bar()}<div class="row between">${pills('src', src, [['all', 'Все'], ['steam', 'Steam'], ['epic', 'Epic'], ['gog', 'GOG'], ['inst', 'Установленные игры']])}<div class="row">${btn('go', 'Мини-игры', 'arcade', 'pri')}${btn('go', 'Во что поиграть компанией', 'party')}<span class="dim">${l.length} ${plural(l.length, 'игра', 'игры', 'игр')}${src !== 'inst' && have < l.length ? ` · Установлено: ${have}` : ''}</span></div></div>
    ${l.length ? `<div class="wall2">${l.map((g, i) => tile(gameItem(g), i === 0)).join('')}</div>` : `<div class="card col"><h2>${games.loaded ? 'Игр пока не нашлось' : 'Ищу игры…'}</h2><p class="dim">${src === 'inst' || src === 'all' ? 'Здесь появятся игры из Steam, Epic Games, GOG и других лаунчеров. Остальные ищите в «Приложениях».' : 'Откройте этот лаунчер, войдите в аккаунт и загляните в библиотеку. После этого игры появятся здесь.'}</p></div>`}</div>${foot(HF)}`;
  },
  apps() {
    const all = allApps(), own = all.filter((a) => a.own);
    const cell = (a, br, i) => `<button class="app" data-act="item" data-v="${esc('app|' + a.id)}" ${i === 0 ? 'data-first' : ''}><span class="ai" data-icon="${esc(a.id)}" data-file="${a.file ? 1 : ''}">${esc(letters(a.name))}</span><span>${esc(a.name)}${br && a.main ? '<br><span class="dim">По умолчанию</span>' : ''}</span>${(S.fav || {})['app|' + a.id] ? `<span class="fvb ${fresh_ === 'app|' + a.id ? 'pop' : ''}">${svg(I.heart, 18)}</span>` : ''}</button>`;
    return `<div class="page tabp">${bar()}${pills('acat', act, [['all', 'Все'], ['web', 'Браузеры'], ['open', 'Сейчас открыто'], ...(own.length ? [['own', 'Добавленные']] : [])])}
    ${act === 'all' || act === 'web' ? `<h2>Браузеры</h2>${browsers.length ? `<div class="apps">${browsers.map((b, i) => cell(b, true, i)).join('')}</div>` : '<p class="dim">Windows не сообщила ни об одном браузере.</p>'}` : ''}
    ${(act === 'all' && wins.length) || act === 'open' ? `<h2>Сейчас открыто</h2>${wins.length ? `<div class="row">${wins.map((w) => `<span class="duo">${btn('win', w.title.length > 38 ? w.title.slice(0, 37) + '…' : w.title, w.id)}${ibtn('winx', 'x', 'Закрыть ' + w.title, w.id)}</span>`).join('')}</div>` : '<p class="dim">Открытых окон нет.</p>'}` : ''}
    ${act === 'all' || act === 'own' ? `<div class="row between"><h2>${act === 'own' ? 'Добавленные' : 'Все программы'}</h2><span class="dim">${apps ? (act === 'own' ? own : all).length : 'Загружаю…'}</span></div><div class="apps">${(act === 'own' ? own : all).map((a) => cell(a)).join('')}</div>` : ''}
    <div class="row">${btn('addapp', 'Добавить свою программу')}<span class="dim">Список берётся из меню «Пуск» и Microsoft Store.</span></div></div>${foot(HF)}`;
  },
  store() {
    const t = (v, n, d, i, f) => `<button class="card tile" data-act="store" data-v="${v}" ${f ? 'data-first' : ''}><span class="ti">${svg(I[i], 28)}</span><span><b>${n}</b><span class="dim">${d}</span></span></button>`;
    return `<div class="page tabp">${bar()}<div class="three">${t('steam', 'Steam', 'Откроется в клиенте Steam', 'pad', 1)}${t('epic', 'Epic Games', 'Скидки и бесплатные игры недели', 'shop')}${t('gog', 'GOG', 'Откроется в браузере', 'globe')}${t('ms', 'Microsoft Store', 'Программы и игры Xbox', 'grid')}</div><p class="dim">Магазин откроется поверх JoyDock. Левый стик ведёт курсор, вернуться можно кнопками «${K().v}» и «${K().m}» вместе.</p></div>${foot(HF)}`;
  },
  downloads() {
    const wait = games.filter((g) => !g.ready && g.installed !== false && !(dls || []).some((d) => 'steam:' + d.id === g.id));
    const m = dl() || (dls || [])[0], rest = (dls || []).filter((d) => d !== m), st = (l, k, d, sub = '') => `<div><span class="dim">${l}</span>${dv(d, k, 'v num')}${sub}</div>`;
    return `<div class="page tabp">${bar()}${m ? `<section class="dlm"><span class="chip">${dv(m, 'st')}</span><h1>${esc(m.name)}</h1><div class="row between"><span class="big num">${dv(m, 'pc')}</span><span class="num" style="font-size:1.25rem">${dv(m, 'size')}</span></div><div class="wavy xl">${dbar(m)}</div><div class="dls">${st('Скорость', 'speed', m, dv(m, 'net', 'dim num'))}${st('Осталось', 'eta', m)}${st('Будет готово', 'at', m)}</div></section>` : `<div class="card col"><h2>${dls ? 'Загрузок нет' : 'Проверяю…'}</h2><p class="dim">Когда Steam начнёт что-то скачивать, ход загрузки появится здесь и на острове. Epic и GOG его другим программам не сообщают.</p></div>`}
    ${rest.length ? `<h2>В очереди</h2>${rest.map((d) => `<section class="card dlc"><span class="ti">${svg(I.down, 28)}</span><div class="col" style="flex:1;gap:.5rem"><div class="row between"><b>${esc(d.name)}</b>${dv(d, 'size', 'num')}</div><div class="wavy">${dbar(d)}</div>${dv(d, 'st', 'dim')}</div></section>`).join('')}` : ''}
    ${wait.length ? `<h2>Не докачаны</h2><p class="dim">${wait.map((g) => esc(g.name)).join(', ')}</p>` : ''}<div class="row">${btn('store', 'Управлять загрузками в Steam', 'downloads', '', 'data-first')}</div></div>${foot(HF)}`;
  },
  activity() {
    const top = games.filter((g) => minOf(g) >= 60).sort((a, b) => minOf(b) - minOf(a)).slice(0, 5), week = Array.from({ length: 7 }, (_, i) => { const d = new Date(); d.setDate(d.getDate() - 6 + i); return [d.toLocaleDateString(LOC, { weekday: 'short' }), (S.days || {})[`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`] || 0]; }), mx = Math.max(3600, ...week.map((w) => w[1])), n = Object.keys(S.ach || {}).length;
    return `<div class="page tabp">${bar()}<div class="two"><section class="card col"><h2>За неделю</h2><div class="big num">${dur(week.reduce((a, w) => a + w[1], 0))}</div><div class="wk">${week.map(([d, s]) => `<div><span class="dim num">${s >= 60 ? dur(s) : ''}</span><i style="height:${Math.max(3, s / mx * 100)}%"></i><span class="dim">${d}</span></div>`).join('')}</div></section>
    <div class="col"><button class="card tile" data-act="go" data-v="ach" data-first><span class="ti">${svg(I.cup, 28)}</span><span><b>Достижения</b><span class="dim">Получено ${n} из ${ACH.length}</span></span></button>${yTile()}<section class="card col"><h2>Больше всего времени</h2>${top.map((g) => `<div class="row between"><span class="cut" style="max-width:24rem">${esc(g.name)}</span><b class="num">${dur(minOf(g))}</b></div>`).join('') || '<p class="dim">Здесь появятся игры, запущенные через JoyDock.</p>'}</section></div></div><p class="dim">Считается только время, когда игра на экране. Данные хранятся на этом компьютере.</p></div>${foot(HF)}`;
  },
  ach() {
    return `<div class="page">${head('Достижения', `<span class="pill num">${Object.keys(S.ach || {}).length} из ${ACH.length}</span>`)}<div class="achs">${ACH.map(([id, n, d, f, g], i) => { const at = (S.ach || {})[id], v = Math.min(g, f()); return `<div class="ac ${at ? 'got' : ''}" tabindex="0" ${i ? '' : 'data-first'} data-act="noop" data-v="${id}"><span class="shape s${i % 4}">${svg(I[at ? 'cup' : 'more'], 28)}</span><div><b>${n}</b><span class="dim">${d}</span>${at ? `<span class="dim">Получено ${new Date(at * 1000).toLocaleDateString(LOC, { day: 'numeric', month: 'long' })}</span>` : g > 1 ? `<span class="pb2"><i style="width:${v / g * 100}%"></i></span>` : ''}</div></div>`; }).join('')}</div></div>${foot([['b', 'Назад']])}`;
  },
  party() {
    const pads = padN(), n = partyN || Math.max(2, Math.min(8, pads)), [fit, unk] = partyList(n);
    return `<div class="page">${head(`Нас ${WE[n]}`)}<p class="lead">Вот игры, где хватит места всем.</p><div class="row between">${pills('pn', n, [2, 3, 4, 5, 6, 7, 8].map((x) => [x, String(x)]))}<span class="dim">${pads ? `Подключено геймпадов: ${pads}` : 'Подключите геймпады, и число игроков выставится само'}</span></div>
    ${fit.length + unk.length ? `<div>${btn('rand', 'Выбрать случайную', '', 'main', 'data-first')}</div>` : ''}
    <h2>Подойдут на ${n} ${plural(n, 'игрока', 'игроков', 'игроков')}</h2>${fit.length ? `<div class="wall2" id="fit">${fit.map((g) => tile(gameItem(g))).join('')}</div>` : '<p class="dim">Среди установленных игр таких пока не нашлось.</p>'}
    ${unk.length ? `<h2>Есть общий экран, но число игроков неизвестно</h2><div class="wall2">${unk.map((g) => tile(gameItem(g))).join('')}</div>` : ''}<p class="dim">Про общий экран JoyDock узнаёт в магазине Steam${partyBusy ? ', проверка ещё идёт' : ''}. Точное число игроков там не указано: если знаете его, нажмите ${K().x} на игре и впишите.</p></div>${foot([['a', 'Играть'], ['b', 'Назад'], ['x', 'Число игроков']])}`;
  },
  search() {
    const s = norm(q), hit = (n) => norm(n).includes(s), g = s ? games.filter((x) => hit(x.name)).map(gameItem) : [], a = s ? [...browsers.filter((x) => hit(x.name)).map((b) => appItem(b, true)), ...Object.values(FIX).filter((x) => hit(x.name)), ...allApps().filter((x) => hit(x.name) && !browsers.some((b) => b.name === x.name)).map((x) => appItem(x))] : [];
    return `<div class="page">${head('Поиск')}<input class="field sf" type="text" placeholder="Игра, программа или вопрос" aria-label="Поиск" value="${esc(q)}" data-q data-first>
    ${s ? `<div class="row">${btn('web', `Искать «${q}» в интернете`, '')}${btn('askq', 'Спросить Угу')}</div>` : '<p class="dim">Ищет сразу по играм, программам и браузерам.</p>'}${g.length ? `<h2>Игры</h2><div class="wall2 res">${g.slice(0, 10).map((x) => tile(x)).join('')}</div>` : ''}${a.length ? `<h2>Приложения</h2><div class="wall2 res">${a.slice(0, 15).map((x) => tile(x)).join('')}</div>` : ''}${s && !g.length && !a.length ? '<p class="dim">На компьютере ничего не нашлось.</p>' : ''}</div>${foot([['a', 'Открыть'], ['b', 'Назад'], ['y', 'Печатать']])}`;
  }
};

// ---------- действия ----------
const focusItem = () => { const e = Nav.cur; return (e && e.dataset.act === 'item' && find(e.dataset.v)) || (screen === 'home' ? item : null); };
let partyRun = false;
const NewAct = {
  noop() {}, tab: (v) => goTab(v), acat: (v) => { act = v; draw(); }, pn: (v) => { partyN = +v; draw(); }, store: (v) => run('open_store', { which: v }), mk: async (k) => { await call('media_key', { key: k }); setTimeout(pollLive, 500); }, web: async () => { if (await call('web_search', { q })) bump('web'); else toast('Не удалось открыть браузер'); },
  item: async (key) => { const t = find(key); if (!t) return; if (t.k === 'party') return go('party'); if (t.k === 'video') return Act.video(t.id); if (t.k === 'game') return t.run ? Act.resume(t.id) : Act.play(t.id); await run('open_app', { id: t.id, file: !!t.file }); if (browsers.some((b) => b.id === t.id)) bump('web'); },
  play: async (id) => {
    const g = games.find((x) => x.id === id); if (!g || $('.launch')) return; if (g.installed === false) { toast(`Открываю установку: ${g.name}`); return run('launch_game', { id }); } if (!g.ready) return toast('Игра ещё не докачана'); await run('launch_game', { id }); blip('start'); if (S.uiVibration) call('rumble', { low: S.vibLow / 200, high: S.vibHigh / 200, ms: 180 });
    if (new Date().getHours() < 5) bump('night'); if (screen === 'party' && padN() > 1) { bump('party'); if (padN() > 3) bump('party4'); } bump('launch');
    $('#over').innerHTML = `<div class="launch">${g.cover ? `<img src="${esc(fileUrl(g.cover))}" alt="">` : ''}<h1>${esc(g.name)}</h1><p class="dim">Запускаю…</p></div>`; setTimeout(() => { $('#over').innerHTML = ''; }, 6000);
  },
  resume: async (id) => { await run('resume_game', { id }); bump('resume'); },
  closeg: async (id) => {
    const r = live.find((x) => x.id === id); if (!r) return; await run('close_game', { id, force: false }); say(`Закрываю: ${r.name}`);
    setTimeout(async () => { live = await call('running'); if (!isRun(id)) return OV ? call('overlay_close') : refresh(); ask(`${r.name} ещё не закрылась`, [['', 'Подождать', 1], ['back', 'Вернуться в игру'], ['kill', 'Закрыть принудительно, несохранённое пропадёт']], (v) => v === 'kill' ? run('close_game', { id, force: true }) : v === 'back' && Act.resume(id)); }, 9000);
  },
  fav: (key) => { const v = !(S.fav || {})[key]; fresh_ = v ? key : ''; setTimeout(() => { fresh_ = ''; }, 900); blip(v ? 'ok' : 'back'); if (v) nudge(); save({ fav: { [key]: v } }); toast(v ? 'Добавлено в избранное' : 'Убрано из избранного'); draw(); checkAch(); },
  menu: (key) => {
    const t = find(key); if (!t || t.k === 'party') return; const g = t.k === 'game' && games.find((x) => x.id === t.id), own = (S.extraApps || []).includes(t.id), pl = () => ask('Сколько человек играет за одним ПК?', [1, 2, 3, 4, 5, 6, 7, 8].map((n) => [n, `${n} ${plural(n, 'игрок', 'игрока', 'игроков')}`, maxP(g) === n]), (v) => { save({ players: { [g.id]: +v } }); draw(); });
    if (screen === 'party') return g && pl();
    ask(t.name, [...(t.run ? [['resume', 'Продолжить', 1], ['closeg', 'Закрыть игру']] : [['go', t.get ? 'Установить' : t.k === 'game' ? 'Играть' : 'Открыть', 1]]), ['fav', (S.fav || {})[key] ? 'Убрать из избранного' : 'Добавить в избранное'], ...(g ? [['pad', 'Управление геймпадом']] : []), ...(g ? [['pl', maxP(g) ? `Игроков за одним ПК: ${maxP(g)}` : 'Указать число игроков']] : []), ...(g && g.source === 'steam' ? [['sach', 'Достижения Steam']] : []), ...(own ? [['rm', 'Убрать из JoyDock']] : []), ['', 'Отмена']], (v) => { if (v === 'pad') openPlay(g.id, g.name); else if (v === 'go') Act.item(key); else if (v === 'resume' || v === 'closeg') Act[v](t.id); else if (v === 'fav') Act.fav(key); else if (v === 'pl') pl(); else if (v === 'sach') Act.sachg(t.id); else if (v === 'rm') { save({ extraApps: S.extraApps.filter((x) => x !== t.id) }); draw(); } });
  },
  rand: async () => {
    if (partyRun) return; const n = partyN || Math.max(2, Math.min(8, padN())), [f, u] = partyList(n), l = f.length ? f : u; if (!l.length) return; partyRun = true; const g = l[Math.floor(Math.random() * l.length)], show = (x) => Nav.focus(byKey('item|game|' + x.id));
    if (l.length > 1 && !matchMedia('(prefers-reduced-motion:reduce)').matches) for (let i = 0; i < 9; i++) { show(l[Math.floor(Math.random() * l.length)]); await new Promise((r) => setTimeout(r, 70 + i * 18)); }
    show(g); partyRun = false; if (screen !== 'party') return; ask(`Играем в «${g.name}»?`, [['go', 'Играть', 1], ['again', 'Другую'], ['', 'Отмена']], (v) => { if (v === 'go') { bump('random'); Act.play(g.id); } else if (v === 'again') Act.rand(); });
  }
};
const refresh = () => { if (typing()) { refresh.late = true; return; } if (['home', 'games', 'party'].includes(screen) && !modal && !$('.launch')) draw(); };
function goTab(v) { if (v === screen) return; const a = TABS.findIndex((t) => t[0] === screen), b = TABS.findIndex((t) => t[0] === v); stack.length = 0; delete mem[v]; go(v, 0, b < a); blip('tab'); nudge(); }
function openSearch() { if (screen !== 'search') { q = ''; go('search'); } openKb($('[data-q]')); }
const LoadNew = {
  games: () => Load.home(), downloads: pollDl, discord: pollDsc, activity: syncStats, ach: syncStats,
  party: async () => { const ids = games.filter((g) => g.source === 'steam' && g.ready && !maxP(g)).map((g) => g.id.slice(6)); if (!ids.length) return; local = await call('party_info', { ids }) || {}; partyBusy = ids.some((i) => !(i in local)); if (screen === 'party') draw(); }
};
async function syncStats() { const n = await call('settings'); for (const k of ['stats', 'days', 'recent', 'years', 'hours']) S[k] = n[k]; checkAch(); if (screen === 'activity' || screen === 'ach') draw(); }
let hadPads = null;
function padsChanged() { const n = padN(); if (hadPads !== null && n > hadPads && n > 1) { partyN = 0; say(`Вас ${WE[Math.min(8, n)]}. Во что поиграем?`); } if (hadPads !== n) { hadPads = n; if (screen === 'home' || screen === 'party') refresh(); } }
async function initNew() {
  on('running', (l) => { live = l; refresh(); if (l.length === 0) syncStats(); }); on('party', (l) => { local = l; if (screen === 'party' && !modal && !partyRun) draw(); }); drawDock();
  call('running').then((l) => { live = l || []; refresh(); }); call('browsers').then((b) => { browsers = b || []; if (screen === 'home' || screen === 'apps') draw(); });
  setTimeout(() => { pollLive(); pollDl(); checkAch(); }, 1500); setInterval(pollLive, 3000); call('discord_state').then((d) => { dsc = d || dsc; drawDock(); }); setInterval(pollDsc, 2500);
  addEventListener('focusin', (e) => { if (screen !== 'home' || modal || dockOpen) return; const b = e.target.closest && e.target.closest('.tl2'); if (b) hero(find(b.dataset.v)); });
}
