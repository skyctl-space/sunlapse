# Translating SunLapse

The window is in English, Spanish and French. English is the source, and what a language lacks is shown in English. The decisions behind this are in [ADR 0043](adr/0043-the-window-in-spanish-and-french.md); the choice of words follows [SkyCtl's](https://github.com/skyctl-space/skyctl/blob/main/docs/project/translating.md), so that both programs call things the same.

The guide, the release notes, the command line, the names of files and what is written in `session.json` stay in English.

| What | Where |
|---|---|
| The words | `crates/review/ui/words-en.js`, `words-es.js`, `words-fr.js`: one flat list of `"key": "text"` each |
| The lookup | `crates/review/ui/words.js` |
| The check | `crates/review/tests/words.rs`, part of `cargo test` |

**You found a bad translation?** Change it in `words-es.js` or `words-fr.js` and send it, or [write what is wrong](https://github.com/skyctl-space/sunlapse/issues). The translations were made by a machine. The French one was reviewed by an observer who uses it ([issue 1](https://github.com/skyctl-space/sunlapse/issues/1)), the Spanish one by nobody yet.

## Adding a text

- **Every text has a key:** `tr('days.open')`, never the text itself. A key is `part.what`, is made of letters, digits and dots, and stays when the wording changes.
- **Whole sentences.** Languages have other orders of words. Never put a sentence together from parts: write one for each case, `tr(playing ? 'picture.stop' : 'picture.go')`. Two complete sentences can stand beside each other.
- **What changes is a parameter:** `tr('update.get', { name })` with `"Get {name}"`. A number is written with the decimal sign of the language; give `num(x, 1)` for a fixed number of decimals.
- **One and many:** give the number as `n`, and write `key_one` and `key_other`. French says *0 image*, English *0 images*; the lookup knows that. `count(n, 'picture')` is a number with one of the usual words; its keys begin with `count.`.
- **No article in a parameter.** `de {body}` goes wrong as soon as `{body}` is *el Sol* or *le Soleil*. Write a sentence for each of the few cases, `tr('frames.edge.' + s.subject)`, or let the word stand alone after a colon.
- **Elements in a sentence:** `trParts('days.goTo', { path: el('b', …) })`.
- **In `index.html`** the English stays in the page, and `data-t`, `data-t-title` and `data-t-label` name the keys.
- **The Rust side speaks English.** Its errors and reasons reach the window as English sentences, and older days have them in their files. The window recognizes them by the English text of the keys `rust.…` and says them in its language: `fromRust(text)`. If you change such a sentence in Rust, change it in `words-en.js`, too; the check finds those that do not fit any more. Texts for the menu and the dialogs of the system are the keys `app.…`.

`localStorage.setItem('language', 'qps')` in the console of the window, and then loading it again, makes every text 40 % longer with accents. It shows what does not fit, and what has no key yet. Spanish and French are 20 to 30 % longer than English: find a shorter wording before you change the layout.

## Rules for both languages

- Every `{parameter}`, every number and every unit stays.
- The names of the stations, looks, buttons and panels are the same wherever they are mentioned.
- Short, plain sentences, as in English. No exclamation marks.
- Names stay: SunLapse, SkyCtl, ImPPG, PixInsight, Siril, ffmpeg, GitHub, and the kinds of files.
- These words stay in English, because observers use them: *stack*, *seeing*, *flat*, *dark*, *gain*, *binning*, *offset*.

## Spanish

*Tú*, never *usted* or *vosotros*; buttons are infinitives (*Abrir*), instructions are imperatives (*Abre el día*). Words that are natural in Latin America and in Spain. Decimal comma, quotes « ».

| English | Spanish | |
|---|---|---|
| day, night | día, noche | |
| picture | imagen | |
| frame | fotograma | |
| video, recording | vídeo, grabación | |
| timelapse | timelapse | masculine |
| stack; to stack | *stack*; apilar | the process is *apilado* |
| draft | borrador | |
| look | aspecto | the station is *Aspecto* |
| stations Stacks, Frames, Look, Video, Finished | Stacks, Fotogramas, Aspecto, Vídeo, Terminado | |
| adjustments, settings | ajustes | |
| sharpening, sharp, soft | nitidez, nítido, suave | |
| noise, grain | ruido, grano | |
| limb, edge | borde | |
| disc, prominence, sunspot | disco, protuberancia, mancha solar | |
| meridian flip | giro de meridiano | |
| cloud, dim, patchy | nube, tenue, con manchas | |
| to leave out, take back | descartar, recuperar | |
| copy | copia | |
| station, path (at the top of the window) | etapa, camino | |
| to make, to update a video | crear, actualizar | |
| slider | control | |
| unsharp mask | máscara de enfoque | |
| drive, disk | unidad, disco | |
| computer | equipo | |
| Trash | papelera | |
| press, click | pulsa, haz clic | |

## French

*Vous*; buttons are infinitives (*Ouvrir*), instructions are imperatives (*Ouvrez la journée*). A no-break space before `:` and `%`, between a number and its unit and inside « »; a narrow one before `;`, `!` and `?`. Decimal comma, and the apostrophe ’.

| English | French | |
|---|---|---|
| day, night | journée, nuit | *jour* for a date |
| picture, frame | image | |
| video, recording | vidéo, enregistrement | |
| timelapse | timelapse | masculine |
| stack; to stack | *stack*; empiler | the process is *empilement* |
| tile | tuile | |
| exposure | pose | *temps de pose* for how long |
| to lay on each other | recaler sur | |
| field, as in field rotation | champ | |
| faint | faible | |
| draft | aperçu | *brouillon* sounds like writing |
| look | rendu | the station is *Rendu* |
| stations Stacks, Frames, Look, Video, Finished | Stacks, Images, Rendu, Vidéo, Terminé | |
| adjustments, settings | réglages | |
| sharpening, sharp, soft | netteté, net, peu net | *doux* only for a look |
| noise, grain | bruit, grain | |
| limb, edge | bord | *limbe* where the word is needed |
| disc, prominence, sunspot | disque, protubérance, tache solaire | |
| meridian flip | retournement au méridien | |
| cloud, dim, patchy | nuage, sombre, inégale | |
| to leave out, take back | écarter, reprendre | |
| copy | copie | |
| station, path (at the top of the window) | étape, parcours | |
| to make, to update a video | créer, actualiser | |
| slider | curseur | |
| unsharp mask | masque flou | |
| drive, disk | disque | |
| computer | ordinateur | |
| Trash | corbeille | |
| press, click | appuyez, cliquez | |
