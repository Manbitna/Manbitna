import SwiftUI

// What the tuition pages share: how an amount, a day and a state are written, and the figure cards.

/// The school's money and calendar, from its verified context, for the tuition pages.
struct TuitionContext: Equatable, Sendable {
    var money: SchoolMoney
    var monthNames: String?

    @MainActor
    init(_ app: AppModel) {
        let school = app.context?.school
        money = SchoolMoney(school: school)
        monthNames = school?.monthNames
    }

    init(money: SchoolMoney, monthNames: String?) {
        self.money = money
        self.monthNames = monthNames
    }
}

/// Words and formats of the tuition pages, built from the school's settings and the person's language.
struct TuitionFormat {
    let context: TuitionContext
    let l10n: L10n

    private var symbol: String {
        let key = "currency-\(context.money.currency)"
        let word = l10n.t(key)
        return word == key ? context.money.currency : word
    }

    func amount(_ minor: Int64) -> String { context.money.text(minor, symbol: symbol) }

    /// "الخميس 3 ديسمبر 2026" for `2026-12-03`; the text itself when it is not a day.
    func day(_ iso: String?) -> String? {
        guard let iso else { return nil }
        guard let date = LocalDate(iso: iso) else { return isolate(iso) }
        return formatFullDate(
            date, language: l10n.language.rawValue, monthNames: context.monthNames, digits: context.money.digits
        )
    }

    /// "ديسمبر 2026" for a period month (`2026-12-01`).
    func month(_ iso: String?) -> String? {
        guard let iso, let date = LocalDate(iso: iso), let month = YearMonth(year: date.year, month: date.month) else { return nil }
        return formatMonthYear(
            month, language: l10n.language.rawValue, monthNames: context.monthNames, digits: context.money.digits
        )
    }

    func status(_ status: String) -> String {
        switch status {
        case "due": l10n.t("tuition-status-due")
        case "overdue": l10n.t("tuition-status-overdue")
        case "paid": l10n.t("tuition-status-paid")
        case "waived": l10n.t("tuition-status-waived")
        default: l10n.t("status-none")
        }
    }

    static func statusKind(_ status: String) -> MbStatusKind {
        switch status {
        case "overdue": .absent
        case "due": .late
        case "paid": .present
        default: .neutral
        }
    }

    func method(_ method: String) -> String {
        l10n.t(method == "transfer" ? "tuition-method-transfer" : "tuition-method-cash")
    }

    func paymentKind(_ kind: String) -> String {
        switch kind {
        case "reversal": l10n.t("tuition-payment-kind-reversal")
        case "refund": l10n.t("tuition-payment-kind-refund")
        default: l10n.t("tuition-payment-kind-payment")
        }
    }

    func chargeKind(_ kind: String?) -> String? {
        switch kind {
        case "tuition": l10n.t("tuition-kind-tuition")
        case "opening_balance": l10n.t("tuition-kind-opening-balance")
        case "other": l10n.t("tuition-kind-other")
        default: nil
        }
    }

    func adjustment(_ kind: String) -> String {
        switch kind {
        case "discount": l10n.t("tuition-adjustment-discount")
        case "waiver": l10n.t("tuition-adjustment-waiver")
        case "cancellation": l10n.t("tuition-adjustment-cancellation")
        default: l10n.t("tuition-adjustment-correction")
        }
    }

    /// A charge as one sentence: what it is for, and the month it covers.
    func chargeTitle(_ row: TuitionChargeRow) -> String {
        [row.description, month(row.periodMonth)].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · ")
    }

    /// The words of a refusal of the school; its own title when it sent one.
    func problem(_ error: APIError) -> String { AbsenceWords.message(error, l10n) }
}

/// One figure of a summary: a label above an amount. At accessibility sizes the cards stack.
struct TuitionFigure: Identifiable, Equatable {
    var label: String
    var value: String
    var kind: MbStatusKind = .neutral
    var id: String { label }
}

struct TuitionFigures: View {
    let figures: [TuitionFigure]

    @Environment(\.mbTheme) private var theme

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .top, spacing: Tokens.Space.s2) { cards }
            VStack(spacing: Tokens.Space.s2) { cards }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    @ViewBuilder private var cards: some View {
        ForEach(figures) { figure in
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                Text(verbatim: figure.label).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                Text(verbatim: figure.value).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    .monospacedDigit().fixedSize(horizontal: false, vertical: true)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(Tokens.Space.s3)
            .background(theme.colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.control))
            .overlay {
                RoundedRectangle(cornerRadius: theme.radius.control).strokeBorder(theme.colors.stone, lineWidth: Tokens.Size.hair)
            }
            .accessibilityElement(children: .combine)
        }
    }
}

extension MbCalendarLogic {
    /// Today's date in the school's zone, never the phone's (017 FR-025).
    static func today(in zone: TimeZone, now: Date = Date()) -> LocalDate {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = zone
        let parts = calendar.dateComponents([.year, .month, .day], from: now)
        return LocalDate(year: parts.year ?? 2000, month: parts.month ?? 1, day: parts.day ?? 1) ?? today()
    }
}
