import SwiftUI

/// The pages a phone shell shows with the bottom bar (Android `shellPages`).
private let shellPages: Set<SchoolPage> = [.Home, .Registers, .FamilyAttendance, .FamilyWeek, .Inbox, .Scan]

extension SchoolPage {
    /// An icon from `Icons.xcassets` for the drawer and the bottom bar.
    var icon: String {
        switch self {
        case .Home: "house"
        case .More: "layout-grid"
        case .Inbox, .Suggestions: "inbox"
        case .Conversations, .ConversationDetail: "message-circle"
        case .Account: "user"
        case .Registers, .FamilyAttendance, .Outstanding: "clipboard-check"
        case .FamilyWeek, .Week, .Timetables: "calendar-days"
        case .Calendar: "calendar"
        case .Today: "sun"
        case .Changes: "clock"
        case .Students: "graduation-cap"
        case .Staff, .Employees, .Groups: "users"
        case .OfficeAbsences, .CoverDesk, .AbsentPupils, .ReleaseQueue: "user-plus"
        case .PeopleAdmin: "user"
        case .Settings, .Campuses, .AttendanceSettings: "settings"
        case .Grants: "lock"
        case .Audit: "shield-check"
        case .Support: "circle-help"
        case .Tuition: "wallet"
        case .TuitionCharge, .TuitionPayer, .RecordPayment, .ReversePayment: "banknote"
        case .Statement: "wallet"
        case .Inventory: "layout-grid"
        case .Search: "search"
        case .Scan: "camera"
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
/// school header (FR-008; office roles see it on Home only, 028 M01), the bottom bar of each role, and a `NavigationStack` bound to `SchoolNavigation`, saved in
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
    /// Unread notices of the received inbox, for the Messages tab; nil until the school answers.
    @State private var unread: Int?
    @State private var logo: SchoolLogo?
    /// What the person may scan; the scan entry shows only once the school said so (028 T028).
    @State private var scanAccess = ScanAccess()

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

    /// The director, administrator and finance officer: the 028 bar and المزيد.
    private var isOffice: Bool { access.allows(.More) }

    /// The office bar stays everywhere except a dated register, which has its own progress footer.
    private var hasBottomBar: Bool {
        let page = navigation.current.route.page
        return isOffice ? page != .Register && page != .Correction : hasBottomBarRole && shellPages.contains(page)
    }

    /// The pages the office bar opens; as a tab they show no back button.
    private static let officeTabs: [SchoolPage] = [.Week, .Scan, .Inbox, .More]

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
            if !isOffice || navigation.path.isEmpty {
                header
                // The chrome stops growing at xxxLarge, as Apple's navigation and tab bars do: at the accessibility
                // sizes it took half the screen. The page below keeps the full size.
                    .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                    .accessibilityHidden(gateBlocksShell)
            }
            NavigationStack(path: $navigation.path) {
                RoleHomeView(app: app, home: home, officeHome: officeHome, scanEntrance: scanEntrance, open: open)
                    .toolbar(.hidden, for: .navigationBar)
                    .background(SwipeBackEnabler())
                    .navigationDestination(for: SchoolEntry.self) { entry in
                        destination(for: entry)
                            .navigationTitle(entry.route.page == .ConversationDetail ? "" : pageTitle(entry.route))
                            .navigationBarTitleDisplayMode(.inline)
                            .navigationBarBackButtonHidden(
                                isOffice && entry.key == navigation.path.first?.key && Self.officeTabs.contains(entry.route.page)
                            )
                            .toolbarBackground(isOffice ? theme.colors.raised : theme.colors.bg, for: .navigationBar)
                            .toolbarBackground(.visible, for: .navigationBar)
                            .toolbar { officeTitle(entry.route) }
                    }
            }
            .accessibilityHidden(gateBlocksShell)
            .overlay { linkGate }
            if hasBottomBar { bottomBar.accessibilityHidden(gateBlocksShell) }
        }
        .background(theme.colors.bg)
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
        .onChange(of: navigation.current.route.page, initial: true) { _, page in TelemetryHub.current.screen(page.rawValue) }
        .task(id: navigation.current.route.page) { await loadUnread() }
        .task(id: navigation.current.route.page) { await SuggestionAccessCheck.verify(app: app) }
        .task(id: navigation.current.route.page) { await loadScanAccess() }
    }

    private func pageTitle(_ route: SchoolRoute) -> String {
        let key = isOffice ? route.page.serviceName(role: access.role) : route.page.titleKey(role: access.role)
        return key.map { l10n.t($0) } ?? ""
    }

