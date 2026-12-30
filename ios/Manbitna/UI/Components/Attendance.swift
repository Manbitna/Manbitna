import SwiftUI

// Port of Android `ui/components/Attendance.kt` (009 component 14, 012 register row and progress).

enum MbAttendanceMark: String, CaseIterable, Sendable {
    case present
    case absent
    case late
    case excused

    var code: String { rawValue }

    init?(code: String?) {
        guard let code, let mark = MbAttendanceMark(rawValue: code) else { return nil }
        self = mark
    }

    /// One tap sets a mark; tapping the selected mark again clears it back to unmarked (nil).
    static func afterTapping(_ tapped: MbAttendanceMark, current: MbAttendanceMark?) -> MbAttendanceMark? {
        current == tapped ? nil : tapped
    }

    /// The glyph in `Icons.xcassets`: the shape never changes, whatever the school calls the mark.
    var icon: String { Self.icon(for: self) }

    static func icon(for mark: MbAttendanceMark?) -> String {
        switch mark {
        case .present: "check"
        case .absent: "x"
        case .late: "clock"
        case .excused: "circle-minus"
        case nil: "circle-dashed"
        }
    }
}

/// The four mark words and the unmarked one, from the caller so a school that renames its marks
/// (004 FR-013) shows its own words (FR-036: every mark shows its word).
struct MbAttendanceWords: Equatable, Sendable {
    let present: String
    let absent: String
    let late: String
    let excused: String
    let unmarked: String

    func label(of mark: MbAttendanceMark?) -> String {
        switch mark {
        case .present: present
        case .absent: absent
        case .late: late
        case .excused: excused
        case nil: unmarked
        }
    }

    /// The words in the app language.
    static func localized(_ l10n: L10n) -> MbAttendanceWords {
        MbAttendanceWords(
            present: l10n.t("mark-present"), absent: l10n.t("mark-absent"), late: l10n.t("mark-late"),
            excused: l10n.t("mark-excused-short"), unmarked: l10n.t("mark-unmarked")
        )
    }
}

extension MbColors {
    /// The fixed colour of a mark; colours never change with the school's words.
    func markColor(_ mark: MbAttendanceMark?) -> Color {
        switch mark {
        case .present: present
        case .absent: absent
        case .late: late
        case .excused: excused
        case nil: unmarked
        }
    }
}

/// #14 Attendance control · تسجيل الحضور (009), kept for its callers; it draws the 012 register row.
/// Tapping the active segment clears the mark back to unmarked (nil).
struct MbAttendanceControl: View {
    let studentName: String
    let mark: MbAttendanceMark?
    var enabled = true
    var words: MbAttendanceWords?
    let onMark: (MbAttendanceMark?) -> Void

    var body: some View {
        MbRegisterRow(studentName: studentName, mark: mark, enabled: enabled, words: words, onMark: onMark)
    }
}

/// Register row · سطر في السجل (012 FR-029): the pupil's name over four labelled segments, each one
/// tap, each with its fixed colour, icon and word. The selected segment fills with its colour.
struct MbRegisterRow: View {
    let studentName: String
    let mark: MbAttendanceMark?
    var enabled = true
    var words: MbAttendanceWords?
    var showDivider = true
    /// 040 behaviour notes FR-002: the row's «ملاحظة» action and how many notes this lesson already has; absent by default.
    var noteCount: Int?
    var onNote: (() -> Void)?
    /// 044: the mark Spotlight suggests, outlined in its colour until the person taps one (Android `suggested`); it records nothing.
    var suggested: MbAttendanceMark?
    let onMark: (MbAttendanceMark?) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits
    @Environment(\.l10n) private var l10n
    @Environment(\.isEnabled) private var environmentEnabled
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .body) private var target = Tokens.Size.touchTarget

    private var isActive: Bool { enabled && environmentEnabled }

    var body: some View {
        let colors = theme.colors
        let words = words ?? .localized(l10n)
        // At large text the four marks sit two by two, so no word is cut to a few letters (015 FR-034).
        let columns = typeSize >= .xxxLarge ? 2 : 4
        // The note button brings its own room above and below the name.
        VStack(alignment: .leading, spacing: onNote == nil ? Tokens.Space.s2 : 0) {
            HStack(spacing: Tokens.Space.s2) {
                Text(verbatim: studentName)
                    .mbText(theme.type.bodyStrong)
                    .foregroundStyle(isActive ? colors.fg : colors.stone)
                    .lineLimit(3)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if let onNote { noteButton(onNote) } // 040 behaviour notes
            }
            LazyVGrid(
                columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: columns),
                spacing: 6
            ) {
                ForEach(MbAttendanceMark.allCases, id: \.self) { value in
                    segment(value, words: words)
                }
            }
            Rectangle()
                .fill(showDivider ? colors.line : .clear)
                .frame(height: Tokens.Size.hair)
                .padding(.top, Tokens.Space.s1)
                .accessibilityHidden(true)
        }
        .padding(.top, onNote == nil ? Tokens.Space.s3 : Tokens.Space.s1)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(studentName)
        .accessibilityValue(words.label(of: mark))
    }

    /// 040 behaviour notes: a quiet action that never touches the marks.
    static func noteLabel(_ count: Int?, _ l10n: L10n, digits: SchoolDigits = SchoolDigits()) -> String {
        let count = count ?? 0
        return count > 0 ? digits.format(l10n.t("behaviour-note-button-count", count)) : l10n.t("behaviour-note-button")
    }

    private func noteButton(_ action: @escaping () -> Void) -> some View {
        // 040 FR-002: an icon, with the count once this lesson has notes.
        MbIconButton(
            icon: "pencil", label: Self.noteLabel(noteCount, l10n, digits: digits), badgeCount: noteCount.flatMap { $0 > 0 ? $0 : nil },
            enabled: isActive, action: action
        )
            .accessibilityIdentifier("register-note")
    }

    private func segment(_ value: MbAttendanceMark, words: MbAttendanceWords) -> some View {
        let colors = theme.colors
        let selected = mark == value
        let suggests = value == suggested && mark == nil
        let word = words.label(of: value)
        let status = colors.markColor(value)
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        let fill: Color = selected && isActive ? status : selected ? colors.neutrals.sunken : colors.raised
        // `stone` is a boundary colour, too light for words (the receipt of a sent register reads "nearly passes" in the audit).
        let ink: Color = !isActive ? colors.fg2 : selected ? colors.onStatus : colors.fg
        return Button { onMark(MbAttendanceMark.afterTapping(value, current: mark)) } label: {
            HStack(spacing: 4) {
                MbIconImage(name: value.icon, size: 17, color: selected || !isActive ? ink : status)
                // A longer word ("excused absence") wraps at its space rather than shrinking, which the audit reads as clipping.
                Text(verbatim: word)
                    .mbText(theme.type.small)
                    .foregroundStyle(ink)
                    .lineLimit(2)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.horizontal, 2)
            .frame(maxWidth: .infinity, minHeight: target)
            .background(fill, in: shape)
            .overlay(shape.strokeBorder(selected || suggests ? status : colors.neutrals.lineStrong, lineWidth: suggests ? 2 : Tokens.Size.hair))
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .disabled(!isActive)
        .accessibilityLabel(word)
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }
}

