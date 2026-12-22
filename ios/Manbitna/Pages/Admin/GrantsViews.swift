import SwiftUI

// Permission grants (feature 017 T061; parity P18 Grants; 001 US6, FR-017, FR-020, FR-025). Port of Android
// `admin/grants/GrantsScreen.kt`.

/// The school's permission grants, newest first, with a way to grant and to revoke.
struct GrantsView: View {
    let kit: AdminKit
    @State private var model: GrantsModel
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
        SchedPage {
            HStack(spacing: Tokens.Space.s2) {
                SchedHeading(text: l10n.t("grants-title")).frame(maxWidth: .infinity, alignment: .leading)
                MbButton(l10n.t("grant-add")) { creating = true }
            }
            NoticeBanner(text: AdminWords.grantsNotice(model.notice, l10n), onClose: model.clearNotice)
            AdminFailure(failure: model.failure, onRetry: { Task { await model.load() } }, onClose: { model.failure = nil })
            if !model.answered && model.failure == nil {
                MbSkeleton()
            } else if model.grants.isEmpty && model.failure == nil && !model.loading {
                MbEmptyState(text: l10n.t("grants-empty"), icon: "shield-check")
                    .frame(maxWidth: .infinity, minHeight: 240)
            }
            ForEach(model.grants) { grant in card(grant, holders: holders) }
        }
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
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

    private func card(_ grant: Admin.Grant, holders: [String: (name: String, role: String)]) -> some View {
        AdminCard {
            AdminText(text: AdminWords.permission(grant.permission, l10n), style: .title)
            // Who holds it: the name and the role in words, never the raw code or an id.
            AdminText(
                text: holders[grant.membershipId].map { "\($0.name) (\(AdminWords.role($0.role, l10n)))" }
                    ?? l10n.t("audit-actor-unknown"),
                style: .small
            )
            if let reason = grant.reason, !reason.isEmpty { AdminText(text: reason, style: .small, muted: true) }
            AdminText(text: AdminWords.grantState(grant.effectiveState, l10n), style: .small, muted: true)
            if grant.canRevoke {
                MbButton(l10n.t("grant-revoke"), variant: .quiet) {
                    reason = ""
                    revokeTarget = grant
                    revoking = true
                }
            }
        }
    }
}

/// Who gets the permission, which one, and why (at least 3 characters).
private struct CreateGrantSheet: View {
    let model: GrantsModel
    let onDone: () -> Void

    @State private var holder: String
    @State private var permission = "tuition"
    @State private var reason = ""
    @Environment(\.l10n) private var l10n

    init(model: GrantsModel, onDone: @escaping () -> Void) {
        self.model = model
        self.onDone = onDone
        _holder = State(initialValue: model.activeMemberships.first?.id ?? "")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbSelect(
                label: l10n.t("grant-holder-label"),
                options: model.activeMemberships.map { MbOption(id: $0.id, label: "\($0.name) · \(AdminWords.role($0.role, l10n))") },
                selectedId: holder
            ) { holder = $0 }
            MbSelect(
                label: l10n.t("grant-permission-label"),
                options: AdminChoices.grantPermissions.map { MbOption(id: $0, label: AdminWords.permission($0, l10n)) },
                selectedId: permission
            ) { permission = $0 }
            MbTextArea(label: l10n.t("grant-reason-label"), text: $reason, error: model.fieldErrors["reason"])
            AdminFailure(failure: model.failure, showFields: false, onClose: { model.failure = nil })
            MbButton(l10n.t("grant-submit"), loading: model.loading, enabled: !holder.isEmpty && reason.isAdminReason) {
                Task { if await model.create(membershipId: holder, permission: permission, reason: reason) { onDone() } }
            }
            MbButton(l10n.t("action-cancel"), variant: .secondary, action: onDone)
        }
        .padding(Tokens.Space.s4)
    }
}
