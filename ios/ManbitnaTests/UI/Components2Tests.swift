import Foundation
import SwiftUI
import Testing
@testable import Manbitna

/// Components 22 to 41 and the week table (feature 017 T020). The week layout cases are ported from
/// Android `WeekTableLayoutTest` and `RedesignLogicTest`.
struct WeekTableLayoutTests {
    private func lesson(_ id: String, _ start: String, _ end: String, day: Int = 0) -> MbLesson {
        MbLesson(
            id: id, dayIndex: day, startMinute: minutesOf(start)!, endMinute: minutesOf(end)!, group: id,
            timeLabel: "\(start)–\(end)"
        )
    }

    @Test func clockTextBecomesMinutesAndNonTimesAreRefused() {
        #expect(minutesOf("08:30") == 510)
        #expect(minutesOf("00:00") == 0)
        #expect(minutesOf("24:00") == 24 * 60)
        #expect(minutesOf("8") == nil)
        #expect(minutesOf("08:75") == nil)
        #expect(minutesOf("noon") == nil)
    }

    @Test func lessonsThatDoNotOverlapShareOneLane() {
        let placed = placeLessons([lesson("a", "08:00", "09:00"), lesson("b", "09:00", "10:00")], minMinutes: 30)

        #expect(placed.map(\.lane) == [0, 0])
        #expect(placed.map(\.lanes) == [1, 1])
        #expect(placed.map(\.cluster) == [0, 1], "two clusters, since nothing overlaps")
    }

    @Test func simultaneousLessonsSitNextToEachOtherAndEachKeepsItsOwnCell() {
        let placed = placeLessons([lesson("a", "08:00", "09:00"), lesson("b", "08:00", "09:00")], minMinutes: 30)

        #expect(Set(placed.map(\.lane)) == [0, 1])
        #expect(placed.map(\.lanes) == [2, 2])
        #expect(Set(placed.map(\.cluster)).count == 1)
    }

    @Test func aChainOfOverlapsIsOneClusterThatNeedsAsManyLanesAsItsBusiestMoment() {
        // a overlaps b, b overlaps c, a and c do not overlap: c reuses a's lane.
        let placed = placeLessons(
            [lesson("a", "08:00", "09:00"), lesson("b", "08:30", "09:30"), lesson("c", "09:00", "10:00")],
            minMinutes: 30
        )
        let byId = Dictionary(uniqueKeysWithValues: placed.map { ($0.lesson.id, $0) })

        #expect(Set(placed.map(\.cluster)).count == 1)
        #expect(byId["a"]?.lanes == 2)
        #expect(byId["a"]?.lane == byId["c"]?.lane)
        #expect(byId["b"]?.lane != byId["a"]?.lane)
    }

    @Test func aShortLessonIsDrawnLongEnoughToTapAndPushesWhatItNowOverlaps() {
        // 08:00–08:10 is drawn to 08:45 (a 45-minute target), so the 08:30 lesson goes to the next lane.
        let placed = placeLessons([lesson("short", "08:00", "08:10"), lesson("next", "08:30", "09:30")], minMinutes: 45)
        let short = placed.first { $0.lesson.id == "short" }!

        #expect(short.visualEnd == minutesOf("08:45"))
        #expect(short.lanes == 2)
        #expect(placed.first { $0.lesson.id == "next" }!.lane != short.lane)
    }

    @Test func theAxisCoversWholeHoursFromTheEarliestStartToTheLatestVisualEnd() {
        let placed = placeLessons([lesson("a", "08:30", "09:15"), lesson("b", "13:00", "14:10")], minMinutes: 30)

        #expect(axisHours(placed) == 8...15)
        #expect(axisHours([]) == 8...9, "an empty day still has an axis")
    }

    @Test func aClusterListsItsLessonsForTheOverflowCell() {
        let placed = placeLessons(
            [lesson("a", "08:00", "09:00"), lesson("b", "08:00", "09:00"), lesson("c", "11:00", "12:00")],
            minMinutes: 30
        )
        let cluster = placed.first { $0.lesson.id == "a" }!.cluster

        #expect(Set(clusterOf(placed, cluster: cluster).map(\.id)) == ["a", "b"])
    }

