import SwiftUI

// The school's side of operator access (053 US3; Android `admin/support/SupportGrantsScreen.kt`): who opened
// the school, why, when and as whom, and ending an open one at once. The school grants nothing.

struct SupportView: View {
    let kit: AdminKit
    @State private var model: SupportModel
    @State private var list = MbDataViewState()
    @State private var endTarget: Admin.SchoolAccess?
    @State private var ending = false

    @WrittenDates private var dates
    @Environment(\.l10n) private var l10n

    init(kit: AdminKit) {
        self.kit = kit
        _model = State(initialValue: SupportModel(service: kit.service))
    }

    var body: some View {
        LocalRowsView(
            source: kit.queue, printPath: "/admin/support-grants/print", title: l10n.t("support-title"), emptyText: l10n.t("support-empty"),
            rows: model.accesses.map(row),
            phase: model.answered || !model.accesses.isEmpty ? .ready : model.failure == nil ? .loading : .failed,
            onRetry: { Task { await model.load() } },
            state: $list,
            header: {
                SchedBody(text: l10n.t("support-intro"))
                NoticeBanner(text: AdminWords.grantsNotice(model.notice, l10n), onClose: model.clearNotice)
                AdminFailure(failure: model.failure, onClose: { model.failure = nil })
            }
        )
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .mbDialog(
            isPresented: $ending, title: l10n.t("support-end"), message: l10n.t("support-end-body"),
            confirmLabel: l10n.t("support-end"), destructive: true
        ) {
            if let access = endTarget { Task { await model.end(id: access.id) } }
        }
    }

    private func row(_ access: Admin.SchoolAccess) -> MbDataRow {
        // Already on the school's clock.
        let times = [access.openedAt, access.endedAt].compactMap { $0 }
            .map { "\(dates.day(String($0.prefix(10)))) \(isolate(dates.digits.format(String($0.dropFirst(11).prefix(5)))))" }
            .joined(separator: " – ")
        let detail = [
            l10n.t(access.level == "read" ? "support-level-read" : "support-level-act"), times, access.operatorEmail,
            access.impersonated.map { "\(l10n.t("support-col-impersonated")): \($0)" },
        ].compactMap { $0 }.joined(separator: " · ")
        let open = access.endedAt == nil
        return MbDataRow(
            id: access.id, title: access.reason, second: detail,
            chip: MbDataChip(kind: open ? .late : .neutral, label: l10n.t(open ? "support-status-active" : "support-status-ended")),
            menu: open ? [MbDataAction(label: l10n.t("support-end"), icon: "x", danger: true) {
                endTarget = access
                ending = true
            }] : []
        )
    }
}
