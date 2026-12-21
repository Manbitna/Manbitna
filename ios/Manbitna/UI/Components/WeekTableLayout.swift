import Foundation

// Port of Android `ui/components/WeekTableLayout.kt` (013 FR-001..FR-007; 015 FR-033): where each
// lesson of a week table sits. Pure functions, so the layout is tested without drawing anything.

/// A lesson on a week table. Times are minutes after midnight; `dayIndex` is the position of the
/// day in the week the table shows, in the school's week order.
struct MbLesson: Identifiable, Equatable, Sendable {
    var id: String
    var dayIndex: Int
    var startMinute: Int
    var endMinute: Int
    var group: String
    /// The time range as displayed, in the school's digits, for example `08:00–09:00`.
    var timeLabel: String
    var room: String?
    var teacher: String?
    var cancelled = false
    /// A word, never colour alone: cancelled, changed or extra. Nil for an ordinary lesson.
    var statusWord: String?
    /// What changed, for example the usual room; read in the details of the lesson.
    var notes: [String] = []
    /// 039 FR-017: an extra session, drawn in the school's second colour with a plus (its word is `statusWord`).
    var extra = false
    /// Its type, shown as a sub-line.
    var extraType: String?
}

/// A lesson with the lane it occupies among the lessons that overlap it.
struct PlacedLesson: Equatable, Sendable {
    var lesson: MbLesson
    /// 0-based lane, counted from the start edge.
    var lane: Int
    /// How many lanes the overlapping group of lessons needs (at least 1).
    var lanes: Int
    /// Lessons of one overlapping group share a cluster; clusters never overlap in time.
    var cluster: Int
    /// The end the block is drawn to: the lesson's end, or longer when it would be too short to tap.
    var visualEnd: Int
}

/// `08:30` to 510, or nil when the text is not a time.
func minutesOf(_ clock: String) -> Int? {
    let parts = clock.trimmingCharacters(in: .whitespacesAndNewlines).split(separator: ":", omittingEmptySubsequences: false)
    guard parts.count >= 2, let hour = Int(parts[0]), let minute = Int(parts[1]),
          (0...24).contains(hour), (0...59).contains(minute)
    else { return nil }
    return hour * 60 + minute
}

/// Places the lessons of one day side by side. Lessons that overlap, directly or through a chain
/// of others, form a cluster; each takes the first free lane, so two simultaneous classes sit next
/// to each other and both stay readable and tappable. A lesson shorter than `minMinutes` is drawn
/// that long (a 44-point target) and pushes what it now overlaps into the next lane.
func placeLessons(_ lessons: [MbLesson], minMinutes: Int) -> [PlacedLesson] {
    let ordered = lessons.sorted { a, b in
        (a.startMinute, a.endMinute, a.id) < (b.startMinute, b.endMinute, b.id)
    }
    var placed: [PlacedLesson] = []
    var laneEnds: [Int] = []
    var clusterEnd = Int.min
    var cluster = -1
    var clusterStart = 0

    func closeCluster() {
        guard !laneEnds.isEmpty else { return }
        let lanes = laneEnds.count
        for index in clusterStart..<placed.count { placed[index].lanes = lanes }
    }

    for lesson in ordered {
        let visualEnd = max(lesson.endMinute, lesson.startMinute + minMinutes)
        if lesson.startMinute >= clusterEnd {
            closeCluster()
            laneEnds = []
            clusterEnd = Int.min
            cluster += 1
            clusterStart = placed.count
        }
        let lane: Int
        if let free = laneEnds.firstIndex(where: { $0 <= lesson.startMinute }) {
            lane = free
        } else {
            laneEnds.append(0)
            lane = laneEnds.count - 1
        }
        laneEnds[lane] = visualEnd
        clusterEnd = max(clusterEnd, visualEnd)
        placed.append(PlacedLesson(lesson: lesson, lane: lane, lanes: 1, cluster: cluster, visualEnd: visualEnd))
    }
    closeCluster()
    return placed
}

/// The hours the axis covers, from the earliest start to the latest visual end, whole hours.
func axisHours(_ placed: [PlacedLesson]) -> ClosedRange<Int> {
    guard let earliest = placed.map(\.lesson.startMinute).min(),
          let latest = placed.map(\.visualEnd).max()
    else { return 8...9 }
    let first = earliest / 60
    let last = (latest + 59) / 60
    return first...max(last, first + 1)
}

/// The lessons of one cluster, for the "N sessions" cell when the lanes do not fit.
func clusterOf(_ placed: [PlacedLesson], cluster: Int) -> [MbLesson] {
    placed.filter { $0.cluster == cluster }.map(\.lesson)
}

/// The day a one-day view opens on: the one asked for, else today; on a rest day, the next school day of
/// the week (the first one when none follows); else the first day with a lesson, else the first school day
/// (017 FR-040: a student's week no longer opens on an empty Saturday).
func weekTableFirstDay(
    days: [MbWeekTableDay], lessonCounts: [Int: Int], initialDay: Int?
) -> Int {
    guard !days.isEmpty else { return 0 }
    let firstSchoolDay = days.firstIndex { !$0.restDay } ?? 0
    let chosen: Int
    if let initialDay {
        chosen = initialDay
    } else if let today = days.firstIndex(where: \.isToday) {
        chosen = days[today].restDay
            ? days.indices.first { $0 > today && !days[$0].restDay } ?? firstSchoolDay
            : today
    } else {
        chosen = days.indices.first { (lessonCounts[$0] ?? 0) > 0 } ?? firstSchoolDay
    }
    return min(max(chosen, 0), days.count - 1)
}
