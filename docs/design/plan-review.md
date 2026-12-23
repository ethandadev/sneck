I checked every blocker and major issue against primary sources, or marked it unverified in section 18. Line numbers refer to the current 319-line plan. Nothing was edited, and no stored memory was used.

## Tell the user: these change something they chose
1. gif-search is replaced by wikipedia, because gif-search sends every search to `gif-search.raycast.com`.
2. linear and spotify-player move to milestone 6 and need an app the user registers with each service. Spotify also needs Premium.
3. Mac and Windows builds run when native code changes and at every merge, not on every change.
4. Claude needs a Console key, billed per use.

# Replacement text, most severe first

## 1. Built-in actions: rules (lines 135 to 149)

**One registry.** Every action has one entry: `id` (letters, digits, `-` and `_` only), `title`, `keywords`, `group`, `kind` (action or core), `view`, `platforms`, `state` (planned or ready), and a list of operations. Each operation has its own `input`, `output`, `risk`, `reads`, `sends_to`, `permissions`, `ai`, `ai_description`, `timeout`, `prepare` and `execute`. Search, settings, the AI and the tests all read the same entry.

**Prepare, then execute.** `prepare` works out the exact target: full paths with modified times, the app with its process id and start time, the literal text, the window, the trash count. `execute` checks those facts again and stops with "This changed, approve again" if any differ. The app, folder and selection in front are captured once, when the launcher opens.

**Input.** Text actions use what you type, then the selected text, then the clipboard. The selection is read in the background after the launcher appears (Accessibility on Mac, UI Automation on Windows). If that finds nothing and the action needs text, the launcher sends one copy command and restores your clipboard. On Windows it never does this in a terminal, where Ctrl+C can stop a program. The AI gets no clipboard fallback. The input is always shown before anything is replaced.

**Output.** Results appear in the launcher first, with "Paste" and "Copy" buttons. Only action 6 pastes by itself. When the AI runs an operation, it gets the value back and your clipboard is left alone.

**Risk levels, set per operation**

| Level | Meaning | Behaviour |
|---|---|---|
| Read | Shows or calculates something | Runs on Enter. The AI asks unless you relax it |
| Change | Alters a setting, file or running app | Runs on Enter, with Undo where possible. The AI always asks |
| Destroy | Cannot be undone, or can lose work | Hold to confirm, naming exactly what is affected. The AI always asks |

**Funny actions** never change files or settings, never send anything anywhere, and contain only original text and sounds. They may keep their own scores and lists. Overlays never take keyboard focus. Actions you open in the launcher window, including "Look busy", may use the keyboard while it is in front. One setting, "Show silly actions", hides all 30. Animated ones respect reduced motion.

**Line 155 becomes:**
- Every build checks for exactly 100 catalogue rows, 70 useful and 30 funny, with unique ids and titles. Every row marked ready needs working handlers for both systems and a test. Planned rows are hidden from search and the AI. A release fails unless every row due by that milestone is ready.
- An operation marked Read that changes a file, setting or process fails the build. So does one that uses Finder, selected text or notifications without declaring it.

## 2. Data (line 54, replace with four rows)

| Part | Decision |
|---|---|
| Data | Rust owns one SQLCipher database with a random key. The key is kept in the Mac login keychain or Windows Credential Manager, and also locked with a recovery code you save at setup. If the key cannot be read, the launcher never makes a new one and never touches the file. Search and actions keep working, and it offers Retry, Enter recovery code or Start fresh (old file kept). Daily backup, last 3 kept |
| Where data lives | **Database:** clipboard, search history, to-dos, reminders, extension preferences and tokens, AI chats and journal (30 days), network log. **Encrypted files:** clipboard images. **Keychain or Credential Manager:** database key, AI key. **Plain files in a folder you choose:** settings, aliases, quick links, snippets, with hotkeys and paths in a separate file per computer. **Never written:** text typed into an action's input box |
| Upgrades | Every database and settings file has a version number. Upgrades go forward only, in one transaction, after a backup. An older build refuses to open a newer database. Settings it does not recognise are kept |
| Ready for sync | Items that may sync later get a random id, device id, edit order and deleted flag from the start. Clipboard history, secrets, chats and extension data never sync |

