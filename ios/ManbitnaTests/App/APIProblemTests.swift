import Foundation
import Testing
@testable import Manbitna

struct APIProblemTests {
    private func decode(_ json: String) throws -> APIProblem {
        try JSONDecoder().decode(APIProblem.self, from: Data(json.utf8))
    }

    @Test func decodesConfirmationExtrasOf002() throws {
        let problem = try decode("""
        {"type":"about:blank","title":"Possible duplicate","status":409,"code":"possible_duplicate",
         "needs":["distinct_from","shared_phone"],
         "matches":[{"kind":"student","basis":"name_dob","student":{"student_id":"s1","person_id":"p1",
           "school_number":"001","status":"enrolled","adult_learner":false,"date_of_birth":"2014-01-02"}}]}
        """)
        #expect(problem.needs == ["distinct_from", "shared_phone"])
        #expect(problem.matches?.count == 1)
        #expect(problem.matches?.first?.student?.studentId == "s1")
        #expect(problem.matches?.first?.basis == "name_dob")
        let failure = StudentFailure(APIError.problem(problem))
        #expect(failure.needs == ["distinct_from", "shared_phone"])
        #expect(failure.matches.count == 1)
    }

    @Test func decodesClashesAndCanOverrideOf003() throws {
        let clash = try decode("""
        {"type":"about:blank","title":"Booked","status":409,"code":"slot_clash",
         "clashes":[{"resource":"room","resource_name":"Room 2","group_label":"Group A","weekday":1,
           "date":null,"start_time":"08:00","end_time":"09:00"},
           {"resource":"teacher","weekday":1,"start_time":"08:30","end_time":"09:30","code":"teacher_inactive"}]}
        """)
        #expect(clash.clashes?.count == 2)
        #expect(clash.clashes?.first == ProblemClash(
            resource: "room", resourceName: "Room 2", groupLabel: "Group A", startTime: "08:00", endTime: "09:00", code: nil
        ))
        #expect(clash.clashes?.last?.code == "teacher_inactive")
        #expect(clash.canOverride == nil)

        let capacity = try decode(#"{"title":"Full","status":409,"code":"capacity_exceeded","can_override":true}"#)
        #expect(capacity.canOverride == true)
    }

    @Test func aBrokenExtraKeepsTheProblemCode() throws {
        let problem = try decode(#"{"title":"x","status":409,"code":"slot_clash","clashes":"nope","needs":3,"can_override":"yes"}"#)
        #expect(problem.code == "slot_clash")
        #expect(problem.clashes == nil && problem.needs == nil && problem.canOverride == nil)
    }
}
