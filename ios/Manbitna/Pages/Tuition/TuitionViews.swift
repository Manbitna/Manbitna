import SwiftUI

// The finance desk (P42 to P45; 006 US5, FR-006, FR-007, FR-010, FR-014; 017 FR-034) and the guardian's
// statement (P46; 006 FR-012; 017 FR-035). Port of the web pages `finance/tuition` and `family/statement`.
// Receipts are not built: the API has none (017 FR-023).

// MARK: - Follow-up list (P42)

struct TuitionFollowUpView: View {
    let format: TuitionContext
    let open: (SchoolRoute) -> Void
    @State private var model: TuitionFollowUpModel

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(service: any TuitionService, context: TuitionContext, open: @escaping (SchoolRoute) -> Void) {
        format = context
        self.open = open
        _model = State(initialValue: TuitionFollowUpModel(service: service))
    }

    private var words: TuitionFormat { TuitionFormat(context: format, l10n: l10n) }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = model.problem { AbsenceProblemBanner(error: problem) { Task { await model.load() } } }
                if let summary = model.summary { summaryCard(summary) }
                filters
                if !model.loaded {
                    MbSkeleton().padding(.horizontal, Tokens.Space.s4)
                } else if model.items.isEmpty && model.problem == nil {
                    // Zero due and no match are different answers; the totals above stay whatever the filters say.
                    let filtered = model.filter.status != nil || model.filter.trimmedQuery != nil
                    MbEmptyState(
                        text: l10n.t(filtered ? "tuition-no-match" : "tuition-followup-empty"), icon: "banknote",
                        actionLabel: filtered ? l10n.t("more-clear-search") : nil,
                        onAction: filtered ? { model.filter = TuitionFilter(status: nil) } : nil
                    )
                } else {
                    MbListCard {
                        ForEach(model.items) { row in
                            chargeRow(row, last: row.id == model.items.last?.id)
                                .onAppear { if row.id == model.items.last?.id { Task { await model.loadMore() } } }
                        }
                    }
                    .padding(.horizontal, Tokens.Space.s4)
                    if model.loadingMore { MbSkeleton(rows: 1).padding(.horizontal, Tokens.Space.s4) }
                }
            }
            .padding(.vertical, Tokens.Space.s4)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(theme.colors.bg)
        .mbLoad(id: model.filter, owner: model) {
            if !model.filter.query.isEmpty { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled else { return false }
            // The figures too: this also runs after a payment recorded elsewhere and on a pull.
            await model.load()
            return model.problem == nil
        }
    }

    /// المتبقي for the whole school as the headline, labelled by its scope, with the overdue part of it and the collected
    /// beneath (FR-031). It does not move with the filters.
    private func summaryCard(_ summary: TuitionSummary) -> some View {
        let colors = theme.colors
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            Text(verbatim: l10n.t("tuition-school-total")).mbText(theme.type.small).foregroundStyle(colors.onMain.opacity(0.85))
            Text(verbatim: words.amount(summary.outstanding)).mbText(theme.type.title).foregroundStyle(colors.onMain).monospacedDigit()
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: l10n.t("tuition-summary-overdue-part")).mbText(theme.type.small)
                    Text(verbatim: words.amount(summary.overdue)).mbText(theme.type.bodyStrong).monospacedDigit()
                }
                Spacer()
                VStack(alignment: .trailing, spacing: 2) {
                    Text(verbatim: l10n.t("tuition-summary-collected")).mbText(theme.type.small)
                    Text(verbatim: words.amount(summary.collectedThisMonth)).mbText(theme.type.bodyStrong).monospacedDigit()
                }
            }
            .foregroundStyle(colors.onMain)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(Tokens.Space.s4)
        .background(colors.main, in: RoundedRectangle(cornerRadius: theme.radius.card))
        .padding(.horizontal, Tokens.Space.s4)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("tuition.summary")
    }

    private var filters: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbSearchField(label: l10n.t("tuition-filter-search"), query: $model.filter.query, showsLabel: false)
            MbSegmented(
                options: [MbOption(id: "any", label: l10n.t("tuition-filter-any"))]
                    + ["overdue", "due", "paid"].map { MbOption(id: $0, label: words.status($0)) },
                selectedId: model.filter.status ?? "any"
            ) { model.filter.status = $0 == "any" ? nil : $0 }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    private func chargeRow(_ row: TuitionChargeRow, last: Bool) -> some View {
        MbListRow(
            primary: row.studentName, secondary: words.status(row.status), showDivider: !last,
            onTap: { open(SchoolRoute(.TuitionCharge, id: row.id)) },
            leading: { EmptyView() },
            trailing: {
                HStack(spacing: Tokens.Space.s2) {
                    MbStatusChip(kind: TuitionFormat.statusKind(row.status), label: words.amount(row.outstanding), showsIcon: false)
                    MbChevron()
                }
            }
        )
        .accessibilityIdentifier("tuition-row")
    }
}

