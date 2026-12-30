import SwiftUI

/// A record a form or list needs first (008 FR-012).
enum Needs: String, Sendable {
    case year, programme, group

    var textKey: String { "missing-\(rawValue)" }
    var addKey: String { "missing-\(rawValue)-add" }
}

/// Shown in place of a form: which record is missing and, for whoever may create it, the way there.
struct MbMissing: View {
    let needs: Needs
    var onAdd: (() -> Void)?

    @Environment(\.l10n) private var l10n

    var body: some View {
        MbEmptyState(text: l10n.t(needs.textKey), actionLabel: onAdd == nil ? nil : l10n.t(needs.addKey), onAction: onAdd)
    }
}