    @Test func lessonsOfOtherDaysNeverShareLanes() {
        let monday = placeLessons([lesson("a", "08:00", "09:00", day: 0)], minMinutes: 30)
        let tuesday = placeLessons([lesson("b", "08:00", "09:00", day: 1)], minMinutes: 30)

        #expect(monday.map(\.lanes) == [1])
        #expect(tuesday.map(\.lanes) == [1])
    }
}

/// 013 FR-001..FR-007: the school's week, its rest days and the day a phone opens on.
struct SchoolWeekTests {
    private let thursday = LocalDate(year: 2026, month: 12, day: 3)!

    @Test func weekStartsAfterTheLongestWeekend() {
        #expect(SchoolWeek.start(weekendDays: [5, 6]) == 7, "Friday-Saturday weekend: Sunday")
        #expect(SchoolWeek.start(weekendDays: [6, 7]) == 1, "Saturday-Sunday weekend: Monday")
        #expect(SchoolWeek.start(weekendDays: []) == 1, "no weekend: Monday")
        #expect(SchoolWeek.start(weekendDays: [7, 1, 5]) == 2, "Sunday-Monday is the longest block")
    }

    @Test func theSevenDaysStartOnTheSchoolsFirstDayAndKeepWeekendDays() {
        let days = SchoolWeek.days(anchor: thursday, weekendDays: [5, 6])

        #expect(days.count == 7)
        #expect(days.first == LocalDate(year: 2026, month: 11, day: 29), "the Sunday before")
        #expect(days.last == LocalDate(year: 2026, month: 12, day: 5))
        #expect(days.contains(thursday))
    }

    @Test func aWeekThatCrossesAMonthAndAYearEndsOnTheRightDay() {
        let days = SchoolWeek.days(anchor: LocalDate(year: 2027, month: 1, day: 1)!, weekendDays: [6, 7])

        #expect(days.first == LocalDate(year: 2026, month: 12, day: 28), "Monday")
        #expect(days.last == LocalDate(year: 2027, month: 1, day: 3))
    }

    @Test func restDaysAreShadedAndTodayIsMarked() {
        let days = SchoolWeek.days(anchor: thursday, weekendDays: [5, 6])
        let table = SchoolWeek.tableDays(
            days: days, today: thursday, weekendDays: [5, 6], language: "ar", monthNames: "maghreb"
        )

        #expect(table.map(\.restDay) == [false, false, false, false, false, true, true])
        #expect(table.map(\.isToday) == [false, false, false, false, true, false, false])
        #expect(table[0].label == "الأحد")
        #expect(table[0].dateLabel == "29 نوفمبر")
    }

    @Test func aPhoneOpensOnTheRequestedDayElseTodayElseTheFirstDayWithLessons() {
        let plain = [MbWeekTableDay(label: "a"), MbWeekTableDay(label: "b"), MbWeekTableDay(label: "c")]
        var withToday = plain
        withToday[1].isToday = true

        #expect(weekTableFirstDay(days: withToday, lessonCounts: [2: 1], initialDay: 2) == 2)
        #expect(weekTableFirstDay(days: withToday, lessonCounts: [2: 1], initialDay: nil) == 1)
        #expect(weekTableFirstDay(days: plain, lessonCounts: [2: 1], initialDay: nil) == 2)
        #expect(weekTableFirstDay(days: plain, lessonCounts: [:], initialDay: nil) == 0)
        #expect(weekTableFirstDay(days: plain, lessonCounts: [:], initialDay: 9) == 2, "clamped to the week")
        #expect(weekTableFirstDay(days: [], lessonCounts: [:], initialDay: nil) == 0)
    }

    @Test func aRestDayTodayOpensOnTheNextSchoolDay() {
        // Sunday to Saturday, Friday and Saturday rest: today is Saturday, the week wraps to its first school day.
        var days = (0..<7).map { MbWeekTableDay(label: "d\($0)") }
        days[5].restDay = true
        days[6].restDay = true
        days[6].isToday = true
        #expect(weekTableFirstDay(days: days, lessonCounts: [:], initialDay: nil) == 0)
        // Friday rest, Saturday school: Friday today opens on Saturday.
        var friday = (0..<7).map { MbWeekTableDay(label: "d\($0)") }
        friday[5].restDay = true
        friday[5].isToday = true
        #expect(weekTableFirstDay(days: friday, lessonCounts: [:], initialDay: nil) == 6)
        // A week with no today skips a rest day with no lessons.
        var other = (0..<3).map { MbWeekTableDay(label: "d\($0)") }
        other[0].restDay = true
        #expect(weekTableFirstDay(days: other, lessonCounts: [:], initialDay: nil) == 1)
    }
}

