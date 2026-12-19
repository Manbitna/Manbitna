import SwiftUI

/// A model that runs one request at a time and keeps the failure for its page (015 FR-030, FR-039).
@MainActor
protocol Failing: AnyObject {
    var loading: Bool { get set }
    var failure: APIError? { get set }
}

extension Failing {
    /// Runs `work`; a failure is kept as `failure` (never thrown to the page) and the result says whether
    /// it worked. A request ended because the page went away is not a failure.
    @discardableResult
    func attempt(_ work: () async throws -> Void) async -> Bool {
        loading = true
        failure = nil
        defer { loading = false }
        do {
            try await work()
            return true
        } catch {
            if Task.isCancelled || error is CancellationError { return false }
            failure = APIError.from(error)
            return false
        }
    }

    /// The school's per-field messages of a refused request (`errors`), keyed by the wire field name.
    var fieldErrors: [String: String] {
        if case .problem(let problem) = failure { problem.errors ?? [:] } else { [:] }
    }

    /// The school's own refusal, when it was one.
    var problem: APIProblem? {
        if case .problem(let problem) = failure { problem } else { nil }
    }
}

/// Dates, times and numbers as the school writes them (015 FR-037): its language, month names and digits,
/// never `2026-12-04`.
struct PageFormat {
    let l10n: L10n
    let monthNames: String?
    let digits: SchoolDigits

    /// A localised message with the school's digits.
    func t(_ key: String) -> String { digits.format(l10n.t(key)) }
    func t(_ key: String, _ a: any CVarArg) -> String { digits.format(l10n.t(key, a)) }
    func t(_ key: String, _ a: any CVarArg, _ b: any CVarArg) -> String { digits.format(l10n.t(key, a, b)) }
    func t(_ key: String, _ a: any CVarArg, _ b: any CVarArg, _ c: any CVarArg) -> String {
        digits.format(l10n.t(key, a, b, c))
    }

    /// "الخميس 3 ديسمبر 2026"; the original text when it is not a date.
    func date(_ iso: String) -> String {
        LocalDate(iso: iso).map {
            formatFullDate($0, language: l10n.language.rawValue, monthNames: monthNames, digits: digits)
        } ?? iso
    }

    /// "from … to …" for a closed period, "since …" for an open one.
    func period(from: String, to: String?, openKey: String, rangeKey: String) -> String {
        to.map { t(rangeKey, date(from), date($0)) } ?? t(openKey, date(from))
    }

    /// "08:00–09:00" in the school's digits.
    func time(_ start: String, _ end: String) -> String {
        digits.format("\(start)–\(end)")
    }

    func number(_ value: Int) -> String { digits.format(value) }

    func weekday(_ weekday: Int) -> String { l10n.t(weekdayKey(weekday)) }
}

/// Builds the `PageFormat` of the school from the environment, for the pages of this area.
struct PageFormatReader<Content: View>: View {
    let monthNames: String?
    @ViewBuilder var content: (PageFormat) -> Content

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        content(PageFormat(l10n: l10n, monthNames: monthNames, digits: digits))
    }
}

extension EnvironmentValues {
    /// The school's rest days from the verified context; nil while a saved copy predates them (no day is shaded then).
    @Entry var schoolWeekendDays: Set<Int>?
}

/// A date field that shows the day as the school writes it and, when optional, can be emptied again.
struct SchedDateField: View {
    let label: String
    @Binding var value: LocalDate?
    let format: PageFormat
    var error: String?
    var optional = false

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolWeekendDays) private var weekendDays

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            MbDatePicker(
                label: label, value: value, weekendDays: weekendDays ?? [],
                monthStyle: MonthStyle(setting: format.monthNames), error: error
            ) { value = $0 }
            if optional, value != nil {
                MbButton(l10n.t("android-date-clear"), variant: .quiet) { value = nil }
            }
        }
    }
}

enum SchedDates {
    /// `2026-12-04` for a picked day, as the school's API reads it.
    static func iso(_ date: LocalDate) -> String {
        String(format: "%04d-%02d-%02d", date.year, date.month, date.day)
    }

    static func iso(_ date: LocalDate?) -> String { date.map { iso($0) } ?? "" }

    /// Today as a calendar day in the school's zone; the phone's zone when the school's is unknown.
    static func today(zone: String) -> LocalDate {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: zone) ?? .current
        let parts = calendar.dateComponents([.year, .month, .day], from: Date())
        return LocalDate(year: parts.year ?? 2000, month: parts.month ?? 1, day: parts.day ?? 1) ?? MbCalendarLogic.today()
    }

    static func addingDays(_ days: Int, to iso: String) -> String? {
        LocalDate(iso: iso).map { Self.iso(SchoolWeek.adding(days, to: $0)) }
    }
}

/// The weekdays a form offers: Sunday first, as the Android forms do.
let scheduleFormWeekdays = [7, 1, 2, 3, 4, 5, 6]

/// The page's scroll, spacing and background; every page of this area uses it.
struct SchedPage<Content: View>: View {
    var padded = true
    @ViewBuilder var content: Content

    @Environment(\.mbTheme) private var theme

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) { content }
                .padding(.horizontal, padded ? Tokens.Space.s4 : 0)
                .padding(.vertical, Tokens.Space.s3)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(theme.colors.bg)
        .scrollDismissesKeyboard(.interactively)
    }
}

extension String {
    var schedTrimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }
}

extension View {
    /// The page's own title in the navigation bar; nil keeps the shell's. Keep `text`'s nil-ness fixed for a page:
    /// switching it changes the view's identity.
    @ViewBuilder func schedTitle(_ text: String?) -> some View {
        if let text { navigationTitle(text) } else { self }
    }
}

/// A page heading and a line of body text in the school's theme.
struct SchedHeading: View {
    let text: String
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: text).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
            .accessibilityAddTraits(.isHeader)
    }
}

struct SchedBody: View {
    let text: String
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: text).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// The failure of the last request, in the person's language, with a way to dismiss it (and to retry).
struct FailureBanner: View {
    let failure: APIError?
    var onRetry: (() -> Void)?
    let onClose: () -> Void

    @Environment(\.l10n) private var l10n

    var body: some View {
        if let failure {
            MbBanner(
                kind: .error, text: failure.userMessage(l10n),
                actionLabel: failure.isRetryable && onRetry != nil ? l10n.t("sync-retry") : nil, onAction: onRetry,
                onClose: onClose, closeLabel: l10n.t("action-close")
            )
        }
    }
}

/// A message that follows a saved change ("The availability was saved."), until it is dismissed.
struct NoticeBanner: View {
    let text: String?
    let onClose: () -> Void

    @Environment(\.l10n) private var l10n

    var body: some View {
        if let text {
            MbBanner(kind: .success, text: text, onClose: onClose, closeLabel: l10n.t("action-close"))
        }
    }
}

/// One line of a clash or blocking item: the resource, the group and the time.
func clashText(_ clash: Sched.Clash, _ format: PageFormat) -> String {
    [clash.resourceName, clash.groupLabel, format.time(clash.startTime, clash.endTime)]
        .compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · ")
}

/// The same line for the clash a refused slot carries in its problem (`APIProblem.clashes`, 003).
func clashText(_ clash: ProblemClash, _ format: PageFormat) -> String {
    clashText(
        Sched.Clash(resourceName: clash.resourceName, groupLabel: clash.groupLabel, startTime: clash.startTime, endTime: clash.endTime),
        format
    )
}
