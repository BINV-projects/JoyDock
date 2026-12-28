/* Экраны JoyDock */
let S = {}, screen = 'home', stack = [], games = [], apps = null, wins = [], devs = { pads: [], bluetooth: [] }, dockOpen = false, src = 'all', q = '', modal = null, resting = null, ikb = null, mix = null, wp = null, focused = true, test = false;
const mem = {};
const BODY = 'M190 90C150 84 118 100 104 140L62 300C50 352 72 392 108 392C140 392 160 366 184 334C196 318 212 310 232 310L408 310C428 310 444 318 456 334C480 366 500 392 532 392C568 392 590 352 578 300L536 140C522 100 490 84 450 90C430 94 420 100 400 100L240 100C220 100 210 94 190 90Z';
const svg = (d, s = 24) => `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${d}"/></svg>`;
const btn = (act, label, v = '', cls = '', extra = '') => `<button class="btn ${cls}" data-act="${act}" data-v="${esc(v)}" ${extra}>${esc(label)}</button>`;
const pills = (act, cur, list) => `<div class="row">${list.map(([v, l]) => btn(act, l, v, String(v) === String(cur) ? 'on' : '', `aria-pressed="${String(v) === String(cur)}"`)).join('')}</div>`;
const sw = (key, label, sub = '') => `<button class="sw" role="switch" aria-checked="${!!val(key)}" data-act="flip" data-v="${key}"><span><b>${label}</b>${sub ? `<span class="dim">${sub}</span>` : ''}</span><i></i></button>`;
const slider = (key, label, min = 0, max = 100) => `<label class="sl"><span>${label}</span><span class="dim num" data-l="${key}">${val(key)}%</span><input type="range" min="${min}" max="${max}" value="${val(key)}" data-set="${key}" style="--p:${(val(key) - min) / (max - min) * 100}%"></label>`;
const val = (k) => k.split('.').reduce((o, p) => (o || {})[p], S);
const letters = (n) => (n.match(/[\p{L}\d]+/gu) || ['?']).slice(0, 2).map((w) => w[0]).join('').toUpperCase();
const head = (t, right = '') => `<div class="row between"><div class="row"><button class="btn back" data-act="back" aria-label="Назад">${svg(I.back, 20)}</button><h1>${t}</h1></div>${right}</div>`;
const hints = (l) => `<div class="hints">${l.map(([k, t]) => `<span><b>${k}</b>${t}</span>`).join('')}</div>`;
const AB = [['A', 'Выбрать'], ['B', 'Назад']];

function toast(t) { $('#toast').textContent = t; clearTimeout(toast.t); toast.t = setTimeout(() => ($('#toast').textContent = ''), 4000); }
async function run(cmd, args) { try { return await call(cmd, args); } catch (e) { toast(String(e)); throw e; } }
let saveT = {};
function save(patch, later) {
  const put = (o, p) => { for (const k in p) if (p[k] && typeof p[k] === 'object' && !Array.isArray(p[k])) put(o[k] = o[k] || {}, p[k]); else o[k] = p[k]; }; put(S, patch);
  const send = () => run('set_settings', { patch }).catch(() => {});
  if (later) { const k = Object.keys(patch)[0]; clearTimeout(saveT[k]); saveT[k] = setTimeout(send, 250); } else return send();
}
const nest = (key, v) => key.split('.').reduceRight((o, k) => ({ [k]: o }), v);

// ---------- «Док» ----------
function devList() {
  const l = devs.pads.filter((p) => p.wireless).map((p) => ({ ...p, icon: I.pad })).concat(devs.bluetooth.map((d) => ({ ...d, icon: d.audio ? I.ear : I.dev, wireless: true })));
  return l.map((d) => ({ ...d, low: d.percent != null && d.percent <= 15 && !d.charging }));
}
const clock = () => nowT().toLocaleTimeString(LOC, { hour: '2-digit', minute: '2-digit' });
async function loadDevs() { try { devs = await call('devices'); drawDock(); padsChanged(); if (screen === 'controller') drawPadInfo(); } catch (e) {} }

