/* 0.10: виджеты на главном экране. Сетка 4 на 3, у каждого виджета свой размер */
I.send = 'M5 12h13M12.500 6.500L18 12l-5.500 5.500';
const WW = 4, WH = 3, WSZ = { s: [1, 1], m: [2, 1], l: [2, 2] }, WSN = { s: 'Маленький', m: 'Широкий', l: 'Большой' };
// код: название, описание, значок, доступные размеры
const WID = {
  gstat: ['Статистика игры', 'Часы, запуски и место среди ваших игр', 'chart', 'ml'],
  week: ['Часы в играх', 'Сколько вы играли по дням недели', 'clock', 'ml'],
  ach: ['Достижения', 'Выбранной игры из Steam или самого JoyDock', 'cup', 'ml'],
  ai: ['Помощник Угу', 'Печатайте вопрос прямо на главном экране', 'chat', 'ml'],
  music: ['Музыка', 'Что играет, пауза и переключение песен', 'note', 'ml'],
  rand: ['Во что поиграть', 'Случайная игра из установленных', 'dice', 'ml'],
  quick: ['Быстрые кнопки', 'Мини-игры, снимки, музыка и обои', 'grid', 'm'],
  time: ['Часы и дата', 'Крупное время', 'clock', 'sm'],
  wx: ['Погода', 'Сейчас и на ближайшие дни', 'part', 'sml'],
  dl: ['Загрузка', 'Скорость и сколько осталось', 'down', 'm'],
  bat: ['Заряд', 'Геймпад и беспроводные устройства', 'pad', 'sm'],
  gap: ['Пустое место', 'Здесь видны обои. Нажмите, чтобы рассмотреть их целиком', 'img', 'sml']
};
const WSET = [['Для игр', [['gstat', 'm'], ['ach', 'm'], ['week', 'l'], ['rand', 'l']]], ['Помощник рядом', [['gstat', 'm'], ['ach', 'm'], ['ai', 'l'], ['music', 'm'], ['quick', 'm']]], ['Спокойный', [['gap', 'l'], ['time', 'm'], ['wx', 'm'], ['gap', 'm'], ['music', 'm']]], ['Только обои', [['gap', 'l'], ['gap', 'l'], ['gap', 'm'], ['gap', 'm']]]];
const wList = () => (Array.isArray(S.widgets) ? S.widgets : []).filter((w) => WID[w[0]] && WSZ[w[1]]);
/** Раскладывает виджеты по сетке по порядку. Кому не хватило места, остаётся без него */
function wPack(list) {
  const g = Array.from({ length: WH }, () => Array(WW).fill(0));
  return list.map(([id, z], i) => {
    const [w, h] = WSZ[z];
    for (let y = 0; y + h <= WH; y++) for (let x = 0; x + w <= WW; x++) {
      let ok = true; for (let a = 0; a < h; a++) for (let b = 0; b < w; b++) if (g[y + a][x + b]) ok = false;
      if (ok) { for (let a = 0; a < h; a++) for (let b = 0; b < w; b++) g[y + a][x + b] = 1; return { id, z, i, x, y, w, h }; }
    }
    return { id, z, i, off: true };
  });
}
const wPos = (p) => `grid-column:${p.x + 1}/span ${p.w};grid-row:${p.y + 1}/span ${p.h}`;

// ---------- данные ----------
let sTime = {}, sAch = {}, achT = 0, rndG = null, wAns = '';
const wGame = () => { const t = typeof item !== 'undefined' && item; return t && t.k === 'game' ? games.find((g) => g.id === t.id) : null; };
const loadSTime = () => call('steam_time').then((t) => { sTime = t || {}; paintW(); }).catch(() => {});
/** Достижения Steam читаются с диска, поэтому ждём, пока выбор остановится, и помним ответ */
function needAch(g) {
  if (!g || g.source !== 'steam' || sAch[g.id] !== undefined || needAch.id === g.id) return;
  needAch.id = g.id; clearTimeout(achT); achT = setTimeout(async () => { const r = await call('steam_ach', { app: g.id.slice(6) }).catch(() => null); sAch[g.id] = r && r.list && r.list.length ? r : null; needAch.id = ''; paintW(); }, 260);
}
const pickRnd = () => { const l = games.filter((g) => g.ready && g.installed !== false && !g.app && !(rndG && g.id === rndG)); rndG = l.length ? l[Math.floor(Math.random() * l.length)].id : null; };
const weekD = () => Array.from({ length: 7 }, (_, i) => { const d = new Date(); d.setDate(d.getDate() - 6 + i); return [d.toLocaleDateString(LOC, { weekday: 'short' }), (S.days || {})[`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`] || 0]; });

