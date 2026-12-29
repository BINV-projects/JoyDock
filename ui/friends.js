/* 0.11: друзья. Steam показывает список и статусы, остальные программы своих друзей другим не отдают */
I.ppl = 'M9 11a3.500 3.500 0 1 0 0-7 3.500 3.500 0 0 0 0 7zM2.500 20c0-3.600 2.900-6 6.500-6s6.500 2.400 6.500 6M16 4.600a3.500 3.500 0 0 1 0 6.400M18 14.500c2.200.8 3.500 2.800 3.500 5.500';
TABS.splice(TABS.findIndex((t) => t[0] === 'activity'), 0, ['friends', 'Друзья', 'ppl']);
let frs = null, frAll = false, frWas = null, frAt = 0;
const FAPP = { epic: 'Epic Games', gog: 'GOG Galaxy', discord: 'Discord', ea: 'EA app', ubi: 'Ubisoft Connect', bnet: 'Battle.net', other: 'Другое' };
const FST = ['Не в сети', 'В сети', 'Не беспокоить', 'Нет на месте', 'Нет на месте', 'В сети', 'В сети', 'Не в сети'];
const fRank = (f) => (f.app || f.game ? 0 : f.state == null ? 3 : [1, 5, 6].includes(f.state) ? 1 : [2, 3, 4].includes(f.state) ? 2 : 3);
const fSort = () => [...((frs && frs.list) || [])].sort((a, b) => (S.frFav || {})[b.id] - (S.frFav || {})[a.id] || fRank(a) - fRank(b) || a.name.localeCompare(b.name));
const fText = (f) => (fRank(f) === 0 ? (f.game ? `Играет в ${f.game}` : 'В игре') : f.state == null ? '' : FST[f.state] || 'Не в сети');
const fPic = (f) => `<span class="fpic r${fRank(f)}">${f.pic ? `<img src="${esc(fileUrl(f.pic))}" alt="" loading="lazy" onerror="this.remove()">` : `<b data-nt>${esc([...f.name][0] || '?')}</b>`}</span>`;
const fGame = (f) => f.app && games.find((g) => g.id === 'steam:' + f.app && g.ready);
async function loadFr(quiet) {
  frAt = Date.now(); const was0 = !frs, r = await call('friends').catch(() => null); if (!r) return; frs = r;
  const now = Object.fromEntries(r.list.filter((f) => f.app).map((f) => [f.id, f.app]));
  if (S.frNote && frWas && r.live) for (const f of r.list) if (f.app && f.game && frWas[f.id] !== f.app) say(`${f.name} играет в ${f.game}`);
  if (r.live) frWas = now; if (screen === 'friends' && !modal && !dockOpen) { draw(!quiet); if (was0 && $('.fr')) Nav.focus($('.fr'), false); } paintW();
}
Object.assign(Screens, {
  friends() {
    const l = fSort(), on = l.filter((f) => fRank(f) < 3), off = l.filter((f) => fRank(f) === 3), mine = S.friendsX || [], live = frs && frs.live;
    const row = (f, i) => `<button class="fr" data-act="fropen" data-v="${esc(f.id)}" ${i ? '' : 'data-first'}>${fPic(f)}<span class="cut2"><b class="cut" data-nt>${esc(f.name)}</b><em class="cut ${fRank(f) === 0 ? 'pl' : ''}">${esc(fText(f))}</em></span></button>`;
    return `<div class="page tabp">${bar()}<div class="two frt"><section class="card col"><div class="row between"><h2>Steam</h2>${live ? `<span class="pill num">В сети: ${on.length}</span>` : ''}</div>${!frs ? '<p class="dim">Загружаю…</p>' : !frs.steam ? '<p>Steam на этом компьютере не найден.</p>'
      : `${live ? '' : `<p>Steam закрыт или не ответил, поэтому не видно, кто в сети.</p><div class="row">${btn('frapp', 'Открыть друзей в Steam', 'steam', 'pri', l.length ? '' : 'data-first')}${btn('frload', 'Обновить')}</div>`}
      ${live && !on.length ? '<p class="dim">Сейчас никого нет в сети.</p>' : ''}<div class="frl">${(live ? on : []).map(row).join('')}</div>${off.length ? `${live ? `<h2>Не в сети</h2>` : ''}<div class="frl">${off.slice(0, frAll ? 1000 : 12).map((f, i) => row(f, live && on.length ? 1 : i)).join('')}</div>${off.length > 12 && !frAll ? `<div>${btn('frall', `Показать всех: ${off.length}`)}</div>` : ''}` : ''}`}</section>
    <div class="col"><section class="card col"><h2>Другие сервисы</h2><p class="dim">Epic Games и другие программы не отдают список друзей. Его можно открыть у них или вписать друзей сюда самим.</p>${frs && frs.apps.length ? `<div class="row">${frs.apps.map((a) => btn('frapp', a.name, a.id)).join('')}</div>` : ''}
    ${mine.length ? `<div class="frl one">${mine.map((f, i) => `<button class="fr" data-act="frmine" data-v="${i}">${fPic({ name: f.n, state: null })}<span class="cut2"><b class="cut" data-nt>${esc(f.n)}</b><em class="cut">${esc(FAPP[f.p] || '')}</em></span></button>`).join('')}</div>` : ''}<div>${btn('go', 'Добавить друга', 'fradd', '', frs && !frs.list.length ? 'data-first' : '')}</div></section>
    <section class="card col">${sw('frNote', 'Сообщать, когда друг начал играть', 'Угу скажет об этом в меню JoyDock')}</section></div></div></div>${foot(HF)}`;
  },
  fradd: () => `<div class="page">${head('Добавить друга')}<section class="card col"><h2>Имя</h2><input class="field" type="text" maxlength="40" placeholder="Имя или ник" aria-label="Имя или ник" value="${esc(frN)}" data-frn data-enter="frsave" data-first><h2>Где он играет</h2>${pills('frp', frP, Object.entries(FAPP))}<div>${btn('frsave', 'Добавить', '', 'pri')}</div></section></div>${foot([['a', 'Выбрать'], ['b', 'Назад']])}`
});
let frN = '', frP = 'epic';
Object.assign(Load, { friends: () => loadFr(), fradd: () => { frN = ''; } });
Object.assign(Act, {
  frload: () => loadFr(), frall: () => { frAll = true; draw(); }, frapp: (v) => run('friend_open', { which: v, id: '' }), frp: (v) => { frP = v; draw(); },
  frsave: async () => { const n = (($('[data-frn]') || {}).value || frN).trim(); if (!n) return toast('Впишите имя'); if (ikb) closeKb(); await save({ friendsX: [...(S.friendsX || []), { n, p: frP }].slice(-100) }); frN = ''; back(); },
  frmine: (i) => { const f = (S.friendsX || [])[+i]; if (f) ask(f.n, [...(frs && frs.apps.some((a) => a.id === f.p) ? [['go', `Открыть ${FAPP[f.p]}`]] : []), ['rm', 'Убрать'], ['', 'Отмена']], async (v) => { if (v === 'go') run('friend_open', { which: f.p, id: '' }); else if (v === 'rm') { await save({ friendsX: S.friendsX.filter((_, k) => k !== +i) }); draw(); } }); },
  fropen: (id) => {
    const f = frs.list.find((x) => x.id === id); if (!f) return; const g = fGame(f), fav = (S.frFav || {})[id];
    ask(f.name, [['chat', 'Написать'], ...(g ? [['play', `Играть в ${g.name}`]] : []), ['page', 'Профиль в Steam'], ['fav', fav ? 'Не закреплять' : 'Закрепить сверху'], ['', 'Отмена']], async (v) => { if (v === 'play') Act.play(g.id); else if (v === 'fav') { await save({ frFav: { [id]: fav ? 0 : 1 } }); draw(); } else if (v) run('friend_open', { which: v, id }); });
  }
});
addEventListener('input', (e) => { if (e.target.hasAttribute && e.target.hasAttribute('data-frn')) frN = e.target.value; });
WID.fr = ['Друзья', 'Кто сейчас в сети и во что играет', 'ppl', 'ml'];
WR.fr = (z) => {
  const l = fSort().filter((f) => fRank(f) < 3); if (!frs || !frs.live) return wbtn('tab', 'friends', `${wt('Друзья')}<span class="wq">${frs ? 'Запустите Steam, чтобы видеть друзей' : 'Загружаю…'}</span>`);
  if (!l.length) return wbtn('tab', 'friends', `${wt('Друзья')}<span class="wq">Сейчас никого нет в сети.</span>`);
  return wbtn('tab', 'friends', `${wt('Друзья в сети', l.length)}<span class="wl">${l.slice(0, z === 'l' ? 4 : 1).map((f) => `<span class="wa">${fPic(f)}<span class="cut2"><b class="cut" data-nt>${esc(f.name)}</b><em class="cut">${esc(fText(f))}</em></span></span>`).join('')}</span>`);
};
if (!OV) setInterval(() => { const tab = screen === 'friends' && focused, wid = screen === 'home' && focused && wList().some((w) => w[0] === 'fr'); if ((tab || wid || S.frNote) && !ikb && Date.now() - frAt > (tab ? 20000 : 60000)) loadFr(true); }, 5000);
if (!OV) setTimeout(() => { if (S && (wList().some((w) => w[0] === 'fr') || S.frNote)) loadFr(true); }, 2500);
