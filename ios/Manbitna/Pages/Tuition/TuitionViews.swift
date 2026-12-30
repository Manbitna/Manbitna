import QuickLook
import SwiftUI

// The finance desk (P42 to P45; 006 US5, FR-006, FR-007, FR-010, FR-014; 017 FR-034) and the guardian's
// statement (P46; 006 FR-012; 017 FR-035). Port of the web pages `finance/tuition` and `family/statement`.
// Receipts are not built on the phones (017 FR-023, 044).

// MARK: - A charge (P43)

struct TuitionChargeView: View {
    let format: TuitionContext
    let canRecord: Bool
    let open: (SchoolRoute) -> Void
    @State private var model: TuitionChargeModel
    private let service: any TuitionService
    private let chargeId: String
    @State private var listState = MbDataViewState()
    @State private var printing = DirectoryPrintModel()

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(service: any TuitionService, context: TuitionContext, chargeId: String, canRecord: Bool, open: @escaping (SchoolRoute) -> Void) {
        format = context
        self.canRecord = canRecord
        self.open = open
        self.service = service
        self.chargeId = chargeId
        _model = State(initialValue: TuitionChargeModel(service: service, chargeId: chargeId))
    }

    private var words: TuitionFormat { TuitionFormat(context: format, l10n: l10n) }

    var body: some View {
        Group {
            if let charge = model.charge {
                MbDataView(
                    state: $listState, rows: rows(charge), total: rows(charge).count,
                    emptyText: l10n.t("tuition-adjustments-empty"),
                    bulk: [],
                    printTitle: l10n.t("tuition-charge-title"),
                    onPrint: { printed in
                        Task {
                            await printing.run(
                                TuitionPrint(service: service, list: .charge(chargeId), state: printed),
                                title: l10n.t("tuition-charge-title")
                            )
                        }
                    },
                    header: {
                        if let failure = printing.failure { AbsenceProblemBanner(error: failure) }
                        TuitionChargeBody(charge: charge, words: words, open: open, canRecord: canRecord, studentPage: true, tables: false)
                    }
                )
                .quickLookPreview($printing.document)
            } else {
                AbsenceScroll {
                    if let problem = model.problem {
                        AbsenceProblemBanner(error: problem, retry: { Task { await model.load() } })
                    } else {
                        MbSkeleton().padding(.horizontal, Tokens.Space.s4)
                    }
                }
            }
        }
        .mbLoad(id: TuitionChanges.shared.count, owner: model) { await model.load(); return model.problem == nil }
    }

    /// The server's id of the `index`th row of one of the charge's tables (1 instalments, 2 adjustments, 3 allocations).
    private func rowId(_ table: Int, _ index: Int) -> String {
        String(format: "00000000-0000-%04x-0000-%012x", table, index + 1)
    }

