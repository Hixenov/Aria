# Aria 0.6.2: user guide (design)

Phase 6 lists "documentation" before 1.0. The README describes every feature, but as a status
list for someone following the project, mixed with build notes. A person who just installed
Aria needs task-shaped pages: how do I add my music, connect Spotify, get music into Discord.

Decided under Phase 6 autonomy (the owner said "now" to starting it); the owner may redirect.

## Goals

- `docs/guide/`, Markdown that reads on GitHub, one page per task area, an index page.
- Every control named exactly as the English interface names it (`locales/en/main.ftl`), and
  every behaviour checked against the code or the README, which is checked against the code.
- Settings, About gets a "User guide" link to the guide of the installed version
  (`https://github.com/Hixenov/Aria/blob/v<version>/docs/guide/README.md`), so the page a user
  opens describes the Aria they have.
- Released as 0.6.2, which is also the first update to check a release signature for real.

## Non-goals

- No translation in this version: English first. Russian and Armenian are the owner's call.
- No screenshots: none can be taken without running the built app, which this project does
  not do from here; text sketches of the window instead.
- The README keeps its sections; the guide links to them for fine print (exclusive mode,
  voice chat details) instead of copying them.

## Anti-goals

- A guide that promises what Aria does not do, or names a button that does not exist.
- Claiming a feature was checked by hand: the guide says once, on the index, that features
  are tested automatically and many not yet by hand.

## Approaches

1. Grow the README into the guide: one long page, already linked from GitHub's front page;
   but it mixes build notes with use, and is already 200 lines.
2. Pages in `docs/guide/` (chosen): readable on GitHub with no tooling, linkable from Aria per
   version, easy to translate later page by page.
3. A generated site (mdBook, GitHub Pages): nicer navigation, but a new tool and a deploy
   step, and a site that shows the latest version, not the one installed.

## Pages

`README.md` (index), `getting-started.md`, `library.md`, `playback.md`,
`favorites-and-playlists.md`, `spotify.md`, `lyrics.md`, `full-screen-and-mini-player.md`,
`appearance.md`, `desktop.md`, `soundboard-and-voice-chat.md`, `updates-and-your-data.md`,
`troubleshooting.md`.

## Code

- `settings-guide = User guide` in en, ru, hy, and in the i18n planned-key list.
- `about()` shows a hyperlink to `GUIDE_URL`, built with `concat!` from `CARGO_PKG_VERSION`.
- Tests: the URL names this version's tag and `docs/guide/README.md`; that file exists in the
  repository; every relative link between guide pages points at a file that exists.
