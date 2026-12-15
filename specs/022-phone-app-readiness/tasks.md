# Tasks: Phone app readiness (Android)

Legend: [and] Android, [ios] iPhone (the iPhone session), [shared] shared-contract session.

- [x] T001 Spec, plan, tasks, audit checklist; amend 006, 018, 021 parity rows, 012 T083
- [x] T002 [and] Back: `android:enableOnBackInvokedCallback`, `SchoolBackHost`, predictive back, `SchoolBackWalkTest` (FR-002)
- [x] T003 [and] One header: `MbTopBar` everywhere, remove full-width Back buttons, titles for framed pages (FR-001)
- [x] T004 [and] `OfficeNavigation` sections + `OfficeDrawer` + menu button (FR-003)
- [x] T005 [and] Search screen on the shared contract (FR-004)
- [x] T006 [and] Office home: band, logo, switcher, blocks `MbDecisionList`, `MbTodayMarks`, `MbTimeline`, `MbGroupTiles`, notice, contracts, fees, quick actions; refresh (FR-005, FR-006)
- [x] T007 [and] `TuitionApi`, follow-up list, payer account, record payment (FR-007)
- [x] T008 [and] Guardian statement and home action (FR-007)
  Receipts (006 receipts milestone, added 2026-12-15): the native receipt screens read `getReceipt` (`GET /api/v1/m/{membershipId}/tuition/receipts/{receiptId}`); they are not built yet and need their own tasks here, with the iPhone twin in the same change (017 FR-003).  
- [x] T009 [and] Finance officer home blocks (FR-006, FR-007)
- [x] T010 [and] Registers list order and date label (FR-011)
- [x] T011 [and] Week views open on the next school day (FR-012)
- [x] T012 [and] Student check-in explanation (FR-013)
- [x] T013 [and] Empty isolate in the guardian today line (FR-015)
- [x] T014 [and] Inventory screens (FR-008)
- [x] T015 [and] Printable directories share/print (FR-009)
- [x] T016 [and] Notice read tracking and reminders from home and notice (FR-010)
- [x] T017 [and] Window size classes: tablet, landscape, multi-window (FR-014)
- [x] T018 [and] Accessibility pass: 48 dp, labels, roles, 200% text, contrast (FR-016)
- [x] T019 [and] Dark mode walk on every role; Paparazzi baselines; Compose tests for the home blocks
- [x] T020 [and] Performance numbers in `checklists/performance.md`; APK size (FR-017)
- [x] T021 [and] Strings ar/fr/en and the completeness lint (FR-018)
- [ ] T022 [ios] iPhone follows `checklists/audit.md` (FR-019; `tokens parity`)
- [x] T023 [and] Emulator walk of every role, light and dark, one tablet profile; record in `checklists/audit.md`
