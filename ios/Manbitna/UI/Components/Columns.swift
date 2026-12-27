import SwiftUI

// 056: which details a person keeps on a list's rows, on this device.

enum MbColumnKind { case fixed, recommended, additional }

struct MbColumn: Identifiable {
    let key: String
    let label: String
    var kind = MbColumnKind.recommended
    var id: String { key }

    /// A saved choice is `key` (shown) or `-key` (hidden), comma separated; empty is the recommendation.
    func shown(_ choice: String) -> Bool {
        let saved = choice.split(separator: ",").map(String.init)
        if kind == .fixed || saved.contains(key) { return true }
        if saved.contains("-\(key)") { return false }
        return kind == .recommended
    }

    static func encode(_ fields: [MbColumn], _ on: Set<String>) -> String {
        let free = fields.filter { $0.kind != .fixed }
        if free.allSatisfy({ on.contains($0.key) == ($0.kind == .recommended) }) { return "" }
        return free.map { on.contains($0.key) ? $0.key : "-\($0.key)" }.joined(separator: ",")
    }
}

extension MbDataRow {
    /// The chosen details, in the list's order.
    func joined(_ fields: [MbColumn], _ choice: String) -> String {
        fields.filter { $0.kind != .fixed && $0.shown(choice) }
            .compactMap { details[$0.key].flatMap { $0.isEmpty ? nil : $0 } }
            .joined(separator: " · ")
    }
}

extension EnvironmentValues {
    /// The membership a column choice belongs to (school, account and role).
    @Entry var columnScope = ""
}

/// The picker: fixed details locked, a sample from the first result, save, restore or leave.
struct MbColumnsPicker: View {
    let fields: [MbColumn]
    let sample: MbDataRow?
    let onSave: (String) -> Void
    let onCancel: () -> Void
    @State private var draft: String

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(fields: [MbColumn], saved: String, sample: MbDataRow?, onSave: @escaping (String) -> Void, onCancel: @escaping () -> Void) {
        (self.fields, self.sample, self.onSave, self.onCancel) = (fields, sample, onSave, onCancel)
        _draft = State(initialValue: saved)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            ForEach(fields) { field in
                MbCheckbox(
                    label: field.kind == .recommended ? "\(field.label) · \(l10n.t("dv-columns-recommended"))" : field.label,
                    isOn: binding(field), enabled: field.kind != .fixed
                )
            }
            if let sample {
                Text(verbatim: sample.title).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                Text(verbatim: draft.isEmpty ? sample.second : sample.joined(fields, draft))
                    .mbText(theme.type.body).foregroundStyle(theme.colors.fg).lineLimit(1)
            }
            HStack(spacing: Tokens.Space.s2) {
                MbButton(l10n.t("dv-columns-reset"), variant: .quiet) { draft = "" }
                Spacer(minLength: 0)
                MbButton(l10n.t("action-cancel"), variant: .secondary, action: onCancel)
                MbButton(l10n.t("dv-columns-save")) { onSave(draft) }
            }
        }
        .padding(Tokens.Space.s4)
    }

    private func binding(_ field: MbColumn) -> Binding<Bool> {
        Binding(
            get: { field.shown(draft) },
            set: { checked in
                var on = Set(fields.filter { $0.shown(draft) }.map(\.key))
                if checked { on.insert(field.key) } else { on.remove(field.key) }
                draft = MbColumn.encode(fields, on)
            }
        )
    }
}
