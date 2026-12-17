# Interface floor — mechanically checkable defaults

Three tiers, none of them about visual direction:

- **Floor** — never ships. Machine-checkable; `ui-gate.mjs` FAILs it, and a waiver is ignored.
- **Reflex** — a default models fall into. Passing it requires a written reason, recorded in evidence.
- **Finish** — craft detail. Recorded, never blocking.

This file governs usability and "made by a machine" tells. Palette, type and mood belong to `taste-skill`.

## Floor (a FAIL blocks delivery)

| id | Rule | Check |
|---|---|---|
| W1 | No `transition: all` | static: `transition` / `transition-property` containing `all` |
| W2 | Never transition or keyframe `width`, `height`, `top`, `left` | static |
| W3 | Horizontal overflow on `html` / `body` uses `overflow-x: clip`, never `hidden` | static |
| W4 | Every interactive element has a visible `:focus-visible` | static: interactive nodes present ⇒ selector must exist |
| W5 | Any motion has a `prefers-reduced-motion: reduce` branch | static |
| W6 | Viewport never disables zoom | static: `maximum-scale=1` / `user-scalable=no` |
| W7 | Every `<img>` has `alt` | static |
| W8 | Exactly one `<h1>` | static |

## Reflex (waive with a reason, in writing)

| id | Rule | Check |
|---|---|---|
| R1 | Colour and font go through `:root` tokens; no literals in rule bodies | static: hex/rgb/hsl outside `:root` |
| R2 | No small-caps or uppercase labels with letter-spacing | static: `text-transform: uppercase` + `letter-spacing` in one rule |
| R3 | No purple-to-blue decorative gradient | static: gradient stops with hue 200–300 spanning > 20 |
| R4 | Section spacing stays under 160px: 180px top and bottom reads as empty air, not rhythm | static: section/padding-block value resolved through tokens > 160px |
| R5 | No pure black or pure white page surface; neutrals carry a tint | static: html/body/:root background is #000/#fff/black/white |
| A1 | No image loaded from the network: a single-file page that points at a remote `src` or `url()` breaks as soon as the link rots, and the delivery pipeline cannot re-host what it never fetched | static: `<img src="http…">` or `url(http…)` outside a data URI |
| P1 | No two runs of text paint over each other: a wordmark on top of its own tagline is a broken page, not a style | render: element boxes of unrelated runs intersect by ≥ 6px in both axes and their text rects by ≥ 8px/6px covering ≥ 25% of the smaller run; runs a reader cannot see (1px clip, closed `<details>`, `aria-hidden`, fixed off-screen, cut by `clip-path`) are dropped first |
| P2 | No text is painted outside the box that clips it, or outside the viewport | render: text right/left of its `overflow: hidden/clip` ancestor or of x=0 |
| P3 | Display type keeps its air: a 40px-or-larger face with body copy glued to it reads as a collision even when nothing overlaps | render: gap between element boxes under 0.12 of the larger face; skips bare prices (`¥199` over a unit line) and runs under 8 characters without sentence punctuation |
| R4 | Hit targets ≥ 24×24 on desktop, ≥ 44×44 on touch | render probe |
| R5 | At 1280×800 the hero shows h1, one sentence and the primary action without scrolling | render probe |
| R6 | For each control named in States, the text centre sits within 1px of the container centre | render probe |
| R7 | Inputs are at least 16px at 390 width | render probe |

## Finish (record only)

- Motion sits between 160 and 260ms, one easing family.
- The focus ring stays visible on both light and dark grounds and is never covered by a sticky header.
- Empty and error states use the same type scale as the normal state.

## Render probes

`ui-gate.mjs` is static only. P1, P2, P3 and R4–R7 need a real browser.

`ui-gate.mjs --render <page.html>` runs the bundled box probe
(`scripts/ui-render.mjs`, local Chromium over CDP, no dependencies) at 1440, 768
and 390 by default, and folds its verdicts into the same report:

```bash
node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs index.html --render
node .agents/skills/ws-frontend-design/scripts/ui-render.mjs index.html --width 390 --json
```

When no Chromium is installed the probe reports `not rendered (…)` and the page
carries that line into evidence; it never fakes a pass. `--width` may be repeated.

The remaining probes need a browser too, run one probe per page:

```bash
PYTHONPATH=<html-skill>/scripts python3 - <<'PY'
from shot import open_page
with open_page("index.html", width=1440, height=800) as pg:
    print(pg.evaluate("""JSON.stringify([...document.querySelectorAll('a[href],button,input,select,textarea')]
      .map(e=>{const r=e.getBoundingClientRect();
        return {t:(e.textContent||e.getAttribute('aria-label')||e.name||'').trim().slice(0,12),
                w:Math.round(r.width),h:Math.round(r.height)}})
      .filter(x=>x.w<24||x.h<24))"""))
PY
```

For a control's centring, compare the centre of the inner text box with the centre of the control box; more than 1px is a FAIL and the delta goes into evidence.

## Non-goals

- Does not judge whether a page looks good, and does not replace taste.
- Ships no Apple font or icon assets; the system stack is `-apple-system, BlinkMacSystemFont, "PingFang SC"`.
- Does not force a global 8pt grid; only layout-level spacing tokens are multiples, optical nudges are exempt.

R4 is a floor for rhythm, not a cap on whitespace: a hero may be tall, but two
180px paddings between short sections leave a screen of nothing. Resolve the
token first - `--section: clamp(96px, 12vw, 180px)` counts as 180.

R5 is about surfaces only. Text at #fff on a dark tinted background is fine; the
page surface itself should be off-black or off-white.

A1 exists because the page ships as one file. Remote images rot, and the publish
step only crawls what sits next to the file. Draw the graphic instead (CSS shapes,
inline SVG, gradients, type as image), or inline the bytes as a data URI; waive
A1 only when the user asked for a live feed that cannot be copied.