    private func rows(_ charge: TuitionCharge) -> [MbDataRow] {
        let instalments = charge.instalments.enumerated().map { index, item in
            MbDataRow(
                id: rowId(1, index), title: words.day(item.dueOn) ?? "", amount: words.amount(item.amount),
                day: l10n.t("tuition-instalments")
            )
        }
        let adjustments = charge.adjustments.enumerated().map { index, item in
            MbDataRow(
                id: rowId(2, index), title: words.adjustment(item.kind),
                second: [item.reason, item.approvedBy.map { "\(l10n.t("tuition-approved-by")) \($0)" }]
                    .compactMap { $0 }.joined(separator: " · "),
                amount: words.amount(item.amount), day: l10n.t("tuition-adjustments")
            )
        }
        let allocations = charge.allocations.enumerated().map { index, item in
            MbDataRow(
                id: rowId(3, index), title: words.day(item.receivedOn) ?? "", amount: words.amount(item.amount),
                day: l10n.t("tuition-allocations")
            )
        }
        return instalments + adjustments + allocations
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
    /// Off where the instalments, adjustments and payments are drawn as a data view.
    var tables = true

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.writer) private var writer
    @Environment(\.openURL) private var openURL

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
                let contact = PayerContact(writer: writer, openURL: openURL, l10n: l10n)
                    .actions(person: row.payerPersonId, phone: row.payerPhone, reminder: row.reminder)
                MbButtonRow(more: contact) {
                    MbButton(l10n.t("tuition-open-account"), variant: .secondary, size: .wide) {
                        open(SchoolRoute(.TuitionPayer, id: payerId))
                    }
                    if canRecord && row.outstanding > 0 {
                        MbButton(l10n.t("tuition-record-payment"), size: .wide) { open(SchoolRoute(.RecordPayment, id: payerId)) }
                    }
                }
                .padding(.horizontal, Tokens.Space.s4)
            }
            if tables && !charge.instalments.isEmpty {
                MbSectionHeader(text: l10n.t("tuition-instalments"))
                ForEach(Array(charge.instalments.enumerated()), id: \.offset) { _, item in
                    MbListRow(primary: words.amount(item.amount), secondary: words.day(item.dueOn))
                }
            }
            if tables {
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
    private let service: any TuitionService
    @State private var listState = MbDataViewState()
    @State private var printing = DirectoryPrintModel()
    @State private var askingAllocation = false
    @State private var people: [String: String] = [:]
    @Environment(\.writer) private var writer

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.inviter) private var inviter

    init(
        service: any TuitionService, context: TuitionContext, source: TuitionAccountModel.Source, canRecord: Bool,
        open: @escaping (SchoolRoute) -> Void
    ) {
        format = context
        self.canRecord = canRecord
        self.open = open
        self.service = service
        _model = State(initialValue: TuitionAccountModel(service: service, source: source))
    }

    private var words: TuitionFormat { TuitionFormat(context: format, l10n: l10n) }

    var body: some View {
        Group {
            if let account = model.account {
                list(account)
            } else {
                AbsenceScroll {
                    if let problem = model.problem {
                        AbsenceProblemBanner(error: problem, retry: { Task { await model.load() } })
                    } else if model.hasNoStatement {
                        MbEmptyState(text: l10n.t("tuition-statement-empty"), icon: "wallet")
                    } else {
                        MbSkeleton().padding(.horizontal, Tokens.Space.s4)
                    }
                }
            }
        }
        .mbLoad(id: TuitionChanges.shared.count, owner: model) { await model.load(); return model.problem == nil }
    }

    private var month: String? { listState.filters["month"] }

    private func charges(_ account: TuitionAccount) -> [TuitionCharge] {
        inScope(account).filter { !isStatement || shownView == "all" || ($0.row.outstanding > 0) == (shownView == "outstanding") }
    }

    private var isStatement: Bool { model.source == .statement }
    private var child: String? { listState.filters["child"] }
    private var shownView: String { listState.view ?? "outstanding" }

    /// The charges under the month and child filters: what the statement's views count.
    private func inScope(_ account: TuitionAccount) -> [TuitionCharge] {
        account.charges.filter { charge in
            (month.map { charge.row.periodMonth?.hasPrefix($0) == true } ?? true) && (child.map { charge.row.studentId == $0 } ?? true)
        }
    }

    private func views(_ account: TuitionAccount) -> [MbViewTab] {
        guard isStatement else { return [] }
        let all = inScope(account)
        let owing = all.filter { $0.row.outstanding > 0 }.count
        return [
            MbViewTab(key: "outstanding", label: l10n.t("dv-view-outstanding"), count: owing),
            MbViewTab(key: "paid", label: l10n.t("tuition-status-paid"), count: all.count - owing),
            MbViewTab(key: "all", label: l10n.t("dv-all"), count: all.count),
        ]
    }

    private func filters(_ account: TuitionAccount) -> [MbDataFilter] {
        var filters: [MbDataFilter] = []
        let names = Dictionary(account.charges.map { ($0.row.studentId, $0.row.studentName) }, uniquingKeysWith: { first, _ in first })
        if isStatement, names.count > 1 {
            let choices = names.sorted { $0.value < $1.value }.map { MbOption(id: $0.key, label: $0.value) }
            filters.append(MbDataFilter(name: "child", label: l10n.t("tuition-student"), choices: choices))
        }
        let months = months(account)
        if !months.isEmpty { filters.append(MbDataFilter(name: "month", label: l10n.t("tuition-filter-month"), choices: months)) }
        return filters
    }

    private func rows(_ account: TuitionAccount) -> [MbDataRow] {
        let charges = charges(account).map { charge in
            MbDataRow(
                id: charge.id, title: words.rowTitle(charge.row),
                second: [charge.row.studentName, words.day(charge.row.nextDueOn)].compactMap { $0 }.joined(separator: " · "),
                amount: words.amount(charge.row.status == "paid" ? charge.row.paidAmount : charge.row.outstanding), amountDanger: charge.row.status == "overdue",
                chip: MbDataChip(kind: TuitionFormat.statusKind(charge.row.status), label: words.status(charge.row.status)),
                day: l10n.t("tuition-charges")
            )
        }
        let payments = account.payments
            // A payment is the payer's, not one child's, and is no part of what is left to pay.
            .filter { payment in child == nil && !(isStatement && shownView == "outstanding") && (month.map { payment.receivedOn.hasPrefix($0) } ?? true) }
            .map { payment in
                let reversible = canRecord && payment.kind == "payment" && !payment.isReversed
                return MbDataRow(
                    id: payment.id, title: words.paymentKind(payment.kind),
                    second: [
                        words.day(payment.receivedOn), words.method(payment.method), payment.reference.map(isolate),
                        payment.isReversed ? l10n.t("tuition-reversed") : nil,
                    ].compactMap { $0 }.joined(separator: " · "),
                    amount: words.amount(payment.signed(in: account.payments)),
                    menu: reversible ? [
                        MbDataAction(label: l10n.t("tuition-reverse"), icon: "undo-2", danger: true) {
                            open(SchoolRoute(.ReversePayment, id: payment.id, relatedId: payment.payerId))
                        },
                    ] : [],
                    day: l10n.t("tuition-payments")
                )
            }
        return charges + payments
    }

    private func months(_ account: TuitionAccount) -> [MbOption] {
        let keys = account.charges.compactMap { $0.row.periodMonth.map { String($0.prefix(7)) } }
            + account.payments.map { String($0.receivedOn.prefix(7)) }
        return Set(keys).sorted(by: >).map { MbOption(id: $0, label: words.month("\($0)-01") ?? $0) }
    }

    @ViewBuilder private func list(_ account: TuitionAccount) -> some View {
        let shown = rows(account)
        MbDataView(
            state: $listState, rows: shown, total: shown.count, emptyText: l10n.t("tuition-charges-empty"),
            views: views(account), filters: filters(account),
            onOpen: canRecord ? { row in
                if account.charges.contains(where: { $0.id == row.id }) { open(SchoolRoute(.TuitionCharge, id: row.id)) }
            } : nil,
            bulk: [],
            printTitle: l10n.t(isStatement ? "tuition-statement-title" : "tuition-payer-title"),
            onPrint: { printed in
                Task {
                    await printing.run(
                        TuitionPrint(service: service, list: isStatement ? .statement : .payer(account.payerId), state: printed),
                        title: l10n.t(isStatement ? "tuition-statement-title" : "tuition-payer-title")
                    )
                }
            },
            header: { header(account) }
        )
        .quickLookPreview($printing.document)
        .mbDialog(
            isPresented: $askingAllocation, title: l10n.t("tuition-allocate-credit"), message: creditLines(account),
            confirmLabel: l10n.t("tuition-allocate-credit")
        ) {
            Task { if await model.allocateCredit() { inviter?.toast.show(l10n.t("tuition-notice-allocated")) } }
        }
    }

    /// The charges the credit goes to, one line each, as the person confirms them (constitution V: allocated explicitly).
    private func creditLines(_ account: TuitionAccount) -> String {
        let lines = PaymentAllocation.credit(of: account).flatMap(\.lines)
        return account.charges.compactMap { charge in
            let amount = lines.filter { $0.chargeId == charge.id }.reduce(0) { $0 + $1.amount }
            return amount > 0 ? "\(charge.row.studentName) · \(words.rowTitle(charge.row)): \(words.amount(amount))" : nil
        }.joined(separator: "\n")
    }

    private func header(_ account: TuitionAccount) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) { headerContent(account) }
            .padding(.bottom, Tokens.Space.s3)
    }

    @ViewBuilder private func headerContent(_ account: TuitionAccount) -> some View {
        if let failure = printing.failure { AbsenceProblemBanner(error: failure) }
        if let problem = model.problem { AbsenceProblemBanner(error: problem, retry: { Task { await model.load() } }) }
        AbsenceLine(text: account.payerName, strong: true)
        TuitionFigures(figures: [
            TuitionFigure(label: l10n.t("tuition-outstanding"), value: words.amount(account.outstanding)),
            TuitionFigure(label: l10n.t("tuition-summary-overdue"), value: words.amount(account.overdue), kind: account.overdue > 0 ? .absent : .neutral),
            TuitionFigure(label: l10n.t("tuition-credit"), value: words.amount(account.credit)),
            TuitionFigure(label: l10n.t("tuition-summary-charged"), value: words.amount(account.charged)),
            TuitionFigure(label: l10n.t("tuition-paid-amount"), value: words.amount(account.paid)),
        ])
        if canRecord {
            MbButtonRow(more: PaymentAllocation.credit(of: account).isEmpty || model.allocating ? [] : [
                MbDataAction(label: l10n.t("tuition-allocate-credit"), icon: "wallet") { askingAllocation = true },
            ]) {
                if let writer, let person = people[account.payerId] {
                    MbButton(l10n.t("conversations-write"), variant: .secondary, size: .wide) { writer.write(person, .guardian) }
                }
                MbButton(l10n.t("tuition-record-payment"), size: .wide) { open(SchoolRoute(.RecordPayment, id: account.payerId)) }
            }
            .writable([account.payerId], .guardian, into: $people)
        }
    }
}