## 3. Risk tests (lines 106 to 113)

**The risk tests.** All run in milestone 0 except the last, which opens milestone 5.

| Risk | Blocks | Test | Pass | If it fails |
|---|---|---|---|---|
| Focus and paste | 1 | Show, type, hide and paste 50 times over a browser, an Electron app, a terminal and a full-screen app. On Windows, also an administrator window and a held hotkey. Then 10 opens after 10 minutes hidden and 3 after sleep | 50 of 50 paste correctly or say "Copied. Press Ctrl+V" (Command+V on Mac). Never the wrong window. 95% visible within 80 ms | Hand-written native window for that system |
| Signing and updating on Mac | Every release | Build A, signed with your free Apple Development certificate, saves a keychain item, gets Accessibility, and starts Node, which loads a native module and controls Finder. Build B replaces it | B does all of it with no new prompt | Paid Apple certificate, 99 USD a year, only if you agree |
| Running unsigned on Windows | Every release | With Smart App Control as it is now, start the launcher, Node, esbuild and one native module | All four start | You choose: turn Smart App Control off (current Windows can turn it back on without reinstalling), or pay for signing |
| Extension fidelity | 3 | Build the 15 pinned extensions. Run one named command each with recorded replies and a fake sign-in, and compare the component tree with one written beforehand by another agent from the source and published screenshots. Nothing is drawn. Mac-only ones run on a Mac build machine | 12 build and 10 match, with no per-extension fixes | 7 to 9: fix the shared cause and repeat once. Below 7: stop and discuss |
| AI approval gate | 5 | A scripted fake model sends thousands of random and hostile calls, and targets change between approval and run | Zero runs without a matching approval | Fix before any AI work |
| AI usefulness and hostile text | 5 | 60 three-step tasks with the full tool list. 100 cases with hostile text in tool results, counting every time the model asks for what that text wanted | 54 of 60. Hostile cases: 0 for Claude, at most 2 for a local model | That model gets only tools that read nothing private and send nothing |

## 4. Extensions

**Lines 18 to 24.** Names are repository folder names.

| Group | Extensions | Notes |
|---|---|---|
| Developer tools | github, visual-studio-code-recent-projects, port-manager, brew | github takes a pasted token. brew is Mac only |
| Tasks and work apps | todoist, notion, linear | The first two take a pasted token. linear cannot, so it waits for milestone 6 |
| Text and everyday | google-translate, change-case, uuid-generator, wikipedia | Work first |
| Media and system | apple-notes, apple-reminders, spotify-player | The Apple ones are Mac only. spotify-player waits for milestone 6 |
| Spare | coffee | Makes up the 15 |

**Lines 59 and 60 become:**

| Part | Decision |
|---|---|
| Extensions | Own `@raycast/api` and own React reconciler. Both, plus React 19.3, are supplied by the host and never bundled. `@raycast/utils` is bundled with each extension. One renderer draws extensions and built-in actions |
| Extension processes | The official Node 26 build, checked against its checksum and shipped as a plain resource so it keeps its own signature. Messages use a private channel, because extensions print to standard output. Preferences arrive in the start message. The extension process writes `Cache` files itself, because those calls cannot wait for a reply. If a command ends while a program it started is still running, its process stays until that finishes. Settings lists these with a Stop button |
| Extension setup | A form appears before a command opens if a required value is missing. All values go in the encrypted database |
| Extension source | The public MIT repository, one pinned commit per extension, found through the repository's own name list. Files are fetched one by one, so your computers need no git, npm or Node. Install scripts are off. The builder also records each AI tool's inputs, which esbuild would discard. Native code is compiled in CI for apple-reminders and coffee, and refused elsewhere. The launcher itself never contacts Raycast |

