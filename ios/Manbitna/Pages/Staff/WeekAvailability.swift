import SwiftUI
import UIKit

/// A teacher's free times as a week (048 FR-009–FR-013). Press and hold on empty hours, then drag, to draw one;
/// drag a selected time's handles to resize it. The same changes without dragging: add, the selected time's
/// fields, copy and delete. `onChange` gets the whole week; nothing is sent from here. Port of Android
/// `staff/WeekAvailability.kt`.
struct MbWeekAvailability: View {
    let windows: [Sched.Window]
    let editable: Bool
    let format: PageFormat
    let onChange: ([Sched.Window]) -> Void

    @State private var selection: WeekBlock?
    // The time under the finger, and the saved one it replaces (nil when it is new).
    @State private var preview: WeekBlock?
    @State private var original: WeekBlock?
    /// Where the press that draws started, in minutes; nil when it started on a time.
    @State private var anchor: Double?
    @State private var handleStart: Double = 0
    @State private var sheet: Sheet?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private enum Sheet { case add, edit, copy }

    private static let hour: CGFloat = 34
    private static let gutter: CGFloat = 44
    private static var pointsPerMinute: CGFloat { hour / 60 }

    private var blocks: [WeekBlock] { AvailabilityWeek.blocks(windows) }
    private var selected: WeekBlock? { selection.flatMap { blocks.contains($0) ? $0 : nil } }
    /// While dragging, the range stays as it was: the grid must not move under the finger.
    private var range: ClosedRange<Int> { AvailabilityWeek.range(blocks) }
    private var shown: [WeekBlock] {
        guard let preview else { return blocks }
        guard let original else { return blocks + [preview] }
        return blocks.map { $0 == original ? preview : $0 }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            if editable { MbFieldMessage(text: l10n.t("staff-availability-hold")) }
            VStack(spacing: 0) {
                HStack(spacing: 0) {
                    Color.clear.frame(width: Self.gutter, height: 1)
                    ForEach(AvailabilityWeek.days, id: \.self) { day in
                        Text(verbatim: narrowName(day)).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                            .lineLimit(1).frame(maxWidth: .infinity)
                    }
                }
                .accessibilityHidden(true)
                .padding(.vertical, Tokens.Space.s2)
                HStack(alignment: .top, spacing: 0) {
                    VStack(spacing: 0) {
                        ForEach(Array(stride(from: range.lowerBound, to: range.upperBound, by: 60)), id: \.self) { minute in
                            Text(verbatim: digits.format(AvailabilityWeek.clock(minute)))
                                .mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
                                .frame(width: Self.gutter, height: Self.hour, alignment: .top)
                        }
                    }
                    .accessibilityHidden(true)
                    ForEach(AvailabilityWeek.days, id: \.self) { day in column(day) }
                }
                .dynamicTypeSize(...DynamicTypeSize.large)
                .padding(.bottom, Tokens.Space.s2)
                if editable, let selected { selectedBar(selected) }
            }
            .background(theme.colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.card))
            .overlay(RoundedRectangle(cornerRadius: theme.radius.card).stroke(theme.colors.line, lineWidth: 1))
            if !editable && blocks.isEmpty { SchedBody(text: l10n.t("staff-availability-none")) }
            if editable {
                MbButton(l10n.t("staff-availability-add"), variant: .secondary, icon: "plus", size: .wide) { sheet = .add }
                    .accessibilityIdentifier("week.add")
            }
        }
        .mbBottomSheet(isPresented: presented(.add), title: l10n.t("staff-availability-add")) {
            WindowSheet(block: nil, format: format) { next in
                save(blocks + [next], keep: next)
                sheet = nil
            }
        }
        .mbBottomSheet(isPresented: presented(.edit), title: l10n.t("staff-availability-edit")) {
            if let block = selected {
                WindowSheet(block: block, format: format) { next in
                    save(blocks.filter { $0 != block } + [next], keep: next)
                    sheet = nil
                }
            }
        }
        .mbBottomSheet(isPresented: presented(.copy), title: l10n.t("staff-availability-copy")) {
            if let block = selected {
                VStack(spacing: 0) {
                    ForEach(AvailabilityWeek.days.filter { $0 != block.day }, id: \.self) { day in
                        MbListRow(primary: format.weekday(day), onTap: {
                            var copy = block
                            copy.day = day
                            save(blocks + [copy], keep: block)
                            sheet = nil
                        })
                    }
                }
            }
        }
    }

    private func presented(_ which: Sheet) -> Binding<Bool> {
        Binding(get: { sheet == which }, set: { if !$0 && sheet == which { sheet = nil } })
    }

    private func narrowName(_ day: Int) -> String {
        var calendar = Calendar(identifier: .gregorian)
        calendar.locale = Locale(identifier: l10n.language.rawValue)
        // ISO 7 is Sunday, the first of the calendar's symbols.
        return calendar.veryShortStandaloneWeekdaySymbols[day % 7]
    }

    private func time(_ block: WeekBlock) -> String {
        "\(AvailabilityWeek.clock(block.start))–\(AvailabilityWeek.clock(block.end))"
    }

    private func offset(_ minute: Int) -> CGFloat { CGFloat(minute - range.lowerBound) * Self.pointsPerMinute }

    private func minute(_ y: CGFloat) -> Double { Double(range.lowerBound) + Double(y / Self.pointsPerMinute) }

    private func block(on day: Int, at minute: Double) -> WeekBlock? {
        blocks.first { $0.day == day && minute >= Double($0.start) && minute <= Double($0.end) }
    }

    private func save(_ next: [WeekBlock], keep: WeekBlock?) {
        let merged = AvailabilityWeek.merge(next)
        selection = keep.flatMap { kept in
            merged.first { $0.day == kept.day && $0.start <= kept.start && $0.end >= kept.end }
        }
        onChange(AvailabilityWeek.windows(merged))
    }

    private func finish(cancelled: Bool) {
        if let drawn = preview, !cancelled { save(blocks.filter { $0 != original } + [drawn], keep: drawn) }
        preview = nil
        original = nil
        anchor = nil
    }

    private func column(_ day: Int) -> some View {
        let height = offset(range.upperBound)
        // The one being resized, else the selected one.
        let handled = (original != nil ? preview : selected).flatMap { $0.day == day ? $0 : nil }
        return ZStack(alignment: .top) {
            VStack(spacing: 0) {
                ForEach(Array(stride(from: range.lowerBound, to: range.upperBound, by: 60)), id: \.self) { _ in
                    Color.clear.frame(height: Self.hour).overlay(alignment: .top) { theme.colors.line.frame(height: 1) }
                }
            }
            .overlay(alignment: .leading) { theme.colors.line.frame(width: 1) }
            .accessibilityHidden(true)
            if editable {
                TouchArea(
                    minimumPress: 0.35, holdsScroll: false,
                    onTap: { y in selection = block(on: day, at: minute(y)) },
                    onBegan: { y, _ in
                        let at = minute(y)
                        // A held finger on a time belongs to that time, not to a new one.
                        guard block(on: day, at: at) == nil else { return }
                        anchor = at
                        original = nil
                        preview = AvailabilityWeek.drawn(day: day, anchor: at, at: at, range: range)
                        selection = nil
                    },
                    onMoved: { y, _ in
                        if let anchor { preview = AvailabilityWeek.drawn(day: day, anchor: anchor, at: minute(y), range: range) }
                    },
                    onEnded: finish
                )
                .accessibilityHidden(true)
            }
            ForEach(Array(shown.filter { $0.day == day }.enumerated()), id: \.offset) { _, item in
                let marked = item == selected || item == preview
                RoundedRectangle(cornerRadius: 6)
                    .fill(marked ? theme.colors.main : theme.colors.mainTint)
                    .overlay(RoundedRectangle(cornerRadius: 6).stroke(theme.colors.main, lineWidth: 1))
                    .frame(height: offset(item.end) - offset(item.start))
                    .padding(.horizontal, 1.5)
                    .offset(y: offset(item.start))
                    .allowsHitTesting(false)
                    .accessibilityElement()
                    .accessibilityLabel("\(format.weekday(day)) \(digits.format(time(item)))")
                    .accessibilityAddTraits(editable ? (marked ? [.isButton, .isSelected] : .isButton) : [])
                    .accessibilityAction { if editable { selection = item } }
            }
            if editable, let handled {
                ForEach([true, false], id: \.self) { startEdge in
                    handle(handled, startEdge: startEdge)
                }
            }
        }
        .frame(maxWidth: .infinity)
        .frame(height: height, alignment: .top)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("week-day-\(day)")
    }

    private func handle(_ handled: WeekBlock, startEdge: Bool) -> some View {
        ZStack {
            RoundedRectangle(cornerRadius: 5).fill(theme.colors.raised)
                .overlay(RoundedRectangle(cornerRadius: 5).stroke(theme.colors.main, lineWidth: 2))
                .frame(width: 22, height: 10)
                .allowsHitTesting(false)
            TouchArea(
                minimumPress: 0, holdsScroll: true,
                onBegan: { _, windowY in
                    original = handled
                    preview = handled
                    handleStart = Double(windowY)
                },
                onMoved: { _, windowY in
                    guard let original else { return }
                    let edge = Double(startEdge ? original.start : original.end)
                    let at = edge + (Double(windowY) - handleStart) / Double(Self.pointsPerMinute)
                    preview = AvailabilityWeek.resized(original, startEdge: startEdge, at: at, range: range)
                },
                onEnded: finish
            )
        }
        .frame(height: 24)
        .offset(y: offset(startEdge ? handled.start : handled.end) - 12)
        .accessibilityElement()
        .accessibilityHidden(true)
        .accessibilityIdentifier(startEdge ? "week-handle-start" : "week-handle-end")
    }

    private func selectedBar(_ block: WeekBlock) -> some View {
        HStack(spacing: Tokens.Space.s2) {
            Button { sheet = .edit } label: {
                HStack(spacing: Tokens.Space.s2) {
                    Text(verbatim: format.weekday(block.day)).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    BidiTimeText(text: time(block))
                }
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            MbIconButton(icon: "pencil", label: l10n.t("staff-availability-edit")) { sheet = .edit }
            MbIconButton(icon: "copy", label: l10n.t("staff-availability-copy")) { sheet = .copy }
            MbIconButton(icon: "trash-2", label: l10n.t("staff-availability-delete")) {
                save(blocks.filter { $0 != block }, keep: nil)
            }
        }
        .padding(.horizontal, Tokens.Space.s3)
        .padding(.vertical, Tokens.Space.s1)
    }
}