// MARK: - A charge (P43)

struct TuitionChargeView: View {
    let format: TuitionContext
    let canRecord: Bool
    let open: (SchoolRoute) -> Void
    @State private var model: TuitionChargeModel

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(service: any TuitionService, context: TuitionContext, chargeId: String, canRecord: Bool, open: @escaping (SchoolRoute) -> Void) {
        format = context
        self.canRecord = canRecord
        self.open = open
        _model = State(initialValue: TuitionChargeModel(service: service, chargeId: chargeId))
    }

    private var words: TuitionFormat { TuitionFormat(context: format, l10n: l10n) }

    var body: some View {
        AbsenceScroll {
            if let problem = model.problem { AbsenceProblemBanner(error: problem, retry: { Task { await model.load() } }) }
            if let charge = model.charge {
                TuitionChargeBody(charge: charge, words: words, open: open, canRecord: canRecord, studentPage: true)
            } else if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            }
        }
        .mbLoad(owner: model) { await model.load(); return model.problem == nil }
    }
}

/// A charge's amounts, instalments, adjustments and the payments taken from it. Used on the desk, on the
/// statement and on a child's page, so the three read the same.
struct TuitionChargeBody: View {
    let charge: TuitionCharge
    let words: TuitionFormat
    var open: ((SchoolRoute) -> Void)?
    var canRecord = false
    /// The desk's statement offers the pupil's own page.
    var studentPage = false

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let row = charge.row
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            HStack {
                Text(verbatim: row.studentName).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                MbStatusChip(kind: TuitionFormat.statusKind(row.status), label: words.status(row.status), showsIcon: false)
            }
            .padding(.horizontal, Tokens.Space.s4)
            AbsenceLine(text: [words.chargeTitle(row), row.groupName].compactMap { $0 }.joined(separator: " · "), muted: true)
            // The exact amounts of the charge, in the school's currency, down to the minor unit.
            MbListCard {
                VStack(spacing: Tokens.Space.s3) {
                    amountLine(l10n.t("tuition-adjusted-amount"), row.adjustedAmount)
                    amountLine(l10n.t("tuition-paid-amount"), row.paidAmount)
                    MbHairline()
                    amountLine(l10n.t("tuition-outstanding"), row.outstanding, strong: true)
                }
                .padding(Tokens.Space.s4)
            }
            .padding(.horizontal, Tokens.Space.s4)
            if studentPage, let open {
                MbListCard {
                    MbListRow(
                        primary: l10n.t("tuition-student-file"), secondary: row.groupName, showDivider: false,
                        onTap: { open(SchoolRoute(.StudentRecord, id: row.studentId)) },
                        leading: { MbIconTile(icon: "user") }, trailing: { MbChevron() }
                    )
                }
                .padding(.horizontal, Tokens.Space.s4)
            }
            MbDetails(rows: details(row)).padding(.horizontal, Tokens.Space.s4)
            if let payerId = row.payerId, let open {
                MbButton(l10n.t("tuition-open-account"), variant: .tinted, icon: "wallet") {
                    open(SchoolRoute(.TuitionPayer, id: payerId))
                }
                .padding(.horizontal, Tokens.Space.s4)
                if canRecord && row.outstanding > 0 {
                    MbButton(l10n.t("tuition-record-payment"), icon: "plus") { open(SchoolRoute(.RecordPayment, id: payerId)) }
                        .padding(.horizontal, Tokens.Space.s4)
                }
            }
            if !charge.instalments.isEmpty {
                MbSectionHeader(text: l10n.t("tuition-instalments"))
                ForEach(Array(charge.instalments.enumerated()), id: \.offset) { _, item in
                    MbListRow(primary: words.amount(item.amount), secondary: words.day(item.dueOn))
                }
            }
            MbSectionHeader(text: l10n.t("tuition-adjustments"))
            if charge.adjustments.isEmpty {
                AbsenceLine(text: l10n.t("tuition-adjustments-empty"), muted: true)
            } else {
                ForEach(Array(charge.adjustments.enumerated()), id: \.offset) { _, item in
                    MbListRow(
                        primary: "\(words.adjustment(item.kind)) · \(words.amount(item.amount))",
                        secondary: [item.reason, item.approvedBy.map { "\(l10n.t("tuition-approved-by")) \($0)" }]
                            .compactMap { $0 }.joined(separator: " · ")
                    )
                }
            }
            MbSectionHeader(text: l10n.t("tuition-allocations"))
            if charge.allocations.isEmpty {
                AbsenceLine(text: l10n.t("tuition-allocations-empty"), muted: true)
            } else {
                ForEach(Array(charge.allocations.enumerated()), id: \.offset) { _, item in
                    MbListRow(primary: words.amount(item.amount), secondary: words.day(item.receivedOn))
                }
            }
        }
    }

    private func amountLine(_ label: String, _ amount: Int64, strong: Bool = false) -> some View {
        HStack {
            Text(verbatim: label).mbText(strong ? theme.type.bodyStrong : theme.type.body).foregroundStyle(theme.colors.fg)
            Spacer()
            Text(verbatim: words.amount(amount)).mbText(strong ? theme.type.title : theme.type.body)
                .foregroundStyle(theme.colors.fg).monospacedDigit()
        }
        .accessibilityElement(children: .combine)
    }

    private func details(_ row: TuitionChargeRow) -> [MbDetailRow] {
        var rows: [MbDetailRow] = []
        if let kind = words.chargeKind(charge.kind) { rows.append(MbDetailRow(label: l10n.t("tuition-kind"), value: kind)) }
        if let payer = row.payerName { rows.append(MbDetailRow(label: l10n.t("tuition-payer"), value: payer)) }
        if let due = words.day(row.nextDueOn) { rows.append(MbDetailRow(label: l10n.t("tuition-due-on"), value: due)) }
        return rows
    }
}

