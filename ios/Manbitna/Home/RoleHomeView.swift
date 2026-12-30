import SwiftUI

extension SchoolPage {
    /// The Fluent id of the page's name, as Android's shortcuts, tabs and top bar label it; nil for a page named
    /// after a record, which gives its own title (`mbPageTitle`).
    func titleKey(role: String) -> String? {
        switch self {
        case .Home: "nav-home"
        case .Account: "nav-account"
        case .NotificationCenter: "notification-center-title"
        case .School: "nav-school"
        case .Admin: "nav-administration"
        case .Inbox: "inbox-title"
        case .Suggestions: "suggestions-title"
        case .Conversations, .ConversationDetail: "conversations-title"
        case .StudentProgress: "progress-open"
        case .Recitation: "recitation-title"
        case .ChildItem: "child-items-title"
        case .PupilAbsences: "absence-notice-title"
        case .BehaviourNotes: "behaviour-feed-title" // 040 behaviour notes
        case .MyBehaviourNotes: "behaviour-mine-title" // 040 behaviour notes
        case .Registers: "nav-registers"
        case .FamilyAttendance: "nav-attendance"
        case .FamilyWeek: "nav-week"
        case .Enquiry: "family-action-message"
        case .FamilyProfiles: "android-family-records"
        case .OwnStudentProfile: "android-my-school-record"
        case .PeopleAdmin: "admin-nav-people"
        case .Settings: "admin-nav-settings"
        case .Campuses: "admin-nav-campuses"
        case .Grants: "admin-nav-grants"
        case .Audit: "admin-nav-audit"
        case .Support: "admin-nav-support"
        case .Today: "today-title"
        case .OfficeAbsences: "absence-office-title"
        case .CoverDesk: "cover-desk-title"
        case .AbsentPupils: "contact-absent-title"
        case .Outstanding: "outstanding-title"
        case .ReleaseQueue: "release-queue-title"
        case .Paper: "paper-title"
        case .Students: "students-directory-title"
        case .Guardians: "guardians-directory-title"
        case .Staff: "teachers-directory-title"
        case .Employees: "employees-directory-title"
        case .Groups: role == "teacher" ? "groups-teacher-title" : "groups-title"
        case .Week: role == "teacher" ? "schedule-teacher-title" : "week-schedule-title"
        case .Scan: "scan-attendance"
        case .Timetables: "timetable-title"
        case .Calendar: "calendar-title"
        case .Changes: "changes-title"
        case .AttendanceSettings: "attendance-settings-title"
        case .OwnStaff: "android-own-staff-record"
        case .ReportMyAbsence: "android-report-my-absence"
        case .MyAbsences: "absence-my-title"
        case .Tuition: "tuition-followup-title"
        case .TuitionCharge: "tuition-charge-title"
        case .TuitionPayer: "tuition-payer-title"
        case .RecordPayment: "tuition-record-payment"
        case .ReversePayment: "tuition-reverse-title"
        case .Statement: "tuition-statement-title"
        case .Inventory: "inventory-title"
        case .Activities, .Supervision: "activities-title"
        case .Search: "search-title"
        case .ExtraSessionForm: "extra-add-action"
        case .ExtraSessions: "extra-list-title"
        case .ExtraSessionTypes: "extra-types-title"
        case .PresenceRequest: "presence-app-title" // 038
        case .PresenceCompose: "presence-app-compose-title"
        case .PresenceGroup: "presence-app-tracking-title"
        case .SessionCancellation: "session-cancel-action"
        case .Enrol: "students-new-title"
        case .EditStudent: "students-edit-title"
        case .Duplicates: "duplicates-title"
        case .Import: "import-title"
        case .ImportHistory: "import-history-title"
        case .MyAbsence, .OfficeAbsence: "absence-detail-title"
        case .PickAbsentTeacher, .ReportTeacherAbsence: "absence-on-behalf-title"
        case .CoverOptions: "cover-options-title"
        case .CoverHistory: "cover-history-title"
        case .CallGuardian: "contact-call-sheet-title"
        case .PupilAttendance: "pupil-attendance-title"
        case .Correction: "register-correct-action"
        default: nil
        }
    }
}

