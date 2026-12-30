import SwiftUI

/// المدرسة (051 FR-018), the office's alone: the school search, then the entries the bar has no room for and
/// «إدارة المدرسة», each with a line naming what is inside; the school switch is at the foot.
struct SchoolHubView: View {
    let access: SchoolAccess
    /// The role and person, shown on the row that switches school or role.
    let person: String
    let counts: MenuCounts
    let open: (SchoolRoute) -> Void
    /// A row of the list is a destination of its own, so its tabs show.
    let go: (SchoolPage) -> Void
    let onSwitchSchool: () -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let listed = SchoolSections.schoolList(access)
        ScrollView {
            // Not lazy: near its end a lazy stack kept swapping its measured height for an estimate, for ever, and froze.
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if access.allows(.Search) {
                    MbListCard {
                        MbListRow(
                            primary: l10n.t("more-people-search"), secondary: l10n.t("more-people-search-detail"), showDivider: false,
                            onTap: { open(SchoolRoute(.Search)) },
                            leading: { MbIconTile(icon: "search") }, trailing: { MbChevron() }
                        )
                        .accessibilityIdentifier("school.Search")
                    }
                }
                MbListCard {
                    ForEach(listed, id: \.place.id) { entry in
                        let waiting = counts.entry(entry.place.tabs.map(\.id))
                        MbListRow(
                            primary: l10n.t(entry.place.labelKey), secondary: l10n.t(entry.lineKey),
                            showDivider: entry.place.id != listed.last?.place.id,
                            onTap: { if let page = entry.place.tabs.first?.page { go(page) } },
                            leading: { MbIconTile(icon: entry.place.icon) },
                            trailing: { if waiting > 0 { MbBadge(count: waiting) } else { MbChevron() } }
                        )
                        .accessibilityIdentifier("school.\(entry.place.id)")
                    }
                }
                MbListCard {
                    MbListRow(
                        primary: l10n.t("nav-switch-context"), secondary: person, showDivider: false, onTap: onSwitchSchool,
                        leading: { MbIconTile(icon: "school") }, trailing: { MbChevron() }
                    )
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
    }
}

extension SchoolPage {
    /// The office's name of a page, the prototype's where it differs from the page's own; also its top bar title.
    func serviceName(role: String) -> String? {
        switch self {
        case .Today: "today-sessions-title"
        case .Tuition: "fees-follow-up-title"
        case .Week: "week-schedule-title"
        case .Inbox: "school-messages-title"
        case .AbsentPupils: "absent-today-title"
        case .Register: "register-title"
        default: titleKey(role: role)
        }
    }
}