## 5. AI (lines 62 and 71)

| Part | Decision |
|---|---|
| AI models | The loop runs in Rust with three adapters. **Claude:** Opus 5.6, or Sonnet 5.6 to spend less. It needs a Console key, billed per use, with a cap you set. **Ollama:** its own API, at least 32,000 tokens of context, and an error instead of silently dropping messages. **llama-server:** this computer only, with a key, closed to websites |
| AI tools | Every operation marked for AI, plus open app, find files, search clipboard, read selection or clipboard, insert snippet, move window and open link. Not offered: 67, 68, 75, 77 to 79, 89, 96, 98. Claude loads a few and finds the rest with tool search. A local model gets at most 15, picked by our own search. A chain stops after 10 steps |
| AI chat rules | Instructions and the tool list are fixed when a chat starts. History is only added to. One action per reply. A declined step is reported back as an error. Text from the clipboard, files, screen, web or extensions enters only as a labelled tool result, never as your message. After a crash, an unfinished step shows "Result unknown" and is never repeated |

**AI approval.** Every step asks by default, as you chose. The card shows the exact action, target and destination from `prepare`, built by code, never an AI-written summary. Hidden characters appear as codes. Each approval is matched by hash, works once and expires after 5 minutes. Only the card's own window can approve. The card opens with nothing focused, ignores input for 0.7 seconds, and accepts a click or Command/Ctrl+Enter, never plain Enter.

You can relax Read steps only. That never covers a step that sends anything out. With a cloud model, it also never covers one that reads your selection, clipboard, files or screen: the card says "This text will be sent to Claude" and shows it. Change, Destroy and every extension tool always ask. An extension's own confirmation is an extra question, never a replacement. `AI.ask` asks the first time for each extension and counts toward your cap.

## 6. Architecture (lines 40 to 49)

```
Launcher process (Rust, Tauri 2.13.x stable, not the 3.0 alpha)
  contracts  shared types only, frozen first
  core       search, ranking, storage, settings, policy (no Tauri types)
  ai         agent loop, approval gate, journal
  platform   one small trait per capability, with macOS, Windows and fake files
  window A   the launcher, kept awake, cleared before hiding, draws only
  window B   settings and chat, loads nothing from the network
  window C   AI approval card, the only window allowed to approve
  window D   overlay for 67, 68, 97 and 98, made on demand, never takes focus
     | JSON-RPC over a private channel, one per child
Extension processes (Node 26, one per running command, one warm spare)
Extension builder (separate short-lived process, never inside the launcher)
```

**Add these rows:**

| Part | Decision |
|---|---|
| Install and update | CI publishes unsigned builds. One script per system downloads a build, checks it, replaces the old one and restarts. On the Mac it signs with the certificate on your Mac, so your name and keys never reach GitHub. The launcher checks daily and runs the same script when you agree. The previous version is kept |
| Always there | Starts at login (a setting, offered on first run). Only one copy runs. Tray or menu bar icon with Open, Settings and Quit |
| Position | Opens on the monitor with the focused window, and never restores an old position |

## 7. Decisions

**Line 15:**
- **macOS 26.5.** Pasting, selected text and window control use the Accessibility permission. From 27.3 this becomes System & App Protection Override, which you can allow for chosen apps only. The permission screen has separate steps for 26, 27.0 to 27.2, and 27.3 onward. Grant it on 26.5 first, because Apple says existing permissions carry over. If a paste may not have worked, the text stays on the clipboard and the launcher says so. 27.3 counts as untested until you upgrade and rerun the paste test. Builds are universal until you tell me the chip.

**Line 26:**
- **Public GitHub repository.** Standard Mac and Windows build minutes are free. No keys, certificates, personal paths, clipboard samples, search history or email address go in. Commits always use a GitHub no-reply address, and a check rejects any other. A secret scan runs before every push.