/// The shortcuts a role's home offers, port of Android `OfficeWorkShortcuts`, `TeacherWorkShortcuts` and the
/// administration chips. Only pages the role may open (`SchoolAccess.allows`), so no link leads to a refusal.
enum HomeLinks {
    struct Group: Equatable {
        /// The Fluent id of the group's heading; nil for the first, unlabelled group.
        var titleKey: String?
        var pages: [SchoolPage]
    }

    static func groups(for access: SchoolAccess) -> [Group] {
        let candidates: [Group]
        switch access.role {
        case "teacher":
            // 033: Messages opens the chat list, so the announcements keep their link here (Android `InboxButton`).
            candidates = [Group(titleKey: nil, pages: [
                .Inbox, .Registers, .ReportMyAbsence, .MyAbsences, .Groups, .OwnStaff, .CoverDesk, .OfficeAbsences,
            ])]
        case "guardian":
            candidates = [Group(titleKey: nil, pages: [.FamilyAttendance, .FamilyWeek, .FamilyProfiles, .Enquiry])]
        case "student":
            candidates = [Group(titleKey: nil, pages: [.FamilyAttendance, .FamilyWeek, .OwnStudentProfile, .Enquiry])]
        default:
            candidates = [
                Group(titleKey: nil, pages: [.Inbox, .Conversations, .Suggestions]),
                Group(titleKey: "daily-ops-nav-label", pages: [
                    .Today, .OfficeAbsences, .CoverDesk, .AbsentPupils, .Outstanding, .ReleaseQueue, .Paper,
                ]),
                Group(titleKey: "nav-section-community", pages: [.Students, .Guardians, .Staff, .Groups]),
                Group(titleKey: "nav-section-today", pages: [.Timetables, .Calendar, .Changes, .AttendanceSettings]),
                Group(titleKey: "admin-title", pages: [.Tuition, .Employees, .PeopleAdmin, .Settings, .Campuses, .Grants, .Audit, .Support]),
                Group(titleKey: nil, pages: [.OwnStaff]),
            ]
        }
        return candidates.compactMap { group in
            let pages = group.pages.filter { access.allows($0) && $0.titleKey(role: access.role) != nil }
            return pages.isEmpty ? nil : Group(titleKey: group.titleKey, pages: pages)
        }
    }
}

/// The role home's data: the snapshot saved on this phone first, then what the school answers (FR-039,
/// data-model.md `homeSnapshot`).
@Observable @MainActor
final class HomeModel {
    private(set) var content: HomeContent?
    private(set) var loading = false
    private(set) var failure: APIError?

    private let app: AppModel

    init(app: AppModel) {
        self.app = app
        content = app.cachedHome
    }

    func load() async {
        if content == nil { content = app.cachedHome }
        loading = true
        defer { loading = false }
        do throws(APIError) {
            content = try await app.fetchHome()
            failure = nil
        } catch {
            failure = error
        }
    }
}

/// The role home (P10; 012 homes, 015 FR-039): a greeting, the role's shortcuts, then every section the
/// school sent, as readable rows (a class reads as group, time and room), never as the objects the server sent.
/// A teacher's sessions open their register. A guardian's and a student's home is `FamilyHomeView`.
struct RoleHomeView: View {
    let app: AppModel
    let home: HomeModel
    var officeHome: OfficeHomeModel?
    /// The school row of the green app bar on the office and family homes (028 M02); nil for a teacher.
    var officeIdentity: OfficeIdentity?
    /// Opens the entrance scanner; nil until the school allows it.
    var scanEntrance: (() -> Void)?
    let open: (SchoolRoute) -> Void

    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase
    @State private var teacherStaffId: String?
    @State private var supervisions: SupervisionsModel?
    /// How many times the home was pulled: the teacher's blocks load themselves again.
    @State private var pulls = 0

    var body: some View {
        if let role = app.context?.role, role == "guardian" || role == "student" {
            // The family blocks (T087); recreated for each membership so no child carries over.
            FamilyHomeView(app: app, home: home, identity: officeIdentity, open: open).id(app.context?.membershipId)
                // The green band runs up under the status bar, with light status bar content (028 M02).
                .overlay(alignment: .top) { if officeIdentity != nil { MbStatusBarBand() } }
        } else {
            staffHome
        }
    }

