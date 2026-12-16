Use closed, nested periods so a single late receipt can be followed across reports. Avoid rankings and combined scores because attendance and learning evidence have different meanings.

## Division references

The 604-page table remains the quran-meta 7.1.0 Warsh table.
For the 480 eighths use [Noureddine El-Ahmadi, ma-mushaf-muhammadi-data v1.0.0](https://github.com/ELAHMADI/ma-mushaf-muhammadi-data)
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
Converted the start references into global verse numbers and within-verse offsets.
All 114 surah and 60 hizb starts agree. Twelve eighths begin inside a verse. Show the start or remainder of the shared verse.
Use every second, fourth or eighth boundary for larger fractions. Keep the two pagination schemes separate.

## Production decisions

- **Warsh data in code, not in the database.** It is the same for every school and never edited.
  A generator script reads the walkthrough’s tables once; a unit test checks 114 surahs, 60 hizb,
  480 eighths, 604 pages, 6214 verses and increasing starts.
- **Server-rendered maps.** The walkthrough’s script is about 94 KB, over the 30 KB page budget.
- **Append-only rows with a root id**, following `profile_photo_revisions`. An audit-only history
  over updated rows was rejected: the constitution asks for corrections as new records.
- **Teacher access from teaching assignments only** (`relationships::teacher`). The general
  teacher reach also includes cover, which FR-021 excludes.
- **Absences read the existing effective-attendance view**, so corrections and family visibility
  behave as in 004.
- **Certificates and passage states are computed**, so a correction changes them without a second
  write.
- **Show the licences** (quran-meta MIT notice, CC BY 4.0 credit) on a page linked from both maps.
