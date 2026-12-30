import Foundation
import Testing
@testable import Manbitna

/// Same cases as Android `home/SchoolNavigationTest.kt` (parity contract).
struct SchoolNavigationTests {
    @Test func officeCanOpenAPupilButNeedsAContactGrantToCall() {
        let office = SchoolAccess(role: "administrator", permissions: [])
        let caller = SchoolAccess(role: "administrator", permissions: ["contact_visibility"])
        #expect(office.allows(.AbsentPupils))
        #expect(office.allows(.PupilAttendance))
        #expect(!office.allows(.CallGuardian))
        #expect(!office.allows(.PeopleAdmin))
        #expect(caller.allows(.CallGuardian))

        let teacherWithContacts = SchoolAccess(role: "teacher", permissions: ["contact_visibility"])
        #expect(!teacherWithContacts.allows(.CallGuardian))
        #expect(!teacherWithContacts.allows(.ReleaseQueue))
    }

    @Test func aTeacherCoverCoordinatorIsVerifiedSeparately() {
        let teacher = SchoolAccess(role: "teacher", permissions: ["cover_announcements"])
        #expect(teacher.allows(.ReportMyAbsence))
        #expect(!teacher.allows(.CoverDesk))
        var coordinator = teacher
        coordinator.verifiedCoverCoordinator = true
        #expect(coordinator.allows(.CoverDesk))
        #expect(coordinator.allows(.OfficeAbsence))
        #expect(!coordinator.allows(.Staff))
        #expect(!coordinator.allows(.Outstanding))
        #expect(teacher.awaitsCoordinator(.CoverDesk))
    }

    @Test func officeCallRestoresAndBackReturnsToTheExactList() {
        let scope = navigationScope(session: "session-a", schoolId: "school-a", membershipId: "membership-a", role: "director")
        let call = SchoolRoute(.CallGuardian, id: "student-a", relatedId: "mark-a")
        let stack = SchoolNavigation(scope: scope)
            .push(SchoolRoute(.AbsentPupils))
            .push(call)
            .push(SchoolRoute(.Account))

        let restored = SchoolNavigation.restore(scope: scope, from: stack.save())
        #expect(restored.current.route.page == .Account)
        #expect(restored.pop().current.route == call)
        #expect(restored.pop().pop().current.route.page == .AbsentPupils)
        #expect(restored.pop().pop().pop().current.route.page == .Home)
    }

    @Test func restoredNavigationIsIsolatedBySessionSchoolMembershipAndRole() {
        let scope = navigationScope(session: "session-a", schoolId: "school-a", membershipId: "membership-a", role: "teacher")
        let saved = SchoolNavigation(scope: scope).push(SchoolRoute(.Register, id: "session-id")).save()
        for other in [
            navigationScope(session: "session-b", schoolId: "school-a", membershipId: "membership-a", role: "teacher"),
            navigationScope(session: "session-a", schoolId: "school-b", membershipId: "membership-a", role: "teacher"),
            navigationScope(session: "session-a", schoolId: "school-a", membershipId: "membership-b", role: "teacher"),
            navigationScope(session: "session-a", schoolId: "school-a", membershipId: "membership-a", role: "guardian"),
        ] {
            #expect(SchoolNavigation.restore(scope: other, from: saved).current.route.page == .Home)
        }
        #expect(!String(decoding: saved, as: UTF8.self).contains("session-a"))
    }

    @Test func familyProfileEntryNeverBecomesAStaffPupilRoute() {
        let guardian = SchoolAccess(role: "guardian", permissions: [])
        let student = SchoolAccess(role: "student", permissions: [])
        #expect(guardian.allows(.ChildProfile))
        #expect(!guardian.allows(.OwnStudentProfile))
        #expect(!guardian.allows(.StudentRecord))
        #expect(!student.allows(.ChildProfile))
        #expect(student.allows(.OwnStudentProfile))
    }

