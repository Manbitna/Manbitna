import Testing
@testable import Manbitna

/// 048 FR-009–FR-012; the same cases as Android `AvailabilityWeekTest`.
struct AvailabilityWeekTests {
    private let day = AvailabilityWeek.range([])

    @Test func touchingAndOverlappingTimesAreOne() {
        let merged = AvailabilityWeek.merge([
            WeekBlock(day: 1, start: 600, end: 660), WeekBlock(day: 7, start: 480, end: 540),
            WeekBlock(day: 1, start: 480, end: 600), WeekBlock(day: 1, start: 720, end: 780),
        ])
        #expect(merged == [
            WeekBlock(day: 7, start: 480, end: 540), WeekBlock(day: 1, start: 480, end: 660),
            WeekBlock(day: 1, start: 720, end: 780),
        ])
    }

    @Test func theRangeStretchesToTimesOutsideIt() {
        #expect(AvailabilityWeek.range([]) == 420...1200)
        #expect(AvailabilityWeek.range([WeekBlock(day: 1, start: 390, end: 1230)]) == 360...1260)
    }

    @Test func drawingGivesAnHourUntilItIsDragged() {
        #expect(AvailabilityWeek.drawn(day: 2, anchor: 495, at: 505, range: day) == WeekBlock(day: 2, start: 480, end: 540))
        #expect(AvailabilityWeek.drawn(day: 2, anchor: 495, at: 660, range: day) == WeekBlock(day: 2, start: 480, end: 660))
        #expect(AvailabilityWeek.drawn(day: 2, anchor: 600, at: 500, range: day) == WeekBlock(day: 2, start: 510, end: 600))
    }

    @Test func aResizedTimeKeepsHalfAnHour() {
        let block = WeekBlock(day: 3, start: 480, end: 600)
        #expect(AvailabilityWeek.resized(block, startEdge: true, at: 900, range: day).start == 570)
        #expect(AvailabilityWeek.resized(block, startEdge: false, at: 100, range: day).end == 510)
        #expect(AvailabilityWeek.clock(510) == "08:30")
    }
}
