import SwiftUI

// Permission grants (feature 017 T061; parity P18 Grants; 001 US6, FR-017, FR-020, FR-025). Port of Android
// `admin/grants/GrantsScreen.kt`.

/// The school's permission grants, newest first, with a way to grant and to revoke.
struct GrantsView: View {
    let kit: AdminKit
    @State private var model: GrantsModel
    @State private var list = MbDataViewState()
    @State private var creating = false
    @State private var revokeTarget: Admin.Grant?
    @State private var revoking = false
    @State private var reason = ""

    @Environment(\.l10n) private var l10n

    init(kit: AdminKit) {
        self.kit = kit
        _model = State(initialValue: GrantsModel(service: kit.service))
    }

    var body: some View {
        let holders = model.holders
        LocalRowsView(
            source: kit.queue, printPath: "/admin/grants/print", title: l10n.t("grants-title"), emptyText: l10n.t("grants-empty"),
            rows: model.grants.map { grant in
                // Who holds it: the name and the role in words, never the raw code or an id.
                let holder = holders[grant.membershipId].map { "\($0.name) (\(AdminWords.role($0.role, l10n)))" } ?? l10n.t("audit-actor-unknown")
                return MbDataRow(
                    id: grant.id, title: AdminWords.permission(grant.permission, l10n),
                    second: [holder, grant.reason].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · "),
                    chip: MbDataChip(kind: grant.effectiveState == "active" ? .present : .neutral, label: AdminWords.grantState(grant.effectiveState, l10n)),
                    menu: grant.canRevoke ? [MbDataAction(label: l10n.t("grant-revoke"), icon: "x", danger: true) {
                        reason = ""
                        revokeTarget = grant
                        revoking = true
                    }] : []
                )
            },
            phase: model.answered || !model.grants.isEmpty ? .ready : model.failure == nil ? .loading : .failed,
            onRetry: { Task { await model.load() } },
            state: $list,
            header: {
                NoticeBanner(text: AdminWords.grantsNotice(model.notice, l10n), onClose: model.clearNotice)
                AdminFailure(failure: model.failure, onClose: { model.failure = nil })
            }
        )
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .toolbar { ToolbarItem(placement: .topBarTrailing) { MbIconButton(icon: "plus", label: l10n.t("grant-add")) { creating = true } } }
        .mbBottomSheet(isPresented: $creating, title: l10n.t("grant-add")) {
            CreateGrantSheet(model: model) { creating = false }
        }
        .mbDialog(
            isPresented: $revoking, title: l10n.t("grant-revoke"),
            message: revokeTarget.map { AdminWords.permission($0.permission, l10n) } ?? "",
            confirmLabel: l10n.t("action-confirm"), destructive: true, reasonRequired: true, reason: $reason
        ) {
            if let grant = revokeTarget { Task { await model.revoke(id: grant.id, reason: reason) } }
        }
    }

}

/// Who gets the permission, which one, and why (at least 3 characters).
private struct CreateGrantSheet: View {
    let model: GrantsModel
    let onDone: () -> Void

    @State private var holder: String?
    @State private var chosen: String?
    @State private var reason = ""
    @Environment(\.l10n) private var l10n

    var body: some View {
        let holders = model.grantable
        let permissions = holders.first { $0.id == holder }?.permissions ?? []
        // Changing the person keeps the permission while it still applies.
        let permission = chosen.flatMap { permissions.contains($0) ? $0 : nil }
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbSelect(
                label: l10n.t("grant-holder-label"),
                options: holders.map { MbOption(id: $0.id, label: "\($0.name) · \(AdminWords.role($0.role, l10n))") },
                selectedId: holder
            ) { holder = $0 }
            if holder != nil {
                MbSelect(
                    label: l10n.t("grant-permission-label"),
                    options: permissions.map { MbOption(id: $0, label: AdminWords.permission($0, l10n)) },
                    selectedId: permission
                ) { chosen = $0 }
            }
            MbTextArea(label: l10n.t("grant-reason-label"), text: $reason, error: model.fieldErrors["reason"])
            AdminFailure(failure: model.failure, showFields: false, onClose: { model.failure = nil })
            MbButtonRow {
                MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide, action: onDone)
                MbButton(l10n.t("grant-submit"), size: .wide, loading: model.loading, enabled: permission != nil && reason.isAdminReason) {
                    guard let holder, let permission else { return }
                    Task { if await model.create(membershipId: holder, permission: permission, reason: reason) { onDone() } }
                }
            }
        }
        .padding(Tokens.Space.s4)
    }
}
