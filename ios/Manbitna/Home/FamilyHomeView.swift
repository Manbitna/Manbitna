import SwiftUI

/// The guardian's and student's home (P10; 012 US3 FR-023, FR-024; port of Android `home/family/FamilyHomeScreens.kt`):
/// the greeting and child switcher in the band, today's mark with the arrival session, the week strip, the
/// actions, the latest notice and the next school day. "Message the school" opens a private enquiry for the
/// selected child; dialling appears only when the school's own number is known. The school name, the context
/// switcher and the account button are the shell's header, above this view.
struct FamilyHomeView: View {
    let app: AppModel
    /// The role home as saved or loaded: its children name the guardian in the band before the school answers.
    let home: HomeModel
    let open: (SchoolRoute) -> Void

    @State private var model: FamilyHomeModel
    @State private var dialUnavailable = false
    @State private var checkIn: CheckInModel?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.openURL) private var openURL

    init(app: AppModel, home: HomeModel, open: @escaping (SchoolRoute) -> Void) {
        self.app = app
        self.home = home
        self.open = open
        let context = app.context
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
            LazyVStack(alignment: .leading, spacing: Tokens.Space.s3) {
                band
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
                if model.subject != nil {
                    if !model.isGuardian {
                        MbButton(l10n.t("check-in-scan"), size: .wide) {
                            checkIn = CheckInModel(api: LiveCheckInAPI(api: app.api), membershipId: app.context?.membershipId ?? "")
                        }
                        .accessibilityIdentifier("family.check-in")
                        .padding(.horizontal, Tokens.Space.s4)
                    }
                    todayCard
                    actions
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
        .refreshable {
            await home.load()
            await model.reload()
        }
        .task { await home.load() }
        .task { await model.reload() }
        .fullScreenCover(isPresented: Binding(get: { checkIn != nil }, set: { if !$0 { checkIn = nil } })) {
            if let checkIn {
                NavigationStack {
                    CheckInView(model: checkIn) {
                        self.checkIn = nil
                        Task { await model.reload() }
                    }
                }
            }
        }
    }

    // MARK: Band

    private var band: some View {
        let children = model.children.isEmpty ? seedChildren : model.children
        return MbHeaderBand {
            MbBandTitle(text: greeting)
            if let meta = bandMeta(children) { MbBandMeta(text: meta, lineLimit: 10) }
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
            // The selected child's full stored name: it wraps instead of being cut off.
            Text(verbatim: model.subject?.name ?? "")
                .mbText(theme.type.heading).foregroundStyle(colors.fg)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
                .accessibilityIdentifier("family.subject")
            MbHairline()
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
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 104), spacing: Tokens.Space.s2, alignment: .top)], alignment: .center, spacing: Tokens.Space.s2) {
                // Dial only the school's own number, when the school supplied one (015 FR-040).
                if let phone = schoolPhone {
                    actionTile("phone", l10n.t("family-action-call"), id: "family.call") { call(phone) }
                }
                // Straight to a private enquiry for the selected child, not to the inbox list.
                actionTile("message-circle", l10n.t("family-action-message"), id: "family.message") {
                    open(SchoolRoute(.Enquiry, id: model.isGuardian ? model.subject?.id : nil))
                }
                if app.access?.allows(profilePage) == true {
                    actionTile(
                        "user", l10n.t(model.isGuardian ? "android-family-records" : "android-my-school-record"), id: "family.profile"
                    ) { open(SchoolRoute(profilePage)) }
                }
                // 006 FR-012: only a guardian who pays has a statement; the others read charges on the child's page.
                if model.isGuardian, model.children.contains(where: \.isPayer), app.access?.allows(.Statement) == true {
                    actionTile("wallet", l10n.t("tuition-statement-title"), id: "family.statement") { open(SchoolRoute(.Statement)) }
                }
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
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
            HStack {
                Spacer(minLength: 0)
                MbButton(l10n.t("family-notice-open"), variant: .tinted) { open(SchoolRoute(.Inbox, id: notice.id)) }
            }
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
            Text(verbatim: isolate(digits.format("\(session.start)–\(session.end)")))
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