// MARK: - An account (P44, P46)

/// A payer's account: the desk's (with the actions of the role) or the guardian's own statement.
struct TuitionAccountView: View {
    let format: TuitionContext
    let canRecord: Bool
    let open: (SchoolRoute) -> Void
    @State private var model: TuitionAccountModel

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(
        service: any TuitionService, context: TuitionContext, source: TuitionAccountModel.Source, canRecord: Bool,
        open: @escaping (SchoolRoute) -> Void
    ) {
        format = context
        self.canRecord = canRecord
        self.open = open
        _model = State(initialValue: TuitionAccountModel(service: service, source: source))
    }

    private var words: TuitionFormat { TuitionFormat(context: format, l10n: l10n) }

    var body: some View {
        AbsenceScroll {
            if let problem = model.problem { AbsenceProblemBanner(error: problem, retry: { Task { await model.load() } }) }
            if let account = model.account {
                content(account)
            } else if model.hasNoStatement {
                MbEmptyState(text: l10n.t("tuition-statement-empty"), icon: "wallet")
            } else if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            }
        }
        .mbLoad(owner: model) { await model.load(); return model.problem == nil }
    }

    @ViewBuilder private func content(_ account: TuitionAccount) -> some View {
        AbsenceLine(text: account.payerName, strong: true)
        TuitionFigures(figures: [
            TuitionFigure(label: l10n.t("tuition-summary-charged"), value: words.amount(account.charged)),
            TuitionFigure(label: l10n.t("tuition-paid-amount"), value: words.amount(account.paid), kind: .present),
            TuitionFigure(label: l10n.t("tuition-outstanding"), value: words.amount(account.outstanding)),
            TuitionFigure(label: l10n.t("tuition-summary-overdue"), value: words.amount(account.overdue), kind: .absent),
            TuitionFigure(label: l10n.t("tuition-credit"), value: words.amount(account.credit)),
        ])
        if canRecord {
            MbButton(l10n.t("tuition-record-payment"), icon: "plus") { open(SchoolRoute(.RecordPayment, id: account.payerId)) }
                .padding(.horizontal, Tokens.Space.s4)
        }
        MbSectionHeader(text: l10n.t("tuition-charges"))
        if account.charges.isEmpty {
            AbsenceLine(text: l10n.t("tuition-charges-empty"), muted: true)
        } else {
            ForEach(account.charges) { charge in
                MbListRow(
                    primary: "\(charge.row.studentName) · \(words.chargeTitle(charge.row))",
                    secondary: words.day(charge.row.nextDueOn),
                    onTap: canRecord ? { open(SchoolRoute(.TuitionCharge, id: charge.id)) } : nil,
                    leading: { EmptyView() },
                    trailing: {
                        VStack(alignment: .trailing, spacing: Tokens.Space.s1) {
                            Text(verbatim: words.amount(charge.row.outstanding)).mbText(theme.type.bodyStrong)
                                .foregroundStyle(theme.colors.fg).monospacedDigit()
                            MbStatusChip(
                                kind: TuitionFormat.statusKind(charge.row.status), label: words.status(charge.row.status)
                            )
                        }
                    }
                )
            }
        }
        MbSectionHeader(text: l10n.t("tuition-payments"))
        if account.payments.isEmpty {
            AbsenceLine(text: l10n.t("tuition-payments-empty"), muted: true)
        } else {
            ForEach(account.payments) { payment in paymentRow(payment) }
        }
    }

    private func paymentRow(_ payment: TuitionPayment) -> some View {
        let reversible = canRecord && payment.kind == "payment" && !payment.isReversed
        let secondary = [
            words.day(payment.receivedOn), words.method(payment.method), payment.reference.map(isolate),
            payment.isReversed ? l10n.t("tuition-reversed") : nil,
        ].compactMap { $0 }.joined(separator: " · ")
        return MbListRow(
            primary: "\(words.paymentKind(payment.kind)) · \(words.amount(payment.amount))", secondary: secondary,
            trailingIsAction: reversible,
            onTap: reversible ? { open(SchoolRoute(.ReversePayment, id: payment.id, relatedId: payment.payerId)) } : nil,
            leading: { EmptyView() },
            trailing: {
                if reversible { MbIconImage(name: "undo-2", color: theme.colors.fg2) }
            }
        )
        .accessibilityHint(reversible ? l10n.t("tuition-reverse") : "")
    }
}

