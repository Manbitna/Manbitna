import SwiftUI

/// The pages a phone shell shows with the bottom bar (Android `shellPages`); 033: the School tab and the
/// Messages segments keep the bar.
private let shellPages: Set<SchoolPage> = [
    .Home, .Registers, .FamilyAttendance, .FamilyWeek, .Inbox, .Scan, .School, .Conversations, .Suggestions,
]

extension SchoolPage {
    /// An icon from `Icons.xcassets` for the drawer and the bottom bar.
    var icon: String {
        switch self {
        case .Home: "house"
        case .School: "layout-grid"
        case .Admin: "settings"
        case .Inbox, .Suggestions: "inbox"
        case .Conversations, .ConversationDetail: "message-circle"
        case .Account: "user"
        case .NotificationCenter: "bell"
        case .Registers, .FamilyAttendance, .Outstanding: "clipboard-check"
        case .FamilyWeek, .Week, .Timetables: "calendar-days"
        case .Calendar: "calendar"
        case .Today: "sun"
        case .Changes: "clock"
        case .ExtraSessions, .ExtraSessionForm: "plus"
        case .ExtraSessionTypes: "settings"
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
        case .Activities: "calendar-days"
        case .Search: "search"
        case .Scan: "camera"
        case .Guardians, .FamilyProfiles: "users"
        case .Paper: "file-text"
        case .OwnStaff, .OwnStudentProfile: "user"
        case .ReportMyAbsence, .MyAbsences: "file-text"
        case .Enquiry: "message-circle"
        case .BehaviourNotes, .MyBehaviourNotes: "pencil" // 040 behaviour notes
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
    /// Unread announcements and unread unmuted rooms, for the Messages tab and its segments (033 FR-016).
    @State private var messages = MessagesSummary()
    /// What waits behind each entry, asked again as the page changes (051 FR-015).
    @State private var counts = MenuCounts()
    @State private var logo: SchoolLogo?
    /// What the person may scan; the scan entry shows only once the school said so (028 T028).
    @State private var scanAccess = ScanAccess()
    /// 057: one per school.
    @State private var inviter: Inviter?
    @AppStorage("push_onboarding_answered") private var pushOnboardingAnswered = false
    @State private var showPushOnboarding = false
    @State private var pushOnboardingUnavailable = false
    /// The bottom bar's pages as they were left, so a tab or segment comes back without loading again (028 FR-036).
    @State private var screens = MbScreenStore()
    /// The on-screen keyboard is up: the bottom bar steps aside, as on Android.
    @State private var typing = false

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

    /// The director, administrator and finance officer: the 028 office chrome (raised header, start-aligned
    /// titles). The bar itself comes from `RoleLayout` for every role (033).
    private var isOffice: Bool { ["director", "administrator", "finance_officer"].contains(access.role) }
    private var isFamily: Bool { ["guardian", "student"].contains(access.role) }
    /// The home draws the school row in its green band (office and family, 028 M02), so the shell header steps aside.
    /// Sub-pages never repeat the school (their navigation bar names the page); the teacher's home, which has no band yet, keeps it.
    private var homeOwnsHeader: Bool { isOffice || isFamily || !navigation.path.isEmpty }

    /// The office bar stays everywhere except a dated register, which has its own progress footer.
    private var hasBottomBar: Bool {
        let page = navigation.current.route.page
        if page == .Register { return false } // for a teacher too: its own footer needs the room (012 FR-028)
        // Phone search is a surface of its own, without the app's bars (044 FR-002).
        guard page != .Search, !typing else { return false }
        // A teacher's pages outside `shellPages` keep the bar when they were reached from it.
        let atRoot = access.role == "teacher" && navigation.isTop(navigation.current)
        return isOffice ? page != .Register && page != .Correction : hasBottomBarRole && (shellPages.contains(page) || atRoot)
    }

    /// The pages an office tab keeps as they were left.
    private static let officeTabs: [SchoolPage] = [.Today, .Students, .Tuition, .Scan, .Conversations, .Inbox, .School]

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
            // The office Home carries the school in its green app bar (028 M02); its other pages have a navigation bar.
            if !homeOwnsHeader {
                header
                // The chrome stops growing at xxxLarge, as Apple's navigation and tab bars do: at the accessibility
                // sizes it took half the screen. The page below keeps the full size.
                    .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                    .accessibilityHidden(gateBlocksShell)
            }
            NavigationStack(path: $navigation.path) {
                RoleHomeView(app: app, home: home, officeHome: officeHome, officeIdentity: officeIdentity, scanEntrance: scanEntrance, open: open)
                    .toolbar(.hidden, for: .navigationBar)
                    .background(SwipeBackEnabler())
                    .navigationDestination(for: SchoolEntry.self) { entry in
                        MbPageTitleReader { title, menu in
                            destination(for: entry)
                                // The cream ground of every page, also for one that paints none itself.
                                .frame(maxWidth: .infinity, maxHeight: .infinity)
                                .background(theme.colors.bg)
                                .environment(\.mbKeptScreen, keptScreen(entry))
                                .navigationTitle(entry.route.page == .ConversationDetail ? "" : title ?? pageTitle(entry.route))
                                .navigationBarTitleDisplayMode(.inline)
                                .navigationBarBackButtonHidden(
                                    entry.key == navigation.path.first?.key
                                        && RoleLayout.barPages(access, scanEntrance: true).contains(entry.route.page)
                                )
                                .toolbarBackground(isOffice ? theme.colors.raised : theme.colors.bg, for: .navigationBar)
                                .toolbarBackground(.visible, for: .navigationBar)
                                .toolbar { officeTitle(entry.route, title, menu) }
                                // Search and the register draw their own header. Hiding only inside the page left
                                // the bar above the register's band on a phone (028 M04), so the shell hides it too.
                                .modifier(HiddenBar(hidden: entry.route.page == .Search || entry.route.page == .Register))
                        }
                    }
            }
            .environment(\.writer, app.context.map { active in
                Writer(
                    service: LiveConversationsService(api: app.api, membershipId: active.membershipId),
                    open: { open(SchoolRoute(.ConversationDetail, id: $0, prefill: $1.map { ["draft": $0] } ?? [:])) }
                )
            })
            .modifier(InviteHost(inviter: inviter, setting: AbsencePageSetting(app)))
            .task(id: app.context?.membershipId) {
                inviter = app.context.map { Inviter(service: LiveAdminService(client: app.api.workspace, membershipId: $0.membershipId)) }
            }
            .accessibilityHidden(gateBlocksShell)
            .overlay { linkGate }
            if hasBottomBar { bottomBar.accessibilityHidden(gateBlocksShell) }
        }
        .background(theme.colors.bg)
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in typing = true }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in typing = false }
        .environment(\.menuCounts, counts)
        .task(id: navigation.current.route.page) { await loadCounts() }
        // A saved «المدرسة» of a role that lost the tab falls back to the home (FR-017).
        .onChange(of: navigation.current.route.page, initial: true) { _, page in
            if page == .School, !access.allows(.School) { go(to: .Home) }
        }
        .task { await resumeSpotlight() }
        // The app bar's green runs up under the status bar on the office Home, as a full-width bar would.
        .background(alignment: .top) {
            if isOffice || isFamily, navigation.path.isEmpty {
                theme.colors.main.frame(height: 1).ignoresSafeArea(edges: .top)
            }
        }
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
        .onChange(of: app.pendingSheet, initial: true) { _, code in
            guard let code, access.allows(.Paper) else { return }
            app.pendingSheet = nil
            navigation.push(SchoolRoute(.Paper, prefill: ["sheet": code]))
        }
        .onChange(of: app.inbox?.pendingStaffAlert, initial: true) { _, alert in showStaffAlert(alert) }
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
        #if !DEMO
        .task(id: "\(app.context?.membershipId ?? "")/\(app.inbox?.push != nil)/\(app.isOffline)") {
            app.inbox?.sessionChanged()
            guard let membershipId = app.context?.membershipId, let push = app.inbox?.push else { return }
            // 037 (2026-12-30): auto-enroll newly visited roles/schools once the user opted in and permission is on.
            if !app.isOffline, !push.isEnrolled(membershipId), !push.enrolledMembershipIds.isEmpty {
                await push.refreshPermissionState()
                if push.permissionState == .allowed {
                    _ = try? await push.enable(membershipId: membershipId)
                    return
                }
            }
            guard PushOnboarding.shouldOffer(answered: pushOnboardingAnswered, offline: app.isOffline,
                                             enrolled: push.isEnrolled(membershipId)) else { return }
            showPushOnboarding = true
        }
        .alert(l10n.t("inbox-push-enable"), isPresented: $showPushOnboarding) {
            Button(l10n.t("inbox-push-enable")) {
                pushOnboardingAnswered = true
                guard let membershipId = app.context?.membershipId, let push = app.inbox?.push else { return }
                Task {
                    do { pushOnboardingUnavailable = try await push.enable(membershipId: membershipId) != .enabled }
                    catch { pushOnboardingUnavailable = true }
                }
            }
            Button(l10n.t("school-install-later"), role: .cancel) { pushOnboardingAnswered = true }
        } message: { Text(verbatim: l10n.t("inbox-first-login-explanation")) }
        .alert(l10n.t("inbox-push-unavailable"), isPresented: $pushOnboardingUnavailable) {
            Button(l10n.t("action-confirm"), role: .cancel) {}
        }
        #endif
    }

    private func pageTitle(_ route: SchoolRoute) -> String {
        if route.page == .Account, let page = route.relatedId.flatMap(AccountPage.init(rawValue:)) { return l10n.t(page.titleKey) }
        let key = isOffice ? route.page.serviceName(role: access.role) : route.page.titleKey(role: access.role)
        return key.map { l10n.t($0) } ?? ""
    }

    /// The office title sits at the start of the bar in the heading font (028 FR-024). A notice or thread names
    /// itself, so it keeps its own title. The empty principal item keeps the centred system title away.
    @ToolbarContentBuilder private func officeTitle(_ route: SchoolRoute, _ title: String?, _ menu: MbTitleMenu?) -> some ToolbarContent {
        if isOffice, !(route.page == .Inbox && (route.id != nil || route.relatedId != nil)) {
            ToolbarItem(placement: .principal) { Color.clear.frame(width: 1, height: 1).accessibilityHidden(true) }
            if #available(iOS 26.0, *) {
                ToolbarItem(placement: .topBarLeading) { titleText(title ?? pageTitle(route), menu) }.sharedBackgroundVisibility(.hidden)
            } else {
                ToolbarItem(placement: .topBarLeading) { titleText(title ?? pageTitle(route), menu) }
            }
        } else if let menu {
            ToolbarItem(placement: .principal) { titleText(title ?? pageTitle(route), menu) }
        }
    }

    private func titleText(_ title: String, _ menu: MbTitleMenu?) -> some View {
        // A long record name must not push the bar's other items out; cut by characters, as a flexible frame squeezes them.
        let name = Text(verbatim: title.count > 26 ? "\(title.prefix(25))…" : title)
            .mbText(menu == nil ? theme.type.heading : theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
            .lineLimit(1).fixedSize()
            .accessibilityLabel(title)
            .accessibilityAddTraits(.isHeader)
            .accessibilityIdentifier("shell.title")
        return VStack(alignment: .leading, spacing: 0) {
            name
            if let menu {
                Button(action: menu.open) {
                    HStack(spacing: Tokens.Space.s1) {
                        Text(verbatim: menu.label).mbText(theme.type.small).lineLimit(1)
                        MbIconImage(name: "chevron-down", size: 14, color: theme.colors.mainText)
                    }
                    .foregroundStyle(theme.colors.mainText)
                    .fixedSize()
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("shell.title.menu")
            }
        }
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

    /// A staff alert opens its feature's page over Home, or Home itself when no feature registered the route.
    private func showStaffAlert(_ alert: PendingStaffAlert?) {
        guard let alert, alert.membershipId == app.context?.membershipId else { return }
        navigation = alert.opening(in: navigation, access: access)
        app.inbox?.consumePendingStaffAlert()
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


    /// The Messages badge: unread announcements plus unread posts of unmuted rooms; suggestions never count.
    /// A failed rooms read adds nothing rather than hiding the count (Android `rememberMessagesSummary`).
    private func loadUnread() async {
        guard let membershipId = app.context?.membershipId else { return }
        let inbox = LiveInboxService(api: app.api, membershipId: membershipId)
        let count = try? await inbox.notices(view: .received, childId: nil, cursor: nil).unreadCount
        var rooms: [ConvRow] = []
        if access.allows(.Conversations) {
            let page = try? await LiveConversationsService(api: app.api, membershipId: membershipId).messages(kind: "all", only: "unread", before: nil)
            rooms = page?.items.compactMap(ConvRow.init) ?? []
        }
        // A cancelled load (the page changed again) keeps what was known.
        guard !Task.isCancelled else { return }
        messages = MessagesSummary(
            inboxUnread: count.map { Int($0) },
            roomUnread: MessagesSummary.roomUnread(rooms.map(\.reading))
        )
    }

    /// A failed read keeps the last answer; a count is never worth an error.
    private func loadCounts() async {
        guard !["guardian", "student"].contains(access.role), let membershipId = app.context?.membershipId else { return }
        let source = LiveQueueSource(api: app.api, membershipId: membershipId)
        if let data = try? await source.page("/menu/counts", query: []), let answer = MenuCounts(json: data) { counts = answer }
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

    /// The school row of the office app bar; tapping it opens the switcher, which also holds the account.
    private var officeIdentity: OfficeIdentity? {
        guard isOffice || isFamily else { return nil }
        // No role and name line: the greeting below names the person, and the switcher shows the role.
        return OfficeIdentity(
            schoolName: app.context?.school.name ?? "", roleAndPerson: "", logo: logo,
            onSwitch: { showingSwitcher = true },
            onSearch: { open(SchoolRoute(.Search)) }
        )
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

    /// Opens the Spotlight row chosen under another role, now that this shell is that role's (044 FR-023).
    private func resumeSpotlight() async {
        guard let handoff = app.spotlightHandoff, handoff.membershipId == app.context?.membershipId else { return }
        await CoverCoordinatorCheck.verify(app: app)
        guard let now = app.access else { return }
        // A note form opens over search, which takes the handoff itself.
        if handoff.target.screen == "behaviour_compose" {
            open(SchoolRoute(.Search))
            return
        }
        app.spotlightHandoff = nil
        if let route = spotlightRoute(handoff.target, role: now.role), now.allows(route.page) {
            navigation = navigation.push(route)
        }
    }

    /// Bottom bar destinations are the top of the stack above Home: Home is the root itself. `overSchool` is for a row
    /// of «المدرسة» and the tabs of the entry it opened, which lead back there.
    private func go(to page: SchoolPage, relatedId: String? = nil, overSchool: Bool = false) {
        guard page != .Home else {
            navigation = SchoolNavigation(scope: navigation.scope)
            return
        }
        guard access.allows(page) else { return }
        let id = access.role == "guardian" && (page == .FamilyAttendance || page == .FamilyWeek)
            ? home.content?.children.first?.id : nil
        navigation = navigation.jump(SchoolRoute(page, id: id, relatedId: relatedId), overSchool: overSchool)
    }

    // MARK: - Destinations

    /// A page the bottom bar, «المدرسة» or a Messages segment opens keeps its state while the shell lives.
    private func keptScreen(_ entry: SchoolEntry) -> MbKeptScreen? {
        guard navigation.isTop(entry),
              shellPages.contains(entry.route.page) || Self.officeTabs.contains(entry.route.page) else { return nil }
        return screens.screen(entry.route)
    }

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
            case .Home: RoleHomeView(app: app, home: home, officeHome: officeHome, officeIdentity: officeIdentity, scanEntrance: scanEntrance, open: open)
            case .Account:
                // 028 FR-032 (M12): حسابي is a menu; each row is its own page, named by the route's relatedId.
                switch entry.route.relatedId.flatMap(AccountPage.init(rawValue:)) {
                case .notifications:
                    InboxPageHost(app: app) { env in
                        NotificationPreferencesView(env: env, onBack: { navigation = navigation.pop() })
                    }
                case .details: AccountDetailsView(model: app)
                case .language: AccountPreferenceView(model: app, page: .language)
                case .appearance: AccountPreferenceView(model: app, page: .appearance)
                case .devices: AccountDevicesView(model: app)
                case nil:
                    AccountView(
                        model: app, onOwnRecord: access.role == "teacher" ? { open(SchoolRoute(.OwnStaff)) } : nil,
                        open: { open(SchoolRoute(.Account, relatedId: $0.rawValue)) }
                    )
                }
            case .School:
                SchoolHubView(
                    access: listed, person: personLine, counts: counts, open: open,
                    go: { go(to: $0, overSchool: true) }, onSwitchSchool: { showingSwitcher = true }
                )
            case .Admin:
                AdminHomeView(access: access, open: open)
            case .Conversations, .Suggestions:
                // The segment row is the page's header, as on Android: no bar above it (028 M06).
                MessagesHubView(access: access, summary: messages, current: page, onSelect: { go(to: $0) }) {
                    routed(entry)
                }
                .toolbar(.hidden, for: .navigationBar)
            case .Inbox where entry.route.id == nil && entry.route.relatedId == nil:
                MessagesHubView(access: access, summary: messages, current: page, onSelect: { go(to: $0) }) {
                    routed(entry)
                }
                .toolbar(.hidden, for: .navigationBar)
            default:
                // The entry's tab row shows on its pages reached from the bar, «المدرسة» or another tab.
                let tabs = navigation.isTop(entry) ? SchoolSections.placeTabs(access, page) : []
                if tabs.isEmpty {
                    routed(entry)
                } else {
                    VStack(spacing: 0) {
                        PlaceTabs(tabs: tabs, page: page) { tab in
                            // «العطل والإغلاق» is one section of the calendar.
                            go(to: tab.page, relatedId: tab.id == "closures" ? tab.id : nil, overSchool: true)
                        }
                        routed(entry).frame(maxHeight: .infinity)
                    }
                }
            }
        }
    }

    @ViewBuilder private func routed(_ entry: SchoolEntry) -> some View {
        if let view = SchoolPageRouter.view(PageContext(app: app, route: entry.route, open: open, back: { navigation = navigation.pop() })) {
            view
        } else {
            PendingPageView(page: entry.route.page, role: access.role)
        }
    }

    /// `access` with what the counts say about «المتابعة الورقية» (061 FR-004).
    private var listed: SchoolAccess {
        var out = access
        out.paperTeachers = counts.tabs["sheets"] != nil
        return out
    }

    // MARK: - Bottom bar

    /// 033 layouts table: Hub roles Home, their working page, Scan, Messages, School; Simple roles Home,
    /// Attendance, Week, Messages. Scan waits for the school's answer. The suggestion box and the announcements
    /// live in Messages (or the School tab), never in the bar.
    private var bottomBar: some View {
        let pages = RoleLayout.barPages(access, scanEntrance: scanAccess.entrance)
        let items: [MbNavItem] = pages.map { page in
            let entry = SchoolSections.places(access).first { $0.tabs.first?.page == page }
            let waiting = entry.map { counts.entry($0.tabs.map(\.id)) }.flatMap { $0 > 0 ? $0 : nil }
            switch page {
            case .Scan: return scanItem
            case .Today: return navItem(.Today, label: "place-today", badge: waiting)
            case .Week: return navItem(.Week, label: "schedule-teacher-title", badge: waiting)
            case .Groups: return navItem(.Groups, label: "groups-teacher-title", badge: waiting)
            case .Tuition: return navItem(.Tuition, label: "nav-section-finance", badge: waiting)
            case .Students: return navItem(.Students, label: "students-directory-title", badge: waiting)
            case .Conversations, .Inbox: return navItem(page, label: "nav-messages", badge: messages.total)
            case .School: return navItem(.School, label: "nav-school")
            default: return navItem(page)
            }
        }
        let current = navigation.current.route.page
        let selected = MessagesSegments.selectedTab(navigation.entries.map(\.route.page), tabs: pages, access: access)
        return MbBottomBar(items: items, selectedId: selected.rawValue) { id in
            if let page = SchoolPage(rawValue: id), page != current { go(to: page) }
        }
    }

    /// The scanner is the one filled item of the bar, a school-coloured disc (028 M01).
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

/// Hides the bar only when asked. Saying `.automatic` otherwise would overrule a page that hides it to draw its own
/// header and back, as the register does (028 M04): two back buttons.
private struct HiddenBar: ViewModifier {
    let hidden: Bool

    func body(content: Content) -> some View {
        if hidden { content.toolbar(.hidden, for: .navigationBar) } else { content }
    }
}
