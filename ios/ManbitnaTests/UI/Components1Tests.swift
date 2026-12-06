import Testing
@testable import Manbitna

/// Logic behind components 1 to 21 (009): input filtering, mark cycling, calendar arithmetic.
struct Components1Tests {
    // MARK: Inputs (#4, #5, #6)

    @Test func codeInputKeepsSixAsciiDigits() {
        #expect(MbCodeInput.sanitize("123456789") == "123456")
        #expect(MbCodeInput.sanitize("٠١٢٣٤٥") == "012345")
        #expect(MbCodeInput.sanitize("۱۲۳ ۴۵۶") == "123456")
        #expect(MbCodeInput.sanitize("12 a-3") == "123")
        #expect(MbCodeInput.sanitize("") == "")
    }

    @Test func numberFieldsStoreAsciiAndTimeKeepsDigitsAndColon() {
        #expect(MbFieldKind.number.filter("٣٠") == "30")
        #expect(MbFieldKind.amount.filter("١٢٫٥") == "12٫5")
        #expect(MbFieldKind.time.filter("٠٨:٣٠٠٠") == "08:30")
        #expect(MbFieldKind.time.filter("8h30") == "830")
        #expect(MbFieldKind.text.filter("٣٠ abc") == "٣٠ abc")
        #expect(MbFieldKind.ltr.isLTR && !MbFieldKind.text.isLTR)
    }

    @Test func counterShowsFromEightyPercent() {
        #expect(!MbTextArea.showsCounter(count: 143, maxChars: 180))
        #expect(MbTextArea.showsCounter(count: 144, maxChars: 180))
        #expect(!MbTextArea.showsCounter(count: 500, maxChars: nil))
    }

    @Test func selectFiltersByLabelAndDetailIgnoringCaseAndMarks() {
        let options = [
            MbOption(id: "1", label: "Tunis", detail: "Nord"),
            MbOption(id: "2", label: "Sfax", detail: "Café"),
            MbOption(id: "3", label: "Gabès"),
        ]
        #expect(MbSelect.filter(options, search: "  ").map(\.id) == ["1", "2", "3"])
        #expect(MbSelect.filter(options, search: "tun").map(\.id) == ["1"])
        #expect(MbSelect.filter(options, search: "cafe").map(\.id) == ["2"])
        #expect(MbSelect.filter(options, search: "gabes").map(\.id) == ["3"])
    }

    // MARK: Attendance (#14)

    @Test func marksCycleInRegisterOrder() {
        #expect(MbAttendanceMark.allCases == [.present, .absent, .late, .excused])
        #expect(MbAttendanceMark.allCases.map(\.code) == ["present", "absent", "late", "excused"])
        #expect(MbAttendanceMark(code: "late") == .late)
        #expect(MbAttendanceMark(code: "other") == nil)
        #expect(MbAttendanceMark(code: nil) == nil)
    }

    @Test func aTapSetsAMarkAndTappingItAgainClearsIt() {
        #expect(MbAttendanceMark.afterTapping(.present, current: nil) == .present)
        #expect(MbAttendanceMark.afterTapping(.absent, current: .present) == .absent)
        #expect(MbAttendanceMark.afterTapping(.absent, current: .absent) == nil)
    }

    @Test func eachMarkKeepsItsShape() {
        #expect(MbAttendanceMark.present.icon == "check")
        #expect(MbAttendanceMark.absent.icon == "x")
        #expect(MbAttendanceMark.late.icon == "clock")
        #expect(MbAttendanceMark.excused.icon == "circle-minus")
        #expect(MbAttendanceMark.icon(for: nil) == "circle-dashed")
    }

    @Test func wordsAreTheCallersAndCountsAddUp() {
        let words = MbAttendanceWords(present: "P", absent: "A", late: "L", excused: "E", unmarked: "U")
        #expect(words.label(of: .late) == "L")
        #expect(words.label(of: nil) == "U")
        let counts = MbMarkCounts.of([.present, .present, .absent, nil, .excused, nil])
        #expect(counts == MbMarkCounts(present: 2, absent: 1, late: 0, excused: 1, unmarked: 2))
        #expect(counts.marked == 4 && counts.total == 6)
        #expect(counts.of(nil) == 2)
    }