// ---------- экраны ----------
const ago = (t) => { const d = (Date.now() / 1000 - t) / 3600; return d < 1 ? 'Только что' : d < 24 ? Math.floor(d) + ' ч назад' : d < 48 ? 'Вчера' : new Date(t * 1000).toLocaleDateString(LOC, { day: 'numeric', month: 'long' }); };
const SRC = { steam: 'Steam', epic: 'Epic Games', gog: 'GOG' };
const Screens = {
  video() {
    const t = (v, n, d, c) => `<button class="card tile" data-act="video" data-v="${v}"><span class="ti" style="background:${c};color:#fff">${svg('M8 5l11 7-11 7z')}</span><span><b>${n}</b><span class="dim">${d}</span></span></button>`;
    return `<div class="page">${head('Видео')}<div class="three">${t('youtube', 'YouTube', 'Во весь экран', '#b91c1c')}${t('twitch', 'Twitch', 'Во весь экран', '#7e22ce')}${t('both', 'YouTube и Twitch', 'Рядом на одном экране', '#1e293b')}</div>
    <div class="card col"><h2>Как управлять</h2><p class="dim">Левый стик ведёт курсор, правый прокручивает, A нажимает, B возвращает на прошлую страницу, X открывает клавиатуру. Центральная кнопка или «Вид» + «Меню» вернут в JoyDock.</p><div>${btn('video', 'Закрыть видеосайты', 'close')}</div></div></div>${hints(AB)}`;
  },
  mixer() {
    if (!mix) return `<div class="page">${head('Звук')}<p class="dim">Загружаю…</p></div>${hints(AB)}`;
    const vs = (id, v) => `<input type="range" min="0" max="100" value="${v}" data-vol="${esc(id)}" aria-label="Громкость" style="--p:${v}%">`;
    return `<div class="page">${head('Звук')}<div class="two"><section class="card col"><h2>Программы</h2>${mix.apps.map((a) => `<div class="mi"><span class="ai" ${a.path ? `data-icon="${esc(a.path)}" data-file="1"` : ''}>${esc(letters(a.id === 'system' ? 'Windows' : a.id))}</span><span class="row between"><b>${a.id === 'system' ? 'Звуки Windows' : esc(a.id)}</b><span class="dim num" data-l="v:${esc(a.id)}">${a.muted ? 'Без звука' : a.volume + '%'}</span></span>${btn('mute', a.muted ? 'Включить' : 'Заглушить', a.id)}${vs(a.id, a.volume)}</div>`).join('') || '<p class="dim">Сейчас ни одна программа не использует звук.</p>'}</section>
    <div class="col"><section class="card col"><h2>Общая громкость</h2>${mix.master ? `<div class="big num" data-l="v:master">${mix.master.muted ? 'Без звука' : mix.master.volume + '%'}</div>${vs('master', mix.master.volume)}<div>${btn('mute', mix.master.muted ? 'Включить звук' : 'Выключить звук', 'master')}</div>` : '<p class="dim">Устройство вывода не найдено.</p>'}</section>
    <section class="card col"><h2>Куда выводить звук</h2><div class="col" style="gap:.5rem">${mix.outs.map((o) => btn('out', o.name, o.id, o.on ? 'on' : '')).join('')}</div></section>
    ${mix.mic ? `<section class="card col"><div class="row between"><h2>Микрофон</h2><span class="dim num" data-l="v:mic">${mix.mic.muted ? 'Выключен' : mix.mic.volume + '%'}</span></div>${vs('mic', mix.mic.volume)}<div>${btn('mute', mix.mic.muted ? 'Включить микрофон' : 'Выключить микрофон', 'mic')}</div></section>` : ''}</div></div></div>${hints([['◀ ▶', 'Громкость'], ...AB])}`;
  },
  settings() {
    const t = (v, i, n, d) => `<button class="card tile" data-act="go" data-v="${v}"><span class="ti">${svg(I[i], 28)}</span><span><b>${n}</b><span class="dim">${d}</span></span></button>`;
    return `<div class="page tabp">${bar()}<div class="three">${t('controller', 'pad', 'Контроллер', 'Проверка, гироскоп, вибрация')}${t('control', 'cursor', 'Управление ПК', 'Курсор и назначение кнопок')}${t('kbtest', 'kb', 'Клавиатура', 'Попробовать печатать')}${t('mixer', 'snd', 'Звук', 'Программы, устройства, микрофон')}${t('themes', 'img', 'Темы и обои', 'Цвета, картинки, Wallpaper Engine')}${t('weather', 'part', 'Погода и время', 'Страна, город, часовой пояс')}${t('cap', 'rec', 'Оверлей и съёмка', 'Скриншоты, видео, кнопки')}${t('hud', 'clock', 'Часы поверх игры', 'Угол, размер, яркость')}${t('startup', 'pow', 'Запуск и режим покоя', 'Заставка и спокойная музыка')}${t('ai', 'chat', 'Помощник', 'Советы по играм, геймпаду и JoyDock')}<button class="card tile" data-act="go" data-v="lang"><span class="ti">${svg(I.globe, 28)}</span><span><b>Язык</b><span class="dim" data-nt>${LANGS.find((l) => l[0] === LANG)[1]}</span></span></button>${gifts.length ? t('gift', 'heart', 'Поддержать JoyDock', 'Донат добровольный: все функции работают и без него.') : ''}</div>
    <div class="two"><section class="card"><h2>Система</h2>${sw('autostart', 'Запускать вместе с Windows', 'JoyDock откроется сразу после входа')}${sw('light', 'Освобождать память во время игры', 'Интерфейс закрывается, остаётся только управление')}${sw('returnAfterGame', 'Возвращаться после игры', 'JoyDock откроется, когда игра закроется')}${sw('uiVibration', 'Отклик вибрацией', 'Короткий толчок при запуске игры')}</section>
    <div class="col"><section class="card"><h2>Магазины</h2>${sw('stores.steam', 'Steam')}${sw('stores.epic', 'Epic Games')}${sw('stores.gog', 'GOG')}</section><section class="card col"><h2>Параметры Windows</h2><div class="row">${[['network', 'Сеть'], ['bluetooth', 'Bluetooth'], ['display', 'Экран'], ['windowsupdate', 'Обновления']].map(([v, l]) => btn('mset', l, v)).join('')}</div></section></div></div>
    <section class="card col"><div class="row between"><h2>Обновления</h2><span class="dim" id="upd">${updText()}</span></div>${upd.notes ? `<p class="dim" style="white-space:pre-line">${esc(upd.notes)}</p>` : ''}<div class="row">${upd.status === 'ready' ? btn('updinst', 'Установить ' + upd.version, '', 'pri') : btn('updcheck', 'Проверить сейчас')}${btn('updrepo', 'Сервер обновлений')}</div>${sw('autoUpdate', 'Загружать обновления автоматически', 'Не во время игры. Установка начнётся только по вашей кнопке')}</section>
    <div class="row between"><span class="dim">JoyDock 0.4.0</span><span class="row">${btn('tour', 'Пройти обучение ещё раз')}${btn('power', 'Выход и питание')}</span></div></div>${hints(AB)}`;
  },
  updrepo: () => `<div class="page">${head('Сервер обновлений')}<div class="card col"><p class="dim">Адрес папки на вашем сайте, где лежат latest.json и JoyDock-Setup.exe. Нужен https. Без адреса обновлять можно вручную: новый установщик ставится поверх старого.</p><input class="field" type="text" data-first data-repo placeholder="example.com/joydock" aria-label="Адрес сервера обновлений" value="${esc(S.updateUrl)}" style="min-height:3.6rem;font-size:1.3rem"><div>${btn('updsave', 'Сохранить и проверить', '', 'pri')}</div></div></div>${hints(AB)}`,
  controller() {
    return `<div class="page">${head('Контроллер', btn('test', test ? 'Идёт проверка: держите B, чтобы выйти' : 'Начать проверку кнопок', '', test ? 'on' : ''))}<div id="pi"></div>
    <div class="two"><section class="card col"><h2>Кнопки и стики</h2><div class="padv" id="pv"></div><div class="row" style="justify-content:space-around">${['l', 'r'].map((n) => `<div style="text-align:center"><span class="dim">${n === 'l' ? 'Левый' : 'Правый'} стик</span><div class="stick"><u></u><i id="s${n}"></i></div><span class="dim num" id="t${n}">0.00  0.00</span></div>`).join('')}</div>${slider('deadzone', 'Мёртвая зона', 0, 40)}</section>
    <div class="col"><section class="card col"><div class="row between"><h2>Гироскоп</h2><span class="row">${btn('center', 'Выровнять')}${btn('calib', 'Калибровать')}</span></div><div class="row"><div class="gy"><svg viewBox="0 0 640 410" id="gm"><path d="${BODY}" fill="#1e3a5f" stroke="#60a5fa" stroke-width="6"/><circle cx="190" cy="165" r="34" fill="#60a5fa"/><circle cx="390" cy="245" r="34" fill="#60a5fa"/></svg></div><div class="col num" id="gn" style="flex:0 0 9rem"></div></div><p class="dim" id="gt"></p>${sw('gyroMouse', 'Точный курсор гироскопом', 'На рабочем столе, пока зажата кнопка точного режима')}${sw('gyroGames', 'Прицеливание гироскопом в играх', 'Двигает мышь, пока зажат левый курок. Игра должна понимать мышь вместе с геймпадом')}${sw('gyroInvert', 'Инвертировать наклон')}${slider('gyroSens', 'Чувствительность', 10, 300)}</section>
    <section class="card col"><h2>Вибрация</h2>${slider('vibLow', 'Сильный мотор')}${slider('vibHigh', 'Слабый мотор')}<div class="row">${[['150,1,1', 'Короткая'], ['350,1,.3', 'Удар'], ['500,0,1', 'Лёгкая'], ['1500,1,1', 'Длинная']].map(([v, l]) => btn('buzz', l, v)).join('')}</div></section></div></div></div>${hints(AB)}`;
  },
  control() {
    return `<div class="page">${head('Управление ПК')}<div class="two"><section class="card"><h2 style="margin-bottom:.6rem">Кнопки на рабочем столе</h2><div class="maprow" style="border:0"><b>Левый стик</b><span class="dim">Курсор</span></div><div class="maprow"><b>Правый стик</b><span class="dim">Прокрутка</span></div>${MAPB.map(([i, n]) => `<button class="maprow" data-act="map" data-v="${i}"><b>${n}</b><span class="dim">${ACTS[S.map[i]] || ACTS.none}</span></button>`).join('')}</section>
    <div class="col"><section class="card col"><h2>Курсор и прокрутка</h2>${slider('cursor', 'Скорость курсора', 20, 250)}${slider('smooth', 'Сглаживание дрожания')}${slider('accel', 'Ускорение')}${slider('scroll', 'Скорость прокрутки', 20, 250)}<div>${btn('desktop', 'Попробовать на рабочем столе', '', 'pri')}</div></section>
    <section class="card col"><h2>Работает всегда</h2><p class="dim">Центральная кнопка геймпада или «Вид» + «Меню» вместе открывают JoyDock из любой программы.</p><p class="dim">В полноэкранных играх управление мышью само отключается. Нажмите оба стика, чтобы включить или выключить его вручную.</p><p class="dim">Окна, запущенные от имени администратора, Windows разрешает трогать только таким же программам. Для них запустите JoyDock от имени администратора.</p></section></div></div></div>${hints([['A', 'Изменить'], ['B', 'Назад']])}`;
  },
  kbtest: () => `<div class="page">${head('Клавиатура')}<input class="field" type="text" data-first placeholder="Нажмите A и начните печатать" aria-label="Проба клавиатуры" style="font-size:1.6rem;min-height:4.2rem"><p class="dim">В других программах клавиатуру открывает кнопка X. Она печатает туда, где стоит курсор.</p></div>${hints([['A', 'Печатать'], ['B', 'Назад']])}`,
  themes() {
    const we = S.wall === 'we';
    return `<div class="page">${head('Темы и обои')}<section class="card col"><h2>Основной цвет</h2><div class="row">${[['Синий', '#2563eb'], ['Бирюзовый', '#0f766e'], ['Зелёный', '#15803d'], ['Янтарный', '#b45309'], ['Красный', '#dc2626'], ['Розовый', '#be185d'], ['Фиолетовый', '#7c3aed'], ['Графит', '#52525b']].map(([n, c]) => `<button class="colr ${c === S.accent ? 'on' : ''}" style="background:${c}" data-act="acc" data-v="${c}" aria-label="${n}" aria-pressed="${c === S.accent}"></button>`).join('')}</div></section>
    <div class="two"><section class="card col"><h2>Картинки</h2><div class="wallg">${Sound.walls.map((w) => `<button class="w ${S.wall === w.id ? 'on' : ''}" data-act="wall" data-v="${w.id}"><span class="th" style='background:${w.css}'></span><span>${w.name}</span></button>`).join('')}</div><div class="row">${btn('wallfile', 'Своя картинка или видео', '', S.wall === 'file' ? 'on' : '')}${S.wall === 'file' && S.wallKind === 'image' ? btn('deskwall', 'Поставить и на рабочий стол') : ''}</div>${S.wall === 'file' ? `<span class="dim">${esc(S.wallFile.split(/[\\/]/).pop())}</span>` : ''}</section>
    <section class="card col"><h2>Wallpaper Engine</h2>${!wp ? '<p class="dim">Ищу коллекцию…</p>' : !wp.exe && !wp.items.length ? '<p class="dim">Wallpaper Engine не найден. Установите его из Steam, и ваши обои появятся здесь.</p>' : `<p class="dim">Обои включатся на рабочем столе. В JoyDock видеообои тоже будут живыми, а от сцен и веб-обоев останется превью.</p><div class="wallg">${wp.items.slice(0, 120).map((w, i) => `<button class="w ${we && S.wallProject === w.project ? 'on' : ''}" data-act="we" data-v="${i}"><span class="th">${w.preview ? `<img src="${esc(fileUrl(w.preview))}" alt="" loading="lazy">` : ''}</span><span>${esc(w.title)}</span></button>`).join('')}</div>`}</section></div></div>${hints([['A', 'Применить'], ['B', 'Назад']])}`;
  },
  startup() {
    const name = (p) => esc((p || '').split(/[\\/]/).pop());
    return `<div class="page">${head('Запуск и режим покоя')}<div class="two"><section class="card col"><h2>Заставка при запуске</h2><div class="prev" id="prev"></div>${pills('intro', S.intro, [['dock', 'Стыковка'], ['wave', 'Волна'], ['line', 'Контур'], ...(S.introFile ? [['file', 'Своя']] : [])])}<div class="row">${btn('introplay', 'Проиграть', '', 'pri')}${btn('introfile', 'Выбрать свой файл')}<span class="dim">${name(S.introFile) || 'MP4, WebM или GIF'}</span></div><div>${sw('introOn', 'Показывать заставку', 'После неё JoyDock ждёт нажатия RT')}${sw('introSound', 'Звук заставки')}</div></section>
    <section class="card col"><h2>Режим покоя</h2><p class="dim">Когда к компьютеру никто не прикасается, появляются часы и тихо включается спокойная музыка. Любая кнопка возвращает обратно.</p>${sw('restOn', 'Включать режим покоя', 'Когда открыт JoyDock')}<b>Включать через</b>${pills('delay', S.restDelay, [5, 10, 15, 30].map((d) => [d, d + ' мин']))}<b>Музыка</b>${pills('kind', S.restKind, [['deep', 'Глубина'], ['dawn', 'Рассвет'], ['rain', 'Дождь'], ...(S.restFile ? [['file', 'Свой трек']] : [])])}<div class="row">${btn('restfile', 'Выбрать свой трек')}<span class="dim">${name(S.restFile)}</span></div>${slider('restVol', 'Громкость')}<div>${sw('restMusic', 'Музыка', 'Без неё останутся только часы')}${sw('restBusy', 'Не включать, пока играет звук', 'Например, во время музыки или фильма')}</div>${btn('restnow', 'Показать сейчас', '', 'pri')}</section></div></div>${hints(AB)}`;
  }
};
let upd = { status: 'idle' };
const updText = () => ({ off: 'Сервер не указан', idle: '', checking: 'Проверяю…', loading: `Загружаю ${upd.version}: ${upd.percent}%`, latest: 'Установлена последняя версия', ready: `Версия ${upd.version} готова к установке`, error: upd.error })[upd.status] || '';
const MAPB = [[0, 'A / ✕'], [1, 'B / ○'], [2, 'X / □'], [3, 'Y / △'], [4, 'LB / L1'], [5, 'RB / R1'], [6, 'LT / L2'], [7, 'RT / R2'], [8, 'Вид / Share'], [9, 'Меню / Options'], [10, 'Нажатие левого стика'], [11, 'Нажатие правого стика'], [12, 'Вверх'], [13, 'Вниз'], [14, 'Влево'], [15, 'Вправо']];
const ACTS = { none: 'Без действия', left: 'Левый клик', right: 'Правый клик', middle: 'Клик колёсиком', precise: 'Точный курсор (держать)', keyboard: 'Экранная клавиатура', joydock: 'Открыть JoyDock', enter: 'Enter', esc: 'Esc', back: 'Назад', space: 'Пробел', tab: 'Tab', backspace: 'Стереть', up: 'Стрелка вверх', down: 'Стрелка вниз', arrowleft: 'Стрелка влево', arrowright: 'Стрелка вправо', start: 'Меню «Пуск»', taskview: 'Все окна', desktop: 'Свернуть всё', nextwin: 'Следующее окно', prevwin: 'Прошлое окно', closewin: 'Закрыть окно', nexttab: 'Следующая вкладка', prevtab: 'Прошлая вкладка', newtab: 'Новая вкладка', fullscreen: 'Во весь экран', copy: 'Копировать', paste: 'Вставить', playpause: 'Пауза и воспроизведение', volup: 'Громче', voldown: 'Тише', mute: 'Без звука' };

