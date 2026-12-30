import Foundation
import Testing
@testable import Manbitna

/// 015 FR-037: dates and figures follow the school's digits and the app language, never ISO syntax.
/// Cases ported from Android `SchoolDatesTest`.
struct SchoolFormatTests {
    private let thursday = LocalDate(year: 2026, month: 12, day: 3)!

    @Test func onlyArabIsArabicIndicAndAnythingElseKeepsWesternDigits() {
        #expect(SchoolDigits(digitSystem: "arab").arabicIndic)
        #expect(!SchoolDigits(digitSystem: "latn").arabicIndic)
        #expect(!SchoolDigits(digitSystem: nil).arabicIndic)
        #expect(SchoolDigits(arabicIndic: true).format("0123456789") == "٠١٢٣٤٥٦٧٨٩")
        #expect(SchoolDigits(arabicIndic: true).format("14:30") == "١٤:٣٠")
        #expect(SchoolDigits().format("14:30") == "14:30")
        #expect(SchoolDigits(digitSystem: "latn").format("٠٣:٥٩") == "03:59")
        #expect(SchoolDigits(digitSystem: "arab").format("۰۳:۵۹") == "٠٣:٥٩")
        #expect(SchoolDigits(arabicIndic: true).format(2026) == "٢٠٢٦")
    }

    @Test func nonDigitCharactersAreLeftAlone() {
        #expect(SchoolDigits(arabicIndic: true).format("Room ½ A-3 ⅷ") == "Room ½ A-٣ ⅷ")
        #expect(SchoolDigits().format("") == "")
    }

    @Test func aPickedDateIsReadInTheAppLanguageWithTheSchoolsDigits() {
        let arabic = formatFullDate(thursday, language: "ar", monthNames: "maghreb", digits: SchoolDigits(arabicIndic: true))
        let french = formatFullDate(thursday, language: "fr", monthNames: nil)
        let english = formatFullDate(thursday, language: "en", monthNames: nil)

        #expect(arabic.contains("٣") && arabic.contains("٢٠٢٦"))
        #expect(arabic.hasPrefix("الخميس"))
        #expect(arabic.contains("ديسمبر"))
        #expect(french == "jeudi 3 décembre 2026")
        #expect(english == "Thursday 3 December 2026")
        #expect(![arabic, french, english].contains { $0.contains("2026-12-03") }, "never ISO syntax")
    }

    @Test func theMonthStyleOfTheSchoolDecidesTheArabicMonthName() {
        let january = LocalDate(year: 2027, month: 1, day: 4)!

        #expect(formatShortDate(january, language: "ar", monthNames: "maghreb") == "4 جانفي")
        #expect(formatShortDate(january, language: "ar", monthNames: "mashreq") == "4 كانون الثاني")
        #expect(formatShortDate(january, language: "ar", monthNames: "egyptian") == "4 يناير")
        #expect(formatShortDate(january, language: "ar", monthNames: nil) == "4 جانفي", "an unknown style is the Maghreb one")
        #expect(formatShortDate(january, language: "fr", monthNames: "mashreq") == "4 janvier", "the style only applies to Arabic")
    }

