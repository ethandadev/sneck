# Sneck

A private, local launcher for macOS (Apple silicon) and Windows 11, built from scratch with its own name, look, artwork and jokes. It is not a copy of any other launcher and contains no code from one. It can run open-source Raycast extensions through its own implementation of the public interface they call. It is not affiliated with Raycast.

Where documents disagree: this plan wins, then `design/action-rules.md`, then `design/plan-review.md` and `design/look-and-feel.md`.

## Architecture

```
Launcher process (Rust, Tauri 2.13.x stable)
  contracts  shared types only, frozen first
  core       search, ranking, storage, settings, policy (no Tauri types)
  ai         agent loop, approval gate, journal
  platform   one small trait per capability: macOS, Windows, fake
  window A   the launcher, kept awake, cleared before hiding, draws only
  window B   settings and chat, loads nothing from the network
  window C   AI approval card, the only window allowed to approve
  window D   overlays for 66 to 68, 97 and 98, made on demand
  window E   the short message strip after the launcher hides, for 8 seconds,
             never takes the keyboard
     | JSON-RPC over a private channel, one per child
Extension processes (Node 26, one per running command, one warm spare)
Extension builder (separate short-lived process)
```

| Part | Decision |
|---|---|
| Data | One SQLCipher database with a random key, kept in the Mac login keychain or Windows Credential Manager and also locked with a recovery code you save at setup. If the key cannot be read, never make a new one and never touch the file: search and actions keep working, and it offers Retry, Enter recovery code, or Start fresh (old file kept). Daily backup, last 3 kept |
| Where things live | Database: clipboard, history, to-dos, reminders, timers, tracked time, saved lists, plant, rates, extension data, chats, journal, network log. Encrypted files: clipboard images. Keychain: database key, AI key. Plain files in a folder you choose: settings, aliases, quick links, snippets |
| Upgrades | Versioned, forward only, one transaction, after a backup. An older build refuses a newer database |
| Search | Titles, keywords and aliases in memory. `frizbee` matcher behind a trait, accents folded. Score blends text match, frequency, recency and past picks. An exact alias always wins. The selection belongs to an item, not a row, so late results never change what Enter does |
| Calculator | Arithmetic and percentages only. Typing a unit, currency, time zone, date, timestamp, number base or color shows the matching action's answer. Nothing goes online while you type |
| Files | System index first (Spotlight, Windows Search). You try 30 files you name. Below 28 in the top five, milestone 4 builds our own name index |
| Hotkey | `global-hotkey` 0.11 directly, because the current Tauri plugin can report success for a key that never fires. Option+Space and Alt+Space. If taken, it says so and asks for another |
| Clipboard | Skips items marked concealed, transient or excluded, plus an app deny list. Text kept until you delete it, images up to 2 GB |
| Extensions | Own `@raycast/api` and React reconciler. The extension sends a tree and our interface draws it. `@raycast/utils` is a dependency of the extensions and is bundled with them |
| Extension source | The public MIT repository at a pinned commit, fetched file by file, install scripts off. The launcher itself never contacts Raycast. An extension might, and any Raycast address in its code is shown before you enable it |
| AI models | Rust loop with three adapters. Claude: Opus 5.6, or Sonnet 5.6 to spend less. Ollama. llama-server on this computer only |
| AI tools | Every operation marked for AI, plus open app, find files, search clipboard, insert snippet, move window, open link. A local model gets at most 15. A chain stops after 10 steps |
| Network | One outbound client refuses undeclared addresses and feeds a log you can open |
| Install and update | CI publishes unsigned builds. One script per system downloads, checks, replaces and restarts. The Mac script signs on your Mac, so your name and keys never reach GitHub. The previous version is kept |
| Always there | Starts at login (offered on first run), one copy only, menu bar or tray icon |

**What the plan does not pretend**
- Extensions are not sandboxed. They run as you, with the permissions you gave the launcher. AI approval protects you from the model, not from an extension you installed.
- With a cloud model, your prompt and everything its steps read leaves the computer. Anthropic normally deletes it within 30 days, longer if flagged or required by law. Only a local model keeps it here.
- Encryption protects a stolen disk or copied backup, not against malware running as you.
- WebView2 on Windows sends Microsoft required diagnostic data, so the wording is "this action sends", never "nothing leaves".
- Lower memory use than Raycast is not promised. It is measured.

