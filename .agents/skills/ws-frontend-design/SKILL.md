---
name: ws-frontend-design
description: Plan a user-facing web page before markup, build to the frozen plan, then verify the page against it with screenshots. Use for landing pages, marketing sites, portfolios, product pages, dashboards, or when a page looks generic.
---

# ws-frontend-design

Frontend work is planned first, built to the plan, then checked against it. The
bundled design skills supply direction and taste rules; this skill supplies the
plan shape, the two sizes of it, and the hand-off between plan and markup.

## When it applies

Mechanically, not by feel: the change touches `*.html`, `*.css`, `*.tsx`,
`*.jsx`, `*.vue` or `*.svelte` under a page, route or component path, or adds a
new route or component family.

- **Full plan** — a new page, a redesign, a new route or component family.
- **Light plan** — restyle only, no new section and no new route: fields 4 and 5
  below, plus one line saying "light plan".

## Where the plan lives

Append a `## Frontend plan` section to the plan file `ws-plan` already owns:
`.aiws/plan/<YYYY-MM-DD>-<change-id>.md`. It freezes with the rest of the plan
and is referenced from the change evidence. No separate document.

## The plan, nine fields

1. **Subject and action** — kind (`software|gaming|tech|product|service|place`),
   what is sold, who buys, the one main action.
2. **Direction** — one sentence of intent, why it follows from the subject, and
   two rejected directions with the reason each lost.
3. **Skeleton** — one line per section: id / the first thing seen / screens (1-2)
   / visual type (`object|use|parts|world|slot|diagram|type`) / holds a moment.
4. **Tokens** — 3-5 colours with use and hex, type pairing with scale steps,
   radius, spacing step, button shape.
5. **States** — hover, focus, disabled, loading, empty, error, success: designed
   or inherited default, named per state, each with the measurable invariant for
   its control (height, font size, centring tolerance ≤ 1px). An adjective is
   not a state.
6. **Breakpoints** — what changes at 1440 / 1024 / 768 / 390 (nav, columns,
   imagery, density).
7. **Accessibility** — contrast target, keyboard path, skip link, focus ring,
   alt text policy.
8. **Assets** — photographs, icons, product UI: source, licence, stand-in.
9. **Non-goals and freeze** — what this change will not do, and who confirmed it.

## Interface floor

Every page also passes `references/interface-floor.md`: eight Floor rules that
never ship, plus Reflex rules that need a written waiver. Run the checker
before the screenshots:

```
node .agents/skills/ws-frontend-design/scripts/ui-gate.mjs <page.html> --render [--waive R1=reason]
```

`--render` adds three box probes: `P1` fails text that paints over other text,
`P2` fails text clipped by its container or pushed off the viewport, and `P3`
fails display type (40px and up) whose gap to the body copy beneath it falls
under 0.12 of its own size. `P3` skips a bare price over its unit line and
short caption-like labels; those are one typographic unit, not a heading and a
body. All three drive a local Chromium at 1440/768/390; with no browser
installed the rows read `not rendered (…)` and that line goes into evidence
instead of a pass.

Before comparing boxes the probe drops text no reader can see: the 1px clip
trick behind a visually hidden label, the answers of a closed `<details>`,
decorative layers marked `aria-hidden`, a fixed element parked outside the
viewport, and the part of a run cut away by a `clip-path: inset(…)`. `P1` also
asks for the two element boxes to meet, since a 144px face reports 169px of
font metrics whether or not a glyph reaches that far.

Floor ids start with `W` and ignore waivers. Reflex ids start with `R`, and asset
rule `A1` is waivable the same way. Structure
rules `S1`–`S6` (`references/slop-tells.md`) catch the machine-made skeleton —
repeated three-column grids, a hero with two equal buttons, identical section
openings, emoji, framework-default classes without tokens, pill everything — and
are waivable like `R`. Copy rules `C1`-`C4` (`references/slop-tells.md`) ban the
page talking about itself: demo disclaimers, click instructions, repeated
limitations, em-dash habit - all of that belongs in the delivery note. `C1` also
matches the paraphrases a model reaches for once it knows the short keyword list
("the photo is not the storefront", "for illustration only", "not a real scene"),
so rewording a disclaimer does not clear it. Rhythm
reflexes `R4`-`R5` cap section padding at 160px and ban pure black/white surfaces. The four
render probes (hit targets, hero above the fold, control centring, mobile input
size) are in the reference; a page with controls runs the centring probe for
every control named in field 5.

