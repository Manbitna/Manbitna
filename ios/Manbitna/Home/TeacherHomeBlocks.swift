import SwiftUI

/// The teacher home's lead (012 FR-022, 017 FR-038; the Android design): the next session as one card that opens its
/// register, then the school week as day buttons that open the week's table. Registers due follow as rows.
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
                        Text(verbatim: isolate(digits.format("\(session.start)–\(session.end)"))).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.mainText)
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