**AI approval.** The card shows the exact action, target and destination, built by code. Approval is matched by hash to the resolved target, works once and expires after 5 minutes. The card opens with nothing selected and ignores input for 0.7 seconds. You pick a row, then press Enter. Destroy steps need a fresh 1.2 second hold, and a tap does nothing. Change, Destroy and every extension tool always ask. Relaxing Read never covers a step that sends something out, or reads private content for a cloud model.

## Look and feel

**The idea.** A heavy line runs down the window: left is this computer, right is everywhere else. The selected row is a solid bar whose length shows how far Enter reaches. It stops short of the line when it only shows something, touches it when it opens or changes something, and crosses it only when something leaves the computer.

```
│  weather [Lisbon]|                                                   ┃     │
│  Sends Lisbon to api.open-meteo.com. It sees your internet address.  ┃     │
│▓▓ (i) Check the weather ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓ Look up, Enter ▌ ░ ↗ ▌│  crosses
│   (i) Convert a time zone                                            ┃     │
```

- **Window:** 832 x 512, opaque, never resizes while open. Nine 40 px rows. Extensions get the full 784 px and a dashed line.
- **Type:** Atkinson Hyperlegible Next and Mono (OFL 1.1, bundled). Sizes 12, 14, 16, 20, 24, 40. Weights 400 and 600.
- **Icons:** Lucide, 20 px, 1.5 px stroke. No Raycast names, logos or artwork.
- **Scales:** spacing 4 to 128, controls 32, 40, 48, radius 4, 8, 12, three shadow levels.

| Token | Light | Dark | Lowest contrast |
|---|---|---|---|
| `ground.inside`, `ground.outside` | `#F7FAFB`, `#C8D3D6` | `#1A282B`, `#081113` | |
| `text` | `#081113` | `#ECF2F4` | 10.95 |
| `text.secondary` | `#54676C` | `#9FAEB2` | 5.25 |
| `border.control` | `#76888D` | `#76888D` | 3.27 |
| `line`, focus ring | `#1A282B` | `#DCE5E7` | 9.94 |
| `ink` (the bar) | `#1A282B` | `#9FAEB2` | 6.63 |
| `leave`, the only accent | `#065D6D` | `#84DBE5` | 4.91 |
| `danger` | `#A3231E` | `#FCADA2` | 6.29 |
| `warning` | `#744E07` | `#F2C36A` | 6.39 |
| `success` | `#206133` | `#92DCA1` | 6.53 |

`leave` means "this leaves the computer" and nothing else, and a style check enforces it. Opening, typing and late results never animate. Reduced motion is respected everywhere. While an input method is composing, no key runs anything.

## Rules for the 100 actions

- **One registry.** Each action has one entry with `id`, `title`, `keywords`, `group`, `platforms`, `reach`, `undo`, and a list of operations. Each operation has its own `risk`, `permissions`, `sends_to`, `ai`, `state`, `prepare` and `execute`.
- **Prepare, then execute.** `prepare` works out the exact target. `execute` checks it again and stops with "This changed, approve again" if anything differs.
- **Input.** What you type, then the selection, then the clipboard, always shown first. Action 6 uses only the clipboard and 7 uses clipboard history. Of the funny ones, only 83 and 91 to 95 read either.
- **Output.** Shown in the launcher first, with Paste and Copy. Only action 6 pastes by itself. None copies by itself.
- **Network.** Only 62 and 70 contact the internet.
- **Funny actions** change no files or settings and send nothing. Only 74 and 76 save anything. One setting hides all 30.

| Level | Meaning | Behavior |
|---|---|---|
| Read | Shows or calculates something | Runs on Enter |
| Change | Alters a setting, file, app or device, saves something you asked to keep, opens a program, or types into another app | Runs on Enter, with Undo where possible |
| Destroy | Cannot be undone, or can lose work | Hold to confirm, naming what is affected |

On macOS, reading selected text and Paste need Accessibility. From 27.3 that becomes System & App Protection Override. Without it, typing, the clipboard and Copy still work.

## Project layout

```
crates/contracts   shared types, TypeScript generated from them
crates/search, ranking, storage, settings, policy, calc, ai
crates/actions     catalog.toml, spec/ and one file per action
crates/platform    <capability>.rs under macos/, windows/, fake/
apps/desktop       src-tauri/ (thin shell), ui/ (React, tokens.css)
packages/extension-api, extension-host, extension-builder
tests/ranking      one file per case
tests/extensions   pinned folders, recorded replies, expected trees
docs/manual-checks one short file per area
```

