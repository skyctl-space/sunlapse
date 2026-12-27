# 43. The window in Spanish and French

- Status: Accepted
- Date: 2026-12-27
- Follows: [SkyCtl's ADR 0053](https://github.com/skyctl-space/skyctl/blob/main/docs/adr/0053-translate-the-interface-by-key-and-let-the-server-send-keys.md)

## Context

SkyCtl speaks English, Spanish and French, and people use both programs on the same day. SunLapse's window had about 1,400 English texts in its scripts, many of them put together from parts. Another 250 sentences come from the Rust side: errors, and the reasons why a frame is left out. Those reasons are kept in `session.json`, so the days that people have already are full of English ones.

## Decision

**Every text of the window has a key,** as in SkyCtl, and each language has a flat list of them: `words-en.js`, `words-es.js` and `words-fr.js`. The lookup is `words.js`, 70 lines without a library, because the window has no build step. A sentence is never put together from parts. A text that a language lacks is shown in English.

**The Rust side stays English.** SkyCtl's server sends keys instead of sentences. Here the window recognizes the English sentence by a pattern and says it in its language: the keys `rust.…`. So the reasons in old days are translated as well, the log and the command line stay as they are, and a new error that nobody translated is readable. A test fails when a sentence in the Rust sources is not the one in the list any more.

**The language is the first one of the computer's that we have,** and can be chosen in the settings and above the list of days. A change loads the window again. The choice is kept with the other things that SunLapse remembers.

**The menu and the dialogs of the system get their words from the window** when it opens. `Info.plist` names the three languages, so that macOS shows its own parts of these dialogs in the user's.

**The labels in pictures with measurements** are in the language of the window, also in exported copies. The words are not kept with the day: they are how it is told, not what was laid over it. A copy that exists stays as it was made. The command line writes English ones.

**An exported web page is in the language of whoever looks at it,** if it is one of the three. So is its title, unless somebody wrote one.

**In English stay** the guide, the release notes, the command line, the names of files and folders, and these words that observers use in every language: stack, seeing, flat, dark, gain.

**The translations are made by a machine and shipped without a native reader,** as in SkyCtl. `docs/translating.md` has the rules and the glossary, and asks for corrections.

## Alternatives considered

- **A library such as i18next:** SkyCtl has one, and a build that takes it in. We need a lookup, plurals and numbers; the browser has the last two.
- **Keys from the Rust side:** about 250 places would have to change, the command line would need the texts as well, and the reasons in old days would stay English.
- **The English text as the key,** as with gettext: a corrected comma would lose the translations.
- **Lists as JSON files that are loaded when needed:** then nothing could be shown before they are there. All three together are 300 KB, and they come from the disk.

## Consequences

- A new text needs three entries. `cargo test` tells when one is missing, has other parts or numbers than the English one, or breaks the typography of French.
- Spanish and French are 20 to 30 % longer. A pseudo language, `qps`, shows every text 40 % longer.
- Texts of ffmpeg, PixInsight and the system stay in the language they come in.
