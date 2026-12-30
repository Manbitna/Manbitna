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

    /// A record date, "3 ديسمبر 2026" (009 FR-036); the text itself when it is not a day.
    func day(_ iso: String?) -> String? {
        guard let iso else { return nil }
        guard let date = LocalDate(iso: iso) else { return isolate(iso) }
        return formatRecordDate(date, language: l10n.language.rawValue, monthNames: context.monthNames, digits: context.money.digits)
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

    /// The same in a list row, which has one line: the month first, so that it is never the part cut off.
    func rowTitle(_ row: TuitionChargeRow) -> String {
        [month(row.periodMonth), row.description].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · ")
    }

    /// The words of a refusal of the school; its own title when it sent one.
    func problem(_ error: APIError) -> String { AbsenceWords.message(error, l10n) }
}

/// One figure of a summary: a label and an amount.
struct TuitionFigure: Identifiable, Equatable {
    var label: String
    var value: String
    var kind: MbStatusKind = .neutral
    var id: String { label }
}

/// The figures of an account in one card: the first, what is left, on its own and larger, the others two by two;
/// one column at accessibility sizes, where two amounts clip (017 FR-041).
struct TuitionFigures: View {
    let figures: [TuitionFigure]

    @Environment(\.mbTheme) private var theme
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let columns = typeSize.isAccessibilitySize ? 1 : 2
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let first = figures.first { cell(first, theme.type.title) }
            LazyVGrid(
                columns: Array(repeating: GridItem(.flexible(), spacing: Tokens.Space.s3, alignment: .topLeading), count: columns),
                alignment: .leading, spacing: Tokens.Space.s3
            ) {
                ForEach(figures.dropFirst()) { cell($0, theme.type.bodyStrong) }
            }
        }
        .padding(Tokens.Space.s4)
        .mbCard()
    }

    private func cell(_ figure: TuitionFigure, _ style: MbTextStyle) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: figure.label).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            Text(verbatim: figure.value).mbText(style).monospacedDigit()
                .foregroundStyle(figure.kind == .absent ? theme.colors.absent : theme.colors.fg)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}

/// «مراسلة وليّ الأمر» with the school's reminder as an editable draft, and «اتصال», each only when the answer carried
/// what it needs (006 FR-014). Nothing is sent before the person presses send.
struct PayerContact {
    let writer: Writer?
    let openURL: OpenURLAction
    let l10n: L10n

    @MainActor
    func actions(person: String?, phone: String?, reminder: String?) -> [MbDataAction] {
        var actions: [MbDataAction] = []
        if let writer, let person {
            actions.append(MbDataAction(label: l10n.t("tuition-write-payer"), icon: "message-circle") {
                writer.write(person, .guardian, draft: reminder)
            })
        }
        if let url = SchoolContact.dialURL(phone) {
            actions.append(MbDataAction(label: l10n.t("call-action"), icon: "phone") { openURL(url) })
        }
        return actions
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
