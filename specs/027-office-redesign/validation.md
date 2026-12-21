# Validation notes (027)

## Needs-attention list: accessibility, keyboard and RTL (T062, 2026-12-20)

T062 asks for a screen reader, keyboard, RTL and 200% zoom check at 1440 px and 375 px. Only the part that can be checked in code was done; the rest is open, so T062 stays unticked.

### Checked in code (`crates/app/tests/office_home_attention.rs`, runs against the real router and templates)

- **Labels.** The block is a `<section>` labelled by its heading «يحتاج انتباهك». Each card has an `<h3>` title and one status line. The action link is named by its own label plus its card's title (`aria-labelledby`), and both ids exist on the page, so five «افتح» links are not five identical names.
- **Icon with its word.** In every card the kind icon is `aria-hidden` and its word is text in the same paragraph. No card shows an icon alone.
- **One action, no drawer.** Exactly one link or button per card. The page markup contains no drawer, and the block's CSS has no fixed-position rule. A `sheet` action is a link with `data-presentation="sheet"` to the feature's page.
- **Focus order.** Order is the document order: cards in list order, each with its link, then the «عرض الكل (n)» button. No `tabindex` in the block. The cards past the fifth carry `hidden`, so they are not focusable until opened.
- **Expand button.** A `<button type="button">` with `aria-expanded="false"` and `aria-controls` naming the list. `static/js/ui.js` flips `aria-expanded` and the `hidden` attribute of the extra rows, and moves focus to the first revealed row's link. A test reads the script and checks those pieces are present.
- **RTL.** The page is `dir="rtl"`. The block's CSS (everything after the `Foundation 038–040` comment) uses logical properties only (`inline`/`block`); a test fails on any physical `left`, `right`, `float` or `position: fixed`. A test also fails on `#000`/`black`, and checks that the open toggle uses the school tint (`--mb-main`).
- **Uniform height.** The CSS sets one fixed `block-size` per card (124 px wide, 176 px under 600 px) and clips the text; a test checks both values are there.

### Not checked (needs a real browser or assistive technology)

- **Screen reader.** No VoiceOver, TalkBack or NVDA run. The reading order and names above come from the markup, not from listening to it.
- **Keyboard in a browser.** The `ui.js` toggle was not run in a browser (no browser-driven test of this block exists). The focus move after expanding and the Tab order are read from code only.
- **200% zoom at 1440 px and 375 px, and the card layout itself.** Not looked at on screen, so clipping of a long title or status line, the stacked layout under 600 px, and the 176 px height at 375 px are unverified. Long Arabic titles are the case to look at first.
- **Urgency without colour.** An urgent card gets a thicker start border and the filled button, and an escalated one a thicker border still; the colour (`--mb-late`) is a third cue. There is no text for urgency in the foundation: each feature's title or status line has to say it. Check this when 038 lands.
- **Contrast** of `--mb-fg2` status text on the tinted hover background was not measured.

### Behaviour worth knowing

- The block sits inside `#home-live`, which htmx swaps every few minutes (FR-047) unless focus is inside it. A refresh restores the five-card state: an expanded list collapses again after a refresh.
- Without JavaScript the rows past the fifth stay hidden and «عرض الكل (n)» does nothing; the first five cards and their actions work.
