# Why no web page is visible on GitHub's Mac with macOS 27

In the pictures that `spikes/glass` took on the runner `xcode-27` (macOS 27.0.1), every web page is missing, while everything that AppKit draws is there. The same app shows its pages on `macos-26`. This folder looks for the cause. It is not part of the product, and only `.github/workflows/mac27.yml` runs it.

`run.sh pages FOLDER` opens one page (`page.html`, with six ways to draw a colored area) in one small program after the other. Each time one thing differs. Every experiment leaves pictures, the answers of the page and of WebKit, and its part of WebKit's log.

## What could be the reason, written down before the first run

| Reason | Experiment that tells | What it would show |
|---|---|---|
| The machine cannot show any page of WebKit | `plain-swift`, `safari`, and `chrome` with an engine of its own | Safari and 30 lines of Swift are blank too, Chrome is not |
| WebKit draws in the page process when the Mac has fewer than 4 cores, and the sandbox of macOS 27 forbids that process the memory for it. GitHub's Mac has 3 cores | `switch-*` and `cores-*` | The page appears as soon as only the switches are on, or as soon as only the answer about the cores is 4. The log says that surfaces are refused, and stops saying so |
| `screencapture` leaves pages out | `*-place.png`, `*-window.png`, `*-screen.png`, and `*-snapshot.png`, which WebKit draws without the screen | No way to take a picture shows the page, whatever the switches say |
| The window: its level, no decorations, a clear page | `window-bare`, `window-clear`, `window-look`, `window-all` | `usual` shows the page and one of these does not |
| The page is covered or believes that it is hidden | The answers in every `.txt`: visibility, focus, number of frames | "hidden", or no frames |
| What the test app hands to WebKit, wry or Tauri | `plain-swift` and `usual` against `product-*` | Only the programs with Tauri are blank |
| The program names an older SDK | `sdk-26` | It differs from `usual` |
| Only a canvas or a layer of its own needs the graphics process | The six areas of the page | Some areas are there and others are not |

`stall` is about something else, which people report from real Macs with macOS 27: the graphics process of WebKit starts too slowly, WebKit gives up on it, and the page stays blank. The script holds that process still for 8 seconds and ends it later, to see what helps.

## Sources

- WebKit asks for 4 cores in [`defaultUseGPUProcessForDOMRenderingEnabled`](https://github.com/WebKit/WebKit/blob/safari-7625.1.29.18-branch/Source/WebKit/Shared/WebPreferencesDefaultValues.cpp) and in [`WebViewImpl`](https://github.com/WebKit/WebKit/blob/safari-7625.1.29.18-branch/Source/WebKit/UIProcess/mac/WebViewImpl.mm).
- WebKit bug [323879](https://bugs.webkit.org/show_bug.cgi?id=323879), "Blank Safari webpage render with fewer than 4 CPU cores", and [323881](https://bugs.webkit.org/show_bug.cgi?id=323881), which takes the question about the cores away for `arm64`.
- [The standard Macs of GitHub](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) have 3 cores.
- WebKit bug [324797](https://bugs.webkit.org/show_bug.cgi?id=324797) and [331017](https://bugs.webkit.org/show_bug.cgi?id=331017) about the graphics process that starts too slowly.
