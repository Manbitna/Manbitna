import SwiftUI

/// The audit trail (feature 017 T061; parity P19 Audit; constitution IV, 001 FR-020, FR-025) as the one data view
/// (046). Read only: history is never rewritten here.
struct AuditView: View {
    let kit: AdminKit
    @Environment(\.l10n) private var l10n

    var body: some View {
        RowsView(
            source: kit.queue, path: "audit", printPath: "/admin/audit/print", title: l10n.t("audit-title"), emptyText: l10n.t("audit-empty")
        )
    }
}