// ---------- отрисовка ----------
const keyOf = (e) => e && (e.dataset.act ? e.dataset.act + '|' + e.dataset.v : e.dataset.set || e.dataset.vol || (e.hasAttribute('data-q') ? 'q' : null));
const byKey = (k) => k && $$('button,input', $('#view')).find((e) => keyOf(e) === k);
function draw(keep = true) {
  const v = $('#view'), top = v.scrollTop, k = keep ? (Nav.moved || !String(keyOf(Nav.cur)).startsWith('back') ? keyOf(Nav.cur) : null) : mem[screen];
  document.body.classList.toggle('hdr', isTab(screen) || screen === 'ov');
  v.innerHTML = Screens[screen](); v.scrollTop = keep ? top : 0;
  if (!modal && !ikb) Nav.focus(byKey(k) || $('[data-first]', v) || $('.tl2,.app,.tile,.sw,.card button,.card input', v) || $('button', v), !keep && !!byKey(k));
  icons(); if (screen === 'controller') { drawPad(); drawPadInfo(); } if (screen === 'startup') preview(false);
}
Object.assign(Screens, New);
function go(to, push = true, left = !push) {
  if (!Screens[to]) return; mem[screen] = keyOf(Nav.cur); if (ikb) closeKb(); if (push) stack.push(screen); if (screen === 'controller') { test = false; call('pad_test', { on: false }); }
  dockOpen = false; drawDock(); Nav.moved = false; screen = to; Nav.fast = true; draw(false); Nav.fast = false; const p = $('.page'); p.classList.add('enter'); if (left) p.classList.add('bk'); setTimeout(() => p.classList.remove('enter', 'bk'), 700); (Load[to] || LoadNew[to] || (() => {}))();
}
function back() { if (OV && screen === 'browser' && web.open) call('web_do', { what: 'close' }); if (OV && screen === 'ov' && !dockOpen) return call('overlay_close'); if (dockOpen) { dockOpen = false; drawDock(); return Nav.focus(byKey(Nav.was) || $('[data-first]') || $('#view button')); } if (stack.length) go(stack.pop(), false); else if (OV) go('ov', false); else if (screen !== 'home') goTab('home'); else call('to_desktop'); }
const Load = {
  home: async () => { const l = await run('games'); l.loaded = true; const first = !games.loaded, same = !first && JSON.stringify(l) === JSON.stringify(games); games = l; if (first) delete mem.home; if ((screen === 'home' || screen === 'games') && !same && !modal) draw(!first); checkAch(); },
  apps: async () => { call('windows').then((w) => { wins = w; if (screen === 'apps') draw(); }); { const a = await run('apps'); if (apps && a.length === apps.length) return; a.sort((x, y) => x.name.localeCompare(y.name, LANG)); apps = a; if (screen === 'apps') draw(); } },
  mixer: async () => { const m = await run('mixer'); if (screen === 'mixer' && Date.now() > (Load.hold || 0) && JSON.stringify(m) !== JSON.stringify(mix)) { mix = m; draw(); } },
  controller: () => { call('pad_test', { on: true }); ang = [0, 0]; loadDevs(); },
  themes: async () => { if (!wp) { wp = await run('wallpapers'); if (screen === 'themes') draw(); } }
};
const iconCache = {}, io = new IntersectionObserver((l) => l.forEach((x) => { if (x.isIntersecting) { io.unobserve(x.target); icon1(x.target); } }), { rootMargin: '300px' });
async function icon1(e) {
  const id = e.dataset.icon, k = id + e.dataset.size; if (!(k in iconCache)) iconCache[k] = call('icon', { id, file: !!e.dataset.file, size: +(e.dataset.size || 64) }).catch(() => null);
  const u = await iconCache[k]; if (u) e.innerHTML = `<img src="${u}" alt="" class="ico">`;
}
const icons = () => $$('[data-icon]').forEach((e) => io.observe(e));

