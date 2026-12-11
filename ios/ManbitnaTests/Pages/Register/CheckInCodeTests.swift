import Foundation
import Testing
@testable import Manbitna

struct CheckInCodeTests {
    private struct Vectors: Decodable {
        struct Phone: Decodable { let unix_seconds: Int; let code: String }
        let session: UUID
        let teacher: UUID
        let phone_key_b64: String
        let phone: [Phone]
    }

    private func vectors() throws -> Vectors {
        // ios/ManbitnaTests/Pages/Register/<this file>: five levels up is the repository.
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        url.append(path: "crates/domain/tests/fixtures/check_in_vectors.json")
        return try JSONDecoder().decode(Vectors.self, from: Data(contentsOf: url))
    }

    @Test func theCodesMatchTheServersVectors() throws {
        let v = try vectors()
        let key = try #require(Data(base64Encoded: v.phone_key_b64))
        for p in v.phone {
            #expect(CheckInCode.phone(key: key, session: v.session, teacher: v.teacher, unixSeconds: p.unix_seconds) == p.code)
        }
    }

    @Test func theQrIsDrawn() throws {
        let image = try #require(CheckInCode.image(try vectors().phone[0].code))
        #expect(image.width == image.height && image.width >= 21)
    }

    @Test func theCodeShowsOnlyInsideTheScanWindow() throws {
        let key = RegisterCheckIn(
            phoneKey: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=", teacherMembershipId: "00000000-0000-7000-8000-000000000002",
            windowOpensAt: "2026-12-10T07:45:00Z", windowClosesAt: "2026-12-10T09:00:00Z", serverTime: "2026-12-10T07:00:00Z"
        )
        func code(_ time: String) -> String? {
            WireTime.date(time).flatMap { CheckInCode.at(key, session: "00000000-0000-7000-8000-000000000001", serverNow: $0) }
        }
        #expect(code("2026-12-10T07:44:59Z") == nil)
        #expect(code("2026-12-10T07:45:00Z") != nil)
        #expect(code("2026-12-10T09:00:00Z") == nil)
    }

    @Test func aPupilStoredBeforeSelfCheckInStillDecodes() throws {
        let stored = Data(#"{"student_id":"p-1","name":"أمين","mark":"present"}"#.utf8)
        #expect(try JSONDecoder().decode(RosterPupil.self, from: stored).source == nil)
    }
}
