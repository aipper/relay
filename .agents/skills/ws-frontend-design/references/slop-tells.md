# Slop tells — what makes a page read as machine-made

Ranked from 3,033 comments across 125 threads (3.2M posts scanned, 2020–2026),
the study behind `JCarterJohnson/vibecoded-design-tells` (MIT). Percentages are
share of on-topic comments naming that tell.

| Tell | Share | Tier here |
|---|---|---|
| "Screams AI" / soulless | 6.4% | umbrella |
| All looks the same / template | 6.1% | umbrella |
| shadcn / Tailwind default kit | 2.5% | S5 |
| Purple / violet | 2.3% | R3 |
| Gradients everywhere | 2.0% | R3 |
| Too many animations | 1.1% | W5 |
| Rounded corners / pill buttons | 0.8% | S6 |
| Dark mode + neon glow | 0.7% | R3 |
| Emoji in copy | 0.5% | S4 |
| Generic sans (Inter / Geist) | 0.4% | S6 |
| Three-column feature cards | 0.4% | S1 |
| Mesh / blob backgrounds | 0.3% | rejected as keyword artefact |
| Glassmorphism | 0.2% | S6 |
| Hero: huge headline + 2 buttons | 0.2% | S2 |
| Stock illustrations | 0.2% | Finish |
| Centred everything | 0.2% | S3 |
| Bento grid | 0.1% | Finish |

The loudest complaint is not a feature: it is that the page is recognisable on
sight. That is a structure problem, so the checks below are structural.

## S1–S6 (Reflex tier, waivable on the record)

| id | Rule | Static detection |
|---|---|---|
| S1 | No repeated three-column grid: the same 3-column track used 3+ times on one page | count `repeat(3` / `1fr 1fr 1fr` occurrences ≥ 3 |
| S2 | The first screen has one primary action, not two equal buttons | count `btn`-classed elements inside the first `<section>` ≥ 2 |
| S3 | Sections must not all be h2-then-paragraph: 4+ identical openings means one rhythm | count `<section>` blocks whose first heading is followed by a `<p>` ≥ 4 |
| S4 | No emoji in copy or as icons | emoji range scan over text nodes |
| S5 | No framework default look: a page that only restyles shadcn/Tailwind primitives | presence of `--radius`, `bg-background`, `text-muted-foreground` or `className=".*rounded-(md\|lg).*border"` without a token block |
| S6 | One type family, at most two; no pill-everything | count distinct `font-family` declarations > 2, or `border-radius:9999px` on 3+ rules |

S5 is a proxy: it fires when the markup carries framework default class names and
no `:root` token block. A project that genuinely uses shadcn but tokens it in
`globals.css` passes.

## How to use

- Run `ui-gate.mjs` first; S findings are waivable, W findings are not.
- For every S waiver, the reason must name what the repetition buys (e.g. "three
  pricing tiers genuinely differ in content, not just colour").
- Fix by changing the skeleton, not the skin: reorder a section, merge two,
  move a block to a sidebar, drop one card. Recolouring does not clear S1–S3.

## Not in scope

- Whether the direction is good; that is `taste-skill`.
- Contrast, focus, motion safety; those are W1–W8 in `interface-floor.md`.

## C1-C4: copy that explains the page instead of selling it

A machine-written page talks about itself: how to click, that the data is fake,
that the photo is a stand-in. A person writing for a customer never does that -
those sentences belong in the delivery note, not on the page.

| id | Rule | Static detection |
|---|---|---|
| C1 | No demo disclaimer in the page body: "demo / sample / mock / for reference only" is a delivery note, not copy | keyword scan over text lines, including the paraphrases listed below |
| C2 | No instructional copy: "click" / "tap" / "will auto-fill" / "please first" in a sentence longer than 12 characters | instruction verb + sentence length |
| C3 | The page states its limits at most once | two or more lines that name the page and disclaim it |
| C4 | No em-dash habit (at most one line) | count lines containing a double dash |

The principle: every sentence on the page must be the product speaking to the
customer. Anything the system says to its user is a delivery note.

C2 fires only on long sentences, because short affordance labels ("Select",
"Book") are the right way to say it. If the page really is a help page, waive C2
with that reason.

C1 does not stop at the four keywords. A model handed a short list paraphrases
around it - the disclaimer survives as "the photo is not the storefront", "for
illustration only", "not a real scene", "shown for layout only". Those phrasings
only ever appear in a disclaimer, so the gate matches them too. The exact
literals live in `scripts/ui-gate.mjs` (the `disclaimer` regex); the check is on
the whole disclaimer phrase, not on the negation inside it, so a selling line
saying membership is not required still passes, while a line saying the photo is
not the storefront fails. Keep this page in English: the gate script carries the
localised phrases, the prose does not.