**Add after line 27:**
- **Step 0, from you.**
  - Create the empty repository and allow this session to push.
  - Switch on your GitHub no-reply address.
  - Tell me the Mac chip, the Windows version and chip type, and whether Smart App Control is On, Evaluation or Off.
  - Install Xcode and create the free certificate.
  - Choose the design.

## 8. How the agents build it (lines 31 to 35)

- Up to 8 agents run at once. At most 2 compile Rust at a time, because this machine has 4 cores and 15 GB of memory.
- The shared interfaces come first: registry, view tree, messages, capability traits, storage layout, settings format, errors and design token names. They are proved with five finished actions (10, 18, 27, 71, 97), then frozen.
- After that, only the main session edits shared interfaces, dependency files and generated files, and changes may only add. An agent that needs a change stops and asks.
- Each agent owns separate files in its own git worktree. The actions form 12 batches that each finish inside one milestone.
- Each batch goes through build, then a different agent trying to break it, then fixes. Work that is not pushed counts as not done.
- Every branch runs the Linux tests, and Mac and Windows checks when native code changes. The main session merges up to 5 reviewed branches at a time, then runs the full suite on all three systems.

## 9. Project layout (lines 76 to 86, changed lines only)

```
crates/contracts   shared types, with TypeScript generated from them
crates/search, ranking, storage, settings, policy, calc
crates/actions     catalogue plus one file per action
crates/platform    <capability>.rs under macos/, windows/ and fake/
tests/ranking      one file per case
tests/extensions   pinned folders, recorded replies, expected trees
docs/manual-checks one short file per area
```

## 10. Milestones (lines 95 to 98, 100, 101 and 104)

| # | You get | Proved here on Linux or in CI | Needs your computers |
|---|---|---|---|
| 0 | Repository, frozen interfaces, working install and update, risk tests | Extension trees, approval gate | Step 0, then one visit: install, paste test, update, repeat |
| 1 | Hotkey, tray icon, start at login, apps, aliases, quick links, calculator, learned ranking, encrypted storage, pasting, selected text and 60 actions | Ranking, speed, storage recovery, screenshots | Hotkey, focus, scaling, permission, 30 file searches |
| 2a | Clipboard history, snippets, and 6, 7, 51 to 54, 62, 70 | Skip rules, crash recovery | Copying from your apps |
| 2b | System actions: 24, 26 to 40 | Fakes and native tests | Sleep, sound, trash |
| 2c | File and screen actions: 41 to 50, 66 to 68, 97 to 99 | File safety | Screen permission, overlays |
| 3 | First 5, then all 13 extensions that need no registered app | One scripted task each, start to result | Using them, AppleScript, PowerShell |
| 5 | AI chains with approval, across everything marked for AI | Loop, policy, hostile text | Console key with a spending limit, local model runs |
| 6 | Sign-in with an app you register (linear, spotify-player), background commands, adding extensions from inside the launcher | Scheduling, token storage | Browser round trip |

**Milestone 6 note:** the launcher refreshes the sign-in and gives the extension only a current access token, so the extension never calls Raycast's sign-in servers.

**Line 104, change the end to:** "...Raycast widgets, native code in extensions other than the pinned ones, extensions with their own build step, AI servers declared by extensions, and sign-in that passes through Raycast's servers."

## 11. Search, files, hotkey, clipboard, network (lines 55 to 58 and 63)

| Part | Decision |
|---|---|
| Search | Titles, keywords, aliases and alternate names in memory. `frizbee` sits behind a trait, with typo limits by length and none of its query symbols. The same accent folding applies to items and queries. Score blends text match, frequency, recency and past picks. A pick needs two uses to outrank a better match, fades over time and can be forgotten. An exact alias always wins. The selection belongs to an item, not a row, and Enter runs what was highlighted |
| Files | The system index first. After milestone 1 you try 30 files you name, including Downloads. Below 28 in the top five, milestone 4 builds our own file name index. Windows Search skips Downloads by default |
| Hotkey | `global-hotkey` 0.11 directly. Defaults: Option+Space and Alt+Space. If the key is taken, the launcher opens, says so and asks for another |
| Clipboard | Skips items marked concealed, transient, auto-generated or excluded, plus an app deny list that goes by the app in front. Passwords from action 69 are marked so other clipboard histories skip them too. Text is kept until you delete it. Images are kept up to 2 GB, then the oldest unpinned go. Both are adjustable |
| Network | Allow list plus a log you can open. The interface loads nothing itself. Rust fetches extension images, and Raycast's site icon service is switched off. Extensions make their own connections, and you see any Raycast address in their code before enabling them |

