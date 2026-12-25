import Foundation
import Students002
import Testing

/// 002 FR-011: a pupil record with a current group decodes. The list and the record share the `groups` key
/// with different item types.
struct StudentDetailDecodingTests {
    @Test func aPupilWithAGroupDecodes() throws {
        let json = """
        {"student_id":"a","person_id":"b","school_number":"D26-001","status":"enrolled",
         "guardians":[],"permissions":{"can_edit":true,"can_view_contacts":true,"can_verify":true,"can_call":true},
         "groups":[{"group_label":"الأولى أ"}]}
        """
        let detail = try JSONDecoder().decode(Components.Schemas.StudentDetail.self, from: Data(json.utf8))
        #expect(detail.value2.groups?.first?.groupLabel == "الأولى أ")
    }
}
