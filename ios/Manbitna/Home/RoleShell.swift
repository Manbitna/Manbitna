import SwiftUI

/// The pages a phone shell shows with the bottom bar (Android `shellPages`).
private let shellPages: Set<SchoolPage> = [.Home, .Registers, .FamilyAttendance, .FamilyWeek, .Inbox]

extension SchoolPage {
    /// An icon from `Icons.xcassets` for the drawer and the bottom bar.
    var icon: String {
        switch self {
        case .Home: "house"
        case .Inbox, .Suggestions: "inbox"
        case .Conversations, .ConversationDetail: "message-circle"
        case .Account: "user"
        case .Registers, .FamilyAttendance, .Outstanding: "clipboard-check"
        case .FamilyWeek, .Calendar, .Timetables: "calendar-days"
        case .Today, .Changes: "clock"
        case .Students, .Staff, .Employees, .Groups: "users"
        case .OfficeAbsences, .CoverDesk, .AbsentPupils, .ReleaseQueue: "user-plus"
        case .PeopleAdmin: "user"
        case .Settings, .Campuses, .AttendanceSettings: "settings"
        case .Grants: "lock"
        case .Audit: "shield-check"
        case .Support: "circle-help"
        case .Tuition, .TuitionCharge, .TuitionPayer, .RecordPayment, .ReversePayment: "banknote"
        case .Statement: "wallet"
        case .Inventory: "layout-grid"
        case .Search: "search"
        case .Guardians, .FamilyProfiles: "users"
        case .OwnStaff, .OwnStudentProfile: "user"
        case .ReportMyAbsence, .MyAbsences: "file-text"
        case .Enquiry: "message-circle"
        default: "list"
        }
    }
}

/// A page whose screen a later task builds. It is only ever reached for a page the role may open, and
/// says so plainly; each later task replaces its case in `RoleShell.destination(for:)`.
struct PendingPageView: View {
    let page: SchoolPage
    var role = ""

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        ScrollView {
            MbEmptyState(
                text: page.titleKey(role: role).map { l10n.t($0) } ?? page.rawValue,
                detail: l10n.t("android-school-work-unavailable"), icon: "clock"
            )
            .frame(maxWidth: .infinity, minHeight: 360)
        }
        .background(theme.colors.bg)
    }
}

/// The in-school shell (P03, P10; port of Android `SignedInSchool` and `RoleShell`, research R14): the
/// school and role always visible at the top (FR-008), the bottom bar of a teacher, guardian or student or
/// the drawer of the office roles, and a `NavigationStack` bound to `SchoolNavigation`, saved in
/// `SceneStorage` under the scope of this sign-in, school, membership and role. A saved stack of another
/// scope is never restored, and a page the role may not open is never drawn.
struct RoleShell: View {
    let app: AppModel

    @SceneStorage("school.navigation") private var saved = Data()

    var body: some View {
        if let scope = app.navigationScopeID, let access = app.access {
            ShellContent(app: app, access: access, scope: scope, saved: saved) { saved = $0 }
                .id(scope)
                // A teacher reaches the cover desk only once the school confirms the coordinator role.
                .task(id: scope) { await CoverCoordinatorCheck.verify(app: app) }
        }
    }
}

private struct ShellContent: View {
    let app: AppModel
    let access: SchoolAccess
    let onSave: (Data) -> Void

    @State private var navigation: SchoolNavigation
    @State private var home: HomeModel
    /// The summary of the director, administrator and finance-officer home; nil for any other role.
    @State private var officeHome: OfficeHomeModel?
    @State private var showingSwitcher = false
    @State private var showingDrawer = false
    /// Unread notices of the received inbox, for the Messages tab; nil until the school answers.
    @State private var unread: Int?
    @State private var logo: SchoolLogo?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(app: AppModel, access: SchoolAccess, scope: String, saved: Data, onSave: @escaping (Data) -> Void) {
        self.app = app
        self.access = access
        self.onSave = onSave
        _navigation = State(initialValue: SchoolNavigation.restore(scope: scope, from: saved))
        _home = State(initialValue: HomeModel(app: app))
        if ["director", "administrator", "finance_officer"].contains(access.role), let id = app.context?.membershipId {
            _officeHome = State(initialValue: OfficeHomeModel(service: LiveOfficeHomeService(api: app.api, membershipId: id)))
        }
    }

    private var hasBottomBarRole: Bool { ["teacher", "guardian", "student"].contains(access.role) }

    private var hasBottomBar: Bool { hasBottomBarRole && shellPages.contains(navigation.current.route.page) }

    private var hasDrawer: Bool { !hasBottomBarRole }

