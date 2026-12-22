import SwiftUI

// The audit trail (feature 017 T061; parity P19 Audit; constitution IV, 001 FR-020, FR-025). Port of Android
// `admin/audit/AuditScreen.kt`. Read only: history is never rewritten here.

/// Audit events, newest first, filtered by action and period, read a page at a time.
struct AuditView: View {
    let kit: AdminKit
    @State private var model: AuditModel

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(kit: AdminKit) {
        self.kit = kit
        _model = State(initialValue: AuditModel(service: kit.service))
    }

    var body: some View {
        @Bindable var model = model
        let format = PageFormat(l10n: l10n, monthNames: kit.setting.monthNames, digits: digits)
        SchedPage {
            filters(action: $model.action, from: $model.from, to: $model.to, format: format)
            AdminFailure(failure: model.failure, showFields: false, onClose: { model.failure = nil })
            if !model.answered && model.failure == nil {
                MbSkeleton()
            } else if model.items.isEmpty && model.failure == nil && !model.loading {
                MbEmptyState(text: l10n.t("audit-empty"), icon: "clipboard-check")
                    .frame(maxWidth: .infinity, minHeight: 240)
            }
            ForEach(model.items) { event in card(event) }
            if model.nextCursor != nil {
                MbButton(l10n.t("nav-more"), variant: .secondary, size: .wide, enabled: !model.loading) {
                    Task { await model.loadMore() }
                }
            }
        }
        .mbLoad(id: [model.action, model.from?.absenceISO ?? "", model.to?.absenceISO ?? ""], owner: model) {
            if !model.action.isEmpty { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled, !model.periodIsBackwards else { return false }
            await model.load()
            return model.failure == nil
        }
    }

    private func filters(
        action: Binding<String>, from: Binding<LocalDate?>, to: Binding<LocalDate?>, format: PageFormat
    ) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbTextField(label: l10n.t("audit-filter-action"), text: action, kind: .ltr)
            SchedDateField(label: l10n.t("audit-filter-from"), value: from, format: format, optional: true)
            SchedDateField(
                label: l10n.t("audit-filter-to"), value: to, format: format,
                error: model.periodIsBackwards ? l10n.t("android-absence-error-order") : nil, optional: true
            )
            MbButton(
                l10n.t("action-search"), size: .wide, loading: model.loading,
                enabled: !model.loading && !model.periodIsBackwards
            ) { Task { await model.load() } }
        }
    }

    private func card(_ event: Admin.AuditEvent) -> some View {
        let who = switch event.actorKind {
        case "operator": l10n.t("audit-actor-operator")
        case "system": l10n.t("audit-actor-system")
        default: event.actorName ?? ""
        }
        let when = AbsenceFormat.moment(event.occurredAt, kit.setting, language: l10n.language.rawValue, digits: digits)
        return AdminCard {
            AdminText(text: AdminWords.auditAction(event.action, l10n), style: .title)
            AdminText(text: "\(who) · \(when)", style: .small, muted: true)
            if let reason = event.reason, !reason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                AdminText(text: reason)
            }
        }
    }
}
