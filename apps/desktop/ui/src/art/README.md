# Drawings

Every drawing here was made by hand for Sneck. Braces stand for one file each: `{a,b}` is a and b, `{00..10}` is 00 to 10. Sizes are in points, and a drawing is shown at that size unless the table says otherwise.

| File | Size | Use |
| --- | --- | --- |
| `icon.svg` | 1024x1024 | The mark inside the app, from 64 points up |
| `icon-32.svg` | 32x32 | The mark inside the app at 32 points, without the hole |
| `menu-bar-18.svg` | 18x18 | The Mac menu bar, as a template image |
| `tray-16.svg` | 16x16 | The Windows notification area, and the mark at 16 points |
| `nothing-found.svg` | 120x96 | A search without results |
| `nothing-here-yet.svg` | 120x96 | An empty list, before anything was saved in it |
| `coin-{heads,tails}.svg` | 96x96 | Flip a coin |
| `duck.svg` | 128x112 | Ask the rubber duck |
| `duck-credit.svg` | 128x112 | The duck after "Solved it", when it takes the credit |
| `trombone.svg` | 144x112 | Play a tiny trombone |
| `plant-{00..10}-{content,sulking}.svg` | 132x168 | Look after a desk plant, one pair for each step of growth |
| `parade-{1-staff,2-drum,3-flag,4-umbrella,5-horn,6-late}-{a,b}.svg` | 72x90 | Hold a tiny parade. They walk to the right in the order of the numbers, and a and b take turns as the two steps |
| `parade-still.svg` | 492x124 | The parade as a still card, for reduced motion |
| `glacier.svg` | 64x48 | Race a glacier |

## Rules

- Put the SVG in the page itself. In an `img` element the color names do not work.
- Colors are only the names from `docs/design/look-and-feel.md`: `--sneck-line` for the drawing, `--sneck-border-control` for one second part, and `--sneck-text` for the two system icons. The parade and the glacier float over other apps, so they also have an outline in `--sneck-ground-inside`.
- The leave color is never used in a drawing.
- `art.test.ts` checks these rules, the sizes above and that this table names every file.

## Packaged icon

`apps/desktop/src-tauri/icons/make.mjs` draws the packaged icon in every size and writes the `.png`, `.ico` and `.icns` files. Run it with `node apps/desktop/src-tauri/icons/make.mjs` after a change to the mark. The menu bar and the notification area need pixels, so whoever wires them up has to turn `menu-bar-18.svg` and `tray-16.svg` into pictures in the color of the system.