function wall() {
  document.documentElement.style.setProperty('--acc', S.accent); const w = $('#wall'), b = Sound.walls.find((x) => x.id === S.wall); w.innerHTML = ''; if (OV) return; const n = S.wall === 'night'; document.body.classList.toggle('amb', n); w.style.background = b && !n ? b.css : '';
  if (!b && S.wallFile) { const e = document.createElement(S.wallKind === 'video' ? 'video' : 'img'); if (S.wallKind === 'video') { e.muted = e.loop = e.autoplay = true; } else e.alt = ''; e.src = fileUrl(S.wallFile); w.append(e); }
}
async function pick(name, extensions) { try { return await T.dialog.open({ multiple: false, filters: [{ name, extensions }] }); } catch (e) { toast(String(e)); return null; } }

// ---------- окна поверх ----------
function ask(title, list, cb) { modal = { prev: keyOf(Nav.cur), cb }; $('#over').innerHTML = `<div class="modal" role="dialog" aria-label="${esc(title)}"><div class="card"><h2>${esc(title)}</h2>${list.map(([v, l, on]) => btn('pick', l, v, on ? 'on' : '')).join('')}</div></div>`; Nav.focus($('.modal .on') || $('.modal .btn')); }
function closeModal() { if (!modal) return; $$('#over video').forEach((v) => { v.pause(); v.removeAttribute('src'); v.load(); }); const p = modal.prev; modal = null; $('#over').innerHTML = ''; Nav.focus(byKey(p) || $('#view button')); }
window.openKb = (input) => {
  if (ikb) return; input.focus();
  const ed = (f) => { let [a, b] = [input.selectionStart, input.selectionEnd]; const r = f(input.value, a, b); input.value = r[0]; input.setSelectionRange(r[1], r[1]); input.dispatchEvent(new Event('input', { bubbles: true })); };
  $('#ikb').innerHTML = '<div style="height:24rem"></div>';
  ikb = new Keyboard($('#ikb').firstChild, { text: (t) => ed((v, a, b) => [v.slice(0, a) + t + v.slice(b), a + t.length]), close: closeKb,
    key: (k) => k === 'enter' ? enterKb() : ed((v, a, b) => k === 'backspace' ? (a === b ? [v.slice(0, Math.max(0, a - 1)) + v.slice(b), Math.max(0, a - 1)] : [v.slice(0, a) + v.slice(b), a]) : [v, Math.max(0, a + (k === 'arrowleft' ? -1 : 1))]) });
};
function enterKb() { const i = $('[data-enter]'); closeKb(); if (i) Act[i.dataset.enter]('', i); }
function closeKb() { ikb = null; $('#ikb').innerHTML = ''; Nav.focus(screen === 'search' && q ? $('.res .tl2') || $('[data-act=web]') : (q && $('.qres button')) || $('#view input[type=text]')); }

