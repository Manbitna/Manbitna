import SwiftUI

// What the absence and cover pages share: the school's time and calendar settings, how a moment or a state is
// written, loading a page's first read, and the words for a refusal.

/// The school's zone and calendar settings, from the verified context (the iPhone never uses its own zone).
struct AbsencePageSetting: Equatable, Sendable {
    var zone: TimeZone
    var monthNames: String
    var showHijri: Bool
    /// The school's rest days (ISO weekdays); empty while a saved copy predates them, so no day is shaded.
    var weekendDays: Set<Int>

    init(zone: TimeZone, monthNames: String, showHijri: Bool, weekendDays: Set<Int>) {
        self.zone = zone
        self.monthNames = monthNames
        self.showHijri = showHijri
        self.weekendDays = weekendDays
    }

    @MainActor
    init(_ app: AppModel) {
        let school = app.context?.school
        zone = school.flatMap { TimeZone(identifier: $0.timezone) } ?? .current
        monthNames = school?.monthNames ?? "maghreb"
        showHijri = (school?.calendarDisplay ?? "both") != "gregorian"
        weekendDays = Set(school?.weekendDays ?? [])
    }
}

/// The three ways a text is shown from a moment: a day and time, a day, a clock range.
enum AbsenceFormat {
    static func moment(_ date: Date, _ setting: AbsencePageSetting, language: String, digits: SchoolDigits) -> String {
        formatMoment(date, zone: setting.zone, language: language, monthNames: setting.monthNames, digits: digits)
    }

    /// The time of an absence (004 FR-043): a whole day by its day, several by the first and the last, anything else
    /// with its times.
    static func range(_ startsAt: Date, _ endsAt: Date, _ setting: AbsencePageSetting, l10n: L10n, digits: SchoolDigits) -> String {
        let language = l10n.language.rawValue
        let calendar = absenceCalendar(setting.zone)
        let wholeDays = calendar.startOfDay(for: startsAt) == startsAt
            && calendar.startOfDay(for: endsAt) == endsAt
        let first = LocalDate(startsAt, zone: setting.zone)
        guard wholeDays, let beforeEnd = calendar.date(byAdding: .day, value: -1, to: endsAt),
              case let last = LocalDate(beforeEnd, zone: setting.zone), last >= first
        else {
            if LocalDate(endsAt, zone: setting.zone) == first {
                func time(_ date: Date) -> String {
                    let parts = calendar.dateComponents([.hour, .minute], from: date)
                    return MbTimeLogic.text(parts.hour ?? 0, parts.minute ?? 0)
                }
                return "\(formatSessionDay(first, language: language, monthNames: setting.monthNames, digits: digits)) \(timeRange(time(startsAt), time(endsAt), digits))"
            }
            return l10n.t(
                "absence-range", moment(startsAt, setting, language: language, digits: digits),
                moment(endsAt, setting, language: language, digits: digits)
            )
        }
        let start = formatSessionDay(first, language: language, monthNames: setting.monthNames, digits: digits)
        guard last != first else { return l10n.t("absence-whole-day", start) }
        return l10n.t("absence-range", start, formatSessionDay(last, language: language, monthNames: setting.monthNames, digits: digits))
    }

    /// "08:00–09:30", isolated so it keeps its order in a right-to-left sentence.
    static func clock(_ start: String, _ end: String, digits: SchoolDigits) -> String {
        timeRange(start, end, digits)
    }

    /// "Thursday 3 December 08:00–09:30" for a session of the desk.
    static func session(_ item: CoverDeskItem, _ setting: AbsencePageSetting, language: String, digits: SchoolDigits) -> String {
        let clock = clock(item.startTime, item.endTime, digits: digits)
        guard let day = LocalDate(iso: item.sessionDate) else { return "\(isolate(digits.format(item.sessionDate))) \(clock)" }
        return "\(formatSessionDay(day, language: language, monthNames: setting.monthNames, digits: digits)) \(clock)"
    }
}

enum AbsenceWords {
    static func status(_ status: String, _ l10n: L10n) -> String {
        switch status {
        case "confirmed": l10n.t("absence-status-confirmed")
        case "reported": l10n.t("absence-status-reported")
        case "withdrawn": l10n.t("absence-status-withdrawn")
        default: l10n.t("status-none")
        }
    }

    static func statusKind(_ status: String) -> MbStatusKind {
        switch status {
        case "confirmed": .present
        case "reported": .late
        default: .neutral
        }
    }