    /// The office title sits at the start of the bar in the heading font (028 FR-024). A notice or thread names
    /// itself, so it keeps its own title. The empty principal item keeps the centred system title away.
    @ToolbarContentBuilder private func officeTitle(_ route: SchoolRoute) -> some ToolbarContent {
        if isOffice, !(route.page == .Inbox && (route.id != nil || route.relatedId != nil)) {
            ToolbarItem(placement: .principal) { Color.clear.frame(width: 1, height: 1).accessibilityHidden(true) }
            if #available(iOS 26.0, *) {
                ToolbarItem(placement: .topBarLeading) { titleText(route) }.sharedBackgroundVisibility(.hidden)
            } else {
                ToolbarItem(placement: .topBarLeading) { titleText(route) }
            }
        }
    }

    private func titleText(_ route: SchoolRoute) -> some View {
        Text(verbatim: pageTitle(route)).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
            .lineLimit(1).fixedSize()
            .accessibilityAddTraits(.isHeader)
            .accessibilityIdentifier("shell.title")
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

    // MARK: - Scanning

    /// The Home action, once the school allows entrance scanning.
    private var scanEntrance: (() -> Void)? {
        scanAccess.entrance && access.allows(.Scan) ? { go(to: .Scan) } : nil
    }

    private func loadScanAccess() async {
        guard access.allows(.Scan), let membershipId = app.context?.membershipId else { return }
        await scanAccess.load(LiveCheckInAPI(api: app.api, membershipId: membershipId))
    }

    // MARK: - Unread


    private func loadUnread() async {
        guard hasBottomBarRole || isOffice, let membershipId = app.context?.membershipId else { return }
        let service = LiveInboxService(api: app.api, membershipId: membershipId)
        let count = try? await service.notices(view: .received, childId: nil, cursor: nil).unreadCount
        // A cancelled load (the page changed again) keeps what was known.
        if !Task.isCancelled { unread = count }
    }

    // MARK: - Header

    /// The current school and role; tapping the name opens the context switcher.
    private var header: some View {
        let context = app.context
        return VStack(spacing: 0) {
            MbSchoolHeader(
                schoolName: context?.school.name ?? "",
                roleAndPerson: personLine,
                hasLogo: logo != nil,
                // The office header draws the school and the person only (028 M02).
                showsRole: !isOffice,
                onSwitch: { showingSwitcher = true },
                logo: { if let logo { SchoolLogoView(logo: logo) } },
                actions: {
                    if isOffice {
                        MbButton(firstName, variant: .quiet, icon: "user") { open(SchoolRoute(.Account)) }
                            .accessibilityLabel(l10n.t("nav-account"))
                            .accessibilityIdentifier("school-header.account")
                    } else {
                        MbIconButton(icon: "user", label: l10n.t("nav-account")) { open(SchoolRoute(.Account)) }
                            .accessibilityIdentifier("school-header.account")
                    }
                }
            )
            if isOffice { MbHairline() }
        }
        .environment(\.mbSurfaceFill, isOffice ? theme.colors.raised : nil)
    }

    private var firstName: String {
        app.personName?.split(separator: " ").first.map(String.init) ?? l10n.t("nav-account")
    }

    private var personLine: String {
        app.context.map {
            roleAndPerson(role: $0.role, person: app.personName, formOfAddress: app.formOfAddress, l10n)
        } ?? ""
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

    /// Bottom bar destinations are the top of the stack above Home: Home is the root itself.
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
            case .Home: RoleHomeView(app: app, home: home, officeHome: officeHome, scanEntrance: scanEntrance, open: open)
            case .Account: AccountView(model: app)
            case .More:
                MoreView(access: access, person: personLine, open: open, onSwitchSchool: { showingSwitcher = true })
            default:
                if let view = SchoolPageRouter.view(PageContext(app: app, route: entry.route, open: open, back: { navigation = navigation.pop() })) {
                    view
                } else {
                    PendingPageView(page: page, role: access.role)
                }
            }
        }
    }

    // MARK: - Bottom bar

    private var bottomBar: some View {
        var items: [MbNavItem] = if isOffice {
            // 028 M01 order: Home, Week, Scan, Messages, More. Scan waits for the school's answer.
            [navItem(.Home)] + (access.allows(.Week) ? [navItem(.Week, label: "nav-timetable")] : [])
                + (scanAccess.entrance ? [scanItem] : [])
                + [navItem(.Inbox, label: "nav-messages", badge: unread), navItem(.More)]
        } else if access.role == "teacher" {
            [navItem(.Home), navItem(.Registers)] + (scanAccess.entrance ? [scanItem] : [])
                + [navItem(.Inbox, label: "nav-messages", badge: unread)]
        } else {
            [navItem(.Home), navItem(.FamilyAttendance), navItem(.FamilyWeek), navItem(.Inbox, label: "nav-messages", badge: unread)]
        }
        // 030 FR-001: the suggestion box is reached from Messages (and More for the office), not the bar,
        // where its name wrapped.
        // 031: beside the inbox for eligible adult roles (teachers and guardians; never students).
        if access.allows(.Conversations) && items.count < 5 { items.append(navItem(.Conversations)) }
        return MbBottomBar(items: items, selectedId: navigation.current.route.page.rawValue) { id in
            if let page = SchoolPage(rawValue: id), page != navigation.current.route.page { go(to: page) }
        }
    }

    /// The scanner is the one filled item of the bar (028 M01).
    private var scanItem: MbNavItem {
        MbNavItem(id: SchoolPage.Scan.rawValue, label: l10n.t("nav-scan"), icon: SchoolPage.Scan.icon, emphasised: true)
    }

    private func navItem(_ page: SchoolPage, label: String? = nil, badge: Int? = nil) -> MbNavItem {
        MbNavItem(
            id: page.rawValue, label: l10n.t(label ?? page.titleKey(role: access.role) ?? "nav-home"), icon: page.icon,
            badgeCount: badge
        )
    }
}