const bootHtml = (v) => v === 'wave' ? `<div class="boot"><div class="bars">${Array.from({ length: 24 }, (_, i) => `<i style="height:${Math.round(18 + Math.sin((i + 1) / 25 * Math.PI) * 62 + i % 3 * 7)}%;background:linear-gradient(${['#2563eb', '#1d4ed8', '#60a5fa'][i % 3]},transparent);animation-delay:${(Math.abs(i - 11.5) * .045).toFixed(2)}s"></i>`).join('')}</div><div class="up" style="font-size:9cqw;font-weight:800;top:-16cqh">JoyDock</div></div>`
  : v === 'line' ? `<div class="boot"><svg viewBox="0 0 640 410" style="width:34cqw" fill="none"><path pathLength="1" d="${BODY}" stroke="#fafafa" stroke-width="9"/></svg><div class="up">JoyDock</div></div>`
  : '<div class="boot"><div class="glow"></div><div class="fl"></div><div class="rs"><i></i><i></i></div><div class="wd">JoyDock</div></div>';
/** Возвращает длительность через обещание: своё видео длится сколько длится, встроенная заставка 3,4 с */
function playIntro(el, sound) {
  if (S.intro === 'file' && S.introFile) {
    if (/\.gif$/i.test(S.introFile)) { el.innerHTML = `<img src="${esc(fileUrl(S.introFile))}" alt="">`; return new Promise((r) => setTimeout(r, 4500)); }
    el.innerHTML = ''; const v = document.createElement('video'); v.src = fileUrl(S.introFile); v.muted = !sound; el.append(v); return new Promise((r) => { v.onended = v.onerror = r; v.play().catch(r); setTimeout(r, 30000); });
  }
  el.innerHTML = bootHtml(S.intro); if (sound) Sound.chime(S.intro); return new Promise((r) => setTimeout(r, 3400));
}
function preview(play) { const p = $('#prev'); if (p) { if (play || S.intro !== 'file') playIntro(p, play && S.introSound); else { const g = /\.gif$/i.test(S.introFile); p.innerHTML = g ? `<img src="${esc(fileUrl(S.introFile))}" alt="">` : `<video src="${esc(fileUrl(S.introFile))}" muted preload="metadata"></video>`; } } }
let booting = null;
/** Заставка: любая кнопка пропускает анимацию, затем RT открывает JoyDock */
async function boot() {
  const b = document.createElement('div'); b.id = 'boot'; document.body.append(b);
  await Promise.race([playIntro(b, S.introSound), new Promise((r) => (booting = () => r()))]);
  const v = $('video', b); if (v) { if (v.readyState < 2) b.innerHTML = bootHtml('dock'); else v.pause(); }
  const g = document.createElement('div'); g.className = 'go'; g.innerHTML = `<span>Нажмите на <b>${Tour.names().rt}</b><span class="cm">, чтобы продолжить</span></span>`; b.append(g);
  await new Promise((r) => (booting = (i) => { if (i === undefined || i === 7 || i === 9) r(); }));
  booting = null; b.classList.add('out'); setTimeout(() => b.remove(), 600); if (!S.tourDone) Tour.start(); else { const p = $('.page'); p.classList.add('enter'); setTimeout(() => p.classList.remove('enter'), 700); }
}

function rest() {
  if (resting) return; const C = { deep: ['#10275c', '#173a85', '#0c1d45'], dawn: ['#5b2c3f', '#8a4a3c', '#3a2146'], rain: ['#1c3a40', '#2a5159', '#122a30'] }[S.restKind] || ['#10275c', '#173a85', '#0c1d45'];
  const d = document.createElement('div'); d.id = 'rest'; d.innerHTML = `${C.map((c, i) => `<div class="h h${i + 1}" style="background:${c}"></div>`).join('')}<div class="t num" data-clock>${clock()}</div><div class="dt">${new Date().toLocaleDateString(LOC, { weekday: 'long', day: 'numeric', month: 'long' })}</div>`; document.body.append(d);
  resting = { at: Date.now(), d };
  if (S.restMusic) {
    if (S.restKind === 'file' && S.restFile) { const a = new Audio(fileUrl(S.restFile)); a.loop = true; a.volume = 0; a.play().catch(() => {}); const t = setInterval(() => { a.volume = Math.min(S.restVol / 100, a.volume + .02); if (a.volume >= S.restVol / 100) clearInterval(t); }, 150); resting.stop = () => { clearInterval(t); a.pause(); a.src = ''; }; }
    else { const s = Sound.ambient(S.restKind, S.restVol / 100); if (s) resting.stop = () => s.stop(); }
  }
}
function wake() { if (!resting) return false; if (Date.now() - resting.at < 700) return true; if (resting.stop) resting.stop(); resting.d.remove(); resting = null; return true; }

