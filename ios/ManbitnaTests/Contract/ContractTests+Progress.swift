import Foundation
import Progress029
import Testing
@testable import Manbitna

/// 029 FR-031 to FR-036: what an assigned teacher records, against the demo school, in the teacher's own demo copy.
extension ContractTests {
    private func progress(_ who: ContractSession) -> StudentProgressService {
        StudentProgressService(client: who.api.progress, membershipId: who.membershipId)
    }

    @Test func teacherRecordsCorrectsPractisesAndVoidsALesson() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let service = progress(teacher)
        let groups = try await teacher.api.scheduling.listGroups(path: .init(membershipId: teacher.membershipId), query: .init()).ok.body.json
        var found: ProgressWire.RecitationSheet?
        for group in groups.items where found == nil {
            let sheet = try await read("getRecitationSheet") { try await service.recitation(group.id, date: nil) }
            if sheet.pupils.contains(where: { !$0.absent }) { found = sheet }
        }
        let sheet = try #require(found)
        let pupil = try #require(sheet.pupils.first { !$0.absent }).studentId
        let opening = try await read("getRepetitionMap") { try await service.repetition(pupil, hizb: 1, period: .month, on: nil) }
        let passage = try #require(opening.units.first?.passage)
        let options = try await read("getPassageOptions") { try await service.passages(pupil, passage: passage) }
        #expect(options.selected?.passage == passage && options.kinds.count == 3 && options.surahs.count == 114)

        // The same id twice records once; with other values it is refused.
        let id = UUID().uuidString.lowercased()
        var lesson = ProgressWire.LessonInput(date: sheet.today, kind: "new", passage: passage, mark: 17, errors: 1, target: 5)
        try await read("recordLesson") { try await service.record(pupil, lessonId: id, lesson) }
        try await read("recordLesson(again)") { try await service.record(pupil, lessonId: id, lesson) }
        lesson.mark = 3
        let reused = await #expect(throws: StudentFailure.self) { try await service.record(pupil, lessonId: id, lesson) }
        #expect(reused?.problem?.status == 409 && reused?.code == "idempotency_key_reused")
        lesson.mark = 25
        let refused = await #expect(throws: StudentFailure.self) { try await service.record(pupil, lessonId: UUID().uuidString.lowercased(), lesson) }
        #expect(refused?.fieldErrors["mark"]?.isEmpty == false)

        let correction = UUID().uuidString.lowercased()
        lesson.mark = 18
        for _ in 1...2 {
            try await read("correctLesson") { try await service.correct(pupil, lessonId: id, id: correction, reason: "contract test", lesson) }
        }
        let practice = UUID().uuidString.lowercased()
        for _ in 1...2 {
            try await read("addPractice") { try await service.practise(pupil, lessonId: id, id: practice, count: 2, date: sheet.today, reason: "") }
        }
        let report = try await read("getProgressReport") { try await service.report(pupil, period: .month, on: nil) }
        #expect(report.canRecord == true)
        let values = try #require(report.lessons.filter { $0.lessonId == id }.first?.values)
        #expect(report.lessons.filter { $0.lessonId == id }.count == 1)
        #expect(values.mark == 18 && values.done == 2 && values.target == 5)
        let map = try await read("getRepetitionMap") { try await service.repetition(pupil, hizb: 1, period: .month, on: nil) }
        #expect(map.canRecord == true && map.units.contains { $0.assignments?.contains { $0.lessonId == id } == true })

        let void = UUID().uuidString.lowercased()
        for _ in 1...2 { try await read("voidLesson") { try await service.void(pupil, lessonId: id, id: void, reason: "contract test") } }
        let after = try await service.report(pupil, period: .month, on: nil)
        #expect(!after.lessons.contains { $0.lessonId == id })
    }

    /// FR-021, FR-022: the office reads, and records nothing.
    @Test func directorCannotRecord() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let groups = try await director.api.scheduling.listGroups(path: .init(membershipId: director.membershipId), query: .init()).ok.body.json
        let group = try #require(groups.items.first)
        let refused = await #expect(throws: StudentFailure.self) { try await progress(director).recitation(group.id, date: nil) }
        #expect(refused?.problem?.status == 403)
    }
}