    private var logoPath: String? {
        guard let context = app.context else { return nil }
        return SchoolLogoLoader.path(reference: context.school.logoReference, schoolId: context.schoolId)
    }

    var body: some View {
        VStack(spacing: 0) {
            #if DEMO
            DemoBar(app: app) { open(SchoolRoute(.DemoMailbox)) }
                .accessibilityHidden(gateBlocksShell)
            #endif
            header
                // The chrome stops growing at xxxLarge, as Apple's navigation and tab bars do: at the accessibility
                // sizes it took half the screen. The page below keeps the full size.
                .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                .accessibilityHidden(gateBlocksShell)
            NavigationStack(path: $navigation.path) {
                RoleHomeView(app: app, home: home, officeHome: officeHome, open: open)
                    .toolbar(.hidden, for: .navigationBar)
                    .background(SwipeBackEnabler())
                    .navigationDestination(for: SchoolEntry.self) { entry in
                        destination(for: entry)
                            .navigationTitle(
                                entry.route.page == .ConversationDetail
                                    ? ""
                                    : (entry.route.page.titleKey(role: access.role).map { l10n.t($0) } ?? "")
                            )
                            .navigationBarTitleDisplayMode(.inline)
                            .toolbarBackground(theme.colors.bg, for: .navigationBar)
                            .toolbarBackground(.visible, for: .navigationBar)
                    }
            }
            .accessibilityHidden(gateBlocksShell)
            .overlay { linkGate }
            if hasBottomBar { bottomBar.accessibilityHidden(gateBlocksShell) }
        }
        .background(theme.colors.bg)
        .mbNavigationDrawer(isPresented: $showingDrawer) { drawer }
        .mbContextSwitcher(
            isPresented: $showingSwitcher, memberships: switcherItems,
            onAccount: { showingSwitcher = false; open(SchoolRoute(.Account)) },
            onSignOut: { showingSwitcher = false; Task { await app.signOut() } },
            onSelect: { item in
                showingSwitcher = false
                Task { await app.switchContext(to: item.id) }
            }
        )
        .onChange(of: navigation) { _, new in onSave(new.save()) }
        .onChange(of: app.inbox?.pending, initial: true) { _, pending in showPending(pending) }
        .task(id: logoPath) {
            logo = nil
            guard let logoPath else { return }
            logo = await SchoolLogoLoader.load(path: logoPath)
        }
        // The Messages tab refreshes whenever the page changes, as on Android.
        .task(id: navigation.current.route.page) { await loadUnread() }
        .task(id: navigation.current.route.page) { await SuggestionAccessCheck.verify(app: app) }
    }

    // MARK: - Alerts

    /// A link or notification tap opens its notice on this stack, through the same access check as any page.
    private func showPending(_ pending: PendingNotice?) {
        guard let pending, pending.membershipId == app.context?.membershipId else { return }
        if let next = pending.opening(in: navigation, access: access) {
            navigation = next
            app.inbox?.consumePending(unavailable: false)
        } else {
            app.inbox?.consumePending(unavailable: true)
        }
    }

    private var gateBlocksShell: Bool { app.inbox?.link?.blocksShell == true }

    /// What the person must see before an alert opens: the question about leaving this school and role,
    /// or that the notice is no longer available.
    @ViewBuilder private var linkGate: some View {
        if let link = app.inbox?.link, link.blocksShell {
            InboxLinkGateView(model: link) { app.inbox?.dismissLink() }
        }
    }

    // MARK: - Unread

    private func loadUnread() async {
        guard hasBottomBarRole, let membershipId = app.context?.membershipId else { return }
        let service = LiveInboxService(api: app.api, membershipId: membershipId)
        let count = try? await service.notices(view: .received, childId: nil, cursor: nil).unreadCount
        // A cancelled load (the page changed again) keeps what was known.
        if !Task.isCancelled { unread = count }
    }

    // MARK: - Header

    /// The current school and role, always visible; tapping the name opens the context switcher.
    private var header: some View {
        let context = app.context
        return MbSchoolHeader(
            schoolName: context?.school.name ?? "",
            roleAndPerson: context.map {
                roleAndPerson(role: $0.role, person: app.personName, formOfAddress: app.formOfAddress, l10n)
            } ?? "",
            hasLogo: logo != nil,
            onSwitch: { showingSwitcher = true },
            logo: { if let logo { SchoolLogoView(logo: logo) } },
            actions: {
                if hasDrawer {
                    MbIconButton(icon: "menu", label: l10n.t("nav-label")) { showingDrawer = true }
                }
                MbIconButton(icon: "user", label: l10n.t("nav-account")) { open(SchoolRoute(.Account)) }
                    .accessibilityIdentifier("school-header.account")
            }
        )
    }