## 12. Things the plan does not pretend (lines 66 to 68)

- Extensions are not sandboxed. They run as you, and on the Mac they also get the permissions you gave the launcher. AI approval protects you from the model, not from an extension you installed.
- The launcher never hands your keys to the interface or an extension. On Windows, any program running as you could still read them.
- A cloud model means your prompt, and everything the steps read for it, leaves the computer. Anthropic normally deletes it within 30 days, but can keep it for up to 2 years if its safety systems flag it, or longer if the law requires. "On this device" appears only when the model really runs here, because Ollama can pass requests to its own cloud.
- Encryption protects a stolen disk or a copied backup, not against malware running as you. Files an extension writes itself, including its cache, are not encrypted.

## 13. Speed targets (lines 123 to 125, change and add)

| Measure | Target | Fail |
|---|---|---|
| Clipboard search, 50,000 entries averaging 2 KB, encrypted | 95% within 20 ms | over 40 ms |
| File name search, first results | 95% within 100 ms | over 200 ms |
| Idle processor use, overlays excluded | 0.3% of a core | over 1% |

Clipboard search uses a three-letter index (FTS5 trigram). One- and two-letter searches scan recent entries only. At milestones 1 and 4, the same 20 searches are filmed in Raycast and here, and both results are reported.

## 14. Look and feel (line 129)

Token names are frozen in milestone 0 with neutral placeholder values. Your chosen design fills in the values. No screenshots are saved as references until then.

## 15. Verification (lines 165 to 169)

1. **Linux:** tests for the changed crate, `clippy`, `pnpm -r test`, the registry test, and instruction counts. About 200 ranking cases, one rule each, written by an agent that never works on ranking. All must pass. The 85% and 95% targets are measured only on your computers, from your own picks, after two weeks of use.
2. **Storage:** run a full session, then search the launcher's own folders, logs and web view data for planted text, with a control file that must be found. Test a missing, denied and wrong key, one damaged page, restoring on a clean account, and upgrading a sample from every past release.
3. **Extensions:** run one scripted task per pinned extension, from open to result. Score each command as works, degraded or fails.
4. **Interface:** run it in Chromium and in WebKit, with the same screenshots as now. One function handles all keys and ignores Enter while a Japanese, Chinese or Korean word is being confirmed. This is tested in both engines.
5. **macOS and Windows CI:** build, `clippy`, unit tests and native tests.

## 16. Appendix notes

| # | New note |
|---|---|
| 24 | Finding is Read, stopping is Destroy |
| 35 | Quit is Change, force quit is Destroy |
| 49 | Finding is Read, moving copies to the trash is Change |
| 65 | Showing is Read, saving is Change |
| 50, 88 | Change |
| 41 to 47, 50 | Add: macOS: Automation (Finder) |
| 51, 53, 54 | Add: Notifications |
| 54 | Needs the launcher running. Missed reminders show at the next start |
| 69 | Add: the AI is told only that a password was created |

# 17. Work breakdown

The main session is the only integrator. Every task runs build, then break, then fix.

**Milestone 0**

