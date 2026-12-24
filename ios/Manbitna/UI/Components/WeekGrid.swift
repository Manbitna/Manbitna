import SwiftUI

// Port of Android `ui/components/WeekGrid.kt`: the read-only week grid for wide screens (003 plan,
// research R11), and the bidi-isolated time text the week views share.

/// The Fluent key of an ISO weekday, 1 (Monday) to 7 (Sunday): `weekday-1` … `weekday-7`.
func weekdayKey(_ weekday: Int) -> String {
    "weekday-\(min(max(weekday, 1), 7))"
}

/// A time or range ("08:00–09:00") isolated left to right inside right-to-left text, in tabular
/// digits and the school's digit system.
struct BidiTimeText: View {
    let text: String
    var arabicIndic: Bool?
    var color: Color?

    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var schoolDigits

    init(text: String, arabicIndic: Bool? = nil, color: Color? = nil) {
        self.text = text
        self.arabicIndic = arabicIndic
        self.color = color
    }

    private var digits: SchoolDigits {
        arabicIndic.map { SchoolDigits(arabicIndic: $0) } ?? schoolDigits
    }

    var body: some View {
        Text(verbatim: mbLTRIsolate(digits.format(text)))
            .mbText(theme.type.small)
            .monospacedDigit()
            .foregroundStyle(color ?? theme.colors.fg2)
    }
}

struct MbWeekGridBlock: Identifiable, Equatable, Sendable {
    var id: String
    var title: String
    var subtitle = ""
    var timeRange: String
    var flagged = false
}

struct MbWeekGridDay: Identifiable, Equatable, Sendable {
    var weekday: Int
    var label: String
    var blocks: [MbWeekGridBlock]
    var id: Int { weekday }
}

/// Read-only week grid for wide screens (600 points and up). Columns follow the school's week
/// order, the first teaching day at the reading start.
struct MbWeekGrid: View {
    let days: [MbWeekGridDay]
    var arabicIndic: Bool?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(days: [MbWeekGridDay], arabicIndic: Bool? = nil) {
        self.days = days
        self.arabicIndic = arabicIndic
    }

    var body: some View {
        let colors = theme.colors
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(alignment: .top, spacing: Tokens.Space.s2) {
                ForEach(days) { day in
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        Text(verbatim: day.label)
                            .mbText(theme.type.bodyStrong)
                            .foregroundStyle(colors.fg)
                            .accessibilityAddTraits(.isHeader)
                        ForEach(day.blocks) { block in
                            VStack(alignment: .leading, spacing: 2) {
                                Text(verbatim: block.title)
                                    .mbText(theme.type.small)
                                    .foregroundStyle(colors.fg)
                                if !block.subtitle.isEmpty {
                                    Text(verbatim: block.subtitle)
                                        .mbText(theme.type.caption)
                                        .foregroundStyle(colors.fg2)
                                }
                                BidiTimeText(text: block.timeRange, arabicIndic: arabicIndic)
                            }
                            .padding(Tokens.Space.s2)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(colors.bg, in: shape)
                            .overlay(shape.strokeBorder(block.flagged ? colors.late : colors.line, lineWidth: Tokens.Size.hair))
                            .accessibilityElement(children: .combine)
                        }
                    }
                    .padding(Tokens.Space.s2)
                    .frame(width: 148, alignment: .topLeading)
                    .background(colors.surface, in: shape)
                    .overlay(shape.strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
                    .accessibilityElement(children: .contain)
                }
            }
        }
        .accessibilityLabel(l10n.t("timetable-grid-label"))
    }
}
