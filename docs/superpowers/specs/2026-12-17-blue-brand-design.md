# Blue brand and a redrawn logo: design

Status: waiting for the founder's approval. No product code has changed.
Drawings: [screens.png](2026-12-17-blue-brand/screens.png), [logo.png](2026-12-17-blue-brand/logo.png).

## Why

The founder asked for blue, or something else, in place of the brown (rust) look, and for a better logo.

**Decided by the founder, 17 December 2026**

- Colour A, Blue. Not picked: blue on cream, violet, teal.
- Logo 1, the Heart p redrawn. Not picked: orbit p, heart planet, talking p.

The rest is my call, and the bigger calls are marked so.

## Goals

1. No brown is left in anything Plutos draws: screens, icons, wallpapers, start-up, installer, phone app, website.
2. Blue never confuses the labels people rely on. "On this device", "cloud" and "Needs your OK" each stay easy to tell apart.
3. Text has at least 4.5:1 contrast, and 7:1 with high contrast on, as the tests already require.
4. Documents, sheets and slides people already have look the same as before.

## Not included

- A theme picker, or letting people choose the brand colour.
- New layouts, new fonts, or a light and dark switch.
- The app accent colours in Settings. They are the person's own choice, and "Brown" stays in that list.
- Renaming Pikko to Plutos in code. That has its own plan.

**It has failed if** some screens are blue and others still brown in one release, or if someone's old slides change colour.

## Colours

| Role | Today | New | Used for |
|---|---|---|---|
| Brand | `#8E3B22` | `#1F4FC4` | Main buttons and the logo on light |
| Brand on dark | `#C98E62` | `#8FB0FF` | Main buttons and highlights on dark |
| Brand deep | `#6B2A17` | `#14317D` | Wallpapers, second shade |
| Text on dark | `#F4E6D2` | `#EAF0FC` | Text on dark surfaces |
| Dark surface | `#2E2B33` | `#1C2436` | The jobs rail, bars, menus |
| Raised dark surface | `#3A3640` | `#2A3449` | Cards on dark |
| Deepest ground | `#16141A` | `#131A2A` | Lock screen, start-up, text on light blue |
| Page | `#FBF5EC` | `#F4F7FD` | The conversation |
| Lines on the page | `#E9DECF` | `#D9E2F3` | Card edges |
| Assistant, on this device | `#8CCBEA` | `#7BDCC0` | The moon, running jobs, "on this Mac" |
| The same, as text on light | `#245A73` | `#14655A` | "on this device" |
| Cloud, needs your OK | `#C98E62` | `#FFA8A0` | Labels on dark |
| The same, on light | `#8E3B22` | `#C02F3C` | The "Needs your OK" tag |

Three changes in meaning come with this:

- **The assistant becomes mint.** It is light blue today, which would be lost beside blue buttons.
- **"Cloud" and "Needs your OK" get their own coral.** Today they share the main button's colour.
- **The keyboard focus ring becomes blue,** `#8FB0FF` on dark and `#1F4FC4` on light. Today it shares the assistant's colour.

## Logo

- One shape for the p, with a flat shoulder and no notch where the stem meets the bowl.
- The heart stands upright and is about 40% larger. The moon is larger and sits close to the bowl.
- In the full logo the symbol is the "p" of "plutos", so the letter is no longer there twice.
- The moon is mint on dark and on blue, and a deeper mint, `#25B48F`, on white.
- The drawings are drafts. I will finish the curves, the spacing to the "l", and a version for 16 to 24 px.
- The 1.5 second build and the circling moon stay, with the same timing, redrawn for the new shape. The word then builds five letters after the p.
- Nobody has checked the mark against registered trademarks. That is worth doing before it goes on the website.

## Approaches considered

| | What | Trade-off |
|---|---|---|
| **A, picked (my call)** | Rename the colour tokens by what they do (`--brand`, `--assistant`, `--cloud`), change the values, and move fixed colours onto them where possible | More lines change once. Cloud, assistant and focus can be told apart, and the next colour change is small |
| B | Keep the names and change only the values | Fastest, but `--rust` would be blue, and today's shared uses would stay mixed up |
| C | A full theme system | Nobody asked for it, and every screen would need testing in each theme |

## What changes

About 83 files on `main` name one of the old colours, and more use them as `rgba(...)`.

1. **The source of truth:** `brand/` (README, SVG and PNG files), `desktop/ui/src/lib/tokens.css`, `Logo.tsx` and `logo.css`.
2. **Screens and apps:** stylesheets with fixed colours, the conversation home, and the app icons.
3. **Parts drawn without our web pages:** prompts, safe mode, the share picker, lock and sign-in, the terminal's colours, the browser theme and extension, and window frames.
4. **Wallpapers:** Sunrise, Dawn, Monsoon and Night are redrawn in blue. Their names stay, so saved settings keep working.
5. **Start-up and installer:** GRUB, Plymouth and Calamares, including their pictures.
6. **The phone app:** colours, logo and app icons, in its own repository, `plutos-mobile`. If pull request #86 is still open then, nothing is changed in the old `mobile/` folder.
7. **The website:** `assets/site.css`, the icons and the screenshots.
8. **Plutos for Mac:** its pages aren't built yet, so they start from the new tokens. Its approved layouts stay; only the colours in the drawings are out of date.

**People's documents.** Slides save a theme by name, so changing the "Pikko" theme would recolour old slides. It keeps its colours, and new presentations start with a new blue theme. Charts need the same care: charts already in a sheet keep their colours.

## Testing

- A check that fails if an old brand colour, as hex or `rgb`, is used outside a short list of exceptions (the old slide theme, old charts, Settings' "Brown").
- The existing accessibility and high-contrast tests, plus contrast checks for the pairs in the table.
- The existing tests that look for exact colours (lock, theme, start-up and others) move to the new values.
- The logo tests, updated for the new shape, including Reduce Motion.
- An old presentation and an old chart are opened and compared before and after.
- Before and after pictures of the main screens go to the founder before release.

## Order of work

1. `brand/`, the tokens and the logo, with the check for old colours listing what is left.
2. Screens, apps, icons and wallpapers.
3. The parts drawn without web pages, then start-up and installer. The list of leftovers is now empty.
4. The phone app and the website, prepared and held.

Steps 1 to 3 are built on one branch and merged together, so `main` is never half blue. Office files are also being changed on `pap-stage3` and `office-templates`, so whichever lands second takes the other's changes.

The desktop release, the phone app and the website should change at about the same time. Each of those goes out only with the founder's yes.

## Left to the builder

Exact token names, the in-between shades (hover, tints, tiles), the wallpaper drawings, and how old charts are recognised.
