import SwiftUI

/// The guardian's and student's home (P10; 012 US3 FR-023, FR-024; port of Android `home/family/FamilyHomeScreens.kt`):
/// the greeting and child switcher in the band, today's mark with the arrival session, the week strip, the
/// actions, the latest notice and the next school day. "Message the school" opens a private enquiry for the
/// selected child; dialling appears only when the school's own number is known. The school row (name, role, context
/// switcher, which holds the account) opens the green band, as on the office home.
struct FamilyHomeView: View {
    let app: AppModel
    /// The role home as saved or loaded: its children name the guardian in the band before the school answers.
    let home: HomeModel
    let open: (SchoolRoute) -> Void
    /// The school row of the green band, as on the office home and the web (028 M02); its switcher holds the account.
    var identity: OfficeIdentity?

    @State private var model: FamilyHomeModel
    /// A guardian's open child-specific items, every linked child's (005 FR-033); unused for a student.
    @State private var childItems: ChildItemsModel
    /// 038: the state of each open presence request on Home.
    @State private var presence: PresenceItemStates
    /// 066: the changed lessons of the guardian's children.
    @State private var changes: FamilyChangeCardsModel
    /// 047 FR-009: the invitations to come.
    @State private var activities: FamilyActivitiesModel
    @State private var supervisions: SupervisionsModel
    @State private var dialUnavailable = false
    @State private var showAttendanceCard = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.openURL) private var openURL

    init(app: AppModel, home: HomeModel, identity: OfficeIdentity? = nil, open: @escaping (SchoolRoute) -> Void) {
        self.app = app
        self.home = home
        self.identity = identity
        self.open = open
        let context = app.context
        _childItems = State(initialValue: ChildItemsModel(
            reader: LiveChildItemReader(api: app.api, membershipId: context?.membershipId ?? ""), studentId: nil, openOnly: true
        ))
        _presence = State(initialValue: PresenceItemStates(
            service: LivePresenceService(api: app.api, membershipId: context?.membershipId ?? "")
        ))
        _changes = State(initialValue: FamilyChangeCardsModel(
            service: LiveFamilyChangeService(api: app.api, membershipId: context?.membershipId ?? "")
        ))
        _activities = State(initialValue: FamilyActivitiesModel(
            service: LiveActivitiesService(client: app.api.activities, membershipId: context?.membershipId ?? ""), studentId: nil, openOnly: true
        ))
        _supervisions = State(initialValue: SupervisionsModel(
            service: LiveActivitiesService(client: app.api.activities, membershipId: context?.membershipId ?? "")
        ))
        _model = State(initialValue: FamilyHomeModel(
            reader: FamilyService(api: app.api, membershipId: context?.membershipId ?? ""),
            notices: LiveFamilyNoticeReader(api: app.api, membershipId: context?.membershipId ?? ""),
            membershipId: context?.membershipId ?? "", isGuardian: context?.role == "guardian",
            ownName: (app.personName ?? "").trimmingCharacters(in: .whitespacesAndNewlines),
            today: FamilyClock.today(zone: context?.school.timezone), weekendDays: app.weekendDays,
            onFailure: { [app] error in app.noteFailure(error) }
        ))
    }

    private var monthNames: String? { app.context?.school.monthNames }
    private var language: String { l10n.language.rawValue }
    /// The school's own number, only when it can be dialled.
    private var schoolPhone: String? {
        let phone = app.context?.school.contactPhone
        return SchoolContact.dialTarget(phone) == nil ? nil : phone
    }

    private var words: MbAttendanceWords {
        let catalog = MbAttendanceWords.localized(l10n)
        return model.attendance?.words(fallback: catalog) ?? catalog
    }

    private var stripWords: MbAttendanceWords {
        let catalog = MbAttendanceWords.localized(l10n)
        return model.attendance?.stripWords(fallback: catalog, full: .full(l10n)) ?? catalog
    }

    var body: some View {
        ScrollView {
            // Not lazy: a short lazy stack whose height differs from its estimate can hang the app.
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                band
                // 059 SC-001: first under the children, so that it is in reach however many invitations wait.
                if model.isGuardian, let child = model.subject {
                    ReportAbsenceBlock(app: app, studentId: child.id, childName: model.children.count > 1 ? child.name : nil)
                        .id(child.id)
                        .padding(.horizontal, Tokens.Space.s4)
                }
                if app.context?.role == "student" {
                    MbButton(l10n.t("attendance-card-my"), variant: .tinted, size: .wide) {
                        showAttendanceCard = true
                    }
                    .accessibilityIdentifier("family.attendance-card")
                    .padding(.horizontal, Tokens.Space.s4)
                }
                if let failure = model.failure {
                    MbBanner(
                        kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                        onAction: { Task { await model.reload() } }
                    )
                    .padding(.horizontal, Tokens.Space.s4)
                } else if model.unavailable {
                    MbBanner(
                        kind: .warning, text: l10n.t("android-family-unavailable"), actionLabel: l10n.t("sync-retry"),
                        onAction: { Task { await model.loadSubject() } }
                    )
                    .padding(.horizontal, Tokens.Space.s4)
                }
                // Only what cannot wait goes above the child's day (005 FR-033).
                presenceCards(urgent: true)
                if model.subject != nil {
                    todayCard
                    actions
                }
                if model.isGuardian {
                    FamilyChangeCards(model: changes, monthNames: monthNames, open: open)
                    waiting
                }
                if model.subject != nil {
                    if let notice = model.notice { noticeCard(notice) }
                    nextCard
                } else if model.settled, model.failure == nil {
                    MbEmptyState(text: l10n.t("empty-child-chooser"), icon: "users")
                        .frame(maxWidth: .infinity, minHeight: 280)
                } else if model.failure == nil {
                    MbSkeleton(rows: 4).padding(.horizontal, Tokens.Space.s4)
                }
                Text(verbatim: l10n.t("provider-endorsement"))
                    .mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
                    .padding(Tokens.Space.s4)
            }
        }
        .background(theme.colors.bg)
        // Back from a page does not load the home again (028 FR-036); a pull loads all three.
        .mbLoad(owner: home) { await home.load(); return home.failure == nil }
        .mbLoad(owner: model) { await model.reload(); return model.failure == nil }
        .mbLoad(owner: childItems) { await loadChildItems() }
        .task { await model.followChoice() }
        .sheet(isPresented: $showAttendanceCard) {
            if let context = app.context, context.role == "student" {
                StudentAttendanceCardView(api: app.api, membershipId: context.membershipId)
                    .mbSheetRoot()
                    .environment(\.mbTheme, theme)
                    .environment(\.l10n, l10n)
            }
        }
        .onChange(of: app.context?.membershipId) { _, _ in showAttendanceCard = false }

    }

    private func childName(_ id: String) -> String? { model.children.first { $0.id == id }?.trimmedName }

    @ViewBuilder private func presenceCards(urgent: Bool) -> some View {
        if model.isGuardian {
            PresenceHomeCards(
                items: childItems.items.filter { $0.isPresence && $0.urgent == urgent }, states: presence, childName: childName, open: open
            )
        }
    }

    /// Under the child's day (012 FR-023): the person's own supervisions, what waits for an answer about any child,
    /// then the answered invitations, one line each. 173 adds its announced absences here.
    @ViewBuilder private var waiting: some View {
        SupervisionCards(model: supervisions, monthNames: monthNames, open: open)
        presenceCards(urgent: false)
        FamilyActivityCards(model: activities, monthNames: monthNames, open: open)
        ChildItemCards(
            items: childItems.items.filter { !$0.isPresence && !$0.isActivity }, childName: childName, open: open
        )
        FamilyActivityRows(model: activities, monthNames: monthNames, open: open)
    }

    private func loadChildItems() async {
        if model.isGuardian {
            await childItems.load()
            await presence.load(childItems.items)
            await activities.load()
            await supervisions.load()
            if model.isGuardian { await changes.load() }
        }
    }

    // MARK: Band

    private var band: some View {
        let children = model.children.isEmpty ? seedChildren : model.children
        return MbHeaderBand(stretches: true) {
            if let identity {
                MbBandIdentity(
                    schoolName: identity.schoolName, roleAndPerson: identity.roleAndPerson,
                    switchLabel: l10n.t("nav-switch-context"), action: identity.onSwitch, search: identity.onSearch
                ) {
                    // the same mark the school header falls back to when the school has no logo
                    if let logo = identity.logo { SchoolLogoView(logo: logo).padding(4) } else {
                        MbMark(kind: .school, size: 36, contentDescription: l10n.t("logo-alt", identity.schoolName))
                    }
                }
                .padding(.bottom, Tokens.Space.s4)
            }
            HStack(alignment: .top, spacing: Tokens.Space.s2) {
                VStack(alignment: .leading, spacing: 0) {
                    MbBandTitle(text: greeting)
                    if let meta = bandMeta(children) { MbBandMeta(text: meta, lineLimit: 10) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                // 051 FR-006: the school name alone did not say that the account is behind it.
                if identity != nil {
                    MbBandButton(icon: "user", label: l10n.t("nav-account")) { open(SchoolRoute(.Account)) }
                        .accessibilityIdentifier("school-header.account")
                }
            }
            if model.children.count > 1 {
                MbChildSwitcher(
                    children: model.children.map { MbChild(id: $0.id, name: $0.trimmedName) },
                    selectedId: model.subject?.id,
                    onSelect: { id in
                        model.select(id)
                        Task { await model.loadSubject() }
                    }
                )
                .accessibilityIdentifier("family.children")
                .padding(.top, 14)
            }
        }
    }

    /// The children the saved or loaded home named, until the school's own list answers.
    private var seedChildren: [FamilyChild] {
        (home.content?.children ?? []).compactMap { person in
            person.id.map { FamilyChild(id: $0, name: person.name, isPayer: false, status: nil) }
        }
    }

    /// The stored names, whole: the first word of «عبد الرحمن» and «عبد الله» is the same (015 FR-035).
    private var greeting: String {
        let name = (app.personName ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else { return l10n.t("home-title") }
        let morning = FamilyHomeLogic.isMorning(now: Date(), zone: app.context?.school.timezone)
        return l10n.t(morning ? "greeting-morning" : "greeting-evening", name)
    }

    private func bandMeta(_ children: [FamilyChild]) -> String? {
        guard let role = app.context?.role else { return nil }
        guard role == "guardian", !children.isEmpty else { return roleTitle(role, formOfAddress: app.formOfAddress, l10n) }
        let names = children.map(\.trimmedName)
        let joined = names.dropFirst().reduce(names.first ?? "") { l10n.t("list-pair", $0, $1) }
        // Generated gendered strings keep the selector as argument 1.
        return l10n.t(
            app.formOfAddress == "f" ? "family-guardian-of-female" : "family-guardian-of-male",
            app.formOfAddress ?? "", joined
        )
    }

    // MARK: Today and the week

    private var todayCard: some View {
        let colors = theme.colors
        return VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            Text(verbatim: l10n.t(
                "family-today-overline", formatDayDate(model.today, language: language, monthNames: monthNames, digits: digits)
            ))
            .mbText(theme.type.small).foregroundStyle(colors.fg2)
            todayStatus
            MbHairline()
            weekSummary
            MbWeekStrip(days: stripDays)
            MbButton(l10n.t("family-all-attendance"), variant: .quiet) {
                open(SchoolRoute(.FamilyAttendance, id: model.isGuardian ? model.subject?.id : nil))
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, 14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
        // The band names the child (switcher or greeting); screen readers still hear whose day it is.
        .accessibilityElement(children: .contain)
        .accessibilityLabel(model.subject?.name ?? "")
        .accessibilityIdentifier("family.subject")
        .padding(.horizontal, Tokens.Space.s4)
    }

    @ViewBuilder private var todayStatus: some View {
        let colors = theme.colors
        switch model.todayStatus {
        case .marked:
            let mark = FamilyAttendanceLogic.dayMark(model.todayEntries)
            HStack(spacing: 10) {
                MbStatusChip(kind: MbStatusKind(mark: mark), label: words.label(of: mark))
                if let arrival = FamilyAttendanceLogic.arrival(model.todayEntries) {
                    Text(verbatim: FamilyAttendanceLogic.arrivalLine(arrival, l10n: l10n, digits: digits))
                        .mbText(theme.type.body).foregroundStyle(colors.fg)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        case .notPublished:
            // A class is scheduled but its mark is not released: never read as absent or present.
            HStack(spacing: 10) {
                MbStatusChip(kind: .unmarked, label: l10n.t("family-not-published-short"))
                Text(verbatim: l10n.t("family-today-not-published"))
                    .mbText(theme.type.body).foregroundStyle(colors.fg2)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        case .noClass:
            // A closure, a rest day or a cancelled class: nothing was scheduled, so nothing is missing.
            Text(verbatim: l10n.t("family-today-no-class")).mbText(theme.type.body).foregroundStyle(colors.fg)
        case .loading:
            MbSkeleton(rows: 1)
        case .unavailable:
            Text(verbatim: l10n.t("android-family-unavailable")).mbText(theme.type.body).foregroundStyle(colors.fg2)
        }
    }

    private var weekSummary: some View {
        let counts = MbMarkCounts.of(model.stripDays.filter { $0 <= model.today }.map { model.mark(on: $0) })
        let marks = MbAttendanceMark.allCases.filter { counts.of($0) > 0 }
            .map { "\(isolate(digits.format(counts.of($0)))) \(words.label(of: $0))" }
            .joined(separator: " · ")
        return HStack(alignment: .firstTextBaseline) {
            Text(verbatim: l10n.t("family-this-week")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            Spacer(minLength: Tokens.Space.s2)
            Text(verbatim: marks).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
    }

    private var stripDays: [MbWeekDay] {
        let classDays = model.classDays
        let known = model.todaySessions != nil
        return model.stripDays.map { day in
            let mark = model.mark(on: day)
            let word: String =
                if let mark { stripWords.label(of: mark) }
                else if day > model.today { "–" }
                else if known, !classDays.contains(day) { l10n.t("android-family-no-class-short") }
                else { l10n.t("family-not-published-short") }
            return MbWeekDay(
                label: day == model.today ? l10n.t("family-today-short") : weekdayName(day, language: language),
                mark: mark, word: word, isToday: day == model.today
            )
        }
    }

    // MARK: Actions

    private var actions: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            if dialUnavailable {
                MbBanner(
                    kind: .warning, text: l10n.t("inbox-dialer-unavailable"),
                    onClose: { dialUnavailable = false }, closeLabel: l10n.t("action-close")
                )
            }
            // Rows of three that fill the width, a short last row included, as the Android FlowRow does.
            ForEach(Array(actionRows.enumerated()), id: \.offset) { _, row in
                HStack(alignment: .top, spacing: Tokens.Space.s2) {
                    ForEach(row, id: \.id) { item in actionTile(item.icon, item.label, id: item.id, action: item.action) }
                }
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    private struct ActionItem {
        let icon: String
        let label: String
        let id: String
        let action: () -> Void
    }

    private var actionItems: [ActionItem] {
        var tiles: [ActionItem] = []
        // Dial only the school's own number, when the school supplied one (015 FR-040).
        if let phone = schoolPhone {
            tiles.append(ActionItem(icon: "phone", label: l10n.t("family-action-call"), id: "family.call", action: { call(phone) }))
        }
        // Straight to a private enquiry for the selected child, not to the inbox list; not where the school takes none (005 FR-017).
        if model.mayAsk, home.content?.canMessageSchool != false {
            tiles.append(ActionItem(icon: "message-circle", label: l10n.t("family-action-message"), id: "family.message", action: {
                open(SchoolRoute(.Enquiry, id: model.isGuardian ? model.subject?.id : nil))
            }))
        }
        if app.access?.allows(profilePage) == true {
            tiles.append(ActionItem(
                icon: "user", label: l10n.t(model.isGuardian ? "android-family-records" : "android-my-school-record"),
                id: "family.profile", action: { open(SchoolRoute(profilePage)) }
            ))
        }
        // 006 FR-012: only a guardian who pays has a statement; the others read charges on the child's page.
        if model.isGuardian, model.children.contains(where: \.isPayer), app.access?.allows(.Statement) == true {
            tiles.append(ActionItem(icon: "wallet", label: l10n.t("tuition-statement-title"), id: "family.statement", action: { open(SchoolRoute(.Statement)) }))
        }
        // 029 FR-031: the selected child's progress, or the learner's own, as the web homes link them.
        if let child = model.progressId, app.access?.allows(.StudentProgress) == true {
            tiles.append(ActionItem(icon: "chart-bar", label: l10n.t("progress-open"), id: "family.progress", action: { open(SchoolRoute(.StudentProgress, id: child)) }))
        }
        return tiles
    }

    /// The tiles in rows of three; the last row's tiles share its whole width.
    private var actionRows: [[ActionItem]] {
        let items = actionItems
        return stride(from: 0, to: items.count, by: 3).map { Array(items[$0..<min($0 + 3, items.count)]) }
    }

    private var profilePage: SchoolPage { model.isGuardian ? .FamilyProfiles : .OwnStudentProfile }

    /// Opens the phone's dialler with the number filled in; the call is never placed from here.
    private func call(_ phone: String) {
        guard let url = SchoolContact.dialURL(phone) else { return }
        openURL(url) { accepted in dialUnavailable = !accepted }
    }

    private func actionTile(_ icon: String, _ label: String, id: String, action: @escaping () -> Void) -> some View {
        let colors = theme.colors
        return Button(action: action) {
            VStack(spacing: 7) {
                MbIconImage(name: icon, size: 20, color: colors.mainText)
                    .frame(width: 38, height: 38)
                    .background(colors.mainTint, in: RoundedRectangle(cornerRadius: 12))
                Text(verbatim: label)
                    .mbText(theme.type.bodyStrong).foregroundStyle(colors.fg)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.horizontal, 2)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity, minHeight: 88)
            .mbCard()
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier(id)
    }

    // MARK: Notice

    private func noticeCard(_ notice: FamilyHomeNotice) -> some View {
        let colors = theme.colors
        let published = notice.published.map { FamilyClock.today(zone: app.context?.school.timezone, now: $0) }
        return VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: Tokens.Space.s2) {
                if notice.unread { Circle().fill(colors.secondUi).frame(width: 8, height: 8) }
                Text(verbatim: l10n.t(notice.unread ? "family-notice-new" : "family-notice-title"))
                    .mbText(theme.type.small).fontWeight(.semibold).foregroundStyle(colors.mainText)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if let published {
                    Text(verbatim: formatShortDate(published, language: language, monthNames: monthNames, digits: digits))
                        .mbText(theme.type.small).foregroundStyle(colors.fg2)
                }
            }
            Text(verbatim: notice.summary)
                .mbText(theme.type.body).foregroundStyle(colors.fg)
                .mbLineLimit(4)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.top, 6)
            MbButton(l10n.t("family-notice-open"), variant: .tinted, size: .wide) { open(SchoolRoute(.Inbox, id: notice.id)) }
                .padding(.top, 10)
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, 14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
        .padding(.horizontal, Tokens.Space.s4)
        .accessibilityIdentifier("family.notice")
    }

    // MARK: Next sessions

    private var nextCard: some View {
        let colors = theme.colors
        return VStack(alignment: .leading, spacing: 0) {
            if let next = model.next {
                Text(verbatim: l10n.t(
                    "family-next-sessions-title",
                    formatDayDate(next.day, language: language, monthNames: monthNames, digits: digits)
                ))
                .mbText(theme.type.heading).foregroundStyle(colors.fg)
                .accessibilityAddTraits(.isHeader)
                ForEach(Array(next.sessions.enumerated()), id: \.element.id) { index, session in
                    if index > 0 { MbHairline() }
                    sessionRow(session)
                }
            } else {
                Text(verbatim: l10n.t("family-no-next-sessions")).mbText(theme.type.body).foregroundStyle(colors.fg2)
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, 14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
        .padding(.horizontal, Tokens.Space.s4)
        .accessibilityIdentifier("family.next")
    }

    private func sessionRow(_ session: FamilySession) -> some View {
        let colors = theme.colors
        let places = [session.room, session.teacher].compactMap { $0 }.joined(separator: " · ")
        return HStack(alignment: .center, spacing: Tokens.Space.s3) {
            Text(verbatim: timeRange(session.start, session.end, digits))
                .mbText(theme.type.small).fontWeight(.semibold).foregroundStyle(colors.fg2)
                .frame(width: 96, alignment: .leading)
            VStack(alignment: .leading, spacing: 0) {
                Text(verbatim: session.group).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg).mbLineLimit(1)
                if !places.isEmpty {
                    Text(verbatim: places).mbText(theme.type.small).foregroundStyle(colors.fg2).mbLineLimit(2)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(minHeight: 54)
        .accessibilityElement(children: .combine)
    }
}