/// Counts per mark for a register or a week (012 FR-028).
struct MbMarkCounts: Equatable, Sendable {
    var present = 0
    var absent = 0
    var late = 0
    var excused = 0
    var unmarked = 0

    var marked: Int { present + absent + late + excused }
    var total: Int { marked + unmarked }

    func of(_ mark: MbAttendanceMark?) -> Int {
        switch mark {
        case .present: present
        case .absent: absent
        case .late: late
        case .excused: excused
        case nil: unmarked
        }
    }

    static func of(_ marks: some Sequence<MbAttendanceMark?>) -> MbMarkCounts {
        marks.reduce(into: MbMarkCounts()) { counts, mark in
            switch mark {
            case .present: counts.present += 1
            case .absent: counts.absent += 1
            case .late: counts.late += 1
            case .excused: counts.excused += 1
            case nil: counts.unmarked += 1
            }
        }
    }
}

/// Register progress · تقدّم التسجيل (012 FR-028): marked of total, a bar with one cell per pupil in
/// each mark's colour, and a chip per state in use.
struct MbRegisterProgress: View {
    let counts: MbMarkCounts
    let markedOfTotal: String
    var remaining: String?
    var words: MbAttendanceWords?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let colors = theme.colors
        let words = words ?? .localized(l10n)
        let order: [MbAttendanceMark?] = [.present, .absent, .late, .excused, nil]
        let cells = order.flatMap { mark in Array(repeating: mark, count: counts.of(mark)) }
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            // The counts follow the title, so the first tap does not push the rows down; many counts wrap below it.
            MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                Text(verbatim: markedOfTotal).mbText(theme.type.heading).foregroundStyle(colors.fg)
                if let remaining {
                    Text(verbatim: remaining).mbText(theme.type.small).foregroundStyle(colors.fg2)
                }
                ForEach(MbAttendanceMark.allCases.filter { counts.of($0) > 0 }, id: \.self) { mark in
                    chip(mark, words: words)
                }
            }
            HStack(spacing: cells.count > 30 ? 2 : 4) {
                ForEach(Array(cells.enumerated()), id: \.offset) { _, mark in
                    RoundedRectangle(cornerRadius: 4)
                        .fill(mark == nil ? colors.line : colors.markColor(mark))
                        .frame(height: 8)
                }
            }
            .accessibilityHidden(true)
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, 14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
        .accessibilityElement(children: .combine)
    }

    /// A status chip (shape, colour and word); the shared chip is `MbStatusChip`.
    private func chip(_ mark: MbAttendanceMark, words: MbAttendanceWords) -> some View {
        let colors = theme.colors
        return HStack(spacing: 4) {
            MbIconImage(name: mark.icon, size: 14, color: colors.markColor(mark))
            Text(verbatim: "\(words.label(of: mark)) \(counts.of(mark))")
                .mbText(theme.type.caption).foregroundStyle(colors.fg)
        }
        .padding(.horizontal, 8)
        .frame(minHeight: 24)
        .background(colors.surface, in: Capsule())
    }
}

#Preview("Attendance · RTL · Waha") {
    @Previewable @State var mark: MbAttendanceMark? = .absent
    return VStack(spacing: 8) {
        MbAttendanceControl(studentName: "أمين بن علي", mark: mark) { mark = $0 }
        MbRegisterRow(studentName: "سلمى الهادي", mark: nil, enabled: false) { _ in }
        MbRegisterProgress(
            counts: MbMarkCounts(present: 12, absent: 2, late: 1, excused: 1, unmarked: 4),
            markedOfTotal: "16 من 20", remaining: "4 متبقية"
        )
    }
    .padding()
    .mbTheme(paletteId: nil, styleId: "waha", appearance: .light)
    .environment(\.layoutDirection, .rightToLeft)
}

#Preview("Attendance · RTL · Daftar dark") {
    MbAttendanceControl(studentName: "أمين بن علي", mark: .late) { _ in }
        .padding()
        .background(Color.black)
        .mbTheme(paletteId: nil, styleId: "daftar", appearance: .dark)
        .environment(\.layoutDirection, .rightToLeft)
}