    // MARK: Date picker (#9)

    @Test func monthGridStartsOnTheSchoolsFirstDay() {
        let december = YearMonth(year: 2026, month: 12)!
        let sunday = MbCalendarLogic.cells(for: december, firstDayOfWeek: 1)
        #expect(sunday.prefix(3).map { $0?.day } == [nil, nil, 1])
        #expect(sunday.count == 2 + 31)
        let saturday = MbCalendarLogic.cells(for: december, firstDayOfWeek: 7)
        #expect(saturday.prefix(4).map { $0?.day } == [nil, nil, nil, 1])
        #expect(MbCalendarLogic.orderedWeekdays(firstDayOfWeek: 7) == [7, 1, 2, 3, 4, 5, 6])
    }

    @Test func monthsRollOverYearsAndLeapFebruaryHasTwentyNineDays() {
        #expect(MbCalendarLogic.adding(1, to: YearMonth(year: 2026, month: 12)!) == YearMonth(year: 2027, month: 1)!)
        #expect(MbCalendarLogic.adding(-1, to: YearMonth(year: 2026, month: 1)!) == YearMonth(year: 2025, month: 12)!)
        #expect(MbCalendarLogic.adding(-13, to: YearMonth(year: 2026, month: 1)!) == YearMonth(year: 2024, month: 12)!)
        #expect(MbCalendarLogic.daysIn(YearMonth(year: 2028, month: 2)!) == 29)
        #expect(MbCalendarLogic.daysIn(YearMonth(year: 2026, month: 2)!) == 28)
    }

    @Test func rangeSelectionStartsAgainAfterAFinishedRangeOrAnEarlierPick() {
        let d3 = LocalDate(year: 2026, month: 12, day: 3)!
        let d9 = LocalDate(year: 2026, month: 12, day: 9)!
        let d1 = LocalDate(year: 2026, month: 12, day: 1)!
        #expect(MbCalendarLogic.rangeSelection(start: nil, end: nil, picked: d3) == (d3, nil))
        #expect(MbCalendarLogic.rangeSelection(start: d3, end: nil, picked: d9) == (d3, d9))
        #expect(MbCalendarLogic.rangeSelection(start: d3, end: nil, picked: d1) == (d1, nil))
        #expect(MbCalendarLogic.rangeSelection(start: d3, end: d9, picked: d1) == (d1, nil))
    }

    @Test func arabicWeekdayHeadersAreTheTwoLetterForms() {
        #expect(MbCalendarLogic.shortWeekday(1, language: "ar") == "أح")
        #expect(MbCalendarLogic.shortWeekday(7, language: "ar") == "سب")
    }

    // MARK: Navigation (#19)

    @Test func navItemNameIsTheCallersDescriptionElseLabelAndUnread() {
        let unread: (Int) -> String = { "\($0) unread" }
        #expect(MbNavItem(id: "a", label: "Inbox", icon: "inbox").accessibleName(unread: unread) == "Inbox")
        #expect(MbNavItem(id: "a", label: "Inbox", icon: "inbox", badgeCount: 3).accessibleName(unread: unread) == "Inbox، 3 unread")
        #expect(MbNavItem(id: "a", label: "Inbox", icon: "inbox", badgeCount: 3, badgeDescription: "Custom").accessibleName(unread: unread) == "Custom")
    }

    // MARK: Button (#1)

    @Test func disabledButtonsAreSurfaceOnStoneWhateverTheVariant() {
        let colors = MbColors.resolve(paletteId: nil, dark: false)
        for variant in MbButtonVariant.allCases {
            let look = MbButtonLook(colors: colors, variant: variant, active: false)
            #expect(look.background(pressed: false) == colors.surface)
            #expect(look.foreground == colors.stone)
            #expect(look.border == nil)
        }
        #expect(MbButtonLook(colors: colors, variant: .primary, active: true).background(pressed: true) == colors.mainPressed)
        #expect(MbButtonLook(colors: colors, variant: .danger, active: true).border == colors.absent)
    }
}