    @Test func aCoverItemCannotRestoreWithoutItsExactArguments() {
        let stack = SchoolNavigation(scope: "scope")
            .push(SchoolRoute(.CoverOptions, id: "session-a", relatedId: "absence-a", date: "2026-12-04"))
        var snapshot = try! JSONSerialization.jsonObject(with: stack.save()) as! [String: Any]
        var entries = snapshot["entries"] as! [[String: Any]]
        var route = entries[1]["route"] as! [String: Any]
        route.removeValue(forKey: "relatedId")
        entries[1]["route"] = route
        snapshot["entries"] = entries
        let damaged = try! JSONSerialization.data(withJSONObject: snapshot)
        #expect(SchoolNavigation.restore(scope: "scope", from: damaged).current.route.page == .Home)
    }

    /// FR-004: the platform operator console is web-only; an operator reaches no school data page.
    @Test func theOperatorRoleReachesNoSchoolDataPage() {
        let op = SchoolAccess(role: "operator", permissions: ["manage_roles", "contact_visibility", "tuition"])
        let reachable = SchoolPage.allCases.filter { op.allows($0) }
        #expect(Set(reachable) == [.Home, .Account, .DemoMailbox])
    }

    /// Same case set as Android's `SchoolPage` (FR-003); `tools/tokens` parity compares the sources.
    @Test func pageCountMatchesAndroid() {
        // 58 + Search, Tuition, TuitionPayer, RecordPayment, Statement, Inventory, TuitionCharge, ReversePayment, Suggestions, Conversations, ConversationDetail (agreed with Android)
        // + School (033, was More in 028 M01), Week (028 M03), Scan (028 M05).
        // + StudentProgress (029 FR-031).
        // + ChildItem (005 FR-033).
        // + ExtraSessionForm, ExtraSessions, ExtraSessionTypes (039 R13).
        // + PresenceRequest, PresenceGroup, PresenceCompose (038).
        // + BehaviourNotes, MyBehaviourNotes (040 behaviour notes).
        // + NotificationCenter (041).
        // + SessionCancellation (038).
        // + Paper (059), Recitation (029 FR-032).
        #expect(SchoolPage.allCases.count == 90)
    }

    /// 028 T015: back from a dated register returns to the screen it came from, after a process restart too.
    @Test func backFromADatedRegisterReturnsToItsOrigin() {
        let origin = SchoolNavigation(scope: "scope").push(SchoolRoute(.Today, date: "2026-12-15"))
        let register = origin.push(SchoolRoute(.Register, id: "session-a"))
        let restored = SchoolNavigation.restore(scope: "scope", from: register.save())
        #expect(restored == register)
        #expect(restored.pop().current == origin.current)
    }

    /// 051 US3 scenario 4: back from a page of «المدرسة», after a change of its tab too, returns to the same «المدرسة»;
    /// a tab of the bar starts again at Home (022 FR-003).
    @Test func backFromAPageOfTheSchoolTabReturnsToIt() {
        let school = SchoolNavigation(scope: "scope").jump(SchoolRoute(.School), overSchool: false)
        #expect(school.isTop(school.current))
        let students = school.jump(SchoolRoute(.Students), overSchool: true)
        let guardians = students.jump(SchoolRoute(.Guardians), overSchool: true)
        #expect(guardians.path.map(\.route.page) == [.School, .Guardians])
        #expect(guardians.isTop(guardians.current), "its tabs still show")
        #expect(guardians.pop().current == school.current, "the same entry, so its scroll position stays")
        let record = guardians.push(SchoolRoute(.GuardianRecord, id: "g-1"))
        #expect(!record.isTop(record.current))
        #expect(SchoolNavigation.restore(scope: "scope", from: record.save()) == record)

        #expect(guardians.jump(SchoolRoute(.Today), overSchool: false).path.map(\.route.page) == [.Today])
        #expect(SchoolNavigation(scope: "scope").jump(SchoolRoute(.Tuition), overSchool: true).path.map(\.route.page) == [.Tuition])
    }
}
