# The launcher on the glass of macOS

A test app that opens the interface of `apps/desktop/ui`, with its fake launcher, on `NSGlassEffectView` and takes pictures of the screen. The window code is that of the product, `sneck_platform::glass`. The app itself is not part of the product: it has its own Cargo workspace, and only `.github/workflows/glass.yml` builds it.

Behind the window lies a second one with pictures that `page/stage.ts` paints: a bright day, a night, white, black and a page of text. For the sets `panel` and `strip` the app starts itself a second time and is then the other app in front. Both have the same name, so the menu bar cannot tell them apart, but only the other app has a menu bar at all. It closes by itself.

```
pnpm install --frozen-lockfile
pnpm --filter @sneck/ui exec vite build --config ../../../spikes/glass/page/vite.config.mjs
cd spikes/glass
cargo run --locked --release -- --out ~/Desktop/sneck-glass
```

It needs macOS 26 or later on Apple silicon. The program that starts it, such as Terminal, needs the permission "Screen & System Audio Recording", or the pictures show only the wallpaper, and "Accessibility" for the keys and clicks of those two sets.

| Set | What it does |
|---|---|
| `open` | Opens ten times, and then over every ground, in both themes, on glass and solid |
| `change` | Changes between glass and solid while the window is open, also with a page that hears of it too late |
| `panel` | Opens over another app, in a window and in full screen, and sends real keys and clicks |
| `strip` | Opens the small window of a message, which never gets the keyboard, over another app and beside the launcher |
| `life` | Loads the page again, changes the height, the style and the screen, and closes the window |
| `plain`, `unused` | Closes a window as Tauri makes it, and one that became a panel and never opened |
| `timing` | Measures the time from the order to open until the window is on the screen, once as the product does it and once with less work, to show what the time goes into |
| `abort`, `stopped`, `again` | Ends the program between the note and the first drawing, and starts it two more times |
| `system` | Changes "Reduce transparency", "Increase contrast" and light or dark while the window is open. It changes settings of the Mac, so it runs only when asked for with `--set system` |

Each set writes a file with one line of JSON for each step: what the window really was, who had the keyboard, and the colors that came out. `corner` is the mean color 2 points inside the upper left corner, and `rim` goes across the left edge.