// ---------- экран контроллера ----------
let ang = [0, 0], gLast = 0, holdB = 0;
const curPad = () => devs.pads.find((p) => p.active) || devs.pads.find((p) => !p.unknown);
function drawPad() {
  const L = (curPad() || {}).layout || 'xbox', ps = L === 'ps', nin = L === 'nin', face = ps ? ['✕', '○', '□', '△'] : nin ? ['B', 'A', 'Y', 'X'] : ['A', 'B', 'X', 'Y'], sh = ps ? ['L1', 'R1', 'L2', 'R2'] : nin ? ['L', 'R', 'ZL', 'ZR'] : ['LB', 'RB', 'LT', 'RT'], LS = ps ? [250, 245] : [190, 165], D = ps ? [190, 165] : [250, 245], C = '50%', s = '.4rem';
  const l = [[0, face[0], 450, 199, 34, 34, C], [1, face[1], 484, 165, 34, 34, C], [2, face[2], 416, 165, 34, 34, C], [3, face[3], 450, 131, 34, 34, C], [4, sh[0], 193, 70, 110, 24, '.6rem'], [5, sh[1], 447, 70, 110, 24, '.6rem'], [6, sh[2], 193, 34, 88, 34, '.8rem .8rem .3rem .3rem'], [7, sh[3], 447, 34, 88, 34, '.8rem .8rem .3rem .3rem'], [8, '', 284, 165, 22, 22, C], [9, '', 356, 165, 22, 22, C], [10, 'L', ...LS, 62, 62, C], [11, 'R', 390, 245, 62, 62, C], [12, '', D[0], D[1] - 24, 24, 26, s], [13, '', D[0], D[1] + 24, 24, 26, s], [14, '', D[0] - 24, D[1], 26, 24, s], [15, '', D[0] + 24, D[1], 26, 24, s], [16, '', 320, 138, 34, 34, C]];
  $('#pv').innerHTML = `<svg viewBox="0 0 640 410" fill="none" aria-hidden="true"><path d="${BODY}" fill="#18181b" stroke="#52525b" stroke-width="2"/></svg>` + l.map(([i, t, x, y, w, h, r]) => `<span class="pb" data-b="${i}" style="left:${x / 6.4}%;top:${y / 4.1}%;width:${w / 6.4}%;height:${h / 4.1}%;border-radius:${r}">${t}</span>`).join('');
  dz(); padFrame(Nav.state || { b: [], a: [0, 0, 0, 0], g: [0, 0, 0] });
}
const dz = () => $$('.stick u').forEach((u) => (u.style.inset = 50 - S.deadzone / 2 + '%'));
function drawPadInfo() {
  const e = $('#pi'); if (!e) return; const p = curPad(), u = devs.pads.find((x) => x.unknown);
  e.innerHTML = `<div class="row"><span class="btn ${p ? 'on' : ''}">${p ? esc(p.name) : 'Геймпад не подключён'}</span>${p ? `<span class="dim">${p.wireless ? 'Без провода' + (p.percent != null ? ', заряд ' + p.percent + '%' : '') : 'По проводу'}, гироскоп ${p.gyro ? 'есть' : 'не найден'}, вибрация ${p.rumble ? 'есть' : 'не найдена'}</span>` : '<span class="dim">Подключите его кабелем, приёмником или через Bluetooth.</span>'}${u ? btn('wizard', 'Настроить «' + u.name + '»', u.guid, 'pri') : ''}</div>`;
  $('#gt').textContent = p && !p.gyro ? 'У этого геймпада нет гироскопа, или в таком подключении он его не передаёт.' : 'Для калибровки положите геймпад на стол и не трогайте его полторы секунды.';
}
function padFrame(p) {
  if (screen !== 'controller' || !$('#pv')) return;
  $$('.pb').forEach((e) => e.classList.toggle('on', !!p.b[e.dataset.b]));
  [['l', 0], ['r', 2]].forEach(([n, i]) => { let [x, y] = [p.a[i], p.a[i + 1]]; if (Math.hypot(x, y) <= S.deadzone / 100) x = y = 0; $('#s' + n).style.cssText = `left:${50 + x * 44}%;top:${50 + y * 44}%`; $('#t' + n).textContent = x.toFixed(2) + '  ' + y.toFixed(2); });
}
setInterval(() => {
  const t = performance.now(), d = Math.min(.1, (t - gLast) / 1000); gLast = t; if (screen !== 'controller' || !$('#gm')) return;
  const g = (Nav.state && Nav.state.g) || [0, 0, 0], k = S.gyroSens / 100 * 57.3 * d; ang[0] = Math.max(-80, Math.min(80, ang[0] + g[0] * k * (S.gyroInvert ? -1 : 1))); ang[1] = Math.max(-80, Math.min(80, ang[1] - g[1] * k));
  $('#gm').style.transform = `rotateX(${ang[0]}deg) rotateY(${ang[1]}deg)`; $('#gn').innerHTML = `<span><span class="dim">Наклон</span><br><b style="font-size:1.6rem">${ang[0].toFixed(0)}°</b></span><span><span class="dim">Поворот</span><br><b style="font-size:1.6rem">${ang[1].toFixed(0)}°</b></span>`;
  if (test && Nav.state && Nav.state.b[1]) { holdB = holdB || t; if (t - holdB > 1000) { holdB = 0; test = false; draw(); } } else holdB = 0;
}, 33);

// мастер для геймпадов, которых нет в базе SDL
let wiz = null;
const WZ = [['a', 'нижнюю кнопку справа (A)'], ['b', 'правую кнопку (B)'], ['x', 'левую кнопку (X)'], ['y', 'верхнюю кнопку (Y)'], ['leftshoulder', 'левый верхний бампер'], ['rightshoulder', 'правый верхний бампер'], ['lefttrigger', 'левый курок'], ['righttrigger', 'правый курок'], ['back', 'кнопку «Вид» или Select'], ['start', 'кнопку «Меню» или Start'], ['leftstick', 'левый стик (вдавить)'], ['rightstick', 'правый стик (вдавить)'], ['dpup', 'крестовину вверх'], ['dpdown', 'крестовину вниз'], ['dpleft', 'крестовину влево'], ['dpright', 'крестовину вправо'], ['leftx', 'левый стик вправо', 1], ['lefty', 'левый стик вниз', 1], ['rightx', 'правый стик вправо', 1], ['righty', 'правый стик вниз', 1]];
function wizDraw() { const w = WZ[wiz.i]; $('#over').innerHTML = `<div class="modal" role="dialog" aria-label="Настройка геймпада"><div class="card"><h2>${w[2] ? 'Отклоните' : 'Нажмите'} ${w[1]}</h2><p class="dim">Шаг ${wiz.i + 1} из ${WZ.length}. Если такой кнопки нет, пропустите.</p>${btn('wizskip', 'Пропустить')}${btn('wizstop', 'Отменить')}</div></div>`; }
function wizRaw(r) {
  if (!wiz) return; if (!r) { wiz.free = true; return; } if (!wiz.free) return; const w = WZ[wiz.i]; if (w[2] && !/a\d/.test(r)) return;
  if (Object.values(wiz.m).includes(r)) return toast('Эта кнопка уже назначена'); wiz.free = false;
  wiz.m[w[0]] = r; wizNext();
}
function wizNext() {
  if (++wiz.i < WZ.length) return wizDraw(); const p = devs.pads.find((x) => x.guid === wiz.g); $('#over').innerHTML = '';
  const v = (k, r) => (WZ.find((w) => w[0] === k)[2] ? r.replace(/^([+-])(a\d+)$/, (_, s, a) => a + (s === '-' ? '~' : '')) : r);
  const m = [wiz.g, (p ? p.name : 'Gamepad').replace(/,/g, ' '), ...Object.entries(wiz.m).map(([k, r]) => k + ':' + v(k, r)), 'platform:Windows'].join(',') + ','; wiz = null; modal = null; call('add_mapping', { mapping: m }); toast('Геймпад настроен'); setTimeout(loadDevs, 1500);
}