    @Test func aServerTimestampBecomesTheSchoolsLocalDayAndTimeNeverRawText() {
        let moment = formatMoment("2026-12-03T13:30:00Z", zone: "Africa/Algiers", language: "fr", monthNames: nil, today: thursday)

        #expect(moment.hasPrefix("jeudi 3 décembre \u{2068}"))
        #expect(moment.contains("14:30"), "14:30 in Algiers")
        #expect(moment.hasSuffix("\u{2068}14:30\u{2069}"), "the time is bidi-isolated")
        #expect(!moment.contains("T13:30"))
        #expect(formatMoment("not a time", zone: "Africa/Algiers", language: "fr", monthNames: nil) == "not a time",
                "unreadable text is returned as it came, nothing is hidden")
    }

    @Test func aTimestampNearMidnightLandsOnTheSchoolsDayNotUTCs() {
        let late = formatMoment("2026-12-03T23:30:00-05:00", zone: "Africa/Algiers", language: "en", monthNames: nil)
        #expect(late.hasPrefix("Friday 4 December"))
        #expect(late.contains("05:30"))
    }

    @Test func timestampsAcceptFractionsAndOffsetsAndRejectInvalidValues() {
        let arabic = SchoolDigits(arabicIndic: true)
        let fractional = formatMoment("2026-12-03T13:30:15.123456Z", zone: "UTC", language: "fr", monthNames: nil, digits: arabic)
        #expect(fractional.hasSuffix("\u{2068}١٣:٣٠\u{2069}"))
        #expect(formatMoment("2026-12-03T14:30+01:00", zone: "UTC", language: "en", monthNames: nil).contains("13:30"))
        #expect(formatMoment("2026-02-30T10:00:00Z", zone: "UTC", language: "en", monthNames: nil) == "2026-02-30T10:00:00Z")
        #expect(formatMoment("2026-12-03T10:00:00", zone: "UTC", language: "en", monthNames: nil) == "2026-12-03T10:00:00",
                "an offset is required")
        #expect(formatMoment("2026-12-03T10:00:00Z", zone: "Nowhere/Land", language: "en", monthNames: nil) == "2026-12-03T10:00:00Z")
    }

    @Test func aCalendarHeaderUsesTheSameMonthNameAndDigits() {
        let december = YearMonth(year: 2026, month: 12)!
        #expect(formatMonthYear(december, language: "fr", monthNames: nil) == "décembre 2026")
        #expect(formatMonthYear(december, language: "ar", monthNames: "egyptian", digits: SchoolDigits(arabicIndic: true)) == "ديسمبر ٢٠٢٦")
    }

    /// 009 FR-036: three written forms, by use.
    @Test func aRecordDateHasItsYearAndASessionDayNamesOnlyAnotherYear() {
        let (thisYear, nextYear) = (LocalDate(year: 2026, month: 1, day: 1)!, LocalDate(year: 2027, month: 1, day: 1)!)
        #expect(formatRecordDate(thursday, language: "ar", monthNames: "maghreb") == "3 ديسمبر 2026")
        #expect(formatRecordDate(thursday, language: "ar", monthNames: "mashreq") == "3 كانون الأول 2026")
        #expect(formatSessionDay(thursday, language: "ar", monthNames: "maghreb", today: thisYear) == "الخميس 3 ديسمبر")
        #expect(formatSessionDay(thursday, language: "ar", monthNames: "maghreb", today: nextYear) == "الخميس 3 ديسمبر 2026")
        #expect(formatMoment("2026-12-03T13:30:00Z", zone: "Africa/Algiers", language: "ar", monthNames: "maghreb", today: nextYear)
            == "الخميس 3 ديسمبر 2026 \u{2068}14:30\u{2069}")
        let dates = SchoolDates(language: "ar", calendar: SchoolCalendar(monthNames: "maghreb", zone: "Africa/Algiers"), digits: SchoolDigits())
        #expect(dates.date("2026-12-03") == "3 ديسمبر 2026")
        #expect(dates.date("not a date") == "not a date")
    }

    /// 009 FR-037: isolated left to right, with marks that hold for Arabic-Indic digits too.
    @Test func aTimeRangeReadsStartFirstInBothDigitStyles() {
        #expect(timeRange("08:00:00", "09:00:00") == "\u{2066}08:00\u{200E}–\u{2060}\u{200E}09:00\u{2069}")
        #expect(timeRange("08:00", "09:00", SchoolDigits(arabicIndic: true)) == "\u{2066}٠٨:٠٠\u{200E}–\u{2060}\u{200E}٠٩:٠٠\u{2069}")
    }

    @Test func isolateWrapsInFirstStrongIsolateAndPop() {
        #expect(isolate("14:30") == "\u{2068}14:30\u{2069}")
    }

    @Test func theUILanguageIsTheFirstShippedOneAndArabicOtherwise() {
        #expect(uiLanguage(preferred: ["fr-FR"]) == "fr")
        #expect(uiLanguage(preferred: ["en"]) == "en")
        #expect(uiLanguage(preferred: ["ar-DZ", "fr"]) == "ar")
        #expect(uiLanguage(preferred: ["de", "fr"]) == "ar")
        #expect(uiLanguage(preferred: []) == "ar")
    }

    @Test func localDateRejectsDaysThatDoNotExist() {
        #expect(LocalDate(year: 2026, month: 2, day: 29) == nil)
        #expect(LocalDate(year: 2028, month: 2, day: 29) != nil)
        #expect(LocalDate(iso: "2026-12-03") == thursday)
        #expect(LocalDate(iso: "2026-1-3") == nil)
        #expect(thursday.weekday == 5)
    }
}
