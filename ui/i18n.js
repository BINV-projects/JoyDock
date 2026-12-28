/* Языки. Исходный текст программы русский; словарь lang/xx.js подменяет его прямо перед показом. */
const LANGS = [['ru', 'Русский'], ['en', 'English'], ['kk', 'Қазақша'], ['uk', 'Українська'], ['uz', 'Oʻzbekcha'], ['tr', 'Türkçe'], ['de', 'Deutsch'], ['fr', 'Français'], ['es', 'Español'], ['pt', 'Português'], ['pl', 'Polski']];
let LANG = 'ru', LOC = 'ru-RU', PATS = [];
const CYR = /[А-Яа-яЁё]/, trMemo = new Map();
function tr1(s) {
  const d = window.DICT; if (!CYR.test(s)) return s; if (d[s] !== undefined) return d[s];
  const up = s[0].toUpperCase() + s.slice(1); if (d[up] !== undefined) return d[up][0].toLowerCase() + d[up].slice(1);
  let r = trMemo.get(s); if (r !== undefined) return r; r = s;
  const n = s.match(/^([\d.,]+)\s(\S+)$/);
  if (n && d[n[2]] !== undefined) r = `${n[1]} ${d[n[2]]}`;
  else if (s.includes(' · ')) r = s.split(' · ').map(tr).join(' · ');
  else for (const [re, to] of PATS) { const m = s.match(re); if (m) { r = to.replace(/\{(\d)\}/g, (_, i) => tr(m[+i + 1])); break; } }
  if (trMemo.size > 3000) trMemo.clear(); trMemo.set(s, r); return r;
}
/** Перевод строки; пробелы по краям сохраняются */
function tr(s) { if (!window.DICT || !s || !CYR.test(s)) return s; const t = s.trim(); const r = tr1(t.replace(/\s+/g, ' ')); return s.slice(0, s.indexOf(t)) + r + s.slice(s.indexOf(t) + t.length); }
const seenText = new WeakMap();
function trNode(n) {
  if (n.nodeType === 3) { const v = n.data; if (!CYR.test(v) || seenText.get(n) === v || (n.parentElement && n.parentElement.closest('[data-nt],script,style'))) return; const t = tr(v); seenText.set(n, t); if (t !== v) n.data = t; }
  else if (n.nodeType === 1) { if (n.closest('[data-nt]')) return; trAttr(n); for (const e of n.querySelectorAll('[aria-label],[placeholder],[title]')) trAttr(e); const w = document.createTreeWalker(n, 4), l = []; while (w.nextNode()) l.push(w.currentNode); l.forEach(trNode); }
}
function trAttr(e) { for (const a of ['aria-label', 'placeholder', 'title']) { const v = e.getAttribute(a); if (!v || !CYR.test(v) || (e.trA && e.trA[a] === v)) continue; const t = tr(v); (e.trA = e.trA || {})[a] = t; if (t !== v) e.setAttribute(a, t); } }
async function initLang(code) {
  if (!LANGS.some((l) => l[0] === code)) code = 'en'; LANG = code; LOC = { ru: 'ru-RU', en: 'en-GB', uk: 'uk-UA', kk: 'kk-KZ', uz: 'uz-Latn-UZ', tr: 'tr-TR', de: 'de-DE', fr: 'fr-FR', es: 'es-ES', pt: 'pt-BR', pl: 'pl-PL' }[code]; document.documentElement.lang = code;
  if (code === 'ru') return;
  await new Promise((ok) => { const s = document.createElement('script'); s.src = `lang/${code}.js`; s.onload = s.onerror = ok; document.head.append(s); });
  if (!window.DICT) return;
  const num = ['{0} мин', '{0} ч{1}', '{0} ч назад', '{0} из {1}'];
  PATS = Object.keys(DICT).filter((k) => /\{\d\}/.test(k)).sort((a, b) => b.replace(/\{\d\}/g, '').length - a.replace(/\{\d\}/g, '').length)
    .map((k) => { const ord = [...k.matchAll(/\{(\d)\}/g)].map((m) => +m[1]); if (ord.some((v, i) => v !== i)) return null; return [new RegExp('^' + k.split(/\{\d\}/).map((x) => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('\u0001').replace('\u0001', num.includes(k) ? '([\\d.,]+)' : '(.*?)').replace(/\u0001/g, '(.*?)') + '$', 's'), DICT[k]]; }).filter(Boolean);
  new MutationObserver((l) => { for (const m of l) { if (m.type === 'childList') m.addedNodes.forEach(trNode); else if (m.type === 'attributes') trAttr(m.target); else trNode(m.target); } }).observe(document.documentElement, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ['aria-label', 'placeholder', 'title'] });
  trNode(document.body);
}