// ---------- действия ----------
const Act = {
  go: (v) => go(v), back, dock: () => { if (dockOpen) return back(); Nav.was = keyOf(Nav.cur); dockOpen = true; drawDock(); Nav.focus($('#isl .pri') || $('#isl .dockbtn')); loadDevs(); }, src: (v) => { src = v; draw(); },
  open: (id, e) => run('open_app', { id, file: !!e.dataset.file }), win: (id) => call('focus_window', { id }), winx: async (id) => { await call('close_window', { id }); setTimeout(Load.apps, 700); },
  addapp: async () => { const f = await pick('Программы', ['exe', 'lnk', 'bat']); if (f && !S.extraApps.includes(f)) { await save({ extraApps: [...S.extraApps, f] }); draw(); } },
  video: (v) => run('open_video', { which: v }).then(() => v === 'close' && toast('Закрыто')), mset: (v) => run('windows_settings', { page: v }), desktop: () => call('to_desktop'), quit: () => call('quit'),
  power: () => ask('Питание', [['sleep', 'Спящий режим'], ['restart', 'Перезагрузить'], ['off', 'Выключить компьютер'], ['', 'Отмена', 1]], (v) => v && call('power', { what: v })), pick: (v) => { const cb = modal.cb; closeModal(); cb(v); },
  flip: (k) => { const v = !val(k); save(nest(k, v)); draw(); if (k.startsWith('stores')) Load.home(); },
  mute: async (id) => { const m = id === 'master' ? mix.master : id === 'mic' ? mix.mic : mix.apps.find((a) => a.id === id); m.muted = !m.muted; draw(); await run('set_volume', { target: id, muted: m.muted }); }, out: async (id) => { await run('set_output', { id }); Load.mixer(); },
  updcheck: () => call('update_check'), updinst: () => run('update_install'), updrepo: () => go('updrepo'), updsave: async () => { await save({ updateUrl: $('[data-repo]').value.trim() }); back(); call('update_check'); },
  tour: () => Tour.start(),
  test: () => { test = !test; draw(); }, center: () => { ang = [0, 0]; }, calib: () => { toast('Не трогайте геймпад…'); call('gyro_calibrate'); }, buzz: (v) => { const [ms, l, h] = v.split(',').map(Number); call('rumble', { low: l * S.vibLow / 100, high: h * S.vibHigh / 100, ms }); },
  map: (i) => ask(MAPB.find((m) => m[0] == i)[1], Object.entries(ACTS).map(([v, l]) => [v, l, S.map[i] === v]), (v) => { save({ map: { [i]: v } }); draw(); }),
  acc: (v) => { save({ accent: v }); wall(); draw(); }, wall: (v) => { save({ wall: v }); wall(); draw(); },
  wallfile: async () => { const f = await pick('Картинка или видео', ['jpg', 'jpeg', 'png', 'webp', 'gif', 'bmp', 'mp4', 'webm']); if (f) { await save({ wall: 'file', wallFile: f, wallKind: /\.(mp4|webm)$/i.test(f) ? 'video' : 'image' }); wall(); draw(); } }, deskwall: () => run('desktop_wallpaper', { path: S.wallFile }).then(() => toast('Готово')),
  we: async (i) => { const w = wp.items[i]; if (wp.exe) await run('wallpaper_engine', { project: w.project }).catch(() => {}); await save({ wall: 'we', wallProject: w.project, wallFile: w.video || w.preview || '', wallKind: w.video ? 'video' : 'image' }); wall(); draw(); },
  intro: (v) => { save({ intro: v }); draw(); preview(true); }, introplay: () => preview(true), introfile: async () => { const f = await pick('Видео или GIF', ['mp4', 'webm', 'gif']); if (f) { await save({ introFile: f, intro: 'file' }); draw(); preview(true); } },
  delay: (v) => { save({ restDelay: +v }); draw(); }, kind: (v) => { save({ restKind: v }); draw(); }, restfile: async () => { const f = await pick('Музыка', ['mp3', 'flac', 'ogg', 'wav', 'm4a']); if (f) { await save({ restFile: f, restKind: 'file' }); draw(); } }, restnow: rest,
  wizard: (g) => { wiz = { g, i: 0, m: {}, free: true }; modal = { prev: null, cb() {} }; wizDraw(); }, wizskip: () => wizNext(), wizstop: () => { wiz = null; closeModal(); }
};

