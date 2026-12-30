import SwiftUI

/// The teacher home's next session (012 FR-022, 017 FR-038; the Android design), one card that opens its register.
struct TeacherNextSessionCard: View {
    let session: HomeSession?
    let monthNames: String?
    let onOpen: (() -> Void)?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t("section-next-session"))
            if let session {
                Button { onOpen?() } label: {
                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        Text(verbatim: session.group).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                        if let iso = session.date, let date = LocalDate(iso: iso) {
                            Text(verbatim: formatDayDate(date, language: l10n.language.rawValue, monthNames: monthNames, digits: digits))
                                .mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                        }
                        Text(verbatim: timeRange(session.start, session.end, digits)).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.mainText)
                        if let room = session.room { Text(verbatim: room).mbText(theme.type.small).foregroundStyle(theme.colors.fg2) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(Tokens.Space.s4)
                    .mbCard()
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(onOpen == nil)
                .padding(.horizontal, Tokens.Space.s4)
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(onOpen == nil ? [] : .isButton)
                .accessibilityIdentifier("teacher.next-session")
            } else {
                Text(verbatim: l10n.t("home-timeline-empty")).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                    .padding(.horizontal, Tokens.Space.s4)
            }
        }
    }
}

/// The school week as day buttons, today marked; a button opens the teacher's week.
struct TeacherWeekSelector: View {
    let today: LocalDate
    let weekendDays: [Int]
    let monthNames: String?
    let onOpen: (LocalDate) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        let days = SchoolWeek.days(anchor: today, weekendDays: weekendDays).filter { !weekendDays.contains(SchoolWeek.isoWeekday($0)) }
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t("nav-week"))
            // One row: the days share the width, and scroll when large text makes them wider.
            ViewThatFits(in: .horizontal) {
                HStack(spacing: Tokens.Space.s2) { buttons(days) }
                ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: Tokens.Space.s2) { buttons(days) } }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
    }

    @ViewBuilder private func buttons(_ days: [LocalDate]) -> some View {
        ForEach(days, id: \.self) { day in
            let isToday = day == today
            Button { onOpen(day) } label: {
                VStack(spacing: 2) {
                    Text(verbatim: weekdayName(day, language: l10n.language.rawValue)).mbText(theme.type.small)
                    Text(verbatim: digits.format(day.day)).mbText(theme.type.bodyStrong)
                }
                .foregroundStyle(isToday ? theme.colors.onMain : theme.colors.fg)
                .lineLimit(1)
                .frame(minWidth: 44, maxWidth: .infinity, minHeight: 56)
                .padding(.horizontal, Tokens.Space.s1)
                .background(isToday ? theme.colors.main : theme.colors.raised, in: RoundedRectangle(cornerRadius: 12))
                .overlay(RoundedRectangle(cornerRadius: 12).stroke(theme.colors.line))
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Text(verbatim: "\(weekdayName(day, language: l10n.language.rawValue)) \(day.day)"))
            .accessibilityAddTraits(isToday ? .isSelected : [])
        }
    }
}

/// The registers the teacher can write now (004 FR-028), with where their marks stand on this phone. Read again when a
/// register left this phone, also from the background, so a delivered one goes away while Home is on screen.
struct TeacherRegistersDue: View {
    let app: AppModel
    let open: (SchoolRoute) -> Void
    /// Changes when the home is pulled.
    let pulls: Int

    @State private var model: RegisterModel?
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    /// Android `HOME_LIST_LIMIT`.
    private static let limit = 5

    init(app: AppModel, pulls: Int, open: @escaping (SchoolRoute) -> Void) {
        self.app = app
        self.pulls = pulls
        self.open = open
        _model = State(initialValue: RegisterModel.make(app: app))
    }

    var body: some View {
        let due = model?.myRegisters.inView("todo") ?? []
        let today = schoolNow(app).prefix(10)
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            if !due.isEmpty {
                MbSectionHeader(
                    text: l10n.t("section-registers-due"), count: digits.format(due.count),
                    actionLabel: due.count > Self.limit ? l10n.t("nav-registers") : nil, onAction: { open(SchoolRoute(.Registers)) }
                )
                ForEach(due.prefix(Self.limit), id: \.session.id) { item in
                    RegisterDueCard(
                        item: item, state: model?.localStates[item.session.id],
                        dateLabel: item.session.sessionDate == today ? nil : LocalDate(iso: item.session.sessionDate).map {
                            formatDayDate($0, language: l10n.language.rawValue, monthNames: app.context?.school.monthNames, digits: digits)
                        }
                    ) { open(SchoolRoute(.Register, id: item.session.id)) }
                    .padding(.horizontal, Tokens.Space.s4)
                }
            }
        }
        .mbLoad(id: "\(pulls)-\(app.offline.contentRevision)-\(app.offline.deliveredRevision)", owner: model, name: "registers-due", refreshable: false) {
            await model?.loadMine(now: schoolNow(app)) ?? true
        }
        .task(id: app.offline.stateRevision) { await model?.refreshStates() }
    }
}

/// The teacher's unread announcements, latest first (012 FR-022); hidden when there is none.
struct TeacherAnnouncements: View {
    let app: AppModel
    let open: (SchoolRoute) -> Void

    /// Changes when the home is pulled.
    let pulls: Int

    @State private var unread: [FamilyHomeNotice] = []
    @Environment(\.l10n) private var l10n
    @WrittenDates private var dates

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !unread.isEmpty {
                MbSectionHeader(
                    text: l10n.t("section-notices"), actionLabel: l10n.t("home-open-inbox"), onAction: { open(SchoolRoute(.Inbox)) }
                )
                ForEach(unread, id: \.id) { notice in
                    MbListRow(
                        primary: notice.title ?? notice.summary, secondary: notice.published.map(dates.moment),
                        showDivider: notice.id != unread.last?.id,
                        onTap: { open(SchoolRoute(.Inbox, id: notice.id)) },
                        trailing: { MbChevron() }
                    )
                    .accessibilityIdentifier("teacher.announcement")
                }
            }
        }
        .mbLoad(id: pulls, refreshable: false) {
            guard let membershipId = app.context?.membershipId else { return true }
            // Optional on Home: a failed read leaves what was there.
            guard let read = try? await LiveFamilyNoticeReader(api: app.api, membershipId: membershipId).unread(limit: 5) else { return false }
            unread = read
            return true
        }
    }
}