// MARK: - Record a payment (P45)

struct RecordPaymentView: View {
    let format: TuitionContext
    let setting: AbsencePageSetting
    let done: (String) -> Void
    @State private var model: RecordPaymentModel

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(model: RecordPaymentModel, context: TuitionContext, setting: AbsencePageSetting, done: @escaping (String) -> Void) {
        format = context
        self.setting = setting
        self.done = done
        _model = State(initialValue: model)
    }

    private var words: TuitionFormat { TuitionFormat(context: format, l10n: l10n) }

    var body: some View {
        AbsenceScroll {
            if let problem = model.problem { AbsenceProblemBanner(error: problem, retry: { Task { await model.load() } }) }
            if let account = model.account {
                AbsenceLine(text: account.payerName, strong: true)
                form
            } else if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            }
        }
        // A payment form: no pull (028 FR-037).
        .mbLoad(owner: model, refreshable: false) { await model.load(); return model.problem == nil }
        .onChange(of: model.phase) { _, phase in
            if case .saved = phase { done(model.payerId) }
        }
    }

    @ViewBuilder private var form: some View {
        if model.phase == .uncertain {
            MbBanner(
                kind: .warning, text: l10n.t("tuition-payment-uncertain"),
                actionLabel: l10n.t("tuition-payment-check"), onAction: { Task { await model.checkAccount() } }
            )
            .padding(.horizontal, Tokens.Space.s4)
        }
        if let refusal = model.refusal {
            MbBanner(kind: .error, text: words.problem(.problem(refusal))).padding(.horizontal, Tokens.Space.s4)
        }
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbTextField(
                label: l10n.t("tuition-amount"), text: $model.amountText, kind: .amount,
                error: model.errors.amount.map { l10n.t($0) }, currencySuffix: symbolOnly,
                enabled: model.canSave, required: true
            )
            .accessibilityIdentifier("payment-amount")
            MbDatePicker(
                label: l10n.t("tuition-received-on"), value: model.date, weekendDays: setting.weekendDays,
                monthStyle: MonthStyle(setting: setting.monthNames), showHijri: setting.showHijri,
                error: model.errors.date.map { l10n.t($0) }
            ) { model.date = $0 }
            MbSegmented(
                options: [MbOption(id: "cash", label: l10n.t("tuition-method-cash")), MbOption(id: "transfer", label: l10n.t("tuition-method-transfer"))],
                selectedId: model.method, enabled: model.canSave
            ) { model.method = $0 }
            MbTextField(
                label: l10n.t("tuition-reference"), text: $model.referenceText, kind: .ltr,
                error: model.errors.reference.map { l10n.t($0) }, enabled: model.canSave
            )
        }
        .padding(.horizontal, Tokens.Space.s4)
        allocations
        MbButton(
            l10n.t("tuition-record-payment"), size: .wide, loading: model.phase == .saving,
            enabled: model.canSave && model.amount != nil
        ) { Task { await model.save() } }
            .padding(.horizontal, Tokens.Space.s4).accessibilityIdentifier("payment-save")
    }

    /// The symbol alone, for the amount field's suffix.
    private var symbolOnly: String {
        let key = "currency-\(format.money.currency)"
        let word = l10n.t(key)
        return word == key ? format.money.currency : word
    }

    @ViewBuilder private var allocations: some View {
        MbSectionHeader(text: l10n.t("tuition-allocated"))
        if model.openCharges.isEmpty {
            AbsenceLine(text: l10n.t("tuition-open-charges-empty"), muted: true)
        } else {
            MbButton(l10n.t("tuition-fill"), variant: .tinted, enabled: model.canSave && model.amount != nil) { model.spread() }
                .padding(.horizontal, Tokens.Space.s4)
            ForEach(model.openCharges) { charge in
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    Text(verbatim: "\(charge.studentName) · \(words.chargeTitle(charge))").mbText(theme.type.body)
                        .foregroundStyle(theme.colors.fg)
                    Text(verbatim: [l10n.t("tuition-outstanding"), words.amount(charge.outstanding)].joined(separator: " ")).mbText(theme.type.small)
                        .foregroundStyle(theme.colors.fg2)
                    MbTextField(
                        label: l10n.t("tuition-amount"),
                        text: Binding(get: { model.lineTexts[charge.id] ?? "" }, set: { model.lineTexts[charge.id] = $0 }),
                        kind: .amount, enabled: model.canSave
                    )
                }
                .padding(.horizontal, Tokens.Space.s4)
            }
            if let message = model.errors.allocations {
                MbFieldMessage(text: l10n.t(message), isError: true).padding(.horizontal, Tokens.Space.s4)
            }
            if let credit = model.credit, credit > 0 {
                AbsenceLine(text: "\(l10n.t("tuition-remainder-credit")): \(words.amount(credit))", muted: true)
            }
        }
    }
}

