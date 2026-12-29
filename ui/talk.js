/* 0.4: выбор языка, помощник и поддержка автора */
const AIFREE = ['gemini', 'groq', 'openrouter', 'mistral'];
let aiMods = null, aiErr = '', aiChk = false;
let chat = [], aiSt = null, aiBusy = false, gifts = [], aiDraft = '';
const aiReady = () => aiSt && aiSt.ready, ASKS = ['Во что поиграть вечером вдвоём?', 'Игра тормозит. Что делать?', 'Как победить сложного босса?', 'Геймпад не подключается. Что проверить?'];
const plain = (t) => t.replace(/\*\*(.+?)\*\*/g, '$1').replace(/^#{1,4}\s*/gm, '').replace(/^\s*[*-]\s+/gm, '• ').replace(/`/g, '');
Object.assign(Screens, {
  lang: () => `<div class="page">${head('Язык')}<div class="apps langs">${[['auto', 'Как в Windows'], ...LANGS].map(([v, n]) => `<button class="app" data-act="lang" data-v="${v}" aria-pressed="${(S.lang || LANG) === v}" ${(S.lang || LANG) === v ? 'data-first' : ''}><span class="ai">${v === 'auto' ? svg(I.globe, 22) : v.toUpperCase()}</span><span ${v === 'auto' ? '' : 'data-nt'}>${n}</span></button>`).join('')}</div></div>${foot([['a', 'Выбрать'], ['b', 'Назад']])}`,
  ai() {
    const set = btn('go', 'Настройки помощника', 'aiset');
    return `<div class="page aip">${head('Помощник', `<div class="row">${chat.length ? btn('ainew', 'Новый разговор') : ''}${set}</div>`)}
    <div class="chat" id="chat">${chat.length ? chat.map((m) => `<div class="msg ${m.role === 'user' ? 'me' : ''}">${m.role === 'user' ? '' : owl()}<p ${m.sys ? '' : 'data-nt'}>${esc(m.role === 'user' || m.sys ? m.content : plain(m.content))}</p></div>`).join('') + (aiBusy ? `<div class="msg">${owl('love')}<p class="dim">Думаю…</p></div>` : '') : `<div class="hello">${owl()}<p>Подскажу, во что поиграть, как пройти трудное место или настроить геймпад. Код не пишу, фото и видео не создаю.</p></div><div class="asks">${ASKS.map((a) => btn('aiask', a, a)).join('')}</div>`}</div>
    <div class="row say"><input class="field sf" type="text" maxlength="1000" placeholder="Ваш вопрос" aria-label="Ваш вопрос" value="${esc(aiDraft)}" data-enter="aisend" data-ai ${chat.length ? 'data-first' : ''}>${btn('aisend', 'Спросить', '', 'pri', aiBusy ? 'disabled' : '')}</div>
    <p class="dim">${aiSt && aiSt.provider === 'local' ? 'Ответы придумывает нейросеть, она может ошибаться. Вопросы не покидают этот компьютер.' : `Ответы придумывает нейросеть, она может ошибаться. Вопросы уходят в сервис ${esc(aiSt && (aiSt.name || (aiSt.provider === 'custom' ? S.aiUrl : 'JoyDock')) || '')}: не пишите туда личное.`}</p></div>${foot([['a', 'Выбрать'], ['b', 'Назад'], ['y', 'Печатать']])}`;
  },
  aiset() {
    const a = aiSt || { list: [] }, P = [...(a.server ? [['server', 'Через сервер JoyDock']] : []), ...a.list.map((s) => [s.id, (s.id === 'custom' ? 'Свой сервер' : s.name) + (s.key ? ' ✓' : '')]), ['local', 'На этом компьютере']], me = a.list.find((s) => s.id === a.provider) || {};
    const big = 'style="min-height:3.4rem;font-size:1.2rem"', mdl = `<div class="row between"><div><b>Модель</b><p class="dim" data-nt>${esc(a.model || '—')}</p></div>${btn('go', 'Выбрать модель', 'aimodel')}</div>`;
    const keys = `<div class="row">${btn('aikey', 'Вставить ключ из буфера', '', a.key ? '' : 'pri', aiChk ? 'disabled' : '')}${me.site ? btn('aisite', 'Где взять ключ') : ''}${a.key ? btn('aikeyx', 'Убрать ключ') : ''}</div>${aiChk ? '<p class="dim">Проверяю ключ…</p>' : aiErr ? `<p class="bad"><b>${esc(aiErr)}</b></p>` : a.key ? '<p><b>Ключ сохранён</b></p>' : ''}<p class="dim">Ключ хранится только на этом компьютере в зашифрованном виде.</p>`;
    return `<div class="page">${head('Настройки помощника')}<div class="two"><section class="card col"><h2>Сервис</h2>${pills('aiprov', a.provider, P).replace('class="btn on"', 'class="btn on" data-first')}<p class="dim">Скопируйте ключ и нажмите «Вставить ключ из буфера». Обычно JoyDock сам узнаёт, от какого он сервиса.</p></section>
    <section class="card col">${a.provider === 'server' ? '<h2>Через сервер JoyDock</h2><p>Ничего настраивать не нужно.</p>' : a.provider === 'local' ? `<h2>На этом компьютере</h2><p>Бесплатно и без интернета. Установите Ollama и загрузите модель, она займёт около 3 ГБ.</p><b>Модель</b><input class="field" type="text" aria-label="Модель" value="${esc(S.aiModel)}" data-model ${big}><p class="dim" data-nt>ollama pull ${esc(S.aiModel)}</p>`
      : a.provider === 'custom' ? `<h2>Свой сервер</h2><p>Подойдёт любой сервис или программа с API как у OpenAI, например LM Studio. Нужен https, на этом компьютере можно http.</p><input class="field" type="text" aria-label="Адрес сервера" placeholder="https://…/v1" value="${esc(S.aiUrl || '')}" data-aiurl ${big}>${a.url ? mdl + keys : '<p class="dim">Сначала укажите адрес сервера</p>'}`
      : `<h2 data-nt>${esc(me.name || '')}</h2><p>Нужен интернет и ключ с сайта ${esc(me.site || '')}</p>${keys}${a.key ? mdl : ''}<p class="dim">${AIFREE.includes(a.provider) ? 'Есть бесплатные запросы, их число ограничено.' : 'Запросы обычно платные, их оплачивает владелец ключа.'}</p>`}</section></div></div>${foot([['a', 'Выбрать'], ['b', 'Назад']])}`;
  },
  aimodel() {
    const f = norm(q), l = (aiMods || []).filter((m) => !f || norm(m).includes(f)), cur = aiSt && aiSt.model, own = q.trim();
    return `<div class="page">${head('Выбрать модель')}<input class="field sf" type="text" placeholder="Название модели" aria-label="Название модели" value="${esc(q)}" data-q><p class="dim">Быстрые и недорогие модели обычно называются flash, mini, lite или small.</p>${aiErr ? `<p class="bad"><b>${esc(aiErr)}</b></p>` : ''}<div class="apps qres">${l.slice(0, 200).map((m, i) => `<button class="app" data-act="aimod" data-v="${esc(m)}" aria-pressed="${m === cur}" ${(cur && l.includes(cur) ? m === cur : !i) ? 'data-first' : ''}><span class="ai">${svg(I.spark || I.gear, 22)}</span><span data-nt>${esc(m)}</span></button>`).join('') || (aiMods ? '' : '<p class="dim">Загружаю…</p>')}</div>${own && !(aiMods || []).includes(own) ? `<div>${btn('aimod', 'Взять это название', own)}</div>` : ''}</div>${foot([['a', 'Выбрать'], ['b', 'Назад'], ['y', 'Поиск']])}`;
  },
  gift: () => `<div class="page">${head('Поддержать JoyDock')}<div class="gift">${owl('love')}<div><p>JoyDock бесплатный. Если он вам нравится, можно поддержать автора.</p><p class="dim">Донат добровольный: все функции работают и без него.</p></div></div><div class="gifts">${gifts.map((g, i) => `<section class="card col"><h2 data-nt>${esc(g.name)}</h2><div class="qr"><svg viewBox="0 0 ${g.size} ${g.size}" shape-rendering="crispEdges" role="img" aria-label="QR"><path d="${g.path}"/></svg></div><p class="dim" data-nt>${esc(g.url.replace(/^https:\/\//, ''))}</p><div>${btn('giftgo', 'Открыть ссылку', i, 'pri', i ? '' : 'data-first')}</div></section>`).join('')}</div><p class="dim">Наведите камеру телефона на код или откройте ссылку здесь.</p></div>${foot([['a', 'Выбрать'], ['b', 'Назад']])}`
});
async function loadAi() { aiSt = await call('ai_state'); if ((screen === 'ai' || screen === 'aiset') && !modal && !ikb) draw(); }
const errText = (e) => String(e && e.message || e);
Object.assign(Load, { ai: loadAi, aiset: loadAi, aimodel: async () => { q = ''; aiMods = null; aiErr = ''; draw(false); try { aiMods = await call('ai_models'); } catch (e) { aiMods = []; aiErr = errText(e); } if (screen === 'aimodel') redrawQ(); } });
// кнопки ключа и модели появляются, когда адрес дописан
function aiUrlDone() { if (screen !== 'aiset') return; if (ikb || (document.activeElement || {}).tagName === 'INPUT') { volT.aiurl = setTimeout(aiUrlDone, 600); return call('ai_state').then((a) => { aiSt = a; }); } loadAi(); }
async function aiCheck() { aiChk = true; aiErr = ''; await loadAi(); try { await call('ai_check'); toast('Ключ работает'); } catch (e) { aiErr = errText(e); } aiChk = false; await loadAi(); }
const chatEnd = () => { const c = $('#chat'); if (c) c.scrollTop = c.scrollHeight; };
async function aiSend(text) {
  text = (text || '').trim(); if (!text || aiBusy) return; if (ikb) closeKb();
  if (!aiReady()) { toast('Сначала подключите помощника'); return go('aiset'); }
  chat.push({ role: 'user', content: text }); aiDraft = ''; aiBusy = true; if (screen === 'home') paintW(); else draw(); chatEnd();
  try { const r = await call('ai_ask', { messages: chat.filter((m) => !m.sys).slice(-10).map(({ role, content }) => ({ role, content })) }); chat.push(r === null ? { role: 'assistant', sys: true, content: 'Я только даю советы: код не пишу, фото и видео не создаю. Спросите, что делать или как лучше.' } : { role: 'assistant', content: r }); }
  catch (e) { chat.push({ role: 'assistant', sys: true, content: String(e) }); }
  aiBusy = false; if (screen === 'ai' && !ikb) { draw(); chatEnd(); const f = $('[data-ai]'); if (f) Nav.focus(f, false); } else if (screen === 'home' && $('.wai.l')) { paintW(); say('Угу ответил'); } else if (screen !== 'ai') say('Помощник');
}
Object.assign(Act, {
  lang: async (v) => { await save({ lang: v }); location.replace(location.pathname + (OV ? '#overlay' : '')); location.reload(); },
  aisend: () => aiSend($('[data-ai]').value), aiask: (t) => aiSend(tr(t)), ainew: () => { chat = []; draw(); }, askq: () => { const t = q; go('ai'); aiSend(t); },
  aiprov: async (v) => { aiErr = ''; await save({ aiProvider: v }); loadAi(); }, aikey: async () => { await run('ai_key', { set: true }); aiCheck(); }, aikeyx: async () => { aiErr = ''; await run('ai_key', { set: false }); loadAi(); }, aisite: () => call('ai_site'),
  aimod: async (m) => { await run('ai_model', { id: m }); aiErr = ''; q = ''; back(); loadAi(); },
  giftgo: async (i) => { if (await call('open_gift', { i: +i })) toast('Спасибо!'); else toast('Не удалось открыть браузер'); }
});
addEventListener('input', (e) => { if (e.target.hasAttribute('data-ai')) aiDraft = e.target.value; if (e.target.hasAttribute('data-model')) save({ aiModel: e.target.value.trim() }, true); if (e.target.hasAttribute('data-aiurl')) { save({ aiUrl: e.target.value.trim() }, true); clearTimeout(volT.aiurl); volT.aiurl = setTimeout(aiUrlDone, 900); } });
call('gifts').then((g) => { gifts = g || []; if (screen === 'settings' && gifts.length) draw(); });
