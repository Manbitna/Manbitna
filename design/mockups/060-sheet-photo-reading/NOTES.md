# 060 · Read a sheet from a photo: mockup notes

Status: **approved, founder, round 3 (2026-12-30)**. Started from four screens of
[059](../059-paper-teachers/NOTES.md) (founder, 2026-12-29: draw this feature on its own). [Spec](../../../specs/060-sheet-photo-reading/spec.md).

Open `index.html` over HTTP from the repo root. `build.py` reuses the phone frame, sheets and captured pages of 059.
Android and iPhone, plus one web page.

## Screens drawn

1. One camera: idle, a student card, a sheet recognised, being read, the result, too dark, several pages.
2. Attendance: doubtful answers first, a closer look, a folded part.
3. Recitation, start, exercises, end of term, availability.
4. What it cannot read: mostly doubtful, replaced sheet, layout newer than the app, handwritten slip, camera refused.
5. A pile: photographing during check-in, the queue to confirm, saved and on to the next.
6. Web: the register's source line says it was read from a photo and who confirmed it.

Not drawn: a blurry photo (same screen as "too dark", other words), a phone too slow to read, a request form (same
as the slip), dark mode, large text.

## Found while drawing

- The start sheet saves little: the unit is read, but every surah and verse is handwritten. It could be read last, or
  left to typing.
- A pile is only kept while the app is open. A long pile is better confirmed every few sheets.
- A layout newer than the app blocks reading until an update, so a layout change should ship in the apps first.

## Decided, founder

- Written parts are not read. The direction types them.
- Round 1 (2026-12-29): «المسح» in the bottom bar scans everything. One pass recognises the sheet from its code and
  reads its marks; there is no separate photo step.
- Round 1: the clear answers must name every pupil. The first drawing showed one of eleven and an unexplained picture of
  the paper.
- Round 2: the idle camera shows nothing but the camera; it cannot know yet that a sheet is coming.
- Round 2: no lining up. The four corner marks only tell the phone where the paper is.
- Round 2: doubtful pupils take less room, and the clear ones use the same row, closed.
- The sheets of 059 only need crosses and carry corner marks, so none has to be printed again for this feature.

## What 059 gives

- The code gives the sheet, page and layout version, so the phone knows where each circle is.
- The entry screens and their rules, and the check-in of returned sheets.

## How it would work

- The corner marks let the phone straighten the photo. A circle counts as crossed when it holds enough ink. No text
  recognition, and the same method on both phones.
- It runs on the phone. The photo is never sent or kept.
- It only fills the entry screen. A faint mark, two marks for one pupil or an empty last row must be settled by a
  person, and nothing is saved or sent before they confirm.
- Handwriting is shown as a piece of the photo to type.

## Decided with the approval (the recommendations, as drawn)

1. Read without a button? **Recommended:** yes. A button after five seconds for a difficult sheet, not drawn.
2. When to stop asking and offer to type? **Recommended:** above a quarter of the answers doubtful.
3. Confirm clear answers one by one? **Recommended:** no. Absences are listed with their piece of the photo, the rest
   is counted, then the review of 059.
4. Two crosses, one underlined? **Recommended:** propose the underlined one and still ask.
5. Keep unconfirmed readings if the app closes? **Recommended:** no.
6. Show that a record was read? **Recommended:** yes, to the office only.
7. Only the code in view? **Recommended:** recognise the sheet and offer typing; in check-in, also mark it returned.

## Before planning

Try the reading on real sheets from 059: pens, cheap printers, folds, photocopies. Accuracy is unproven. Real sheets
never enter the repository. Where these notes and the spec differ, the spec wins.
