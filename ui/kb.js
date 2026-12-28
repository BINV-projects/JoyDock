/* Экранная клавиатура: одна и та же внутри JoyDock и поверх других программ */
const WORDS = {
  ru: 'привет пока спасибо пожалуйста хорошо плохо сейчас сегодня завтра вчера потом можно нужно почему когда где куда откуда сколько давай пойдём играть игра игры играем музыка видео фильм сериал поиск скачать купить погода новости карта время день ночь утро вечер дома работа привезу буду будешь будет было были есть нет да конечно наверное может быть просто очень много мало только ещё уже тоже этот эта это эти который меня тебя его её нас вас они мне тебе как дела что чтобы если или тогда здесь там скоро готов готово минуту минут час часов ладно понял поняла отлично круто сервер команда друг друзья подключайся заходи обзор прохождение трейлер стрим смотреть онлайн слушать песня'.split(' '),
  en: 'hello thanks please good great today tomorrow yesterday now later when where what which with would could should about because before after game games gameplay play playing player music video movie series search download weather news maps time night morning evening home work ready wait minute minutes hour okay sure sorry friend friends server team join stream watch online listen song review trailer guide steam youtube twitch discord google settings windows'.split(' ')
};
// строки: верхняя, средняя, нижняя, дополнительная
const LAY = {
  ru: ['йцукенгшщзхъ', 'фывапролджэё', 'ячсмитьбю.,'], en: ['qwertyuiop', "asdfghjkl'", 'zxcvbnm.,-'], kk: ['йцукенгшщзхъ', 'фывапролджэё', 'ячсмитьбю.,', 'әіңғүұқөһ'], uk: ['йцукенгшщзхї', 'фівапролджєґ', "ячсмитьбю'.,"],
  uz: ['qwertyuiop', 'asdfghjklʻʼ', 'zxcvbnm.,-'], tr: ['qwertyuıopğü', 'asdfghjklşi', 'zxcvbnmöç.,'], de: ['qwertzuiopü', 'asdfghjklöä', 'yxcvbnmß.,'], fr: ['azertyuiop', 'qsdfghjklm', "wxcvbn.,'-", 'éèêàâçùûôîï'],
  es: ['qwertyuiop', 'asdfghjklñ', 'zxcvbnm.,-', 'áéíóúü¿¡'], pt: ['qwertyuiop', 'asdfghjklç', 'zxcvbnm.,-', 'ãõáéíóúâêôà'], pl: ['qwertyuiop', "asdfghjkl'", 'zxcvbnm.,-', 'ąćęłńóśźż']
};
/** RB перебирает язык интерфейса, английский и русский */
const kbLangs = () => [...new Set([LANG, 'en', ...(['ru', 'kk', 'uk', 'uz'].includes(LANG) ? ['ru'] : [])])];
class Keyboard {
  constructor(el, o) { this.el = el; this.o = o; this.lang = localStorage.getItem('kbLang'); if (!kbLangs().includes(this.lang)) this.lang = kbLangs()[0]; this.shift = 0; this.sym = false; this.word = ''; this.draw(); el.addEventListener('mousedown', (e) => e.preventDefault()); el.addEventListener('click', (e) => { const b = e.target.closest('[data-c]'); if (b) this.key(b.dataset.c); }); }
  draw() {
    const L = this.sym ? ['@#№$%&*()_', '!?:;"«»/|=', '+-[]{}<>~^'] : LAY[this.lang]; const cy = ['ru', 'kk', 'uk'].includes(this.lang);
    const k = (c, t, cls, f) => `<button ${t === undefined || c.startsWith('w:') ? 'data-nt' : ''} data-c="${esc(c)}" class="${cls || ''}" style="${f ? 'flex-grow:' + f : ''}">${esc(t ?? (this.shift ? this.up(c) : c))}</button>`, ch = (s) => [...s].map((c) => k(c)).join('');
    const sug = this.suggest(), keep = this.last;
    this.el.innerHTML = `<div class="kb ${L[3] ? 'r5' : ''}"><div class="s">${sug.map((w) => k('w:' + w, w, 'd')).join('')}<span class="dim"><span>X стереть</span><span>Y пробел</span><span>LB большая буква</span><span>RB язык</span><span>Меню ввод</span><span>B закрыть</span></span></div>
      <div class="r">${ch('1234567890')}</div>${L[3] ? `<div class="r">${ch(L[3])}</div>` : ''}<div class="r">${ch(L[0])}</div><div class="r">${ch(L[1])}</div>
      <div class="r">${k('shift', this.shift === 2 ? 'CAPS' : 'Shift', this.shift ? 'a' : 'd', 1.6)}${ch(L[2])}${k('del', 'Стереть', 'd', 1.6)}</div>
      <div class="r">${k('sym', this.sym ? (cy ? 'АБВ' : 'ABC') : '#+=', this.sym ? 'a' : 'd', 1.4)}${k('lang', this.lang === 'ru' ? 'РУС' : this.lang.toUpperCase(), 'd', 1.4)}${k('left', '◀', 'd')}${k('space', 'Пробел', 'd', 5)}${k('right', '▶', 'd')}${k('enter', 'Ввод', 'a', 1.6)}${k('close', 'Закрыть', 'd', 1.4)}</div></div>`;
    const b = keep && $$('[data-c]', this.el).find((e) => e.dataset.c === keep); Nav.focus(b || $$('[data-c]', this.el).find((e) => e.dataset.c === (cy ? 'п' : 'g')) || $('[data-c]', this.el), false);
  }
  suggest() { const p = this.word.toLowerCase(); return p ? (WORDS[this.lang] || []).filter((w) => w.startsWith(p) && w !== p).slice(0, 5) : []; }
  text(t) { this.o.text(t); }
  up(c) { return c === 'ß' ? 'ẞ' : c.toLocaleUpperCase(this.lang); }
  key(c) {
    this.last = c.startsWith('w:') ? null : c;
    if (c.startsWith('w:')) { this.text(c.slice(2 + this.word.length) + ' '); this.word = ''; }
    else if (c === 'shift') this.shift = (this.shift + 1) % 3;
    else if (c === 'sym') this.sym = !this.sym;
    else if (c === 'lang') { const l = kbLangs(); this.lang = l[(l.indexOf(this.lang) + 1) % l.length]; this.sym = false; this.word = ''; localStorage.setItem('kbLang', this.lang); }
    else if (c === 'del') { this.word = this.word.slice(0, -1); this.o.key('backspace'); }
    else if (c === 'left' || c === 'right') { this.word = ''; this.o.key(c === 'left' ? 'arrowleft' : 'arrowright'); }
    else if (c === 'space') { this.word = ''; this.text(' '); }
    else if (c === 'enter') { this.word = ''; return this.o.key('enter'); }
    else if (c === 'close') return this.o.close();
    else { const v = this.shift ? this.up(c) : c; this.text(v); this.word = /[\p{L}]/u.test(v) ? this.word + v : ''; if (this.shift === 1) this.shift = 0; }
    this.draw();
  }
  button(i) {
    const m = { 1: 'close', 2: 'del', 3: 'space', 4: 'shift', 5: 'lang', 6: 'sym', 9: 'enter' }[i]; if (!m) return false;
    const keep = this.last; const at = Nav.cur && Nav.cur.dataset.c; this.key(m); if (m !== 'close' && m !== 'enter' && at) { this.last = at; const b = $$('[data-c]', this.el).find((e) => e.dataset.c === at); if (b) Nav.focus(b, false); } else this.last = keep;
    clearInterval(this.t); if (m === 'del') { const s = Date.now(); this.t = setInterval(() => { if (!Nav.state || !Nav.state.b[2]) return clearInterval(this.t); if (Date.now() - s > 420) this.key('del'); }, 70); }
    return true;
  }
}