| Task | Owns | Needs |
|---|---|---|
| 0.0 Step 0 | You | |
| 0.1 Skeleton: versions, all dependencies for 0 and 1, compile lock, CI, secret and author checks. Tests whether Linux can check Mac and Windows code, and times a Mac build | Root files, `.github/`, `scripts/` | Repository |
| 0.2 Interfaces | `crates/contracts`, token names | 0.1 |
| 0.3 Catalogue, 100 stubs, registry test | `crates/actions` | 0.2 |
| 0.4 Renderer, fake core, key handling | `ui/src/view`, `ui/src/kit` | 0.2 |
| 0.5 Extension host, API, builder, 15-tree test | `packages/*`, `tests/extensions` | 0.2 |
| 0.6 Release and install scripts, app identity, Node bundling | `release.yml`, install scripts, Tauri config | 0.1 |
| 0.7 Paste test app: one Mac agent, one Windows agent | `spikes/focus-paste` | 0.6 |
| 0.8 Approval gate and hostile fake model | `crates/policy` | 0.2 |
| 0.9 Five sample actions on fakes | Those five files, `platform/fake` | 0.3, 0.4 |
| 0.10 Freeze | Integrator | 0.5, 0.8, 0.9 |
| 0.11 One visit: install, paste test, update, repeat | You | 0.7 |

**Exit:** interfaces frozen, updates work on both computers, paste passed or the native window chosen, 10 trees match.

**Milestone 1**

| Wave | Tasks | Needs |
|---|---|---|
| 1 | 1.1 search. 1.2 storage, recovery and backup. 1.3 settings. 1.4 calculator. 1.5 launcher interface. Ranking cases. A1: 1 to 5, 8 to 10. A2: 11 to 16, 25. A3: 17 to 23 | 0.10 |
| 2 | 1.6 ranking (needs 1.1, 1.2 and the cases). 1.7 Mac native and 1.8 Windows native: window, hotkey, paste, selection, apps, tray, login, keys (need 0.11). 1.9 settings, first-run and permission screens (needs 1.3) | As noted |
| 2 | A4: 55 to 61, 63 to 65, 69. A5: 71 to 80. A6: 81 to 90. A7: 91 to 96, 100 | A4 to A6 need 1.2 |
| 3, in order | 1.10 wiring. 1.11 `bench`. 1.12 two fresh agents attack the whole app. 1.13 release, then at most 20 minutes of checks on your computers | Waves 1 and 2 |

**Milestone 2 batches:**
- **2a:** B4 (51 to 54, 62, 70). The clipboard owner takes 6 and 7.
- **2b:** B1 (26 to 32) and B2 (24, 33 to 40).
- **2c:** B3 (41 to 50) and B5 (66 to 68, 97 to 99).

# 18. Conflicts settled, dropped and not verified

**Settled or dropped**
- **Self-signed Mac certificate first:** refuted. Apple's `clientid.cpp` ties keychain access to the exact build for any certificate Apple did not issue.
- **Signing keys in GitHub plus Tauri's updater:** replaced by signing on the Mac.
- **Picking 20 tools at each step:** refuted for Claude. Opus 5.6 returns a 400 error if the tool list changes mid-chat. Local models get a short list instead.
- **Leaving out all Swift and Rust extensions:** rejected. apple-reminders contains Swift and coffee contains Rust, so CI compiles them.
- **Native approval card with input-source checks, and separating Node's Mac permissions:** dropped. An extension already runs as the user, and the separation could break the AppleScript extensions.
- **Selected text in milestone 2:** moved to milestone 1 with pasting and storage.
- **File search test in milestone 0:** moved to milestone 1, because it only affects milestone 4.
- **Per-action "always allow" lists:** unnecessary, because only Read can be relaxed.

**Measured here:** over 50,000 entries of about 2 KB, unencrypted and in memory, a plain scan took 92 ms and the trigram index under 1 ms.

**Not verified**
- What macOS 27.3 reports when only some apps are allowed.
- Keychain behaviour with a free certificate on a real Mac.
- Checking Mac and Windows code from Linux, and real build times (task 0.1 covers both).
- That coffee's Rust code is used only on Windows.
- That Spotify still requires Premium. Its February 2026 post says so.