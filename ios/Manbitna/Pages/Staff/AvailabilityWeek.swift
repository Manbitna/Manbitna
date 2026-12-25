import Foundation

/// The week of a teacher's free times (048 FR-009–FR-012), in minutes of the day. Port of Android
/// `staff/AvailabilityWeek.kt`.
struct WeekBlock: Equatable, Hashable, Sendable {
    var day: Int
    var start: Int
    var end: Int
}

enum AvailabilityWeek {
    /// Sunday first, as the school week is listed elsewhere.
    static let days = [7, 1, 2, 3, 4, 5, 6]
    static let step = 30
    private static let dayEnd = 24 * 60 - step

    private static func minutes(_ time: String) -> Int {
        let parts = time.split(separator: ":").compactMap { Int($0) }
        return parts.count < 2 ? 0 : parts[0] * 60 + parts[1]
    }

    static func clock(_ minutes: Int) -> String {
        String(format: "%02d:%02d", locale: Locale(identifier: "en_US_POSIX"), minutes / 60, minutes % 60)
    }

    static func blocks(_ windows: [Sched.Window]) -> [WeekBlock] {
        windows.map { WeekBlock(day: $0.weekday, start: minutes($0.startTime), end: minutes($0.endTime)) }
    }

    static func windows(_ blocks: [WeekBlock]) -> [Sched.Window] {
        blocks.map { Sched.Window(weekday: $0.day, startTime: clock($0.start), endTime: clock($0.end)) }
    }

    /// Overlapping or touching times of one day are one, listed in week order.
    static func merge(_ blocks: [WeekBlock]) -> [WeekBlock] {
        var out: [WeekBlock] = []
        for block in blocks.sorted(by: { (days.firstIndex(of: $0.day) ?? 0, $0.start) < (days.firstIndex(of: $1.day) ?? 0, $1.start) }) {
            if let last = out.last, last.day == block.day, block.start <= last.end {
                out[out.count - 1].end = max(last.end, block.end)
            } else {
                out.append(block)
            }
        }
        return out
    }

    /// 07:00 to 20:00, stretched to whole hours when a time falls outside.
    static func range(_ blocks: [WeekBlock]) -> ClosedRange<Int> {
        let from = min(7 * 60, blocks.map { $0.start / 60 * 60 }.min() ?? 7 * 60)
        let to = max(20 * 60, blocks.map { ($0.end + 59) / 60 * 60 }.max() ?? 20 * 60)
        return from...to
    }

    static func snap(_ minutes: Double) -> Int { Int((minutes / Double(step)).rounded()) * step }

    /// The time drawn by pressing at `anchor` and dragging to `at`: an hour until it moves.
    static func drawn(day: Int, anchor: Double, at: Double, range: ClosedRange<Int>) -> WeekBlock {
        let from = Int(anchor / Double(step)) * step
        let to = snap(at)
        let moved = to < from || to > from + step
        let start = moved ? min(from, to) : from
        let end = moved ? max(from, to) : from + 60
        let first = min(max(start, range.lowerBound), range.upperBound - step)
        return WeekBlock(day: day, start: first, end: min(min(max(end, first + step), range.upperBound), dayEnd))
    }

    /// One end of `block` moved to `at`; a time stays at least one step long.
    static func resized(_ block: WeekBlock, startEdge: Bool, at: Double, range: ClosedRange<Int>) -> WeekBlock {
        var next = block
        if startEdge {
            next.start = min(max(snap(at), range.lowerBound), block.end - step)
        } else {
            next.end = min(min(max(snap(at), block.start + step), range.upperBound), dayEnd)
        }
        return next
    }
}
