Open design/mockups/029-student-progress/index.html locally. Compare periods, open الحصيلة then الدراسة and inspect absences and homework, switch to teacher and accept one item. Check guardian totals, then staff filters and print preview. Reload to reset.

## Local validation · 2026-12-15

- Chromium and WebKit, 320, 390 and 1280 CSS pixels. All nine role and period combinations fit the viewport.
- June missing-work filter returns two pupils. Office has no receipt action. Guardian has no roster.
- Record the most recent missing June exercise for Yassine. Guardian sees 14/16, 43/48 and 130/144. Reload restores 13/16 in June.
- Chromium monthly A4 preview contains one pupil on one page without role or period controls.

Physical devices and school review of the proposed Arabic copy remain outside this walkthrough.

## Qur’an walkthrough checks

Chromium and WebKit, 320, 390 and 1280 CSS pixels. All four destinations fit in each role.
Every hizb has page and verse ranges. Boundaries use Warsh data from
[quran-meta 7.1.0](https://github.com/quran-center/quran-meta), MIT notice in the mockup.

## Three criteria — SC-006

- Yassine starts June with two absences including one excused, 16.83/20 for memorization and 102/120 repetitions.
- Under الدراسة record a late submission. All three results stay the same.
- As teacher open خريطة الحفظ then خطة التسميع and give the first passage 19/20 with 11 repetitions against 10 assigned. The family report shows 17.00/20 and 112/130. The detail page shows 113 performed.
- Leave a second passage unassessed and enter five repetitions. Only repetition totals change.
- Change the office deduction to three points. Only the unexcused day is charged.
- Reload and record an absence instead. Either reason leaves the other two results unchanged.
- Verified these flows in Chromium and WebKit and checked the three period reports fit one A4 page each in Chromium.

Earlier examples are fictional. No live register, identity checks or permanent storage.

## Paired maps — SC-007

The walkthrough starts on خريطة التكرار. The report holds the optional schoolwork and awards sections. The daily recitation plan sits below خريطة الحفظ.

- Open page 562 in juz 29, hizb 57. Switch maps in the dialog and verify the same page. The guardian has no recording action.
- Choose teacher and complete the three outstanding repetitions. June changes from 102/120 to 105/120 on the report and roster. The mark stays at 16.83/20 and the second pupil keeps the original count.
- Create an ungraded 10-repetition assignment for page 591 in hizb 60. Complete it via hizb 59. Both lists show 10/10 and the overall denominator rises by 10 only.
- Chromium and WebKit passed the above, including the keyboard selector for all 30 juz and access to both hizb at 320 and 1280 CSS pixels. Checked the four destinations at 390 and 900 pixels too. Chromium A4 report remained one page.

Use page mode for this example. The center shows the overall result and the list shows the selected hizb subtotal.

## Learning units — SC-008

Open the walkthrough with #short for a short-surah example, or use the page default.
From either map, select وحدة العرض as a guardian or وحدة التعلّم as teacher or office.
Choose سورة كاملة or مقطع من سورة to optionally jump to hizb 60. The verse option takes a group size and the teacher may adjust the surah, first verse and last verse on a lesson.

1. Preview all seven units. Changing the view alone preserves June's 102/120 and 16.83/20 and keeps historical passage names.
2. As teacher choose three verses, open a repetition assignment and select الملك 4–7. Record five of ten. Switch to quarters and open the first quarter of hizb 57. Complete the original assignment. Expect 112/130 and the same memorization grade.
3. Switch to guardian. The new teacher default is visible. A family preview cannot change it. Set an eighth for a different pupil as office and confirm the first pupil still uses quarters.
4. Test coverage for every unit from global verse 1 to 6214 inclusive, successive intervals adjacent, and all 60 hizb available. Re-run the paired map checks on the page default.

Repeated work is grouped at the first verse of the original assignment. A passage that spans a boundary can be opened from either side. The report counts it once.