// ---------- содержимое ----------
/** Большие числа без минут: «1205 ч» читается быстрее */
const durW = (s) => (s >= 36000 ? `${Math.round(s / 3600)} ч` : dur(s));
const wt = (t, sub = '') => `<span class="wt"><span class="cut">${t}</span>${sub ? `<span class="num">${sub}</span>` : ''}</span>`, wv = (l, v) => `<span class="wv"><b class="num">${v}</b><span>${l}</span></span>`;
const wbtn = (act, v, html, cls = '') => `<button class="wb ${cls}" data-act="${act}" data-v="${esc(v)}">${html}</button>`;
const nt = (s) => `<span class="cut" data-nt>${esc(s)}</span>`;
const WR = {
  gstat(z) {
    const g = wGame(), st = S.stats || {}, big = z === 'l';
    if (!g) { const n = Object.values(st).filter((s) => s.sec >= 60).length, runs = Object.values(st).reduce((a, s) => a + (s.n || 0), 0); return wbtn('tab', 'activity', `${wt('Все игры')}<span class="wvs">${wv('В играх', durW(total()))}${wv('Игр запускали', n)}${big ? wv('Запусков', runs) : ''}</span>`); }
    const s = st[g.id] || {}, sm = (sTime[g.id.slice(6)] || [])[0] || 0, two = (sTime[g.id.slice(6)] || [])[1] || 0, steam = g.source === 'steam' && sm > 0;
    const rank = Object.entries(st).filter((x) => x[1].sec >= 60).sort((a, b) => b[1].sec - a[1].sec).findIndex((x) => x[0] === g.id) + 1, all = total();
    const v = [steam && ['Всего в Steam', durW(sm * 60)], ['Через JoyDock', s.sec >= 60 ? durW(s.sec) : '—'], ['Запусков', s.n || 0], two > 0 && ['За две недели', durW(two * 60)], s.n > 1 && s.sec >= 60 && ['В среднем за раз', dur(s.sec / s.n)], ['Последний запуск', g.last ? ago(g.last) : '—'], rank > 0 && ['Место среди ваших игр', rank]].filter(Boolean);
    return wbtn('tab', 'activity', `<span class="wt">${nt(g.name)}</span><span class="wvs">${v.slice(0, big ? 6 : 3).map((x) => wv(...x)).join('')}</span>${big && all > 0 && s.sec >= 60 ? `<span class="wf"><span>Доля вашего времени: ${Math.max(1, Math.round(s.sec / all * 100))}%</span><i class="wp"><u style="width:${Math.max(1, s.sec / all * 100)}%"></u></i></span>` : ''}`);
  },
  week(z) {
    const w = weekD(), mx = Math.max(3600, ...w.map((d) => d[1])), sum = w.reduce((a, d) => a + d[1], 0), best = w.reduce((a, d) => (d[1] > a[1] ? d : a), w[0]);
    return wbtn('tab', 'activity', `${wt('За неделю', dur(sum))}<span class="wbars">${w.map(([d, s], i) => `<span class="${i === 6 ? 'now' : ''}"><i style="height:${Math.max(4, s / mx * 100)}%"></i><em data-nt>${d}</em></span>`).join('')}</span>${z === 'l' ? `<span class="wvs">${wv('Сегодня', dur(w[6][1]))}${wv('Самый долгий день', best[1] >= 60 ? dur(best[1]) : '—')}</span>` : ''}`);
  },
  ach(z) {
    const g = wGame(), a = g && g.source === 'steam' ? sAch[g.id] : null; needAch(g);
    if (a) return wbtn('sachg', g.id, `${wt('Достижения', `${a.got} / ${a.list.length}`)}<i class="wp"><u style="width:${a.got / a.list.length * 100}%"></u></i>${z === 'l' ? `<span class="wl">${(a.got ? a.list.filter((x) => x.got) : a.list).slice(0, 3).map((x) => `<span class="wa ${x.got ? '' : 'no'}">${x.icon ? `<img src="${esc(x.icon)}" alt="" loading="lazy" onerror="this.remove()">` : svg(I.cup, 24)}<span class="cut2"><b class="cut" data-nt>${esc(x.name)}</b><em class="cut" data-nt>${esc(x.desc)}</em></span></span>`).join('')}</span>` : `<span class="wa one">${a.list[0].icon && a.got ? `<img src="${esc(a.list[0].icon)}" alt="" loading="lazy" onerror="this.remove()">` : svg(I.cup, 24)}<span class="cut2"><b class="cut" ${a.got ? 'data-nt' : ''}>${a.got ? esc(a.list[0].name) : 'Пока ни одного'}</b><em class="cut">${a.got ? a.list[0].at ? `Получено ${new Date(a.list[0].at * 1000).toLocaleDateString(LOC, { day: 'numeric', month: 'long' })}` : 'Последнее' : 'Самое время начать'}</em></span></span>`}`);
    const have = Object.keys(S.ach || {}), last = ACH.filter((x) => have.includes(x[0])).sort((x, y) => S.ach[y[0]] - S.ach[x[0]]), next = ACH.filter((x) => !have.includes(x[0]) && x[4] > 1).map((x) => [x, Math.min(1, x[3]() / x[4])]).sort((x, y) => y[1] - x[1]);
    const line = (x, no) => `<span class="wa ${no ? 'no' : ''}">${svg(I.cup, 24)}<span class="cut2"><b class="cut">${x[1]}</b><em class="cut">${x[2]}</em></span></span>`;
    return wbtn('go', 'ach', `${wt('Достижения JoyDock', `${have.length} / ${ACH.length}`)}<i class="wp"><u style="width:${have.length / ACH.length * 100}%"></u></i>${z === 'l' ? `<span class="wl">${last.slice(0, 2).map((x) => line(x)).join('')}${next.slice(0, last.length > 1 ? 1 : 3 - last.length).map((x) => line(x[0], 1)).join('')}</span>` : last[0] ? line(last[0]) : next[0] ? line(next[0][0], 1) : ''}`);
  },
  music(z) {
    const m = music; if (!m) return wbtn('go', 'music', `<span class="wm ${z}"><span class="cov">${svg(I.note, 30)}</span><span class="cut2"><b class="cut">Музыка молчит</b><em class="cut">Выберите песню или плеер</em></span></span>`);
    return `<div class="wb wm ${z}"><span class="cov">${m.cover ? `<img src="${esc(m.cover)}" alt="">` : svg(I.note, 30)}</span><span class="cut2"><b class="cut" data-nt>${esc(m.title)}</b><em class="cut" data-nt>${esc(m.artist)}</em></span><span class="wmb">${ibtn('mk', 'prev', 'Прошлая песня', 'mediaprev')}${ibtn('mk', m.playing ? 'pause' : 'play', m.playing ? 'Пауза' : 'Играть', 'playpause', 'pri')}${ibtn('mk', 'next', 'Следующая песня', 'medianext')}</span></div>`;
  },
  rand(z) {
    if (!rndG || !games.some((g) => g.id === rndG && !g.app)) pickRnd(); const g = games.find((x) => x.id === rndG); if (!g) return wbtn('tab', 'games', `${wt('Во что поиграть')}<span class="wq">Установленных игр пока нет</span>`);
    const t = gameItem(g); return `<div class="wb wr ${z}">${t.img ? `<img src="${esc(t.img)}" alt="" onerror="this.remove()">` : ''}<span class="wrt"><em>Может, сыграем?</em><b class="cut" data-nt>${esc(g.name)}</b></span><span class="wmb">${ibtn('play', 'play', 'Играть', g.id, 'pri')}${ibtn('wrnd', 'dice', 'Другую')}</span></div>`;
  },
  quick: () => `<div class="wb wqk">${[['go', 'arcade', 'dice', 'Мини-игры'], ['go', 'gallery', 'cam', 'Снимки'], ['go', 'music', 'note', 'Музыка'], ['peek', '', 'img', 'Обои']].map(([a, v, i, l]) => `<button data-act="${a}" data-v="${v}">${svg(I[i], 26)}<span>${l}</span></button>`).join('')}</div>`,
  time: (z) => wbtn('go', 'weather', `<span class="wck num ${z}" data-nt>${clock()}</span><em class="cut">${nowT().toLocaleDateString(LOC, z === 'm' ? { weekday: 'long', day: 'numeric', month: 'long' } : { weekday: 'short', day: 'numeric', month: 'short' })}</em>`, 'mid'),
  wx(z) {
    if (!wx) return wbtn('go', 'weather', `<span class="wxi">${svg(I.cloud, 34)}</span><em class="cut">${S.city ? 'Загружаю…' : 'Выбрать город'}</em>`, 'mid');
    const [ic, tx] = wmo(wx.current.weather_code, wx.current.is_day), now = `<span class="wxi">${svg(I[ic], z === 's' ? 30 : 40)}<b class="num">${deg(wx.current.temperature_2m)}</b></span>`;
    const days = wx.daily.time.slice(1, z === 'l' ? 6 : 4).map((t, i) => `<span><em data-nt>${new Date(t + 'T12:00').toLocaleDateString(LOC, { weekday: 'short' })}</em>${svg(I[wmo(wx.daily.weather_code[i + 1])[0]], 24)}<b class="num">${deg(wx.daily.temperature_2m_max[i + 1])}</b></span>`).join('');
    if (z === 's') return wbtn('go', 'weather', `${now}<em class="cut" data-nt>${esc(S.city.name)}</em>`, 'mid');
    return wbtn('go', 'weather', z === 'm' ? `<span class="wxr"><span class="wxc">${now}<em class="cut">${tx}</em></span><span class="wxd">${days}</span></span>` : `<span class="wt">${nt(S.city.name)}<span>Ощущается как ${deg(wx.current.apparent_temperature)}</span></span>${now}<span>${tx}</span><span class="wxd">${days}</span>`);
  },
  dl() {
    const d = dl() || (dls || [])[0]; if (!d) return wbtn('tab', 'downloads', `${wt('Загрузка')}<span class="wq">Сейчас ничего не качается</span>`);
    return wbtn('tab', 'downloads', `<span class="wt">${nt(d.name)}<b class="num">${DLV.pc(d)}</b></span><i class="wp"><u style="width:${dlPc(d).toFixed(1)}%"></u></i><span class="wvs">${wv('Скорость', DLV.speed(d))}${wv('Осталось', DLV.eta(d))}</span>`);
  },
  bat(z) {
    const l = devList(); if (!l.length) return wbtn('go', 'controller', `${svg(I.pad, 30)}<em class="cut">${devs.pads.length ? 'По проводу' : 'Геймпада нет'}</em>`, 'mid');
    return wbtn('go', 'controller', z === 's' ? `<span class="wxi">${svg(l[0].icon, 28)}<b class="num ${l[0].low ? 'low' : ''}">${l[0].percent != null ? l[0].percent + '%' : '—'}</b></span><em class="cut" data-nt>${esc(l[0].name)}</em>` : `${l.slice(0, 2).map((d) => `<span class="wbt">${svg(d.icon, 24)}${nt(d.name)}<b class="num ${d.low ? 'low' : ''}">${d.charging ? '⚡ ' : ''}${d.percent != null ? d.percent + '%' : '—'}</b><i class="wp"><u style="width:${d.percent || 0}%"></u></i></span>`).join('')}`, z === 's' ? 'mid' : '');
  },
  gap: () => '<button class="wgap" data-act="peek" data-v="" aria-label="Рассмотреть обои"><span>Рассмотреть обои</span></button>',
  // поле ввода не перерисовывается вместе с ответом, иначе текст терялся бы на полуслове
  ai: (z) => `<div class="wb wai ${z}">${z === 'l' ? `<div class="wans">${wAnsHtml()}</div>` : ''}<div class="wsay">${z === 'l' ? '' : owl()}<input class="field" type="text" maxlength="1000" placeholder="${z === 'l' ? 'Ваш вопрос' : 'Спросить Угу'}" aria-label="Ваш вопрос" value="${esc(aiDraft)}" data-enter="wask" data-ai data-act="noop" data-v="wai">${ibtn('wask', 'send', 'Спросить', '', 'pri')}</div></div>`
};
function wAnsHtml() {
  const last = chat.slice(-2), a = last.find((m) => m.role !== 'user') && chat[chat.length - 1].role !== 'user' ? chat[chat.length - 1] : null, u = [...chat].reverse().find((m) => m.role === 'user'), g = wGame();
  if (aiBusy) return `<button class="wq1" data-act="go" data-v="ai"><em class="cut" data-nt>${esc(u ? u.content : '')}</em><span class="wo">${owl('love')}<span>Думаю…</span></span></button>`;
  if (a) return `<button class="wq1" data-act="go" data-v="ai"><em class="cut" data-nt>${esc(u ? u.content : '')}</em><span class="wtx" ${a.sys ? '' : 'data-nt'}>${esc(a.sys ? a.content : plain(a.content))}</span></button>`;
  const asks = [g && !g.app ? ['Советы: {0}', g.name] : null, ['Во что поиграть вечером вдвоём?'], ['Игра тормозит. Что делать?']].filter(Boolean).slice(0, 2);
  return `<span class="wo">${owl()}<span>${aiSt && !aiSt.ready ? 'Подключите ИИ, и я помогу с играми' : 'Спросите меня о чём угодно про игры'}</span></span>${aiSt && !aiSt.ready ? btn('go', 'Настройки помощника', 'aiset') : asks.map((x) => { const t = x[1] ? tr(`Советы: ${x[1]}`) : x[0]; return btn(x[1] ? 'waskt' : 'wasks', t, x[1] ? x[1] : x[0]); }).join('')}`;
}

