import SwiftUI

/// Localised role title that agrees with the person (012 FR-019): feminine when their form of address is
/// `f`, the masculine form otherwise, including when it has not been set. The platform operator has no
/// school person record, so its title stays as it is.
func roleTitle(_ role: String, formOfAddress: String?, _ l10n: L10n) -> String {
    switch role {
    case "director", "administrator", "teacher", "student", "guardian", "finance_officer":
        let id = role.replacingOccurrences(of: "_", with: "-")
        return l10n.t("role-\(id)-gendered-\(formOfAddress == "f" ? "female" : "male")")
    default:
        return l10n.t("role-operator")
    }
}

/// "role · person", the person left out when unknown (offline, before the school answered).
func roleAndPerson(role: String, person: String?, formOfAddress: String?, _ l10n: L10n) -> String {
    let title = roleTitle(role, formOfAddress: formOfAddress, l10n)
    guard let person, !person.isEmpty else { return title }
    return "\(title) · \(person)"
}

/// The explicit chooser across roles and schools (P03; port of Android `ContextChooserScreen`). It is
/// shown when several roles exist and none was chosen, and when a role was refused. Nothing in it is
/// picked for the person.
struct ContextChooserView: View {
    let memberships: [MembershipItem]
    var activeMembershipId: String?
    /// The signed-in person's form of address (the same person in every membership, 012 FR-019).
    var formOfAddress: String?
    var denied: AppModel.Denied?
    let onSelect: (String) -> Void
    let onSignOut: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let colors = theme.colors
        VStack(spacing: 0) {
            MbTopBar(title: l10n.t("choose-title")) {
                MbIconButton(icon: "log-out", label: l10n.t("action-sign-out"), action: onSignOut)
            }
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    Text(verbatim: l10n.t("choose-intro"))
                        .mbText(theme.type.body).foregroundStyle(colors.fg2)
                        .padding(.horizontal, Tokens.Space.s4)
                    if let denied {
                        MbBanner(kind: .warning, text: denied.title ?? l10n.t("problem-membership-ended"))
                            .padding(.horizontal, Tokens.Space.s4)
                    }
                    if memberships.isEmpty {
                        MbEmptyState(text: l10n.t("choose-empty"), icon: "school")
                            .frame(maxWidth: .infinity)
                            .padding(.top, Tokens.Space.s8)
                    } else {
                        VStack(spacing: 0) {
                            ForEach(memberships) { membership in row(membership) }
                        }
                    }
                }
                .padding(.vertical, Tokens.Space.s2)
            }
        }
        .background(colors.bg)
    }

    private func row(_ membership: MembershipItem) -> some View {
        let colors = theme.colors
        let current = membership.id == activeMembershipId
        return MbListRow(
            primary: membership.schoolName,
            secondary: roleAndPerson(role: membership.role, person: membership.personName, formOfAddress: membership.formOfAddress ?? formOfAddress, l10n),
            selected: current, onTap: { onSelect(membership.id) },
            leading: { MbMark(kind: .school, size: 28, palette: Tokens.palette(membership.paletteId)) },
            trailing: {
                if current {
                    HStack(spacing: Tokens.Space.s1) {
                        MbIconImage(name: "check", color: colors.mainText)
                        Text(verbatim: l10n.t("context-current")).mbText(theme.type.caption).foregroundStyle(colors.mainText)
                    }
                    .accessibilityHidden(true)
                }
            }
        )
        .accessibilityValue(current ? l10n.t("context-current") : "")
    }
}

#Preview("Chooser · RTL") {
    ContextChooserView(
        memberships: [
            MembershipItem(id: "1", schoolId: "s1", schoolName: "مدرسة السدر", role: "teacher", personName: "أمينة بن علي", paletteId: "sidr"),
            MembershipItem(id: "2", schoolId: "s2", schoolName: "مدرسة النور", role: "guardian", personName: "أمينة بن علي", paletteId: "nour"),
        ],
        activeMembershipId: "1", formOfAddress: "f", denied: .init(title: nil), onSelect: { _ in }, onSignOut: {}
    )
    .mbTheme(paletteId: nil, styleId: nil, appearance: .light)
    .environment(\.layoutDirection, .rightToLeft)
}
