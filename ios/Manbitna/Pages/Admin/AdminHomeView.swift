import SwiftUI

/// «إدارة المدرسة» (051 FR-008): the yearly and rare pages, in groups.
struct AdminHomeView: View {
    let access: SchoolAccess
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Tokens.Space.s2) {
                ForEach(SchoolSections.adminGroups(access), id: \.labelKey) { group in
                    MbSectionHeader(text: l10n.t(group.labelKey))
                    MbListCard {
                        ForEach(group.rows, id: \.tab.id) { row in
                            MbListRow(
                                primary: l10n.t(row.tab.labelKey), secondary: row.hintKey.map { l10n.t($0) },
                                showDivider: row.tab.id != group.rows.last?.tab.id, onTap: { open(row.route) },
                                leading: { MbIconTile(icon: row.icon) }, trailing: { MbChevron() }
                            )
                            .accessibilityIdentifier("admin.\(row.tab.id)")
                        }
                    }
                    .padding(.horizontal, Tokens.Space.s4)
                }
            }
            .padding(.vertical, Tokens.Space.s4)
        }
        .background(theme.colors.bg)
    }
}
