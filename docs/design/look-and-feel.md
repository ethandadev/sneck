## Look and feel

**The idea.** A heavy line runs down the window: left of it is this computer, right of it is everywhere else. The selected row is a solid bar that enters from the left edge, and its length shows how far Enter reaches before you press it.

- **Stops short of the line:** it only shows you something. **Touches the line:** it opens or changes something here. **Crosses through a gap:** something leaves the computer.
- A sneck is a door latch, so the working name is **Sneck**. A web search found no launcher with that name, and it has had no trademark check.
- **Icon:** a thick upright with a gap in it, and a heavy bar lifted at an angle just short of the gap. It is one flat color with no box around it. Only the packaged icon sits on a solid tile, `#1A282B` with the mark in `#ECF2F4`, because without one it looks like a disabled app. On a dark Windows taskbar the tile disappears and the mark stands alone, which is accepted, so in the Windows icon the mark fills at least three quarters of the tile's width. Test it at 16 px beside the sidebar, slider and dark mode symbols.
- **Logo test:** a launcher that cannot say what each action touches could not draw the bar honestly.

```
MAIN SEARCH, three moments. (i) is an icon, [ ] marks words that will leave, hosts are examples
┌──────────────────────────────────────────────────────────────────────┰─────┐
│  tim|                                                                ┃     │  you type here, 24/32
│  Shows a time in other cities. Changes nothing.                      ┃     │  what Enter does, 14/20
│▓▓ (i) Convert a time zone ▓▓▓▓▓▓▓▓▓▓▓▓ Show, Enter ▌                 ┃     │  stops short
│   (i) Start a timer                                                  ┃     │
│   (i) Timesheet.xlsx                                  Documents      ┃     │
├──────────────────────────────────────────────────────────────────────╂─────┤
│  Opens ~/Documents/Timesheet.xlsx.                                   ┃     │
│▓▓ (i) Timesheet.xlsx ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓ Open, Enter ▌┃     │  touches the line
├──────────────────────────────────────────────────────────────────────╂─────┤
│  weather [Lisbon]|                                                   ┃     │
│  Sends Lisbon to api.open-meteo.com. It sees your internet address.  ┃     │
│▓▓ (i) Check the weather ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓ Look up, Enter ▌ ░ ↗ ▌│  crosses
│   (i) Weather radar, a quick link                     radar.example     ↗  │
└──────────────────────────────────────────────────────────────────────┸─────┘
AI APPROVAL CARD, its own window. The choices are rows with the same bar
┌──────────────────────────────────────────────────────────────────────┰─────┐
│  Claude asks to run step 2                           Request 4F2A    ┃     │
│  You asked   "Who was in the thread I copied? Add them to my note."  ┃     │
│  Done        1  Your question went to Claude                         ┃14:02│  a time means it already left
│  Now         2  Extract links and emails                             ┃     │
│  Reads       The text you copied at 14:01, 640 characters   Show all ┃     │
│  Does        Lists every address found. Changes nothing.             ┃     │
│  With        kind = emails   source = clipboard                      ┃     │  exact values, monospaced
│  Then        Claude gets the result only if you send it              ┃     │
│▓▓ Run it, then show me the result ▓▓▓▓▓▓▓▓▓▓ Enter ▌                 ┃     │  starts here
│   Run it and send the result to api.anthropic.com                       ↗  │  kept there up to 30 days
│   Skip this step                                                     ┃     │
│   Stop the whole task                                 Esc            ┃     │
├──────────────────────────────────────────────────────────────────────╂─────┤
│  Destroys    214 items, 3.2 GB. This cannot be undone.      Show all ┃     │  the same card, Empty the trash
│▓▓ Skip this step ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓ Enter ▌                 ┃     │  starts here
│▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒| Hold to destroy 214 items                   ┃     │  grows while held, runs at the line
└──────────────────────────────────────────────────────────────────────┸─────┘
```

