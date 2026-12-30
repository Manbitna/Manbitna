import SwiftUI

/// «الأبناء: ليلى، يوسف و2 غيرهم»: how the office recognises a parent, never by a number (002 FR-025).
func childrenLine(_ names: [String], _ count: Int, _ l10n: L10n, _ digits: SchoolDigits) -> String {
    guard !names.isEmpty else { return l10n.t("guardians-no-children") }
    let line = l10n.t("guardians-children-names", names.joined(separator: "، "))
    let more = count - names.count
    return more > 0 ? line + " " + digits.format(l10n.t("guardians-children-more", more)) : line
}

/// A person of the school whose name matches what was typed, with «اختيار».
struct GuardianCandidateRow: View {
    let candidate: StudentSchemas.GuardianCandidate
    let onPick: () -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        MbListRow(
            primary: candidate.displayName,
            secondary: candidate.guardianId == nil
                ? l10n.t("guardians-same-person") : childrenLine(candidate.childrenNames ?? [], candidate.childrenCount ?? 0, l10n, digits),
            trailingIsAction: true,
            onTap: onPick,
            trailing: { MbButton(l10n.t("guardians-pick"), variant: .tinted, action: onPick) }
        )
    }
}

/// A guardian who already holds the typed number, with the button that links them in place of the new person.
struct GuardianMatchRow: View {
    let match: StudentSchemas.ConflictMatch
    let relationship: StudentSchemas.Relationship?
    let loading: Bool
    let onLink: () -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private var female: Bool { relationship.map { [.mother, .grandmother, .aunt].contains($0) } ?? false }

    var body: some View {
        if let guardian = match.guardian {
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                MbListRow(
                    primary: guardian.displayName,
                    secondary: childrenLine(guardian.childrenNames ?? [], guardian.childrenCount ?? 0, l10n, digits)
                )
                if match.guardianIndex != nil {
                    MbButton(
                        l10n.t(female ? "students-link-same-person-female" : "students-link-same-person-male"), variant: .tinted, size: .wide,
                        loading: loading, action: onLink
                    )
                    .accessibilityIdentifier("guardian.same-person")
                }
            }
        }
    }
}