@MainActor
struct Components2Tests {
    private let colors = MbColors.resolve(paletteId: nil, dark: false)

    // MARK: Content

    @Test func aChipUsesItsOwnShapeAndOnlyTheUnmarkedAndNeutralWordsUseFg2() {
        #expect(MbStatusKind.present.iconName == "check")
        #expect(MbStatusKind.absent.iconName == "x")
        #expect(MbStatusKind.late.iconName == "clock")
        #expect(MbStatusKind(mark: nil) == .unmarked)
        #expect(MbStatusKind(mark: .excused) == .excused)
        #expect(MbStatusKind.unmarked.textColor(in: colors) == colors.fg2)
        #expect(MbStatusKind.neutral.textColor(in: colors) == colors.fg2)
        #expect(MbStatusKind.absent.textColor(in: colors) == colors.absent)
        #expect(Set(MbStatusKind.allCases.map(\.iconName)).count == MbStatusKind.allCases.count, "never colour alone")
    }

    @Test func aBadgeCapsAt99() {
        #expect(MbBadge.text(count: 3) == "3")
        #expect(MbBadge.text(count: 99) == "99")
        #expect(MbBadge.text(count: 100) == "99+")
    }

    @Test func anAvatarShowsTheFirstLetterOrAQuestionMark() {
        #expect(MbAvatar(name: "  ليلى بن علي").initial == "ل")
        #expect(MbAvatar(name: "Sara").initial == "S")
        #expect(MbAvatar(name: "   ").initial == "؟")
    }

    @Test func aSectionHeaderJoinsItsCount() {
        #expect(MbSectionHeader(text: "الأفواج اليوم", count: "12").title == "الأفواج اليوم · 12")
        #expect(MbSectionHeader(text: "الأفواج اليوم", count: "").title == "الأفواج اليوم")
        #expect(MbSectionHeader(text: "الأفواج اليوم").title == "الأفواج اليوم")
    }

    @Test func aPhoneTableRowTitlesItsFirstCellAndListsTheRestWithTheirColumns() {
        let columns = [
            MbTableColumn(key: "name", label: "الاسم"), MbTableColumn(key: "class", label: "القسم"),
            MbTableColumn(key: "due", label: "المستحق", numeric: true),
        ]

        #expect(MbDataTable.summary(columns: columns, row: ["أمين", "1أ", "1200"]) == "القسم: 1أ · المستحق: 1200")
        #expect(MbDataTable.summary(columns: columns, row: ["أمين", "", "1200"]) == "المستحق: 1200", "blank cells are left out")
        #expect(MbDataTable.summary(columns: columns, row: ["أمين"]) == "")
    }

    @Test func aLeftToRightValueIsIsolatedAndTextFollowsItsOwnLanguage() {
        #expect(mbLTRIsolate("a@b.tn") == "\u{2066}a@b.tn\u{2069}")
        #expect(mbContentDirection(of: "مرحبا hello", fallback: .leftToRight) == .rightToLeft)
        #expect(mbContentDirection(of: "123 Hello مرحبا", fallback: .rightToLeft) == .leftToRight)
        #expect(mbContentDirection(of: "123 …", fallback: .rightToLeft) == .rightToLeft, "no letter: the app's direction")
    }

    // MARK: Messages

    @Test func aSpokenNoticeStartsWithItsFlags() {
        var notice = MbNoticeData(id: "n", sender: "s", title: "t", time: "9")
        #expect(mbNoticeSpokenPrefix(notice, unreadWord: "u", importantWord: "i", pinnedWord: "p", separator: ", ") == "")
        notice.unread = true
        notice.pinned = true
        #expect(mbNoticeSpokenPrefix(notice, unreadWord: "u", importantWord: "i", pinnedWord: "p", separator: ", ") == "u, p, ")
    }