// MARK: - Reverse a payment (P45)

struct ReversePaymentView: View {
    let payerId: String
    let replace: (String, String) -> Void
    let done: () -> Void
    @State private var model: ReversePaymentModel
    @State private var replacing = false

    @Environment(\.l10n) private var l10n

    init(model: ReversePaymentModel, payerId: String, replace: @escaping (String, String) -> Void, done: @escaping () -> Void) {
        self.payerId = payerId
        self.replace = replace
        self.done = done
        _model = State(initialValue: model)
    }

    var body: some View {
        AbsenceScroll {
            if let problem = model.problem { AbsenceProblemBanner(error: problem) }
            MbTextArea(label: l10n.t("tuition-reason"), text: $model.reason, maxChars: 500, required: true)
                .padding(.horizontal, Tokens.Space.s4)
            MbButton(l10n.t("tuition-reverse"), variant: .danger, size: .wide, loading: model.phase == .saving && !replacing, enabled: model.reasonValid && model.phase != .saving) {
                replacing = false
                Task { await model.reverse() }
            }
            .padding(.horizontal, Tokens.Space.s4).accessibilityIdentifier("payment-reverse")
            MbButton(l10n.t("tuition-reverse-and-replace"), variant: .secondary, size: .wide, loading: model.phase == .saving && replacing, enabled: model.reasonValid && model.phase != .saving) {
                replacing = true
                Task { await model.reverse() }
            }
            .padding(.horizontal, Tokens.Space.s4).accessibilityIdentifier("payment-reverse-replace")
        }
        .onChange(of: model.phase) { _, phase in
            guard phase == .done else { return }
            if replacing { replace(payerId, model.paymentId) } else { done() }
        }
    }
}