**Main search.** The window is 832 x 512, opaque, and never resizes while open: 784 inside, 48 outside, nine 40 px rows. The line, the sentence and the list never move. Cmd or Ctrl with 1 to 9 runs a visible row. Tab swaps the list for that item's other actions. Nothing is selected until you type or press Down. The pointer selects only after it really moves, and Enter waits for the last key you typed.
**Approval card.** Code writes every word. Values wrap and are never cut, and hidden characters show as codes. Running stays off until the last value has been on screen. Keys count only 500 ms after the card appears and once all keys are up. The request number is the start of the approved hash, and the log shows the same one.
**Extensions** get the full 784 px and a dashed line, with "This extension connects on its own. Sneck cannot see where." Rows keep icons, sections and accessories. Grids keep the columns and shape they ask for. A detail pane sits beside its list, with metadata below the text. Dropdowns sit at the end of the search line, forms scroll in one column, and more items load as a last row. Action panels and submenus open with Tab, Cmd+K or Ctrl+K. Toasts use the sentence line, alerts use choice rows, and closing messages use the undo strip. Extension actions never promise an undo.
**States.** Every control has all eight states. Disabled ones say why, loading ones keep their width, and errors say what failed and whether anything left first. No results: "Nothing is called qzx. Press Tab to search inside files." Partial: "Still looking in files", always as the last row. Undo stays for 8 s in a 360 x 48 strip that never takes focus.
**Access.** Screen readers hear "Check the weather. Sends Lisbon to api.open-meteo.com. 1 of 2" after 300 ms of rest. At 200% zoom a 1366 x 768 screen still fits five rows, by calculation. While an input method is composing, it owns every key and nothing runs.

| Token | Light | Dark | Contrast, light / dark (WCAG formula, rounded down) |
|---|---|---|---|
| Neutrals 1 to 11 | `#F7FAFB` `#ECF2F4` `#DCE5E7` `#C8D3D6` `#9FAEB2` `#76888D` | `#54676C` `#394B50` `#27373B` `#1A282B` `#081113` | One ramp for both themes, tinted toward the accent |
| `ground.inside`, `ground.outside` | `#F7FAFB`, `#C8D3D6` | `#1A282B`, `#081113` | 1.45 / 1.25 apart, so the line marks the edge |
| `ground.hover`, also menus in dark | `#ECF2F4` | `#27373B` | Menus in light use `ground.inside`. Both have a control border |
| `text` | `#081113` | `#ECF2F4` | Inside 18.20 / 13.43, hover 16.88 / 10.95, outside 12.49 / 16.88 |
| `text.secondary` | `#54676C` | `#9FAEB2` | Inside 5.66 / 6.63, hover 5.25 / 5.40 |
| `text.outside` | `#394B50` | `#9FAEB2` | Outside 5.98 / 8.33 |
| `border.control`, window edge | `#76888D` | `#76888D` | Inside 3.52 / 4.10, hover 3.27 / 3.34. Never used outside |
| `line` and focus ring | `#1A282B` | `#DCE5E7` | Inside 14.48 / 11.86, outside 9.94 / 14.91 |
| `ink`, the bar and main button | `#1A282B` | `#9FAEB2` | Inside 14.48 / 6.63. One per view, always what Enter does |
| `text.on-ink`, all text and icons on it | `#F7FAFB` | `#081113` | 14.48 / 8.33 |
| `ink.hover`, `ink.pressed` | `#27373B`, `#081113` | `#C8D3D6`, `#76888D` | Label 11.80, 18.20 / 12.49, 5.16 |
| `leave`, the only accent | `#065D6D` | `#84DBE5` | Outside 4.91 / 12.04, its label (`text.on-ink`) 7.16 / 12.04 |
| `leave.hover`, `leave.pressed` | `#054C59`, `#043F4A` | `#A0E6EE`, `#62C3CF` | Label 9.16, 11.03 / 13.68, 9.29 |
| `leave.mark`, behind outgoing words | `#8EE5EF` | `#1B474F` | Text 13.27 / 9.01, `leave` underline 5.22 / 6.42 |
| `danger`, on `danger.soft` | `#A3231E`, `#FDE7E4` | `#FCADA2`, `#532B26` | Inside 7.10 / 8.41, on soft 6.29 / 6.68 |
| `danger.hold`, hold progress | `#F2AAA0` | `#7E3029` | Label 10.03 / 7.93, `danger` edge 3.91 / 4.96 |
| `warning`, on `warning.soft` | `#744E07`, `#FBEDD1` | `#F2C36A`, `#47381E` | Inside 7.06 / 9.25, on soft 6.39 / 6.90 |
| `success`, on `success.soft` | `#206133`, `#DFF6E2` | `#92DCA1`, `#263F2B` | Inside 7.10 / 9.38, on soft 6.53 / 7.09 |