    @ViewBuilder private var staffHome: some View {
        let colors = theme.colors
        let access = app.access
        ScrollView {
            // Not lazy: near its end a lazy stack kept swapping its measured height for an estimate, for ever, and froze.
            VStack(alignment: .leading, spacing: 0) {
                // The office home draws its own hero card (028 M02).
                if officeHome == nil {
                    MbHeaderBand(stretches: true) {
                        if let role = app.context?.role {
                            MbBandMeta(text: roleTitle(role, formOfAddress: app.formOfAddress, l10n))
                        }
                        MbBandTitle(text: greeting)
                    }
                }
                // The office home shows its own failure under the band; one above it would be painted over by the
                // band's stretch and read as an empty gap (028 FR-035).
                if officeHome == nil, let failure = home.failure {
                    MbBanner(
                        kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                        onAction: { Task { await home.load() } }
                    )
                    .padding(Tokens.Space.s4)
                }
                if home.loading, home.content == nil {
                    MbSkeleton(rows: 3).padding(Tokens.Space.s4)
                }
                if let officeHome {
                    OfficeHomeView(
                        model: officeHome, money: SchoolMoney(school: app.context?.school),
                        monthNames: app.context?.school.monthNames, greeting: greeting, identity: officeIdentity, duties: supervisions, scanEntrance: scanEntrance, open: open,
                        openWeb: { if let url = API.webURL(path: $0) { openURL(url) } }
                    )
                    // Without an answer from the school the old shortcuts stay, so nobody is stranded.
                    if officeHome.summary == nil, officeHome.failure != nil, let access { links(access) }
                } else if app.context?.role == "teacher" {
                    // 012 FR-022: what is due first, then the next session and the unread announcements.
                    supervisionCards
                    TeacherRegistersDue(app: app, pulls: pulls, open: open)
                    teacherNext
                    TeacherAnnouncements(app: app, open: open, pulls: pulls)
                    if let access { links(access) }
                    teacherWeek
                } else {
                    supervisionCards
                    if let access { links(access) }
                    if let content = home.content {
                        ForEach(content.sections) { section in sectionView(section) }
                    }
                }
                Text(verbatim: l10n.t("provider-endorsement"))
                    .mbText(theme.type.caption).foregroundStyle(colors.fg2)
                    .padding(Tokens.Space.s4)
            }
        }
        .background(colors.bg)
        // The office app bar's green runs up under the status bar (028 M02), with light status bar content; the
        // demo build's bar sits above it, so there the strip has no height and the status bar keeps its look.
        .overlay(alignment: .top) { if officeHome != nil { MbStatusBarBand() } }
        .refreshable {
            // Its own task: SwiftUI cancels the pull's task when the page redraws, which failed the load as offline.
            await Task {
                pulls += 1
                await home.load()
                await officeHome?.load()
            }.value
        }
        .task(id: app.context?.membershipId) {
            // 047: a supervisor of any role; a failed read shows no card.
            guard let membershipId = app.context?.membershipId else { return }
            let model = SupervisionsModel(service: LiveActivitiesService(client: app.api.activities, membershipId: membershipId))
            await model.load()
            supervisions = model
        }
        .task(id: app.context?.membershipId) {
            // The summary asks again every five minutes while this page is on screen (012 FR-047).
            await officeHome?.keepFresh()
        }
        // Back from a page does not load the home again (028 FR-036); the pull above loads both.
        .mbLoad(id: app.context?.membershipId, owner: home, refreshable: false) {
            guard officeHome == nil else { return true }
            await home.load()
            return home.failure == nil
        }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Task { await officeHome?.load() } }
        }
    }

    @ViewBuilder private var supervisionCards: some View {
        if let supervisions {
            SupervisionCards(model: supervisions, monthNames: app.context?.school.monthNames, open: open)
                .padding(.top, Tokens.Space.s3)
        }
    }

    // MARK: - Teacher

    private var teacherNext: some View {
        let next = home.content?.nextSession
        let opens = next?.id != nil && app.access?.allows(.Register) == true
        return TeacherNextSessionCard(
            session: next, monthNames: app.context?.school.monthNames,
            onOpen: opens ? { if let id = next?.id { open(SchoolRoute(.Register, id: id, date: next?.date)) } } : nil
        )
        .padding(.vertical, Tokens.Space.s3)
    }

    private var teacherWeek: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let weekend = app.weekendDays {
                TeacherWeekSelector(
                    today: FamilyClock.today(zone: app.context?.school.timezone), weekendDays: weekend,
                    monthNames: app.context?.school.monthNames
                ) { day in
                    if let id = teacherStaffId {
                        var route = SubjectWeekRoute.route(.teacher, id: id)
                        route.date = FamilyWeekLogic.iso(day)
                        open(route)
                    }
                }
            }
        }
        .padding(.vertical, Tokens.Space.s3)
        .task(id: app.context?.membershipId) {
            guard teacherStaffId == nil, let membershipId = app.context?.membershipId else { return }
            let service = LiveSchedulingService(api: app.api, membershipId: membershipId)
            teacherStaffId = try? await service.myStaff().id
        }
    }

    // MARK: - Greeting

    private var greeting: String {
        guard let name = app.personName, !name.isEmpty else { return l10n.t("home-title") }
        var calendar = Calendar(identifier: .gregorian)
        if let zone = app.context.flatMap({ TimeZone(identifier: $0.school.timezone) }) { calendar.timeZone = zone }
        let morning = calendar.component(.hour, from: Date()) < 12
        return l10n.t(morning ? "home-greeting-morning" : "home-greeting-evening", name)
    }

    // MARK: - Shortcuts

    @ViewBuilder private func links(_ access: SchoolAccess) -> some View {
        if access.role == "teacher" {
            tiles(access)
        } else {
            rows(access)
        }
    }

    /// The teacher home's shortcuts as tinted tiles, two by two (048 FR-019).
    private func tiles(_ access: SchoolAccess) -> some View {
        let pages = HomeLinks.groups(for: access).flatMap(\.pages)
        let columns = typeSize.isAccessibilitySize ? 1 : 2
        return LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: Tokens.Space.s2), count: columns), spacing: Tokens.Space.s2) {
            ForEach(pages, id: \.self) { page in
                Button { open(SchoolRoute(page, id: linkId(for: page))) } label: {
                    HStack(spacing: Tokens.Space.s2) {
                        MbIconImage(name: tileIcon(page), size: 22, color: theme.colors.mainText)
                        Text(verbatim: l10n.t(page.titleKey(role: access.role) ?? "nav-home"))
                            .mbText(theme.type.small).fontWeight(.semibold).foregroundStyle(theme.colors.mainText)
                            .multilineTextAlignment(.leading)
                            .fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.horizontal, Tokens.Space.s3).padding(.vertical, Tokens.Space.s2)
                    .frame(maxWidth: .infinity, minHeight: 56, maxHeight: .infinity)
                    .background(theme.colors.mainTint, in: RoundedRectangle(cornerRadius: theme.radius.control))
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, Tokens.Space.s4).padding(.bottom, Tokens.Space.s3)
    }

    private func tileIcon(_ page: SchoolPage) -> String {
        switch page {
        case .Inbox: "inbox"
        case .Registers: "clipboard-check"
        case .ReportMyAbsence: "calendar"
        case .MyAbsences: "clock"
        case .Groups: "users"
        case .OwnStaff: "id-card"
        case .CoverDesk: "arrow-up-down"
        default: "file-text"
        }
    }

    @ViewBuilder private func rows(_ access: SchoolAccess) -> some View {
        ForEach(Array(HomeLinks.groups(for: access).enumerated()), id: \.offset) { _, group in
            if let key = group.titleKey { MbSectionHeader(text: l10n.t(key)) }
            ForEach(group.pages, id: \.self) { page in
                MbListRow(
                    primary: l10n.t(page.titleKey(role: access.role) ?? "nav-home"),
                    onTap: { open(SchoolRoute(page, id: linkId(for: page))) },
                    trailing: { MbChevron() }
                )
            }
        }
    }

    /// A guardian's attendance opens for their first child; the page chooses when there is none.
    private func linkId(for page: SchoolPage) -> String? {
        guard app.context?.role == "guardian", page == .FamilyAttendance || page == .FamilyWeek else { return nil }
        return home.content?.children.first?.id
    }

    // MARK: - Sections

    private func sectionView(_ section: HomeContent.Section) -> some View {
        let digits = SchoolDigits(digitSystem: app.context?.school.digitSystem)
        return VStack(alignment: .leading, spacing: 0) {
            MbSectionHeader(
                text: sectionTitle(section.id, l10n), count: section.sent > 0 ? digits.format(section.sent) : nil
            )
            if section.items.isEmpty, section.unreadable == 0 {
                Text(verbatim: sectionEmptyText(section.id, l10n))
                    .mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                    .padding(.horizontal, Tokens.Space.s4).padding(.bottom, Tokens.Space.s3)
            } else {
                ForEach(Array(section.items.enumerated()), id: \.offset) { _, item in
                    switch item {
                    case .session(let session): sessionRow(session, section: section.id, digits: digits)
                    case .person(let person): personRow(person, section: section.id, digits: digits)
                    }
                }
                if section.unreadable > 0 {
                    Text(verbatim: l10n.t("android-home-unreadable"))
                        .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                        .padding(.horizontal, Tokens.Space.s4).padding(.vertical, Tokens.Space.s2)
                }
            }
        }
    }

    /// A teacher's sessions open their register (`SchoolRoute(.Register, id:)`); a cancelled one does not.
    private func sessionRow(_ session: HomeSession, section: String, digits: SchoolDigits) -> some View {
        let monthNames = app.context?.school.monthNames
        let language = l10n.language.rawValue
        var when: [String] = []
        if let iso = session.date, let date = LocalDate(iso: iso) {
            when.append(formatDayDate(date, language: language, monthNames: monthNames, digits: digits))
        }
        when.append(timeRange(session.start, session.end, digits))
        let where_ = [session.room, session.teacher].compactMap { $0 }.joined(separator: " · ")
        let secondary = ([when.joined(separator: " · "), where_]).filter { !$0.isEmpty }.joined(separator: " · ")
        let opens = app.access?.role == "teacher" && app.access?.allows(.Register) == true
            && session.id != nil && !session.cancelled && (section == "next_session" || section == "registers_due")
        return MbListRow(
            primary: session.group, secondary: secondary, enabled: true,
            onTap: opens ? { if let id = session.id { open(SchoolRoute(.Register, id: id)) } } : nil,
            trailing: {
                if session.cancelled {
                    MbStatusChip(kind: .neutral, label: l10n.t("schedule-chip-cancelled"))
                } else if opens {
                    MbChevron()
                }
            }
        )
    }

    private func personRow(_ person: HomePerson, section: String, digits: SchoolDigits) -> some View {
        let opens = section == "children" && app.access?.allows(.FamilyAttendance) == true && person.id != nil
        return MbListRow(
            primary: person.name, secondary: person.detail.map { isolate(digits.format($0)) },
            onTap: opens ? { open(SchoolRoute(.FamilyAttendance, id: person.id)) } : nil,
            trailing: { if opens { MbChevron() } }
        )
    }
}

