# The launcher on the glass of macOS

A test app that puts the interface of `apps/desktop/ui`, with its fake launcher, on `NSGlassEffectView` and takes pictures of the screen. It is not part of the product: it has its own Cargo workspace, and only `.github/workflows/glass.yml` builds it.

Behind the window lies a second one with pictures that `page/stage.ts` paints: a bright day, a night, white, black, gray, one hard edge and a page of text. The app closes by itself.

```
pnpm install --frozen-lockfile
pnpm --filter @sneck/ui exec vite build --config ../../../spikes/glass/page/vite.config.mjs
cd spikes/glass
cargo run --locked --release -- --out ~/Desktop/sneck-glass
```

It needs macOS 26 or later on Apple silicon. The program that starts it, such as Terminal, needs the permission "Screen & System Audio Recording", or the pictures show only the wallpaper.

| Set | Pictures |
|---|---|
| `settle` | None. How fast the glass follows what is behind it, and what the system says about itself |
| `measure` | The material alone, in both styles, with five tints, with and without the keyboard |
| `look` | The interface on glass and on the solid ground |
| `pieces` | Four ways to draw the two controls at the bottom |
| `around` | The web view inside the glass instead of above it |
| `panel` | A panel that has the keyboard while another app is in front |
| `timing` | None. How long the window takes to appear |
| `reduce` | Glass while "Reduce transparency" is on. It runs only when asked for with `--set reduce` |

Each set writes a file with one line of JSON per picture: what was asked for, what the window really was, and the colors that came out.
