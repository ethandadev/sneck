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
| `timing` | Measures the time from the order to open until the window is on the screen, once as the product does it and once with less work, to show what the time goes into |
| `abort`, `stopped`, `again` | Ends the program between the note and the first drawing, and starts it two more times |
| `system` | Changes "Reduce transparency", "Increase contrast" and light or dark while the window is open. It changes settings of the Mac, so it runs only when asked for with `--set system` |

Each set writes a file with one line of JSON for each step: what the window really was, who had the keyboard, and the colors that came out. `corner` is the mean color 2 points inside the upper left corner, and `rim` goes across the left edge.

## The camera

The same app photographs any built page on the glass. Each design is a folder with a file `shots.json`:

```
cargo run --locked --release -- --camera designs --out ~/Desktop/designs
```

```json
{
  "pages": "pages",
  "style": "more.css",
  "script": "more.js",
  "shots": [
    {
      "name": "third-row",
      "page": "index.html?scene=search/usual",
      "do": [{ "press": "Down" }, { "press": "Down" }]
    }
  ]
}
```

| Key | What it means | Without it |
|---|---|---|
| `pages` | The folder of the built page. An address such as `/assets/a.js` starts here | The folder of the design |
| `page` | The page and what comes after its question mark | `index.html` |
| `style`, `script` | Files that are added to every page, after its own | None |
| `width`, `height`, `radius` | The window in points | 832, 528 and 28 |
| `framed` | An ordinary window with a title bar and no glass | `false` |
| `glass` | Whether the window lies on glass | `true` |
| `themes`, `over` | Which looks, and which pictures of `page/stage.ts` lie behind | `dark` and `light`, over `bright`, `dark` and `white` |
| `do` | What happens before the picture, one after the other | Nothing |

Each key can stand in a shot or beside `shots` for all of them. A step is one of `{"press": "Cmd+K"}`, `{"type": "weather"}`, `{"click": "selector"}`, `{"point": "selector"}`, `{"scroll": "selector", "by": 300}`, `{"wait": 500}` and `{"script": "an expression"}`. Keys and clicks are real ones. A picture is called `DESIGN/SHOT-THEME-GROUND.png`, and `notes.jsonl` beside it holds what the page said: its size, its font, the symbols that are missing and every error.

The page is told its look before each picture. One with the fake launcher gets it the way the launcher tells it. Any other gets `data-theme`, `data-material` and `color-scheme` on its root element.

### Symbols of the system

The camera adds a script to each page that fills in the symbols of macOS. Nothing of them is in this repository, and a page shows none in any other browser.

```html
<span data-symbol="clock"></span>
<span data-symbol="trash" data-symbol-size="15" data-symbol-weight="medium" data-symbol-scale="large"></span>
```

The size is that of the text the symbol goes with, in points. Without the attributes the script takes the size and the weight of the text around it, and the scale `medium`. The custom properties `--symbol-size`, `--symbol-weight`, `--symbol-scale` and `--symbol-rendering` do the same for many at once. The element becomes as large as the alignment rectangle of the symbol and takes the color of the text. `data-symbol-rendering` can also be `hierarchical` or `multicolor`. A name that macOS does not know leaves the element as it is, with `data-symbol-state="missing"`.

## What macOS itself shows

`--builtin dark` and `--builtin light` open Spotlight, menus, Finder, System Settings and an alert with real keys and photograph them. They are for measuring only and do not go into the repository. `--measure` writes down what AppKit says about text, controls, colors and symbols, and what a page gets for `system-ui`. `--screen FILE` makes a sharp screen for a Mac that has none, with classes that Apple does not document, for as long as it runs.
