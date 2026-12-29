# 060 · Read a sheet from a photo: mockup notes

Status: **started, incomplete**. Four screens moved from [059](../059-paper-teachers/NOTES.md) on 2026-12-29 (founder:
draw this feature on its own). [Draft spec](../../../specs/060-sheet-photo-reading/spec.md).

Open `index.html` over HTTP from the repo root. `build.py` reuses the phone frame, sheets and captured pages of 059.
Android and iPhone only.

## Drawn

Photograph the sheet, corners missing, check attendance, check recitation.

## Still to draw

Several pages; start, exercises, end-of-term and availability; a bad photo; a sheet that is mostly doubtful; an
unknown layout, a replaced sheet, a slip or a student card; camera refused; a pile in one go; how a read record is
shown to the office.

## Decided, founder

- Written parts are not read. The direction types them.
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

## Open questions, with recommendations

1. Read without a button once the corners are visible? **Recommended:** yes, with a button after a few seconds.
2. How many doubtful answers before offering to type? **Recommended:** a quarter of the sheet.
3. Show the office that a record was read? **Recommended:** yes, beside who entered it.
4. Join it with check-in? **Recommended:** yes, last.

## Before planning

Try the reading on real sheets from 059: pens, cheap printers, folds, photocopies. Accuracy is unproven. Real sheets
never enter the repository.