// ---------- на главном экране ----------
const widOn = () => S.widOn !== false && !OV && wList().length > 0;
const wgHtml = () => widOn() ? `<div class="wg" id="wg" style="--wa:${(S.widAlpha ?? 70) / 100}">${wPack(wList()).filter((p) => !p.off).map((p) => `<div class="wi w-${p.id} z-${p.z}" data-wi="${p.i}" style="${wPos(p)}">${WR[p.id](p.z)}</div>`).join('')}</div>` : '';
const wCache = {};
/** Обновляет только то, что изменилось, выбор и набранный текст остаются на месте */
function paintW() {
  const box = $('#wg'); if (!box || screen !== 'home' || document.body.classList.contains('peek')) return; const l = wList();
  for (const e of $$('.wi', box)) {
    const i = +e.dataset.wi, w = l[i]; if (!w) continue; const isAi = w[0] === 'ai', t = isAi ? $('.wans', e) : e; if (!t) continue;
    const h = isAi ? wAnsHtml() : WR[w[0]](w[1]); if (wCache[i] === undefined) { wCache[i] = h; continue; } if (wCache[i] === h) continue; wCache[i] = h;
    const f = Nav.cur && t.contains(Nav.cur) ? keyOf(Nav.cur) : null; t.innerHTML = h; if (f && !modal && !dockOpen) Nav.focus($$('button', e).find((b) => keyOf(b) === f) || $('button,input', e), false);
    if (isAi) t.scrollTop = 0;
  }
}
const wDrawn = () => { for (const k in wCache) delete wCache[k]; const l = wList(); for (const e of $$('#wg .wi')) { const i = +e.dataset.wi, w = l[i]; if (w) wCache[i] = w[0] === 'ai' ? (w[1] === 'l' ? wAnsHtml() : '') : WR[w[0]](w[1]); } };
const typing = () => !!ikb || (document.activeElement && document.activeElement.matches('#wg input'));
async function wAsk(text) {
  text = (text || '').trim(); if (!text || aiBusy) return; if (ikb) closeKb();
  if (!aiSt) aiSt = await call('ai_state'); if (!aiReady()) { toast('Сначала подключите помощника'); return go('aiset'); }
  if (!$('.wai.l')) { go('ai'); return aiSend(text); } // в широком виджете ответу негде поместиться
  const i = $('#wg input'); if (i) { i.value = ''; i.blur(); } aiSend(text);
}
function peek(onn) {
  const b = document.body; if (onn === b.classList.contains('peek')) return; b.classList.toggle('peek', onn); peek.at = Date.now(); if (onn) toast('Любая кнопка вернёт меню'); else { $('#toast').textContent = ''; Nav.spring(); }
}