Object.assign(Act, NewAct);
addEventListener('click', (e) => { if (resting || booting || Tour.el) return; const b = e.target.closest('[data-act]'); if (b && Act[b.dataset.act]) Promise.resolve(Act[b.dataset.act](b.dataset.v, b)).catch(() => {}); else if (e.target.classList.contains('modal') && !wiz) closeModal(); });
let volT = {};
addEventListener('input', (e) => {
  const t = e.target; if (t.type === 'range') t.style.setProperty('--p', (t.value - t.min) / (t.max - t.min) * 100 + '%');
  if (t.dataset.set) { const l = $(`[data-l="${t.dataset.set}"]`); if (l) l.textContent = Math.round(t.value) + '%'; save(nest(t.dataset.set, Math.round(t.value)), true); if (t.dataset.set === 'deadzone') dz(); }
  if (t.dataset.vol) { const id = t.dataset.vol, v = Math.round(t.value); Load.hold = Date.now() + 1500; const m = id === 'master' ? mix.master : id === 'mic' ? mix.mic : mix.apps.find((a) => a.id === id); if (m) m.volume = v; const l = $$('[data-l]').find((x) => x.dataset.l === 'v:' + id); if (l) l.textContent = v + '%'; clearTimeout(volT[id]); volT[id] = setTimeout(() => call('set_volume', { target: id, volume: v }), 40); }
  if (t.hasAttribute('data-q')) { q = t.value; const [a, b] = [t.selectionStart, t.selectionEnd]; $('#view').innerHTML = Screens[screen](); icons(); const n = $('[data-q]'); n.focus(); n.setSelectionRange(a, b); if (ikb) rebind(n); if (screen === 'city') { clearTimeout(volT.city); volT.city = setTimeout(findCity, 350); } }
  if (t.dataset.set === 'hudSize' || t.dataset.set === 'hudOpacity') { const h = $('#hudp span'); h.style.fontSize = S.hudSize * .011 + 'rem'; h.style.opacity = S.hudOpacity / 100; }
});
const rebind = (n) => { const k = ikb; const ed = (f) => { const r = f(n.value, n.selectionStart, n.selectionEnd); n.value = r[0]; n.setSelectionRange(r[1], r[1]); n.dispatchEvent(new Event('input', { bubbles: true })); }; k.o.text = (t) => ed((v, a, b) => [v.slice(0, a) + t + v.slice(b), a + t.length]); k.o.key = (c) => c === 'enter' ? enterKb() : ed((v, a, b) => c === 'backspace' ? (a === b ? [v.slice(0, Math.max(0, a - 1)) + v.slice(b), Math.max(0, a - 1)] : [v.slice(0, a) + v.slice(b), a]) : [v, Math.max(0, a + (c === 'arrowleft' ? -1 : 1))]); };
addEventListener('keydown', (e) => {
  if (booting) return booting(); if (wake()) return e.preventDefault(); if (Tour.el) { const k = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right' }[e.key]; if (k) { e.preventDefault(); Tour.button('dir', k); } else if (e.key === 'Escape') Tour.end(); return; } if (e.target.type === 'text' && e.key !== 'Escape') { if (e.key === 'Enter' && e.target.dataset.enter) Act[e.target.dataset.enter]('', e.target); if (e.key !== 'ArrowDown') return; }
  const d = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right' }[e.key]; if (d) { e.preventDefault(); Nav.move(d); } else if (e.key === 'Escape') Nav.onButton(1);
});
let mx = null; addEventListener('mousemove', (e) => { if (resting) { if (mx && Math.hypot(e.screenX - mx[0], e.screenY - mx[1]) > 12) wake(); mx = mx || [e.screenX, e.screenY]; } else mx = null; });
addEventListener('mousedown', () => { if (booting) booting(); else wake(); });

Nav.root = () => (ikb ? $('#ikb') : modal ? $('#over') : dockOpen ? $('#isl') : $('#view'));
Nav.paused = () => test || !!$('.launch') || partyRun;
Nav.hide = () => !!(booting || resting || Tour.el || $('.launch') || test);
Nav.onFrame = (p) => { padFrame(p); if (Tour.el) Tour.frame(p); };
Nav.onButton = (i, d) => {
  if (booting) { if (i !== 'dir') booting(i); return true; } if (wake()) return true; if (Tour.el) return Tour.button(i, d); if (i === 'dir') return false;
  if (ikb) return ikb.button(i); if (modal) { if (i === 1) { wiz = null; closeModal(); return true; } return i !== 0; }
  if (i === 1) { back(); return true; } if (i === 8) { Act.dock(); return true; } if (dockOpen) return i !== 0;
  if ((i === 4 || i === 5) && isTab(screen)) { const n = TABS.findIndex((t) => t[0] === screen) + (i === 5 ? 1 : -1); goTab(TABS[(n + TABS.length) % TABS.length][0]); return true; }
  if (i === 9 && isTab(screen)) { Act.power(); return true; }
  if (i === 2 && screen === 'gallery' && Nav.cur && Nav.cur.dataset.act === 'see') { Act.gmenu(Nav.cur.dataset.v); return true; } if (i === 3 && ['country', 'city', 'madd'].includes(screen)) { openKb($('[data-q]')); return true; } if (i === 3 && screen === 'ai') { openKb($('[data-ai]')); return true; }
  if (i === 2 && Nav.cur && Nav.cur.dataset.act === 'mapp') { Act.mmenu(+Nav.cur.dataset.v); return true; }
  if (i === 2) { const t = focusItem(); if (t) { Act.menu(ikey(t)); return true; } } if (i === 3 && (isTab(screen) || screen === 'search')) { openSearch(); return true; }
  return false;
};

(async () => {
  S = await call('settings'); await initLang(await call('lang')); if (!S.lang) save({ lang: LANG }); if (OV) { document.body.classList.add('ov', 'pad'); screen = 'ov'; } wall(); Nav.start(); draw(false); initNew(); initMore();
  on('pads', (p) => { devs.pads = p; drawDock(); padsChanged(); if (screen === 'controller') { drawPad(); drawPadInfo(); } }); on('raw', wizRaw); on('calibrated', () => { ang = [0, 0]; toast('Гироскоп откалиброван'); });
  on('update', (u) => { const was = upd.status; upd = u; if (u.status === 'ready' && was !== 'ready') say(`Обновление ${u.version} готово: Настройки`); if (screen === 'settings') { if (u.status === 'loading' && was === 'loading') $('#upd').textContent = updText(); else draw(); } });
  call('update_state').then((u) => (upd = u));
  on('low-battery', (d) => say(`${d.name}: осталось ${d.percent}%`, true));
  on('focus', (f) => { focused = f; const v = $('#wall video'); if (v) f ? v.play().catch(() => {}) : v.pause(); if (f) { loadDevs(); if (screen === 'home' || screen === 'games') Load.home(); call('running').then((l) => { live = l || []; refresh(); }); syncStats(); if (screen === 'apps') Load.apps(); } else if (resting) { resting.at = 0; wake(); } });
  Load.home(); loadDevs(); setInterval(() => focused && loadDevs(), 30000); setInterval(() => focused && screen === 'mixer' && Load.mixer(), 2000);
  setInterval(() => $$('[data-clock]').forEach((e) => (e.textContent = clock())), 1000);
  setInterval(async () => { if (OV || !S.restOn || resting || booting || Tour.el || !focused || test) return; const i = await call('idle'); if (i.ms >= S.restDelay * 60000 && !(S.restBusy && i.playing)) rest(); }, 5000);
  if (OV) return; if (location.hash === '#boot' && S.introOn) boot(); else if (!S.tourDone) Tour.start(); else { $('.page').classList.add('enter'); setTimeout(() => { const p = $('.page'); if (p) p.classList.remove('enter'); }, 700); }
})();