**Color rules.** `leave` means "this leaves the computer" and nothing else, and a style check fails the build on any other use. It is too close to `ink` (2.02 / 1.44), so a 4 px gap and an arrow separate them. Danger, warning and success always carry an icon and a word.
**Scales.** Spacing 4, 8, 12, 16, 24, 32, 48, 64, 96, 128. Controls 32, 40, 48. Radius 4 (controls, bar tip), 8 (menus with 4 padding), 12 (windows). Shadows in `#081113`: none, 0 1 2 at 12 / 40%, 0 4 16 at 16 / 50%, 0 16 48 at 28 / 60% (light / dark).
**Type.** Atkinson Hyperlegible Next for reading and Atkinson Hyperlegible Mono for exact values, both SIL Open Font License 1.1, bundled and never fetched. They keep 1, l, I, 0 and O apart, which matters when you approve a path or host. Sizes 12/16, 14/20, 16/24, 20/28, 24/32, 40/48. Weights 400 and 600. The longest action title is 245 px and fits the shortest bar. Neither font has Cyrillic or key symbols, so those use the system font and icons.
**Icons.** Lucide (ISC licence), 20 px, 1.5 px stroke. Installed apps keep their own icons.
**Motion.** Opening, typing, late results and held arrow keys never animate. A single arrow press eases the bar to its new length in 120 ms. Opening a result fades and moves it 8 px in 240 ms. When the network client really sends, the marked words cross the line once in 240 ms. The hold runs 1.2 s by the clock, and letting go returns it in 120 ms. Reduced motion uses 100 ms fades and fills the hold in four steps.
**The joke.** Do nothing is the only action whose bar has no length. The line itself never jokes.

**What this changes elsewhere in the plan**
- The registry gains `reach` (none, here, computer, outside), `undo` and a plain `does` sentence. `network` becomes a list of hosts with the inputs sent to each. A test fails the build if drawn and allowed reach differ.
- One outbound client in Rust refuses undeclared hosts and feeds both the line and the log. If it is not ready, ship without the outside strip.
- Copies made by the launcher stay off cloud clipboards by default. Action 62 fetches the whole daily rate table, so your amounts never leave.
- On Windows, turn off SmartScreen checks and crash uploads in WebView2. [Microsoft still collects required diagnostic data](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-privacy), so the wording is always "this action sends", never "nothing leaves".
- **Your decision:** the plan says Enter cannot approve a Destroy step, but your interface rules say a hold works with Enter. Proposed: a tap does nothing, and a fresh 1.2 s hold counts.

**Test before building on it:** 20 app launches against a plain list, outgoing words highlighted by a layer behind the search field on both systems, and a side by side look at current launchers. Originality was checked from text and one screenshot only.

**Rejected**
- Oftener, type that gets heavier with use: plain on day one, shows your habits to anyone watching, and fits extensions poorly.
- Ellwand, four columns of distance: 208 px is too narrow for typing and it needs two layouts. Its bar is kept.
- Slipfold, a sheet that folds and tears: needs a transparent window with an open Tauri bug, and looks ordinary at rest. Its undo wording and request number are kept.
- From Sneck itself: the four-line block above results, the 208 px side strip and the divided square icon.