/// The server's PDF of a tuition list, for the print model of the directories (045).
struct TuitionPrint: DirectoryPrinting {
    let service: any TuitionService
    let list: TuitionList
    let state: MbDataViewState

    func document() async throws(APIError) -> Data { try await service.printList(list, state: state) }
}

// MARK: - Record a payment (P45)

struct RecordPaymentView: View {
    let format: TuitionContext
    let setting: AbsencePageSetting
    let done: (String) -> Void
    @State private var model: RecordPaymentModel

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.inviter) private var inviter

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
            guard case .saved = phase else { return }
            inviter?.toast.show(l10n.t("tuition-notice-payment"))
            done(model.payerId)
        }
        .mbDialog(
            isPresented: $model.askingCredit, title: l10n.t("tuition-remainder-credit"), message: l10n.t("tuition-unallocated-confirm"),
            confirmLabel: l10n.t("tuition-keep-credit")
        ) { Task { await model.save(keepCredit: true) } }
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
            MbBanner(kind: .error, text: model.repeated ? l10n.t("tuition-payment-repeated") : words.problem(.problem(refusal))).padding(.horizontal, Tokens.Space.s4)
        }
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbTextField(
                label: l10n.t("tuition-amount"), text: Binding(get: { model.amountText }, set: { model.type(amount: $0) }), kind: .amount,
                error: (model.errors.amount ?? (model.amountInvalid ? "problem-amount-invalid" : nil)).map { l10n.t($0) }, currencySuffix: symbolOnly,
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
            HStack {
                Text(verbatim: l10n.t("tuition-open-total")).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                Spacer()
                Text(verbatim: words.amount(model.openTotal)).mbText(theme.type.bodyStrong).monospacedDigit().foregroundStyle(theme.colors.fg)
            }
            .accessibilityElement(children: .combine)
            .padding(.horizontal, Tokens.Space.s4)
            if model.amount != model.openTotal {
                MbButton(l10n.t("tuition-pay-all"), variant: .tinted, enabled: model.canSave) { model.payAll() }
                    .padding(.horizontal, Tokens.Space.s4).accessibilityIdentifier("payment-all")
            }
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
    let context: TuitionContext
    let replace: (String, String) -> Void
    let done: () -> Void
    @State private var model: ReversePaymentModel
    @State private var replacing = false

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.inviter) private var inviter

    init(model: ReversePaymentModel, context: TuitionContext, replace: @escaping (String, String) -> Void, done: @escaping () -> Void) {
        self.context = context
        self.replace = replace
        self.done = done
        _model = State(initialValue: model)
    }

    var body: some View {
        AbsenceScroll {
            if let problem = model.problem {
                AbsenceProblemBanner(error: problem, retry: model.payment == nil ? { Task { await model.load() } } : nil)
            }
            if let payment = model.payment { form(payment) } else if model.problem == nil { MbSkeleton().padding(.horizontal, Tokens.Space.s4) }
        }
        .mbLoad(owner: model, refreshable: false) { await model.load(); return model.problem == nil }
        .onChange(of: model.phase) { _, phase in
            guard phase == .done else { return }
            inviter?.toast.show(l10n.t("tuition-notice-reversed"))
            if replacing { replace(model.payerId, model.paymentId) } else { done() }
        }
    }

    @ViewBuilder private func form(_ payment: TuitionPayment) -> some View {
        let words = TuitionFormat(context: context, l10n: l10n)
        MbListCard {
            MbListRow(
                primary: model.payerName ?? "",
                secondary: [words.day(payment.receivedOn), words.method(payment.method)].compactMap { $0 }.joined(separator: " · "),
                showDivider: false,
                trailing: { Text(verbatim: words.amount(payment.amount)).mbText(theme.type.bodyStrong).monospacedDigit().foregroundStyle(theme.colors.fg) }
            )
        }
        .padding(.horizontal, Tokens.Space.s4)
        MbTextArea(label: l10n.t("tuition-reason"), text: $model.reason, maxChars: 500, required: true)
            .padding(.horizontal, Tokens.Space.s4)
        MbButtonRow {
            MbButton(l10n.t("tuition-reverse-and-replace"), variant: .secondary, size: .wide, loading: model.phase == .saving && replacing, enabled: model.reasonValid && model.phase != .saving) {
                replacing = true
                Task { await model.reverse() }
            }
            .accessibilityIdentifier("payment-reverse-replace")
            MbButton(l10n.t("tuition-reverse"), variant: .danger, size: .wide, loading: model.phase == .saving && !replacing, enabled: model.reasonValid && model.phase != .saving) {
                replacing = false
                Task { await model.reverse() }
            }
            .accessibilityIdentifier("payment-reverse")
        }
        .padding(.horizontal, Tokens.Space.s4)
    }
}

