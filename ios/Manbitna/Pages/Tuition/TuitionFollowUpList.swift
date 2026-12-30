import SwiftUI

/// The fee follow-up as a data view (046 T019; P42): overdue, due this month, paid, all, with one line of
/// totals for the results shown.
struct TuitionFollowUpList: View {
    struct Item: Decodable, Sendable {
        let id: String
        let studentName: String
        let payerId: String?
        let payerName: String?
        let nextDueOn: String?
        let outstanding: Int64
        let overdueAmount: Int64?
        let paidAmount: Int64?
        let status: String
        let months: [String]?
        let payerPersonId: String?
        let payerPhone: String?
        let reminder: String?

        /// A row of the by-family view (006 FR-014): its id is the payer's.
        var isFamily: Bool { id == payerId }

        /// What the row is about: what was paid, a family's overdue total in the overdue view, or what is left.
        func amount(in view: String?) -> Int64 {
            if view == "paid" || status == "paid" { return paidAmount ?? 0 }
            if isFamily, view == nil || view == "overdue" { return overdueAmount ?? outstanding }
            return outstanding
        }
    }

    let source: any QueueSource
    let format: TuitionContext
    /// Whether the role records payments.
    let canRecord: Bool
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.writer) private var writer
    @Environment(\.openURL) private var openURL
    @State private var view: String?

    var body: some View {
        let words = TuitionFormat(context: format, l10n: l10n)
        QueueView<Item>(
            source: source, path: "/tuition/charges",
            views: [
                ("overdue", l10n.t("tuition-status-overdue")), ("month", l10n.t("tuition-view-month")),
                ("paid", l10n.t("tuition-status-paid")), ("all", l10n.t("behaviour-filter-all")),
            ],
            filters: [("by", l10n.t("tuition-view")), ("month", l10n.t("tuition-filter-month")), ("group", l10n.t("tuition-filter-group"))],
            searchLabel: l10n.t("tuition-filter-search"), emptyText: l10n.t("tuition-followup-empty"),
            printName: l10n.t("tuition-followup-title"),
            onOpen: { open(SchoolRoute($0.isFamily ? .TuitionPayer : .TuitionCharge, id: $0.id)) },
            onState: { view = $0.view },
            refresh: TuitionChanges.shared.count,
            row: { item, _ in
                (item.id, row(item, words))
            }
        )
    }

    private func row(_ item: Item, _ words: TuitionFormat) -> MbDataRow {
        let second: [String?] = item.isFamily
            ? [item.months?.compactMap { words.month($0) }.joined(separator: "، "), item.payerPhone.map(mbLtr), item.studentName]
            : [words.day(item.nextDueOn), item.payerName]
        return MbDataRow(
            id: item.id, title: item.isFamily ? item.payerName ?? "" : item.studentName,
            second: second.compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · "),
            amount: words.amount(item.amount(in: view)), amountDanger: item.status == "overdue",
            // «متأخر» and «مدفوع» already name every row of their view, and the name needs the room.
            chip: view == "month" || view == "all"
                ? MbDataChip(kind: TuitionFormat.statusKind(item.status), label: words.status(item.status)) : nil,
            menu: item.payerId.map { menu(item, payer: $0) } ?? []
        )
    }

    private func menu(_ item: Item, payer: String) -> [MbDataAction] {
        var menu: [MbDataAction] = []
        if canRecord && item.outstanding > 0 {
            menu.append(MbDataAction(label: l10n.t("tuition-pay-action"), icon: "banknote") { open(SchoolRoute(.RecordPayment, id: payer)) })
        }
        menu += PayerContact(writer: writer, openURL: openURL, l10n: l10n)
            .actions(person: item.payerPersonId, phone: item.payerPhone, reminder: item.reminder)
        menu.append(MbDataAction(label: l10n.t("tuition-open-account"), icon: "wallet") { open(SchoolRoute(.TuitionPayer, id: payer)) })
        return menu
    }
}