    /// A desk state or a decision kind.
    static func cover(_ state: String, _ l10n: L10n) -> String {
        switch state {
        case "pending_confirmation": l10n.t("desk-state-pending_confirmation")
        case "pending": l10n.t("desk-state-pending")
        case "assigned": l10n.t("desk-state-assigned")
        case "cancelled": l10n.t("desk-state-cancelled")
        case "uncovered": l10n.t("desk-state-uncovered")
        default: l10n.t("status-none")
        }
    }

    static func coverKind(_ state: String) -> MbStatusKind {
        switch state {
        case "assigned": .present
        case "cancelled": .neutral
        case "uncovered": .absent
        default: .late
        }
    }

    /// A decision as one line: its word, and the substitute when there is one.
    static func decision(_ decision: CoverDecisionRecord, _ l10n: L10n) -> String {
        [cover(decision.kind, l10n), decision.substituteName].compactMap { $0 }.joined(separator: " · ")
    }

    static func staffKind(_ kind: String, _ l10n: L10n) -> String {
        switch kind {
        case "regular": l10n.t("staff-kind-regular")
        case "occasional": l10n.t("staff-kind-occasional")
        case "external": l10n.t("staff-kind-external")
        default: kind
        }
    }

    static func flag(_ flag: String, _ l10n: L10n) -> String {
        let key = "cover-flag-\(flag)"
        let text = l10n.t(key)
        return text == key ? flag : text
    }

    static func blocked(_ reason: String, _ l10n: L10n) -> String {
        let key = "cover-blocked-\(reason)"
        let text = l10n.t(key)
        return text == key ? reason : text
    }

    /// The school's own sentence when it sent one; a translated one for a refusal this app raised itself.
    static func message(_ error: APIError, _ l10n: L10n) -> String {
        if case .problem(let problem) = error, problem.title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            switch problem.code {
            case "late_reason_required": return l10n.t("android-absence-error-late-reason")
            case "validation_failed": return l10n.t("android-absence-error-order")
            default:
                let key = "problem-" + problem.code.replacingOccurrences(of: "_", with: "-")
                let text = l10n.t(key)
                if text != key { return text }
            }
        }
        return error.userMessage(l10n)
    }
}

/// The scrolling page every absence and cover page sits in.
struct AbsenceScroll<Content: View>: View {
    @ViewBuilder let content: Content
    @Environment(\.mbTheme) private var theme

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                content
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.vertical, Tokens.Space.s4)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(theme.colors.bg)
    }
}

/// A heading and the like inside a page: aligned with the rows' text.
struct AbsenceHeading: View {
    let text: String
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: text)
            .mbText(theme.type.heading)
            .foregroundStyle(theme.colors.fg)
            .accessibilityAddTraits(.isHeader)
            .padding(.horizontal, Tokens.Space.s4)
    }
}

struct AbsenceLine: View {
    let text: String
    var strong = false
    var muted = false
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: text)
            .mbText(strong ? theme.type.bodyStrong : theme.type.body)
            .foregroundStyle(muted ? theme.colors.fg2 : theme.colors.fg)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Tokens.Space.s4)
    }
}

/// A refusal or failure, with a way to read again when it can help.
struct AbsenceProblemBanner: View {
    let error: APIError
    var retry: (() -> Void)?
    @Environment(\.l10n) private var l10n

    var body: some View {
        MbBanner(
            kind: .error, text: AbsenceWords.message(error, l10n),
            actionLabel: error.isRetryable ? l10n.t("sync-retry") : nil, onAction: retry
        )
        .padding(.horizontal, Tokens.Space.s4)
    }
}

/// A page's first read (the staff record, the desk row a route names): a skeleton, then the content, or the
/// reason it could not load with a retry.
struct AbsenceRouteLoad<Value: Sendable, Content: View>: View {
    let load: @MainActor () async throws(APIError) -> Value
    @ViewBuilder let content: (Value) -> Content

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @State private var value: Value?
    @State private var failure: APIError?
    @State private var attempt = 0

    var body: some View {
        if let value {
            content(value)
        } else {
            ScrollView {
                if let failure {
                    MbEmptyState(
                        text: AbsenceWords.message(failure, l10n), icon: "clock", actionLabel: l10n.t("sync-retry"),
                        onAction: { self.failure = nil; attempt += 1 }
                    )
                    .frame(maxWidth: .infinity, minHeight: 360)
                } else {
                    MbSkeleton().padding(Tokens.Space.s4)
                }
            }
            .background(theme.colors.bg)
            // The failed state can be pulled too (028 FR-037).
            .mbLoad(id: attempt) {
                do throws(APIError) {
                    value = try await load()
                    failure = nil
                    return true
                } catch {
                    failure = error
                    return false
                }
            }
        }
    }
}