/// The title of a home section (Android `sectionTitle`).
func sectionTitle(_ id: String, _ l10n: L10n) -> String {
    let key = switch id {
    case "todays_groups": "section-todays-groups"
    case "uncovered_sessions": "section-uncovered-sessions"
    case "missing_registers": "section-missing-registers"
    case "notices": "section-notices"
    case "balances": "section-authorised-balances"
    case "enrolment_queue": "section-enrolment-queue"
    case "timetable": "section-timetable"
    case "cover_desk": "section-cover-desk"
    case "office_inbox": "section-office-inbox"
    case "next_session": "section-next-session"
    case "registers_due": "section-registers-due"
    case "todays_classes": "section-todays-classes"
    case "my_attendance": "section-my-attendance"
    case "children": "section-child-chooser"
    case "due_instalments": "section-due-instalments"
    case "receipts": "section-receipts"
    case "open_pay_records": "section-open-pay-records"
    default: "home-title"
    }
    return l10n.t(key)
}

/// The empty sentence of a home section (Android `sectionEmptyText`).
func sectionEmptyText(_ id: String, _ l10n: L10n) -> String {
    let key = switch id {
    case "todays_groups": "empty-todays-groups"
    case "uncovered_sessions": "empty-uncovered-sessions"
    case "missing_registers": "empty-missing-registers"
    case "notices": "empty-notices"
    case "balances": "empty-authorised-balances"
    case "enrolment_queue": "empty-enrolment-queue"
    case "timetable": "empty-timetable"
    case "cover_desk": "empty-cover-desk"
    case "office_inbox": "empty-office-inbox"
    case "next_session": "empty-next-session"
    case "registers_due": "empty-registers-due"
    case "todays_classes": "empty-todays-classes"
    case "my_attendance": "empty-my-attendance"
    case "children": "empty-child-chooser"
    case "due_instalments": "empty-due-instalments"
    case "receipts": "empty-receipts"
    case "open_pay_records": "empty-open-pay-records"
    default: "status-none"
    }
    return l10n.t(key)
}