Each action has a full specification in `crates/actions/spec/`: the method per system, edge cases and an exact test.

## How the agents build it

- Up to 8 agents run at once, at most 2 compiling Rust, because this machine has 4 cores and 15 GB of memory. The rest queue.
- Shared interfaces come first, proved with five finished actions (10, 18, 27, 71, 97), then frozen. After that only the main session edits them, and only by adding.
- Each agent owns separate files in its own git worktree. Each batch is built, attacked by a different agent, then fixed. No agent signs off its own work.
- Linux tests run on every branch. Mac and Windows builds run when native code changes and at every merge. The main session merges at most 5 reviewed branches at a time.

## Milestones

| # | You get | Proved on Linux or in CI | Needs your computers |
|---|---|---|---|
| 0 | Repository, frozen interfaces, working install and update, risk tests | Extension trees, approval gate | One visit: install, paste test, update, repeat |
| 1 | Hotkey, tray, apps, aliases, quick links, calculator, learned ranking, encrypted storage, pasting, 58 actions | Ranking, speed, recovery, screenshots | Hotkey, focus, scaling, permission, 30 file searches |
| 2a | Clipboard history, snippets, 9 actions: 6, 7, 51 to 54, 59, 62, 70 | Skip rules, crash recovery | Copying from your apps |
| 2b | 17 system actions: 24, 26 to 40, 64 | Fakes and native tests | Sleep, sound, trash |
| 2c | 16 file and screen actions: 41 to 50, 66 to 68, 97 to 99 | File safety | Screen permission, overlays |
| 3 | First 5, then 13 extensions | One scripted task each | Using them |
| 4 | Files in the main search, window moves | Blending rules | Index quality, placement |
| 5 | AI chains with approval | Loop, policy, hostile text | Key or local model |
| 6 | Linear and Spotify through your own registered apps, background commands, adding extensions inside the launcher | Scheduling, token storage | Browser sign-in |
| 7 | Optional encrypted sync through a folder you choose, custom themes | Two-device tests | One real sync |

**Left out of version one:** snippet expansion while typing, replacing the Windows key, browser tab control, dictation, Raycast widgets, extensions with their own build step or AI servers, native extension code beyond the pinned ones, and sign-in that passes through Raycast's servers.

**First extensions** (repository folder names): github, visual-studio-code-recent-projects, port-manager, brew (Mac), todoist, notion, google-translate, change-case, uuid-generator, wikipedia, apple-notes (Mac), apple-reminders (Mac), coffee. In milestone 6: linear, spotify-player. gif-search was dropped because it sends every search to a Raycast server.

## Work breakdown

**Milestone 0**

| Task | Owns | Needs |
|---|---|---|
| 0.1 Skeleton, dependencies, CI, secret and author checks | Root files, `.github/`, `scripts/` | Repository |
| 0.2 Interfaces | `crates/contracts`, token names | 0.1 |
| 0.3 Catalog, 100 stubs, registry test, specs copied in | `crates/actions` | 0.2 |
| 0.4 Renderer, fake core, key handling | `ui/src/view`, `ui/src/kit` | 0.2 |
| 0.5 Extension host, API, builder, 15-tree test | `packages/*`, `tests/extensions` | 0.2 |
| 0.6 Install and update scripts, app identity, Node bundling | `release.yml`, install scripts | 0.1 |
| 0.7 Paste test app, click-through overlay test | `spikes/` | 0.6 |
| 0.8 Approval gate and hostile fake model | `crates/policy` | 0.2 |
| 0.9 Five sample actions | Those files, `platform/fake` | 0.3, 0.4 |
| 0.10 Freeze | Main session | 0.5, 0.8, 0.9 |

**Milestone 1**

| Wave | Tasks |
|---|---|
| 1 | Search, storage and recovery, settings, calculator, launcher interface, ranking cases. Actions 1 to 5 and 8 to 10. Actions 11 to 16 and 25. Actions 17 to 23 |
| 2 | Ranking, Mac native, Windows native, settings and first-run screens. Actions 55 to 58, 60, 61, 63, 65, 69. Actions 71 to 80. Actions 81 to 90. Actions 91 to 96 and 100 |
| 3 | Wiring, `bench`, two fresh agents attack the whole app, release, at most 20 minutes of checks by you |

