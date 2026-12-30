import Foundation
import Testing
@testable import Manbitna

/// Groups where the office works and one record per parent (002 FR-024 to FR-029, 003 FR-010a), against a
/// stand-in school. The same cases as Android `EnrolStudentViewModelTest` and `ExistingGuardianTest`.
@MainActor
struct OneParentTests {
    fileprivate nonisolated static func failure(_ code: String, status: Int, title: String = "", extra: String = "") -> StudentFailure {
        let json = #"{"type":"about:blank","title":"\#(title)","status":\#(status),"code":"\#(code)"\#(extra)}"#
        return StudentFailure(api: .problem(try! JSONDecoder().decode(APIProblem.self, from: Data(json.utf8))))
    }

    fileprivate nonisolated static func shared(_ index: Int) -> StudentFailure {
        var failure = failure("phone_shared", status: 409, title: "الرقم مسجّل")
        failure.needs = ["shared_phone"]
        failure.matches = [decode(#"{"kind":"guardian","basis":"phone","guardian_index":\#(index),"guardian":{"guardian_id":"g-1","person_id":"gp-1","name_ar":"سامية","children_count":1,"identity_verified":true}}"#)]
        return failure
    }

    fileprivate nonisolated static func decode<T: Decodable>(_ json: String) -> T { try! JSONDecoder().decode(T.self, from: Data(json.utf8)) }

    fileprivate nonisolated static func link(_ id: String, name: String = "سامية", payer: Bool = false) -> String {
        #"{"link_id":"l-\#(id)","guardian_id":"\#(id)","person_id":"p-\#(id)","name_ar":"\#(name)","relationship":"mother","priority":1,"starts_on":"2026-12-01","flags":{"can_see_charges":false,"is_payer":\#(payer)}}"#
    }

    fileprivate nonisolated static func pupil(_ id: String = "s-1", status: String = "enrolled", guardians: [String] = []) -> StudentSchemas.StudentDetail {
        decode(#"{"student_id":"\#(id)","person_id":"p-1","school_number":"S1","status":"\#(status)","sex":"male","guardians":[\#(guardians.joined(separator: ","))],"permissions":{"can_edit":true,"can_view_contacts":true,"can_verify":true,"can_call":true}}"#)
    }

    fileprivate nonisolated static func candidate(_ id: String?) -> StudentSchemas.GuardianCandidate {
        let guardian = id.map { #""guardian_id":"\#($0)","# } ?? ""
        return decode(#"{\#(guardian)"person_id":"p-\#(id ?? "x")","name_ar":"سامية","roles":[],"already_guardian":false}"#)
    }

    actor School: EnrolmentService {
        var sent: [StudentSchemas.StudentCreate] = []
        var attached: [StudentSchemas.GuardianAttach] = []
        var pupils: [String: StudentSchemas.StudentDetail] = [:]
        private let refuse: @Sendable (StudentSchemas.StudentCreate) -> StudentFailure?
        private let refuseLink: @Sendable (StudentSchemas.GuardianAttach) -> StudentFailure?
        private let record: StudentSchemas.StudentDetail
        private var loseFirst: Bool

        init(
            record: StudentSchemas.StudentDetail, loseFirst: Bool = false,
            refuse: @escaping @Sendable (StudentSchemas.StudentCreate) -> StudentFailure? = { _ in nil },
            refuseLink: @escaping @Sendable (StudentSchemas.GuardianAttach) -> StudentFailure? = { _ in nil }
        ) {
            self.record = record
            self.loseFirst = loseFirst
            self.refuse = refuse
            self.refuseLink = refuseLink
        }

        func listStudents(
            query: String?, statuses: [StudentSchemas.StudentStatus], attention: StudentSchemas.Attention?, cursor: String?, limit: Int
        ) async throws(StudentFailure) -> StudentSchemas.StudentPage { .init(items: []) }
        func guardianCandidates(query: String) async throws(StudentFailure) -> [StudentSchemas.GuardianCandidate] { [] }
        func createStudent(_ body: StudentSchemas.StudentCreate) async throws(StudentFailure) -> StudentSchemas.StudentDetail {
            sent.append(body)
            if let refusal = refuse(body) { throw refusal }
            pupils[body.submissionId ?? UUID().uuidString] = record
            if loseFirst {
                loseFirst = false
                throw StudentFailure(api: .transport(.timeout))
            }
            return record
        }
        func attachGuardian(_ studentId: String, _ body: StudentSchemas.GuardianAttach) async throws(StudentFailure) -> StudentSchemas.StudentDetail {
            attached.append(body)
            if let refusal = refuseLink(body) { throw refusal }
            return record
        }
        func getStudent(_ studentId: String) async throws(StudentFailure) -> StudentSchemas.StudentDetail { record }
    }

    private func filled(_ model: EnrolStudentModel) {
        model.nameAr = "أمين"
        model.sex = .male
        model.dateOfBirth = "2016-01-01"
    }

    // MARK: Enrolment

    @Test func nothingIsPreselectedAndTheFirstMissingFieldIsShown() async {
        let school = School(record: Self.pupil())
        let model = EnrolStudentModel(service: school, canEnterPhone: true)
        #expect(model.sex == nil && model.group.id == nil)
        #expect(model.guardians == [StudentGuardianDraft()])
        #expect(model.guardians[0].relationship == nil && !model.guardians[0].isPayer)
        model.nameAr = "أمين"
        model.addGuardianSlot()
        model.guardians[1].nameAr = "فاطمة"
        await model.submit()
        #expect(model.refusal == MbRefusal(field: "sex", attempt: 1))
        #expect(model.fieldErrors["guardians.1.relationship"] != nil)
        #expect(model.nameAr == "أمين" && model.guardians[1].nameAr == "فاطمة", "what was typed stays")
        await model.submit()
        #expect(model.refusal.attempt == 2, "the same field is shown again")
        #expect(await school.sent.isEmpty)
    }

    @Test func aRefusalOfTheSchoolIsShownAtTheSectionThePersonFilled() async {
        let refusal = Self.failure("validation_failed", status: 422, extra: #","errors":{"guardians.0.phone":"رقم غير صحيح","photo":"الصورة كبيرة"}"#)
        let model = EnrolStudentModel(service: School(record: Self.pupil(), refuse: { _ in refusal }), canEnterPhone: true)
        filled(model)
        model.addGuardianSlot()
        model.guardians[1] = StudentGuardianDraft(nameAr: "فاطمة", phone: "12", relationship: .mother)
        await model.submit()
        #expect(model.refusal.field == "guardians.1.phone")
        #expect(model.elsewhere == ["الصورة كبيرة"])
    }

    @Test func aFullGroupAsksForTheReasonAtTheGroup() async {
        let full = Self.failure("capacity_exceeded", status: 409, title: "المجموعة ممتلئة", extra: #","can_override":true"#)
        let school = School(record: Self.pupil(), refuse: { $0.capacityOverrideReason == nil ? full : nil })
        let model = EnrolStudentModel(service: school, canEnterPhone: true)
        filled(model)
        model.group = GroupPick(groupId: "g-1")
        await model.submit()
        #expect(model.refusal.field == "capacity_override_reason")
        #expect(model.fieldErrors["capacity_override_reason"] == "المجموعة ممتلئة")
        model.group.reason = "موافقة المدير"
        await model.submit()
        #expect(await school.sent.map(\.groupId) == ["g-1", "g-1"])
        #expect(model.created != nil)
    }

    /// «هي نفس الشخص» links the holder of the number and drops the typed person: no second record.
    @Test func linkingTheHolderOfTheNumberSendsTheirIdAndNoNewGuardian() async throws {
        let conflict = Self.shared(0)
        let school = School(record: Self.pupil(), refuse: { ($0.guardians ?? []).allSatisfy { $0.guardianId != nil } ? nil : conflict })
        let model = EnrolStudentModel(service: school, canEnterPhone: true)
        filled(model)
        model.addGuardianSlot()
        model.guardians[1] = StudentGuardianDraft(nameAr: "ساميه", phone: "0555", relationship: .mother, isPayer: true)
        await model.submit()
        #expect(model.refusal.field == EnrolStudentModel.conflictField)
        let match = try #require(model.pendingConflict?.matches.first)
        await model.linkMatch(match)
        let last = try #require(await school.sent.last)
        let guardian = try #require(last.guardians?.first)
        #expect(last.guardians?.count == 1 && guardian.guardianId == "g-1" && guardian.newGuardian == nil)
        #expect(guardian.link.relationship == .mother && guardian.link.isPayer == true)
        #expect(last.confirmations == nil)
        #expect(model.created != nil)
    }

    /// A failed or repeated enrolment never makes a second pupil: one id for every try, and none after success.
    @Test func everyTryCarriesOneSubmissionIdAndNoneFollowsSuccess() async {
        let school = School(record: Self.pupil(), loseFirst: true)
        let model = EnrolStudentModel(service: school, canEnterPhone: true)
        filled(model)
        await model.submit()
        #expect(model.failure?.unanswered == true && model.created == nil && model.nameAr == "أمين")
        await model.submit()
        await model.submit()
        #expect(await school.sent.count == 2)
        #expect(await school.pupils.count == 1)
        #expect(model.created != nil)
    }

    // MARK: Adding a guardian

    @Test func theAddSheetLinksTheHolderOfTheNumber() async throws {
        let conflict = Self.shared(0)
        let school = School(record: Self.pupil(), refuseLink: { $0.guardianId == nil ? conflict : nil })
        let model = AddGuardianModel(service: school, studentId: "s-1", canEnterPhone: true)
        await model.submit()
        #expect(model.refusal.field == "name_ar")
        model.draft.nameAr = "ساميه"
        model.draft.relationship = .mother
        await model.submit()
        #expect(model.needsSharedPhone)
        await model.link(try #require(model.failure?.matches.first))
        await model.submit()
        let attached = await school.attached
        #expect(attached.count == 2, "nothing is sent after success")
        #expect(attached.last?.guardianId == "g-1" && attached.last?.newGuardian == nil)
    }

    @Test func aLostAnswerIsLookedUpBeforeAddingAgain() async {
        let school = School(record: Self.pupil(guardians: [Self.link("g-7")]), refuseLink: { _ in StudentFailure(api: .transport(.offline)) })
        let model = AddGuardianModel(service: school, studentId: "s-1", canEnterPhone: true)
        model.draft.nameAr = "سامية"
        model.draft.relationship = .mother
        await model.submit()
        #expect(model.failure != nil && model.draft.nameAr == "سامية")
        await model.submit()
        #expect(await school.attached.count == 1)
        #expect(model.added != nil)
    }

    // MARK: Merging

    actor Merging: GuardianMergeService {
        var sent: [StudentSchemas.GuardianMerge] = []
        var into: String?
        let lose: Bool
        let differ: Bool
        init(lose: Bool = false, differ: Bool = false, into: String? = nil) {
            (self.lose, self.differ, self.into) = (lose, differ, into)
        }

        func guardianCandidates(query: String) async throws(StudentFailure) -> [StudentSchemas.GuardianCandidate] {
            [OneParentTests.candidate("g-2"), OneParentTests.candidate("g-1"), OneParentTests.candidate(nil)]
        }
        func reviewMerge(_ guardianId: String, into: String) async throws(StudentFailure) -> StudentSchemas.GuardianMergeReview {
            OneParentTests.decode(#"{"duplicate":{"guardian_id":"g-2","name":"سامية"},"keep":{"guardian_id":"g-1","name":"سامية"},"children":[{"student_id":"s-1","name_ar":"ليلى","relationship":"mother","flags":{"can_see_charges":true,"is_payer":true},"shared":\#(differ),"flags_differ":\#(differ)}],"duplicate_has_account":false,"pending_invitation":false}"#)
        }
        func merge(_ guardianId: String, _ body: StudentSchemas.GuardianMerge) async throws(StudentFailure) -> StudentSchemas.GuardianDetail {
            sent.append(body)
            if into != nil { throw OneParentTests.failure("guardian_merged", status: 409) }
            into = body.intoGuardianId
            if lose { throw StudentFailure(api: .transport(.timeout)) }
            return OneParentTests.guardian("g-1", mergedInto: nil)
        }
        func getGuardian(_ guardianId: String) async throws(StudentFailure) -> StudentSchemas.GuardianDetail {
            OneParentTests.guardian(guardianId, mergedInto: into)
        }
    }

    fileprivate nonisolated static func guardian(_ id: String, mergedInto: String?) -> StudentSchemas.GuardianDetail {
        let merged = mergedInto.map { #","merged_into":{"guardian_id":"\#($0)","name":"سامية"}"# } ?? ""
        return decode(#"{"guardian_id":"\#(id)","person_id":"p","name_ar":"سامية","children_count":0,"identity_verified":false,"children":[]\#(merged)}"#)
    }

    private func reviewed(_ school: Merging) async -> MergeGuardianModel {
        let model = MergeGuardianModel(service: school, duplicateId: "g-2")
        await model.search("سامية")
        #expect(model.candidates.map(\.guardianId) == ["g-1"], "never the copy itself, nor someone who is no guardian")
        await model.choose(model.candidates[0])
        model.reason = "نسخة مكررة"
        return model
    }

    @Test func aMergeIsReviewedThenSentOnce() async {
        let school = Merging(differ: true)
        let model = await reviewed(school)
        #expect(!model.ready, "the flags of a shared child are asked")
        await model.merge()
        #expect(await school.sent.isEmpty)
        model.uniteFlags = true
        model.verified = true
        #expect(!model.ready, "a checked document has a kind")
        model.verified = false
        await model.merge()
        await model.merge()
        #expect(await school.sent.count == 1)
        #expect(await school.sent.first?.uniteFlags == true)
        #expect(model.merged == "g-1")
    }

    @Test func aMergeWhoseAnswerIsLostIsDoneAndNotRepeated() async {
        let school = Merging(lose: true)
        let model = await reviewed(school)
        await model.merge()
        #expect(model.merged == "g-1")
        #expect(await school.sent.count == 1)
    }

    @Test func aCopySomebodyMergedElsewhereIsRefused() async {
        let model = await reviewed(Merging(into: "g-5"))
        await model.merge()
        #expect(model.merged == nil)
        #expect(model.failure?.code == "guardian_merged")
    }

    // MARK: Status, payer, groups, words

    @Test func anApplicantIsApprovedWithoutAReasonIntoAGroup() {
        #expect(StudentStatusSheet.reasonAccepted(from: .applicant, to: .enrolled, ""))
        #expect(!StudentStatusSheet.reasonAccepted(from: .applicant, to: .withdrawn, ""))
        #expect(!StudentStatusSheet.reasonAccepted(from: .withdrawn, to: .enrolled, ""))
        let change = StudentStatusSheet.change(to: .enrolled, on: "2026-12-01", reason: " ", group: GroupPick(groupId: "g-1", reason: "موافقة"))
        #expect(change.reason == nil && change.groupId == "g-1" && change.capacityOverrideReason == "موافقة")
        #expect(StudentStatusSheet.change(to: .withdrawn, on: "2026-12-01", reason: "انتقال", group: GroupPick(groupId: "g-1")).groupId == nil)
    }

    @Test func theOnlyPayerHandsOver() {
        let links: [StudentSchemas.GuardianLinkView] = [Self.decode(Self.link("g-1", payer: true)), Self.decode(Self.link("g-2"))]
        #expect(PayerChoice.after(links[0], links)?.map(\.guardianId) == ["g-2"])
        #expect(PayerChoice.after(links[1], links) == nil)
        #expect(!PayerChoice().said && PayerChoice(nobody: true).said)
    }

    @Test func aGroupChoiceSaysItsPlaces() {
        func group(_ id: String, _ programme: String, _ count: Int) -> Sched.Group {
            .init(id: id, label: "الثالثة أ", programmeName: programme, termLabel: "الفصل الأول", capacity: 14, studentCount: count, archived: false)
        }
        let all = [group("g-1", "العربية", 12), group("g-2", "القرآن", 14)]
        #expect(GroupChoices.label(all[1], among: all, full: "ممتلئة") == "الثالثة أ · القرآن · الفصل الأول · 14/14 · ممتلئة")
        #expect(GroupChoices.label(all[0], among: [all[0]], full: "ممتلئة") == "الثالثة أ · 12/14")
        #expect(GroupChoices.needsReason(all, "g-1", adding: 3) && !GroupChoices.needsReason(all, "g-1", adding: 2))
    }

    /// 002 item 19: a line that begins with an argument is read right to left; numbers alone are left as they are.
    @Test func aLineThatBeginsWithAnArgumentIsRightToLeft() {
        let l10n = L10n(.ar)
        #expect(l10n.t("students-row-guardian", "الأم", "رنا زيتوني").unicodeScalars.first == "\u{200F}")
        #expect(l10n.t("groups-places", 14, "14").unicodeScalars.first != "\u{200F}")
        #expect(L10n(.en).t("students-row-guardian", "Mother", "Rana").hasPrefix("\u{200F}") == false)
    }
}
