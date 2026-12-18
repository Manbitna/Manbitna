import SwiftUI

/// المدرسة (033 US1, US3, US5; Android `home/SchoolHubScreen.kt`): people search, the favourites row, then the
/// sections, each opening in place. A typed query filters the services of every section and opens them all; the
/// account and the school switch are at the foot. Replaces the 028 المزيد list.
struct SchoolHubView: View {
    let access: SchoolAccess
    /// Whether the school allows entrance scanning; the scanner row waits for it, as the bar does.
    let scanEntrance: Bool
    /// The role and person, shown on the row that switches school or role.
    let person: String
    /// The open sections' keys. The shell owns them, so they survive a pushed page and Back and are dropped with
    /// the shell on a role, school or session change (FR-010, research R7).
    @Binding var expanded: Set<String>
    let open: (SchoolRoute) -> Void
    let onSwitchSchool: () -> Void

    @State private var query = ""
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let searching = !query.trimmingCharacters(in: .whitespaces).isEmpty
        let sections = SchoolSections.sections(for: access, scanEntrance: scanEntrance).compactMap { section -> SchoolSections.Section? in
            let pages = section.pages.filter { matches(name($0)) }
            return pages.isEmpty ? nil : SchoolSections.Section(titleKey: section.titleKey, pages: pages)
        }
        let account = matches(l10n.t("nav-account"))
        let switches = matches(l10n.t("nav-switch-context"))
        let favourites = RoleLayout.favourites(access)
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if access.allows(.Search) {
                    MbListCard {
                        row(l10n.t("more-people-search"), detail: l10n.t("more-people-search-detail"), icon: "search", last: true) {
                            open(SchoolRoute(.Search))
                        }
                        .accessibilityIdentifier("school.Search")
                    }
                }
                MbSearchField(
                    label: l10n.t("more-search-hint"), query: $query,
                    clearLabel: l10n.t("more-clear-search"), showsLabel: false
                )
                if !searching, !favourites.isEmpty {
                    MbSectionHeader(text: l10n.t("school-favourites"))
                    FavouritesRow(pages: favourites, name: name, open: { open(SchoolRoute($0)) })
                }
                ForEach(sections, id: \.titleKey) { section in
                    let isOpen = searching || expanded.contains(section.titleKey)
                    MbListCard {
                        MbListRow(
                            primary: l10n.t(section.titleKey), selected: isOpen, showDivider: isOpen,
                            onTap: searching ? nil : { toggle(section.titleKey) },
                            trailing: {
                                MbIconImage(name: isOpen ? "chevron-up" : "chevron-down", size: 18, color: theme.colors.fg2)
                            }
                        )
                        // the open state is read out as the row's selected trait, as on Android
                        .accessibilityIdentifier("school.section.\(section.titleKey)")
                        if isOpen {
                            ForEach(section.pages, id: \.self) { page in
                                row(name(page), icon: page.icon, last: page == section.pages.last) { open(SchoolRoute(page)) }
                                    .accessibilityIdentifier("school.\(page.rawValue)")
                            }
                        }
                    }
                }
                if account || switches {
                    MbListCard {
                        if account {
                            row(l10n.t("nav-account"), icon: SchoolPage.Account.icon, last: !switches) { open(SchoolRoute(.Account)) }
                                .accessibilityIdentifier("school.Account")
                        }
                        if switches {
                            row(l10n.t("nav-switch-context"), detail: person, icon: "school", last: true, action: onSwitchSchool)
                        }
                    }
                }
                if sections.isEmpty, !account, !switches {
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

    private func toggle(_ key: String) {
        if expanded.contains(key) { expanded.remove(key) } else { expanded.insert(key) }
    }

    private func name(_ page: SchoolPage) -> String {
        page.serviceName(role: access.role).map { l10n.t($0) } ?? page.rawValue
    }

    private func matches(_ name: String) -> Bool {
        ArabicSearch.matches(name, query)
    }

    private func row(_ title: String, detail: String? = nil, icon: String, last: Bool, action: @escaping () -> Void) -> some View {
        MbListRow(
            primary: title, secondary: detail, showDivider: !last, onTap: action,
            leading: { MbIconTile(icon: icon) }, trailing: { MbChevron() }
        )
    }
}

/// Up to three one-tap shortcuts side by side (FR-008), each at least 88 points tall; no edit control.
private struct FavouritesRow: View {
    let pages: [SchoolPage]
    let name: (SchoolPage) -> String
    let open: (SchoolPage) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(spacing: Tokens.Space.s2))
            : AnyLayout(HStackLayout(alignment: .top, spacing: Tokens.Space.s2))
        layout {
            ForEach(pages, id: \.self) { page in
                Button { open(page) } label: {
                    VStack(spacing: Tokens.Space.s1) {
                        MbIconImage(name: page.icon, size: 22, color: theme.colors.mainText)
                        Text(verbatim: name(page))
                            .mbText(theme.type.small).foregroundStyle(theme.colors.mainText)
                            .multilineTextAlignment(.center)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .padding(.horizontal, Tokens.Space.s2)
                    .padding(.vertical, Tokens.Space.s3)
                    // every tile as tall as the tallest, so a wrapped name does not make one stand out
                    .frame(maxWidth: .infinity, minHeight: 88, maxHeight: .infinity, alignment: .top)
                    .background(theme.colors.mainTint, in: RoundedRectangle(cornerRadius: theme.radius.control))
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("school.favourite.\(page.rawValue)")
            }
        }
        .fixedSize(horizontal: false, vertical: true)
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
