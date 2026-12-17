import SwiftUI

/// المزيد (028 M01; Android `home/MoreScreen.kt`): every service of an office role as one full-height list
/// with a filter over the service names. Filtering is not people search, which has its own row.
struct MoreView: View {
    let access: SchoolAccess
    /// The role and person, shown on the row that switches school or role.
    let person: String
    let open: (SchoolRoute) -> Void
    let onSwitchSchool: () -> Void

    @State private var query = ""
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let sections = NavSections.directory(for: access).compactMap { section -> NavSections.Section? in
            let pages = section.pages.filter { $0 != .Search && matches(name($0)) }
            return pages.isEmpty ? nil : NavSections.Section(titleKey: section.titleKey, pages: pages)
        }
        let switches = matches(l10n.t("nav-switch-context"))
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if access.allows(.Search) {
                    MbListCard {
                        row(l10n.t("more-people-search"), detail: l10n.t("more-people-search-detail"), icon: "search", last: true) {
                            open(SchoolRoute(.Search))
                        }
                        .accessibilityIdentifier("more.Search")
                    }
                }
                MbSearchField(
                    label: l10n.t("more-search-hint"), query: $query,
                    clearLabel: l10n.t("more-clear-search"), showsLabel: false
                )
                ForEach(sections, id: \.pages) { section in
                    if let key = section.titleKey { MbSectionHeader(text: l10n.t(key)) }
                    MbListCard {
                        ForEach(section.pages, id: \.self) { page in
                            row(name(page), icon: page.icon, last: page == section.pages.last) { open(SchoolRoute(page)) }
                                .accessibilityIdentifier("more.\(page.rawValue)")
                        }
                    }
                }
                if switches {
                    MbListCard {
                        row(l10n.t("nav-switch-context"), detail: person, icon: "school", last: true, action: onSwitchSchool)
                    }
                }
                if sections.isEmpty, !switches {
                    MbEmptyState(
                        text: l10n.t("more-no-results"), icon: "search",
                        actionLabel: l10n.t("more-clear-search"), onAction: { query = "" }
                    )
                    .frame(maxWidth: .infinity)
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
    }

    private func name(_ page: SchoolPage) -> String {
        page.serviceName(role: access.role).map { l10n.t($0) } ?? page.rawValue
    }

    private func matches(_ name: String) -> Bool {
        let wanted = query.trimmingCharacters(in: .whitespaces)
        return wanted.isEmpty || name.localizedStandardContains(wanted)
    }

    private func row(_ title: String, detail: String? = nil, icon: String, last: Bool, action: @escaping () -> Void) -> some View {
        MbListRow(
            primary: title, secondary: detail, showDivider: !last, onTap: action,
            leading: { MbIconTile(icon: icon) }, trailing: { MbChevron() }
        )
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