    @Test func sendStaysOffWhileTheReplyIsBlankOrTheComposerIsDisabled() {
        #expect(!MbComposer.canSend(text: "  \n", enabled: true))
        #expect(MbComposer.canSend(text: "شكرا", enabled: true))
        #expect(!MbComposer.canSend(text: "شكرا", enabled: false))
    }

    // MARK: Feedback

    @Test func aReasonOfThreeCharactersUnlocksConfirm() {
        #expect(MbDialog.canConfirm(reasonRequired: false, reason: ""))
        #expect(!MbDialog.canConfirm(reasonRequired: true, reason: ""))
        #expect(!MbDialog.canConfirm(reasonRequired: true, reason: "  ab  "))
        #expect(MbDialog.canConfirm(reasonRequired: true, reason: " abc "))
    }

    @Test func aToastStaysFourSecondsOrEightWithAnAction() {
        #expect(MbToastState.duration(hasAction: false) == .seconds(4))
        #expect(MbToastState.duration(hasAction: true) == .seconds(8))
    }

    @Test func oneToastAtATimeAndItsActionRunsOnceThenHidesIt() {
        let state = MbToastState()
        var undone = 0
        state.show("أُرسل السجل")
        state.show("حُذف", actionLabel: "تراجع") { undone += 1 }

        #expect(state.current?.message == "حُذف")
        #expect(state.current?.actionLabel == "تراجع")
        state.perform()
        state.perform()
        #expect(undone == 1)
        #expect(state.current == nil)
    }

    @Test func anActionWithoutALabelOrAHandlerIsNotOffered() {
        let state = MbToastState()
        state.show("a", actionLabel: "تراجع")
        #expect(state.current?.actionLabel == nil)
        state.show("b", actionLabel: nil) {}
        #expect(state.current?.actionLabel == nil)
    }

    @Test func aSheetFitsItsContentUpToNinetyPercent() {
        #expect(MbBottomSheet<EmptyView, EmptyView>.fitted(240, screen: 800) == .height(240))
        #expect(MbBottomSheet<EmptyView, EmptyView>.fitted(2000, screen: 800) == .fraction(0.9))
    }

    /// `mbNoPull` leans on this: without it a sheet takes the pull to refresh of the page under it.
    @Test func theRefreshActionCanBeTakenOutOfTheEnvironment() {
        #expect(\EnvironmentValues.refresh is WritableKeyPath<EnvironmentValues, RefreshAction?>)
    }