/// Day and times typed: how a time is added or changed without dragging (FR-011).
private struct WindowSheet: View {
    let block: WeekBlock?
    let format: PageFormat
    let onSave: (WeekBlock) -> Void

    @State private var day: String
    @State private var from: String
    @State private var to: String
    @Environment(\.l10n) private var l10n

    init(block: WeekBlock?, format: PageFormat, onSave: @escaping (WeekBlock) -> Void) {
        self.block = block
        self.format = format
        self.onSave = onSave
        _day = State(initialValue: String(block?.day ?? AvailabilityWeek.days[0]))
        _from = State(initialValue: block.map { AvailabilityWeek.clock($0.start) } ?? "08:00")
        _to = State(initialValue: block.map { AvailabilityWeek.clock($0.end) } ?? "12:00")
    }

    private var typed: WeekBlock? {
        let time = /([01]\d|2[0-3]):[0-5]\d/
        guard from.wholeMatch(of: time) != nil, to.wholeMatch(of: time) != nil, from < to, let day = Int(day) else { return nil }
        return AvailabilityWeek.blocks([Sched.Window(weekday: day, startTime: from, endTime: to)]).first
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbSelect(
                label: l10n.t("staff-availability-day"),
                options: AvailabilityWeek.days.map { MbOption(id: String($0), label: format.weekday($0)) }, selectedId: day
            ) { day = $0 }
            HStack(alignment: .top, spacing: Tokens.Space.s2) {
                MbTextField(label: l10n.t("staff-availability-from"), text: $from, kind: .time)
                MbTextField(label: l10n.t("staff-availability-to"), text: $to, kind: .time)
            }
            MbButton(l10n.t("action-save"), size: .wide, enabled: typed != nil) { if let typed { onSave(typed) } }
        }
        .padding(Tokens.Space.s4)
    }
}