## Risk tests

| Risk | Test | Pass | If it fails |
|---|---|---|---|
| Focus and paste | Show, type, hide, paste 50 times over a browser, an Electron app, a terminal and a full-screen app | 50 of 50 paste correctly or say to press the keys. Never the wrong window. 95% visible within 80 ms | Hand-written native window for that system |
| Mac signing and updating | Build A gets its permissions and saves a key. Build B replaces it | No new prompt | With a free account, move to the paid certificate if you agree |
| Unsigned on Windows | Start the launcher, Node, esbuild and a native module. Reads Smart App Control for you | All start | You choose: turn Smart App Control off, or pay for signing |
| Extensions | Build 15 from source and compare each component tree with one written beforehand | 12 build, 10 match, no per-extension fixes | 7 to 9: fix the cause, repeat once. Below 7: stop and discuss |
| AI approval gate | Thousands of hostile calls, with targets changing between approval and run | Zero runs without a matching approval | Fix before any AI work |
| AI usefulness | 60 three-step tasks, 100 hostile texts, before milestone 5 ships | 54 of 60. Hostile requests: 0 for Claude, at most 2 for a local model | That model gets only tools that read nothing private and send nothing |

## Speed targets

Targets I chose, not measurements.

| Measure | Target | Fail |
|---|---|---|
| Hotkey to visible | 95% within 50 ms | over 80 ms |
| Keystroke to results drawn | 95% within 33 ms | over 50 ms |
| Search over 100,000 items | 99% within 8 ms | over 15 ms |
| Clipboard search, 50,000 entries | 95% within 20 ms | over 40 ms |
| File name search, first results | 95% within 100 ms | over 200 ms |
| Idle processor use | 0.3% of a core | over 1% |

## Verification

1. **Every branch, Linux:** `cargo test`, `cargo clippy -- -D warnings`, `pnpm -r test`, about 200 ranking cases that must all pass, and instruction counts.
2. **Registry test:** exactly 100 rows, 70 useful and 30 funny, unique ids and titles. Every ready operation has handlers for both systems and a test. A Read operation that changes something fails the build. A milestone cannot release until every action due is ready.
3. **Exact answers:** published test data for Base64 (RFC 4648), UUID (RFC 9562), JWT (RFC 7519), MD5 (RFC 1321), SHA (NIST files), WCAG contrast and IANA time zones. Round-trip tests with emoji, right-to-left, empty and huge input.
4. **Storage:** search the launcher's folders for planted text and find none. Missing, denied and wrong key, a damaged page, a kill during a write, and a restore on a clean account.
5. **Interface:** Chromium and WebKit against a fake core, with screenshots in light and dark, at 200% zoom, with long text, and in empty, loading and error states. I look at each one.
6. **Extensions:** one scripted task per pinned extension, scored works, degraded or fails.
7. **Mac and Windows CI:** build, `clippy`, unit and native tests.
8. **Your computers:** the list below and one `bench` run per milestone.

**Manual checks**
- Permissions: remove them all, then run 6, 29, 41, 51 and 68. Each names what it needs. Opening the launcher never asks.
- Update over the old build. 6, 29 and 68 work with no new prompt.
- Run 6 in a browser, a document and a terminal. In a Windows administrator app it must not claim success.
- Copy a password from 69. It is not in the launcher's history or Win+V.
- Run 30, 64, 94 and 99 on speakers and headphones, and while muted. Run 32 during a real call.
- Start 51, 52, 54 and 59, then sleep the computer. Each alert appears once on wake.
- Leave a document unsaved, then run 35, 36 and 31. Each lets you save or cancel.
- Delete test files, then run 33. Let go early once, then hold.
- Keep a file open on a USB drive and run 34. Run 40 during a large copy.
- Use phone photos in 42, 45 and 46, scanned PDFs in 47, and a phone camera on a code from 65.
- Run 66 to 68, 97 and 98 on a second screen at another scale.
- Read every line of the 30 funny actions for tone.

**Not yet known, tested early:** clicks passing through overlays, the Mac lock call on 26.5 (27), text recognition on Windows (68), restart and shut down events (31), and alerts after sleep.

The 100 actions are specified in `crates/actions/spec/`.
