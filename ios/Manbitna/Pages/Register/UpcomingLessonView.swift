import SwiftUI

/// M04's upcoming state (028 R3; Android `UpcomingLessonContent`): the dated lesson and its pupils, with nothing
/// to mark or scan, for a day that has no register yet. Without names when the school refuses the roster.
struct UpcomingLessonView: View {
    let context: PageContext
    let sessionId: String

    @State private var lesson: DatedLesson?
    @State private var pupils: [Sched.Ref]?
    @State private var loaded = false

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        VStack(spacing: 0) {
            // The shell hides its bar on the register (028 M04), so this state brings its own back.
            MbTopBar(title: l10n.t("register-title"), onBack: context.back)
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    if let lesson { header(lesson) }
                    SessionCancelEntry(context: context, sessionId: sessionId) // 038 FR-052
                    // 039 FR-025: an extra session's facts, history and edit; nothing for another class.
                    ExtraSessionPanel(context: context, sessionId: sessionId)
                    if lesson?.cancelled != true {
                        MbListCard {
                            Text(verbatim: l10n.t("register-not-open-yet")).mbText(theme.type.body).foregroundStyle(theme.colors.mainText)
                                .frame(maxWidth: .infinity, alignment: .leading).padding(Tokens.Space.s4)
                        }
                    }
                    if let pupils {
                        HStack {
                            Text(verbatim: l10n.t("register-roster-title")).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                                .frame(maxWidth: .infinity, alignment: .leading).accessibilityAddTraits(.isHeader)
                            MbStatusChip(
                                kind: .neutral, label: digits.format(l10n.t("register-pupils-count", pupils.count)), showsIcon: false
                            )
                        }
                        MbListCard {
                            ForEach(pupils) { pupil in
                                let opens = context.app.access?.allows(.StudentRecord) == true
                                MbListRow(
                                    primary: pupil.name, showDivider: pupil.id != pupils.last?.id,
                                    onTap: opens ? { context.open(SchoolRoute(.StudentRecord, id: pupil.id)) } : nil,
                                    leading: { MbIconTile(icon: "user") }, trailing: { if opens { MbChevron() } }
                                )
                            }
                        }
                    } else if !loaded {
                        MbSkeleton(rows: 4)
                    }
                }
                .padding(Tokens.Space.s4)
            }
            // The extra-session panel inside loads too: one pull runs both (028 FR-037).
            .mbRefreshScope()
            .mbLoad { await load() }
        }
        .background(theme.colors.bg)
        .toolbar(.hidden, for: .navigationBar)
    }

    private func header(_ lesson: DatedLesson) -> some View {
        let day = LocalDate(iso: lesson.date).map {
            formatDayDate($0, language: l10n.language.rawValue, monthNames: context.app.context?.school.monthNames, digits: digits)
        }
        let line = [day, AbsenceFormat.clock(lesson.start, lesson.end, digits: digits), lesson.room].compactMap { $0 }
        return VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            HStack {
                Text(verbatim: lesson.group).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading).accessibilityAddTraits(.isHeader)
                MbStatusChip(
                    kind: .neutral, label: l10n.t(lesson.cancelled ? "schedule-chip-cancelled" : "session-upcoming"), showsIcon: false
                )
            }
            Text(verbatim: line.joined(separator: " · ")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            if let teacher = lesson.teacher { Text(verbatim: teacher).mbText(theme.type.small).foregroundStyle(theme.colors.fg2) }
        }
    }

    /// The office reads the school's sessions of the route's date; a teacher their own registers.
    private func load() async {
        defer { loaded = true }
        guard let membershipId = context.app.context?.membershipId else { return }
        var groupId = context.route.relatedId
        var routeDate = context.route.date
        // A staff push (039) names only the session: an extra session's own read gives its date and group.
        if routeDate == nil, let extra = try? await LiveExtraSessionsService(api: context.app.api, membershipId: membershipId).detail(id: sessionId) {
            routeDate = extra.session.date
            groupId = groupId ?? extra.session.group.id
        }
        // Home, «السجلات» and an alert may name only the session: the teacher's own list gives the rest.
        if routeDate == nil, let own = await mine(from: nil, to: nil).first(where: { $0.session.id == sessionId }) {
            routeDate = own.session.sessionDate
        }
        guard let date = routeDate, let next = SchedDates.addingDays(1, to: date) else { return }
        let service = LiveSchedulingService(api: context.app.api, membershipId: membershipId)
        if context.app.access?.office == true,
           let found = (try? await service.sessions(from: date, to: next))?.first(where: { $0.id == sessionId }) {
            groupId = found.groupId
            lesson = DatedLesson(
                id: found.id, groupId: found.groupId, group: found.groupLabel, date: found.date, start: found.startTime,
                end: found.endTime, teacher: found.teacherName, room: found.roomName, cancelled: found.cancelled, extra: found.extra
            )
        } else if let found = await mine(from: date, to: next).first(where: { $0.session.id == sessionId })?.session {
            groupId = found.group.id
            lesson = DatedLesson(
                id: found.id, groupId: found.group.id, group: found.group.label, date: found.sessionDate, start: found.startTime,
                end: found.endTime, cancelled: false
            )
        }
        if let groupId { pupils = (try? await service.roster(groupId: groupId, on: date))?.entries }
    }

    /// The teacher's registers of those days (the school's own range when none are given), or the list saved on this phone.
    private func mine(from: String?, to: String?) async -> [RegisterListing] {
        guard let owner = context.app.offline.scope else { return [] }
        let reader = RegisterReader(api: context.app.api, membershipId: owner.membershipId)
        if let items = try? await reader.mine(from: from, to: to) { return items }
        return await context.app.offline.store.cachedList(owner)
    }
}