// ---------- настройка ----------
const wIcon = (id) => svg(I[WID[id][2]] || I.grid, 26);
Object.assign(Screens, {
  wids() {
    const l = wList(), P = wPack(l), miss = P.filter((p) => p.off), free = WW * WH - P.filter((p) => !p.off).reduce((a, p) => a + p.w * p.h, 0);
    return `<div class="page">${head('Виджеты')}<div class="two"><section class="card col"><h2>Как это выглядит</h2><div class="wprev">${P.filter((p) => !p.off).map((p) => `<button data-act="wedit" data-v="${p.i}" style="${wPos(p)}" class="${p.id === 'gap' ? 'gap' : ''}">${wIcon(p.id)}<span class="cut">${WID[p.id][0]}</span></button>`).join('')}</div><p class="dim">${miss.length ? `Не поместились: ${miss.map((p) => tr(WID[p.id][0])).join(', ')}` : free ? `Свободных клеток: ${free}` : 'Сетка заполнена'}</p>${miss.length ? `<div class="row">${miss.map((p) => btn('wedit', WID[p.id][0], p.i)).join('')}</div>` : ''}<p class="dim">Выберите виджет, чтобы поменять размер, место или убрать его. На главном экране то же самое делает кнопка X.</p>
    ${sw('widOn', 'Показывать виджеты', 'Справа на главном экране')}${slider('widAlpha', 'Плотность фона')}</section>
    <div class="col"><section class="card col"><h2>Готовые наборы</h2><div class="row">${WSET.map(([n], i) => btn('wset', n, i)).join('')}</div></section><section class="card col"><h2>Добавить</h2><div class="wadd">${Object.entries(WID).map(([id, w]) => { const has = id !== 'gap' && l.some((x) => x[0] === id); return `<button class="sw" data-act="wadd" data-v="${id}" ${has ? 'aria-disabled="true"' : ''}><span class="ti">${wIcon(id)}</span><span><b>${w[0]}</b><span class="dim">${has ? 'Уже на экране' : w[1]}</span></span></button>`; }).join('')}</div></section></div></div></div>${foot([['a', 'Выбрать'], ['b', 'Назад']])}`;
  }
});
const wSave = async (l) => { await save({ widgets: l }); if (screen === 'wids' || screen === 'home') draw(); };
Object.assign(Act, {
  peek: () => peek(true), wrnd: () => { pickRnd(); paintW(); }, wask: () => wAsk($('#wg input') ? $('#wg input').value : aiDraft), wasks: (t) => wAsk(tr(t)), waskt: (n) => wAsk(tr(`Дай советы новичку по игре ${n}`)),
  wset: (i) => wSave(WSET[+i][1].map((x) => [...x])),
  wadd: (id) => {
    const l = wList(); if (id !== 'gap' && l.some((w) => w[0] === id)) return Act.wedit(l.findIndex((w) => w[0] === id));
    // берём самый большой размер, который ещё помещается
    for (const z of ['l', 'm', 's'].filter((z) => WID[id][3].includes(z))) if (!wPack([...l, [id, z]]).some((p) => p.off)) return wSave([...l, [id, z]]);
    toast('Места нет. Уменьшите или уберите другой виджет');
  },
  wedit: (i) => {
    i = +i; const l = wList(), w = l[i]; if (!w) return; const put = (n) => wSave(n);
    ask(WID[w[0]][0], [...['s', 'm', 'l'].filter((z) => WID[w[0]][3].includes(z)).map((z) => ['z' + z, WSN[z], w[1] === z]), ...(i > 0 ? [['up', 'Передвинуть раньше']] : []), ...(i < l.length - 1 ? [['down', 'Передвинуть позже']] : []), ['rm', 'Убрать'], ...(screen === 'home' ? [['all', 'Настроить виджеты']] : []), ['', 'Отмена']], (v) => {
      if (!v) return; if (v === 'all') return go('wids'); const n = l.map((x) => [...x]);
      if (v === 'rm') n.splice(i, 1); else if (v === 'up' || v === 'down') { const j = i + (v === 'up' ? -1 : 1); [n[i], n[j]] = [n[j], n[i]]; }
      else { n[i][1] = v[1]; if (wPack(n).filter((p) => p.off).length > wPack(l).filter((p) => p.off).length) toast('Что-то не поместилось. Проверьте в настройках виджетов'); }
      put(n);
    });
  }
});
if (!OV) {
  setInterval(() => { if (focused && screen === 'home' && !resting) paintW(); }, 1000);
  setTimeout(() => { loadSTime(); if (wList().some((w) => w[0] === 'ai')) call('ai_state').then((a) => { aiSt = a; paintW(); }); }, 900);
  on('running', (l) => { if (!l.length) { sAch = {}; setTimeout(loadSTime, 4000); } });
  addEventListener('contextmenu', (e) => { const w = e.target.closest && e.target.closest('#wg .wi'); if (w && screen === 'home') Act.wedit(w.dataset.wi); });
  addEventListener('mousedown', (e) => { if (document.body.classList.contains('peek') && Date.now() - peek.at > 300) { e.preventDefault(); e.stopPropagation(); peek(false); } }, true);
  addEventListener('keydown', (e) => { if (document.body.classList.contains('peek')) { e.preventDefault(); e.stopImmediatePropagation(); peek(false); } }, true);
  addEventListener('focusout', (e) => { if (e.target.matches && e.target.matches('#wg input') && refresh.late) { refresh.late = false; setTimeout(refresh, 300); } });
}
