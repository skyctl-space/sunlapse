'use strict';
// The words of the window in the language of whoever uses it (ADR 0043, docs/translating.md). The sentences are in words-en.js, words-es.js and
// words-fr.js. A sentence that a language lacks is shown in English.
const WORDS = {}, LANGS = { en: 'English', es: 'Español', fr: 'Français' };
/** What was chosen, or nothing: then it is the first language of the computer that we have. The window reads it before it asks the Rust side for anything. */
const chosenLang = (() => { try { return localStorage.getItem('language'); } catch { return null; } })();
/** Tells whether it could be kept. */
function storeLanguage(l) { try { if (l) localStorage.setItem('language', l); else localStorage.removeItem('language'); return localStorage.getItem('language') === l; } catch { return false; } }
const LANG = LANGS[chosenLang] || chosenLang === 'qps' ? chosenLang : (navigator.languages ?? [navigator.language]).map(l => l.slice(0, 2).toLowerCase()).find(l => LANGS[l]) ?? 'en';
const LOCALE = { en: 'en-GB', es: 'es', fr: 'fr' }[LANG] ?? 'en-GB', PLURAL = new Intl.PluralRules(LOCALE);
document.documentElement.lang = LANG === 'qps' ? 'en' : LANG;

/** A number as one writes it here: with a decimal comma where that is usual, and nothing between the thousands. `d`: so many decimals, always. */
const num = (x, d) => typeof x !== 'number' ? x : d == null ? x.toLocaleString(LOCALE, { maximumFractionDigits: 6, useGrouping: false }) : (+x.toFixed(d)).toLocaleString(LOCALE, { minimumFractionDigits: d, maximumFractionDigits: d, useGrouping: false });
/** For looking at the layout: every sentence 40 % stretched, and one sees at once what is not translated. */
const stretched = t => { let k = 0; const own = t.split(/(\{\w+\})/).map(x => x[0] === '{' ? x : (k += x.length, x.replace(/[aeiou]/g, c => 'áéíóú'['aeiou'.indexOf(c)]))).join(''); return `[${own}${'·'.repeat(Math.ceil(k * .4))}]`; };
function wordsFor(key, p) {
  const of = l => { const w = WORDS[l]; return w && (typeof p?.n === 'number' ? w[`${key}_${(l === LANG ? PLURAL : new Intl.PluralRules('en')).select(p.n)}`] ?? w[key + '_other'] ?? w[key] : w[key]); };
  const t = LANG === 'qps' ? of('en') && stretched(of('en')) : of(LANG); return t ?? of('en');
}
/** The sentence with this name. `{x}` in it is filled with `p.x`; `p.n` also chooses between one and many (`name_one`, `name_other`). */
function tr(key, p) {
  const t = wordsFor(key, p); if (t == null) { console.error(`no words for ${key}`); return key; }
  return p ? t.replace(/\{(\w+)\}/g, (all, k) => k in p ? num(p[k]) : all) : t;
}
const hasWords = key => key in WORDS.en || key + '_other' in WORDS.en;
/** The same with elements in it: `parts.x` stands where the sentence has `{x}`. */
const trParts = (key, parts, p) => tr(key, p).split(/(\{\w+\})/).map(x => parts[x.slice(1, -1)] ?? x).filter(x => x !== '');
const LIST = new Intl.ListFormat(LOCALE, { type: 'conjunction' }), listed = a => LIST.format(a);

// ---- sentences of the Rust side ----------------------------------------------------------------------------------------------------
// They are English everywhere: in the log, on the command line, and in the notes of a day, where the reason for each frame is kept. Here they are
// recognized by their English form (the names that begin with "rust.") and told in the language of the window.
let rustWords = null;
/** A number in such a sentence, also with a per cent sign, as one writes it here; anything else may be a sentence itself. */
const inside = t => /^-?\d+(\.\d+)?( %)?$/.test(t) ? t.replace('.', num(.5, 1)[1]).replace(' ', '\u00a0') : fromRust(t);
/** "de" and "el Sol" are "del Sol": only the Sun, the Moon and the planet get into a sentence with their article. */
const joined = t => LANG === 'es' ? t.replace(/\b(de|a) el (?=Sol|planeta)/g, (_, w) => w === 'a' ? 'al ' : 'del ') : LANG === 'fr' ? t.replace(/\bde le (?=Soleil)/g, 'du ').replace(/\bà le (?=Soleil)/g, 'au ') : t;
function rustSentence(t) {
  // what has an edge is a word or two: "no limb: the planet's edge was not found" is a chain of two
  rustWords ??= Object.entries(WORDS.en).filter(([k]) => k.startsWith('rust.')).map(([key, s]) => {
    const names = [], plain = s.replace(/\{\w+\}/g, '').length;
    const form = s.split(/(\{\w+\})/).map(x => x[0] === '{' ? (names.push(x.slice(1, -1)), x === '{body}' ? '([^:]+?)' : '(.+?)') : x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('');
    return { key, names, plain, form: new RegExp(`^${form}$`, 's') };
  }).sort((a, b) => b.plain - a.plain);
  for (const k of rustWords) {
    const m = k.form.exec(t); if (!m) continue;
    return joined(tr(k.key, Object.fromEntries(k.names.map((n, i) => [n, inside(m[i + 1])]))));
  }
  return null;
}
const COLON = LANG === 'fr' ? '\u00a0: ' : ': ';
/** A sentence of the Rust side in the language of the window. What is not known stays as it is: a path, or what the system says. */
function fromRust(t) {
  if (LANG === 'en' || !t) return t;
  const small = t[0].toLowerCase() + t.slice(1), whole = rustSentence(t) ?? (small !== t ? rustSentence(small) : null); if (whole != null) return whole;
  // "what was tried: why it did not work"
  for (let i = t.indexOf(': '); i > 0; i = t.indexOf(': ', i + 2)) { const a = rustSentence(t.slice(0, i)); if (a != null) return a + COLON + fromRust(t.slice(i + 2)); }
  return t;
}

// ---- the words in index.html --------------------------------------------------------------------------------------------------------
/** `data-t` names the words of an element, `data-t-title` and `data-t-label` those of its hint and of its name for a screen reader. */
function translatePage() {
  if (LANG === 'en') return;
  for (const e of document.querySelectorAll('[data-t]')) e.textContent = tr(e.dataset.t);
  for (const e of document.querySelectorAll('[data-t-title]')) e.title = tr(e.dataset.tTitle);
  for (const e of document.querySelectorAll('[data-t-label]')) e.setAttribute('aria-label', tr(e.dataset.tLabel));
}