// MARK: - What is owed for a pupil (006 FR-019)

/// On the pupil's record, for holders of the tuition permission only: what is owed, with the ways to each payer's
/// account and to a payment.
struct StudentBalanceBlock: View {
    let service: any TuitionService
    let context: TuitionContext
    let studentId: String
    let canRecord: Bool
    let open: (SchoolRoute) -> Void
    @State private var balance: TuitionStudentBalance?
    @State private var problem: APIError?

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbSectionHeader(text: l10n.t("tuition-home-title"))
                .padding(.horizontal, -Tokens.Space.s4)
            if let balance {
                card(balance)
            } else if let problem {
                AbsenceProblemBanner(error: problem, retry: { Task { await load() } })
            } else {
                MbSkeleton()
            }
        }
        .mbLoad(id: "\(studentId)-\(TuitionChanges.shared.count)") { await load(); return problem == nil }
    }

    private func load() async {
        problem = nil
        do throws(APIError) { balance = try await service.studentBalance(studentId: studentId) } catch { problem = error }
    }

    private func card(_ balance: TuitionStudentBalance) -> some View {
        let words = TuitionFormat(context: context, l10n: l10n)
        return VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            if balance.outstanding == 0 {
                Text(verbatim: l10n.t("tuition-nothing-due")).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
            } else {
                line(l10n.t("tuition-outstanding"), words.amount(balance.outstanding), theme.colors.fg)
                if balance.overdue > 0 { line(l10n.t("tuition-summary-overdue"), words.amount(balance.overdue), theme.colors.absent) }
            }
            ForEach(balance.payers) { payer in
                Text(verbatim: payer.payerName).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                MbButtonRow {
                    MbButton(l10n.t("tuition-open-account"), variant: .secondary, size: .wide) { open(SchoolRoute(.TuitionPayer, id: payer.payerId)) }
                    if canRecord {
                        MbButton(l10n.t("tuition-record-payment"), variant: .tinted, size: .wide) { open(SchoolRoute(.RecordPayment, id: payer.payerId)) }
                    }
                }
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
    }

    private func line(_ label: String, _ amount: String, _ color: Color) -> some View {
        HStack {
            Text(verbatim: label).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
            Spacer()
            Text(verbatim: amount).mbText(theme.type.bodyStrong).monospacedDigit().foregroundStyle(color)
        }
        .accessibilityElement(children: .combine)
    }
}