    @Test func theSyncIndicatorHasExactlyTheRegisterStates() {
        #expect(MbSyncState.allCases.count == 7)
        let keys = Set(MbSyncState.allCases.map(\.messageKey))
        #expect(keys == [
            "sync-saved-local", "sync-submitted-local", "sync-sending", "sync-sent", "sync-failed",
            "register-sync-auth", "android-register-role-ended",
        ])
    }

    @Test func everySyncStateSaysItInTheAppLanguage() {
        let ar = L10n(.ar)
        for state in MbSyncState.allCases {
            let label = state.label(time: "08:42", l10n: ar)
            #expect(!label.isEmpty && label != state.messageKey, "\(state) has an Arabic sentence")
        }
        let en = L10n(.en)
        #expect(MbSyncState.savedLocal.label(time: nil, l10n: en) == "Saved on this phone, not yet received by the school")
        #expect(MbSyncState.sent.label(time: "08:42", l10n: en).contains("08:42"))
        #expect(MbSyncState.sent.label(time: nil, l10n: en) == en.t("register-draft-received"))
    }

    @Test func theRegisterBarNeverSaysSubmittedForADraft() {
        let en = L10n(.en)
        func label(_ submitted: Bool, _ at: String?, _ receipt: Bool) -> String? {
            MbSyncState.registerLabel(state: .sent, submitted: submitted, receivedAt: at, hasReceipt: receipt, l10n: en)
        }

        #expect(label(true, "09:10", true)?.contains("09:10") == true)
        #expect(label(true, nil, false) == en.t("register-status-submitted"))
        #expect(label(false, "09:10", true)?.contains("09:10") == true)
        #expect(label(false, nil, true) == en.t("register-draft-received"))
        #expect(label(false, nil, false) == nil, "nothing sent yet")
        #expect(MbSyncState.registerLabel(state: .needsSignIn, submitted: false, receivedAt: nil, hasReceipt: false, l10n: en) == en.t("register-sync-auth"))
    }

    @Test func theOverflowCellCountsItsSessionsWithPluralRules() {
        let en = L10n(.en)
        #expect(en.t("wg-overflow", 1) == "One session, show details")
        #expect(en.t("wg-overflow", 3) == "3 sessions, show details")
    }

    // MARK: Brand, family, files, print

    @Test func theSchoolMarkDrawsInOneColourBelow24Points() {
        #expect(MbMark.isMono(size: 23))
        #expect(!MbMark.isMono(size: 24))
    }

    @Test func childrenStackWhenThereAreMoreThanTwoOrTextIsLarge() {
        #expect(!MbChildSwitcher.stacks(childCount: 2, typeSize: .large))
        #expect(MbChildSwitcher.stacks(childCount: 3, typeSize: .large))
        #expect(MbChildSwitcher.stacks(childCount: 2, typeSize: .xxLarge))
    }

    @Test func printingPicksTheClosestPaperTheSheetOffers() {
        let letter = CGSize(width: 612, height: 792)
        let a4 = CGSize(width: 595, height: 842)
        let a5 = CGSize(width: 420, height: 595)

        #expect(MbPrintMedia.a4.closest(in: [letter, a4, a5]) == 1)
        #expect(MbPrintMedia.a5.closest(in: [letter, a4, a5]) == 2)
        #expect(MbPrintMedia.a4.closest(in: [letter]) == 0)
        #expect(MbPrintMedia.a4.closest(in: []) == nil)
    }

    @Test func weekdayKeysFollowTheIsoWeekday() {
        #expect(weekdayKey(1) == "weekday-1")
        #expect(weekdayKey(7) == "weekday-7")
        #expect(weekdayKey(9) == "weekday-7")
    }
}

/// 009 FR-038: a date and a time are chosen, never typed.
struct PickerLogicTests {
    @Test func minutesAreFiveApartAndAStoredOneOffTheGridStays() {
        #expect(MbTimeLogic.minutes(current: nil) == Array(stride(from: 0, through: 55, by: 5)))
        #expect(MbTimeLogic.minutes(current: 7).prefix(4) == [0, 5, 7, 10])
    }

    @Test func aTimeIsReadFromItsTextAndNothingElse() {
        #expect(MbTimeLogic.parts("08:10").map { [$0.hour, $0.minute] } == [8, 10])
        #expect(MbTimeLogic.parts("") == nil)
        #expect(MbTimeLogic.parts("24:00") == nil)
        #expect(MbTimeLogic.text(8, 5) == "08:05")
    }

    @Test func yearsReachACenturyBackAndKeepAnOlderOne() {
        let years = MbTimeLogic.years(today: 2026, shown: 2026)
        #expect(years.first == 1926 && years.last == 2036)
        #expect(MbTimeLogic.years(today: 2026, shown: 1920).first == 1920)
    }

    /// 009 FR-022: the school counts its weekend from Monday, the calendar from Sunday.
    @Test func theWeekendOfTheSchoolIsFridayAndSaturdayInThePicker() {
        #expect((1...7).filter { [5, 6].contains(MbCalendarLogic.isoWeekday($0)) } == [6, 7])
        #expect(MbCalendarLogic.isoWeekday(1) == 7 && MbCalendarLogic.isoWeekday(2) == 1)
    }

    /// 009 FR-040: beside a chip and a button there is no room for the name.
    @Test func aRowWithAChipAndAButtonMovesThemUnderTheName() {
        let chip = MbDataChip(kind: .absent, label: "لم يُتّصل")
        let button = MbDataAction(label: "اتصال", icon: "phone")
        #expect(MbDataRow(id: "1", title: "إبراهيم", chip: chip, button: button).isCrowded)
        #expect(!MbDataRow(id: "1", title: "إبراهيم", chip: chip).isCrowded)
        #expect(!MbDataRow(id: "1", title: "إبراهيم", button: button).isCrowded)
    }
}