/// A tap, and a press that then drags, inside a scroll view. SwiftUI's gestures either stop the page from
/// scrolling or lose the drag to it; UIKit's long press does neither: it fails when the finger moves early.
private struct TouchArea: UIViewRepresentable {
    let minimumPress: TimeInterval
    /// The press starts at once and the page must wait for it, as a handle does.
    let holdsScroll: Bool
    var onTap: ((CGFloat) -> Void)?
    /// The finger's height in this view, and in the window (for a view that moves with the finger).
    let onBegan: (CGFloat, CGFloat) -> Void
    let onMoved: (CGFloat, CGFloat) -> Void
    let onEnded: (Bool) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> UIView {
        let view = UIView()
        let press = UILongPressGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.press))
        press.minimumPressDuration = minimumPress
        press.delegate = context.coordinator
        view.addGestureRecognizer(press)
        if onTap != nil {
            view.addGestureRecognizer(UITapGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.tap)))
        }
        return view
    }

    func updateUIView(_ view: UIView, context: Context) { context.coordinator.area = self }

    final class Coordinator: NSObject, UIGestureRecognizerDelegate {
        var area: TouchArea
        init(_ area: TouchArea) { self.area = area }

        @objc func tap(_ recognizer: UITapGestureRecognizer) {
            area.onTap?(recognizer.location(in: recognizer.view).y)
        }

        @objc func press(_ recognizer: UILongPressGestureRecognizer) {
            let y = recognizer.location(in: recognizer.view).y
            let windowY = recognizer.location(in: nil).y
            switch recognizer.state {
            case .began: area.onBegan(y, windowY)
            case .changed: area.onMoved(y, windowY)
            case .ended: area.onEnded(false)
            case .cancelled, .failed: area.onEnded(true)
            default: break
            }
        }

        func gestureRecognizer(
            _ recognizer: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer
        ) -> Bool {
            area.holdsScroll && other.view is UIScrollView
        }
    }
}
