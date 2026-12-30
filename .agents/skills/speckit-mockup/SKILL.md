---
name: "speckit-mockup"
description: "Optional step before /speckit-specify: build near-real mockups of a new feature in the shipped product (web, Android, iPhone) and review them with the founder, so the spec starts from approved screens. Use only when the feature adds or changes screens."
argument-hint: "Feature description, or NNN-short-name"
user-invocable: true
disable-model-invocation: false
---

## User Input

```text
$ARGUMENTS
```

## When to use

Optional. Run it before `/speckit-specify` when the feature adds or changes screens and the design is not obvious. Skip it for backend, data, infra or copy-only changes, and when an existing mockup already covers the feature. Mockups never replace the spec: they feed it.

## Steps

1. **Number and folder.** Take the next free feature number from `specs/` (and `design/mockups/`). Work only in `design/mockups/NNN-short-name/`.
2. **Ground in the real product.** Read `DESIGN.md`, `PRODUCT.md`, `.specify/memory/constitution.md`, `design/tokens.json`, `static/css/components.css`, the closest existing mockups in `design/mockups/`, the real templates in `crates/app/templates/`, the Android and `ios/Manbitna/Pages/` screens, and the specs the feature touches. Reuse the shipped shell, navigation, components, colours, fonts and icons.
3. **Founder design rules** (non-negotiable):
   - no side drawers on the web: centred modal on desktop, bottom sheet on narrow web and phones;
   - tables keep one uniform row height; details live on the page the row opens;
   - no solid black selected tabs, segments or filters: use the school tint (danger tint only for danger);
   - guardians see child-specific items (requests, notes) on a Home card and the child's page, never in الرسائل (chats and announcements only);
   - use the product's border weights, not heavier ones.
4. **Build** `index.html`: Arabic, RTL, fictional people only. Web frames next to Android + iPhone frames per step and per role, with a short English caption on each screen. It may load `../../../static/` assets. Render each screen inline or in `srcdoc` iframes, never iframes with a `src` URL: Plannotator's live proxy blocks those.
5. **Write** `NOTES.md`: screens drawn, entry points, what the product already gives, and open product questions, each with a recommended answer. Mark anything new for the spec (demo seed data, demo mailbox port, Android + iPhone parity, MCP parity, push events, access tests).
6. **Check and render.** Open the page in the browser pane at real sizes, fix clipping and overlaps, save `overview.png`.
7. **Founder review.** Serve the repo (`python3 -m http.server 8765` from the root) and run `plannotator annotate --app http://127.0.0.1:8765/design/mockups/NNN-short-name/index.html` in the background. Apply each round of feedback, record decisions in `NOTES.md` ("decided, founder, round N"), and reopen until approved.
8. **Hand off.** When approved, run `/speckit-specify` with the feature description, using the same `NNN-short-name`, and point it at `design/mockups/NNN-short-name/` (screens and `NOTES.md` decisions). Open questions left in `NOTES.md` go to `/speckit-clarify`.

When several features are mocked up together, also add an index in `design/mockups/` that links them and lists what they share.