    private var switcherItems: [MbMembershipItem] {
        app.memberships.map { membership in
            let current = membership.id == app.context?.membershipId
            return MbMembershipItem(
                id: membership.id, schoolName: membership.schoolName,
                roleLabel: roleTitle(membership.role, formOfAddress: app.formOfAddress, l10n),
                personName: current ? (app.personName ?? membership.personName) : membership.personName,
                palette: Tokens.palette(membership.paletteId), current: current
            )
        }
    }

    // MARK: - Navigation

    /// Opens a page on top of the stack. A page the role may not open is not opened (the table only hides
    /// navigation; every record is checked by the school again).
    private func open(_ route: SchoolRoute) {
        guard access.allows(route.page) else { return }
        navigation = navigation.push(route)
    }

    /// Bottom bar and drawer destinations are the top of the stack above Home: Home is the root itself.
    private func go(to page: SchoolPage) {
        let root = SchoolNavigation(scope: navigation.scope)
        guard page != .Home else {
            navigation = root
            return
        }
        guard access.allows(page) else { return }
        let id = access.role == "guardian" && (page == .FamilyAttendance || page == .FamilyWeek)
            ? home.content?.children.first?.id : nil
        navigation = root.push(SchoolRoute(page, id: id))
    }

    // MARK: - Destinations

    /// Every page of the role. Later tasks replace the `PendingPageView` cases with their screens; none of
    /// them is reached for a page the role may not open.
    @ViewBuilder private func destination(for entry: SchoolEntry) -> some View {
        let page = entry.route.page
        if !access.allows(page) {
            ScrollView {
                MbEmptyState(text: l10n.t("problem-forbidden"), icon: "lock")
                    .frame(maxWidth: .infinity, minHeight: 360)
            }
            .background(theme.colors.bg)
        } else {
            switch page {
            case .Home: RoleHomeView(app: app, home: home, officeHome: officeHome, open: open)
            case .Account: AccountView(model: app)
            default:
                if let view = SchoolPageRouter.view(PageContext(app: app, route: entry.route, open: open, back: { navigation = navigation.pop() })) {
                    view
                } else {
                    PendingPageView(page: page, role: access.role)
                }
            }
        }
    }

    // MARK: - Bottom bar and drawer

    private var bottomBar: some View {
        var items: [MbNavItem] = if access.role == "teacher" {
            [navItem(.Home), navItem(.Registers), navItem(.Inbox, label: "nav-messages", badge: unread)]
        } else {
            [navItem(.Home), navItem(.FamilyAttendance), navItem(.FamilyWeek), navItem(.Inbox, label: "nav-messages", badge: unread)]
        }
        // 031: beside the inbox for eligible adult roles (teachers and guardians; never students).
        if access.allows(.Conversations) && items.count < 5 { items.append(navItem(.Conversations)) }
        // 030 FR-001: beside the inbox when room remains within the 5-tab ceiling (012 FR-017).
        if access.allows(.Suggestions) && items.count < 5 { items.append(navItem(.Suggestions)) }
        return MbBottomBar(items: items, selectedId: navigation.current.route.page.rawValue) { id in
            if let page = SchoolPage(rawValue: id), page != navigation.current.route.page { go(to: page) }
        }
    }

    private func navItem(_ page: SchoolPage, label: String? = nil, badge: Int? = nil) -> MbNavItem {
        MbNavItem(
            id: page.rawValue, label: l10n.t(label ?? page.titleKey(role: access.role) ?? "nav-home"), icon: page.icon,
            badgeCount: badge
        )
    }

    private var drawer: some View {
        let sections = [MbNavSection(id: "home", title: nil, items: [navItem(.Home)])]
            + NavSections.sections(for: access).enumerated().map { index, section in
                MbNavSection(
                    id: section.titleKey ?? "plain\(index)", title: section.titleKey.map { l10n.t($0) },
                    items: section.pages.map { navItem($0, badge: $0 == .Inbox ? unread : nil) }
                )
            }
        return MbNavigationRail(
            schoolName: app.context?.school.name ?? "",
            sections: sections, selectedId: navigation.current.route.page.rawValue,
            searchLabel: access.allows(.Search) ? l10n.t("search-title") : nil,
            footerItems: [navItem(.Account)],
            onSearch: {
                showingDrawer = false
                go(to: .Search)
            },
            onSelect: { id in
                showingDrawer = false
                if let page = SchoolPage(rawValue: id) {
                    if page == .Account { open(SchoolRoute(.Account)) } else { go(to: page) }
                }
            },
            onSwitchSchool: {
                showingDrawer = false
                showingSwitcher = true
            }
        )
    }
}