## Assets

A single-page build draws its own art. Reach for CSS (shapes, gradients, rules,
type as image) or inline SVG first; that is the default, not the fallback.

- **Do not go looking for photographs.** No asset-marketplace or stock-photo
  crawls, no `assets.mjs`-style source hunting, no Wikimedia / Unsplash / picsum
  round trips. A hunt costs more turns than the page and ends in a licence you
  cannot ship.
- Use a photo only when the brief is about photography or the user supplied the
  file. Then it is one local file, referenced as `assets/…`, never a remote URL.
- `A1` fails any `<img src="http…">` or `url(http…)`; the page ships as one file
  and the publish step can only re-host what sits beside it.
- If the budget allows one generated image, generate it, save it locally, and move
  on; do not shop for a better one.

## Pick the design skill

The runtime lists each skill by its frontmatter `name`, which is not always the
directory name. Each row gives `name` (`directory/`) so the skill resolves
through the index and through the file path alike.

| Situation | Skill |
|---|---|
| New page, redesign, restyle, polish | `design-taste-frontend` (`taste-skill/`); `design-taste-frontend-v1` (`taste-skill-v1/`) or `design-taste-frontend-v2-experimental` (`taste-skill-v2-experimental/`) for pinned older behaviour |
| Brand system or palette work | `brandkit` (`brandkit/`) |
| Editorial, minimal or brutalist direction | `minimalist-ui` (`minimalist-skill/`), `high-end-visual-design` (`soft-skill/`), `industrial-brutalist-ui` (`brutalist-skill/`) |
| Image-driven layout | `image-to-code` (`image-to-code-skill/`), `imagegen-frontend-web` (`imagegen-frontend-web/`), `imagegen-frontend-mobile` (`imagegen-frontend-mobile/`) |
| Redesign of an existing project | `redesign-existing-projects` (`redesign-skill/`) |
| Long-form or dense output formatting | `full-output-enforcement` (`output-skill/`), `gpt-taste` (`gpt-tasteskill/`) |

Skills under `.agents/skills/` only reach the index when the project is trusted;
when the index is empty, open `.agents/skills/<directory>/SKILL.md` directly
instead of concluding the skill does not exist.

Read the chosen skill and follow it; it owns how a direction is chosen and what
its own checks are. When the vendor pin moves to taste 2.5 the map collapses to
one skill (`design-taste-frontend`, which absorbs redesign), and this table is
rewritten in the same change.

## Flow

1. **Plan** — write the section and freeze it with the user. No markup before
   the freeze; a page built on an unfrozen plan is a rewrite waiting to happen.
2. **Build** — section by section against field 3. A section that is not in the
   skeleton does not get built; if it is needed, amend the plan and re-freeze.
   Tokens come from field 4, states from field 5, never from memory.
3. **Verify** — run the interface gate, then screenshots at 1440, 768 and 390;
   compare against fields 3, 5 and 6, and run the render probes the reference
   lists. When the chosen skill ships its own checker or gate, run it and keep
   its verdict line. Record every check that could not run, and why.
   **Stop on convergence**: a pass that changes no gate verdict and no probe
   measurement is polish, not work. After three such passes in a row, stop and
   deliver - the page is done, and the fourth pass only adds churn.
4. **Record** — evidence carries the plan path, the screenshot paths, the gate
   or checker verdict, and every waiver with its reason.

## Rules

- A page that compiles is not a design review; the screenshots are the review.
- If the page and the plan disagree, the page is wrong until the plan is amended
  and re-frozen.
- One direction executed fully beats three half-directions; the two rejected
  directions are recorded so the next round does not reopen them.
- Accessibility items in field 7 are acceptance criteria, not polish.
- Remove the generic filler: centred hero over three lines, icon-card rows,
  gradients with no purpose, monospace captions that say nothing.
- Do not invent a new vendored skill; route to the bundled ones.

## Completion

The plan section exists and is frozen, the page matches it, the screenshots were
read against fields 3, 5 and 6, every skipped check has a stated reason, and the
normal repository gates are green.
