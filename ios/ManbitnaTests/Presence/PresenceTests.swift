import Foundation
import Testing
@testable import Manbitna

/// 038 guardian presence request on the iPhone: the wire, the answers, compose, routing and the office cards.
@MainActor @Suite struct PresenceTests {
    static let detailJSON = """
    {"id":"r1","viewer":"guardian","studentId":"s1","studentName":"آدم خليفي","title":"طلب حضور عاجل","urgency":"urgent",
     "reason":"medicalEmergency","reasonLabel":"حالة صحية طارئة","note":null,"waitingPlace":"مكتب الإدارة","subject":null,
     "message":null,"slots":[],"slotPolicy":null,"replyBy":null,"state":"open","stateLabel":"جارٍ","sentAt":"2026-12-20T10:05:00Z",
     "sentBy":"نبيلة حداد","groupId":null,"escalated":false,
     "myAnswer":{"kind":"coming","label":"قادمة · خلال 30 د","etaMin":30,"at":"2026-12-20T10:07:00Z"},
     "labels":{"coming":"أنا قادمة","someoneElse":"سيأتي شخص آخر","callMe":"اتصلوا بي","waiting":"ينتظر ردّكِ"},
     "coGuardians":[{"name":"زكرياء","relationship":"الأب","answer":null}],"schoolPhone":"+213550000000","canAnswer":true,
     "recipients":null,"counts":null,"canCall":null,"handover":null,"cancelReason":null,"history":null}
    """

    static func detail(_ json: String = detailJSON) throws -> PresenceWire.PresenceRequestDetail {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return try decoder.decode(PresenceWire.PresenceRequestDetail.self, from: Data(json.utf8))
    }

    final class FakeService: PresenceService, @unchecked Sendable {
        var detailResult: Result<PresenceWire.PresenceRequestDetail, APIError>
        var answers: [PresenceWire.AnswerInput] = []
        var sent: [PresenceWire.PresenceRequestInput] = []
        var preview = PresenceWire.RecipientPreviewPage(studentName: "آدم", guardians: [
            .init(guardianId: "g1", name: "زينب", relationship: "الأم", selected: true, receivesAttendance: true, numberVerified: true, appActive: false),
            .init(guardianId: "g2", name: "زكرياء", relationship: "الأب", selected: false, receivesAttendance: false, numberVerified: false, appActive: true),
        ], escalationMinutes: 10)

        init(_ detail: Result<PresenceWire.PresenceRequestDetail, APIError>) { detailResult = detail }

        /// Detail reads that fail before one works.
        var failingReads = 0
        func detail(_ requestId: String) async throws(APIError) -> PresenceWire.PresenceRequestDetail {
            if failingReads > 0 {
                failingReads -= 1
                throw .problem(APIProblem(status: 503, code: "unavailable", title: ""))
            }
            return try detailResult.get()
        }
        func answer(_ requestId: String, _ input: PresenceWire.AnswerInput) async throws(APIError) -> PresenceWire.PresenceRequestDetail {
            answers.append(input)
            return try detailResult.get()
        }
        func recipients(studentId: String, urgency: PresenceWire.Urgency) async throws(APIError) -> PresenceWire.RecipientPreviewPage { preview }
        func send(studentId: String, _ input: PresenceWire.PresenceRequestInput) async throws(APIError) -> PresenceWire.PresenceRequestDetail {
            sent.append(input)
            return try detailResult.get()
        }
        var reminder = PresenceReminder(reminded: 2, unreachable: 0)
        func remind(_ requestId: String) async throws(APIError) -> PresenceReminder { reminder }
        func handOver(_ requestId: String, _ input: PresenceWire.HandoverInput) async throws(APIError) -> PresenceWire.PresenceRequestDetail { try detailResult.get() }
        func cancel(_ requestId: String, reason: String) async throws(APIError) -> PresenceWire.PresenceRequestDetail { try detailResult.get() }
        func close(_ requestId: String) async throws(APIError) -> PresenceWire.PresenceRequestDetail { try detailResult.get() }
        func group(_ groupId: String) async throws(APIError) -> PresenceWire.GroupTracking { throw .transport(.offline) }
        func startCall(requestId: String, studentId: String, guardianId: String, clientId: String) async throws(APIError) -> (attemptId: String, tel: String?) {
            ("a1", "tel:+213550000000")
        }
        func recordCallOutcome(attemptId: String, outcome: String) async throws(APIError) {}
    }

    // MARK: Wire

    @Test func theGuardianDetailDecodesWithItsAnswerLabelsAndCoGuardians() throws {
        let d = try Self.detail()
        #expect(d.viewer == .guardian && d.isUrgent && d.isOpen && d.answerable)
        #expect(d.reason == .medicalEmergency && d.myAnswer?.label == "قادمة · خلال 30 د")
        #expect(d.labels?.waiting == "ينتظر ردّكِ" && d.coGuardians?.first?.answer == nil)
    }

    @Test func aClosedRequestCannotBeAnswered() throws {
        let closed = try Self.detail(Self.detailJSON.replacingOccurrences(of: "\"state\":\"open\"", with: "\"state\":\"handedOver\""))
        #expect(!closed.answerable)
        let refused = try Self.detail(Self.detailJSON.replacingOccurrences(of: "\"canAnswer\":true", with: "\"canAnswer\":false"))
        #expect(!refused.answerable)
    }

    // MARK: Answers (FR-013, FR-014, FR-031)

    @Test func answersAreBuiltOnlyWhenComplete() {
        #expect(PresenceAnswers.coming(eta: 30)?.etaMin == 30)
        #expect(PresenceAnswers.coming(eta: 45) == nil)
        #expect(PresenceAnswers.someoneElse(name: " يوسف بلقاسم ", relationship: "العم", eta: 15)?.otherName == "يوسف بلقاسم")
        #expect(PresenceAnswers.someoneElse(name: " ", relationship: "العم", eta: 15) == nil)
        #expect(PresenceAnswers.someoneElse(name: "يوسف", relationship: "", eta: 15) == nil)
        #expect(PresenceAnswers.callMe.kind == .callMe && PresenceAnswers.callMe.source == .app)
    }

    @Test func lockScreenRepliesRecordComingWithoutTimeOrCallMe() {
        let coming = PresenceAnswers.lockScreen(action: PresenceNotifications.comingAction)
        #expect(coming?.kind == .coming && coming?.etaMin == nil && coming?.source == .lockScreen)
        #expect(PresenceAnswers.lockScreen(action: PresenceNotifications.callMeAction)?.kind == .callMe)
        #expect(PresenceAnswers.lockScreen(action: "other") == nil)
    }

    @Test func quickRepliesNeedTheUnlock() {
        let category = PresenceNotifications.category(L10n(.ar))
        #expect(category.identifier == "PRESENCE_URGENT")
        #expect(category.actions.map(\.identifier) == ["presence.coming", "presence.call_me"])
        #expect(category.actions.allSatisfy { $0.options.contains(.authenticationRequired) })
    }

    @Test func anAnswerReplacesTheShownDetail() async throws {
        let service = FakeService(.success(try Self.detail()))
        let model = PresenceRequestModel(service: service, requestId: "r1")
        #expect(await model.answer(PresenceAnswers.callMe))
        #expect(service.answers.map(\.kind) == [.callMe])
        #expect(model.detail?.id == "r1" && model.done == "presence-ios-answer-sent")
        #expect(await model.remind() && model.reminder == service.reminder)
        #expect(await model.cancel(reason: "  ") == false)
    }

    // MARK: Calls, reminders and the page after a send (FR-065)

    @Test func theReadRightAfterASendIsTriedTwiceAndSaysItWasSent() async throws {
        let service = FakeService(.success(try Self.detail()))
        service.failingReads = 1
        let sent = PresenceRequestModel(service: service, requestId: "r1", justSent: true)
        await sent.load()
        #expect(sent.detail != nil && sent.failure == nil)
        service.failingReads = 2
        let down = PresenceRequestModel(service: service, requestId: "r1", justSent: true)
        await down.load()
        #expect(down.detail == nil && down.failure != nil && down.justSent, "the page keeps «أُرسل الطلب.» above the error")
        service.failingReads = 1
        let opened = PresenceRequestModel(service: service, requestId: "r1")
        await opened.load()
        #expect(opened.failure != nil, "any other opening shows the error at once")
    }

    @Test func aReminderSaysWhomItReachedAndWhomItDidNot() {
        let ar = L10n(.ar)
        let digits = SchoolDigits()
        #expect(PresenceReminder(reminded: 2, unreachable: 0).text(ar, digits) == ar.t("presence-app-reminded", "2"))
        #expect(PresenceReminder(reminded: 1, unreachable: 1).text(ar, digits) == ar.t("presence-app-reminded-some", "1", "1"))
        #expect(PresenceReminder(reminded: 0, unreachable: 2).text(ar, digits) == ar.t("presence-app-remind-nobody"))
    }

    @Test func aRequestWithoutAGuardianIsToldApart() throws {
        let json = Self.detailJSON.replacingOccurrences(of: "\"canAnswer\":true", with: "\"canAnswer\":false,\"noGuardian\":true")
        #expect(try Self.detail(json).noGuardian == true)
        let row = Data(#"{"requestId":"r","studentId":"s","studentName":"سارة","urgent":true,"noGuardian":true,"firstGuardian":null,"state":"notReached","stateLabel":"بلا وليّ أمر موثّق","answerLabel":null,"sinceLabel":null,"answered":false}"#.utf8)
        let item = try JSONDecoder().decode(GroupTrackingView.Item.self, from: row)
        #expect(item.noGuardian == true && GroupTrackingView.kind(item.state) == .absent)
        #expect(Presence.familyTab(studentId: "s") == SchoolRoute(.StudentRecord, id: "s", relatedId: "guardians"))
    }

    // MARK: Compose (FR-002 to FR-008)

    @Test func anUrgentRequestNeedsOneReasonAndKeepsTheSchoolsSelection() async throws {
        let service = FakeService(.success(try Self.detail()))
        let model = PresenceComposeModel(service: service, studentId: "s1", urgency: .urgent)
        await model.loadRecipients()
        #expect(model.draft.selected == ["g1"])
        // زينب has no app: the office confirms before a request no one gets in the app (FR-007).
        #expect(model.reachesNobody)
        #expect(model.draft.input(confirmNoRecipient: false) == nil)
        model.draft.reason = .teacherAbsent
        model.draft.note = "  "
        let input = try #require(model.draft.input(confirmNoRecipient: true))
        #expect(input.reason == .teacherAbsent && input.note == nil && input.confirmNoRecipient == true)
        model.draft.selected.insert("g2")
        #expect(!model.reachesNobody)
        await model.send(confirmNoRecipient: false)
        #expect(service.sent.count == 1 && model.sent?.id == "r1")
    }

    @Test func aMeetingNeedsSubjectMessageReplyByAndValidSlots() throws {
        var draft = PresenceDraft(urgency: .nonUrgent)
        draft.zone = "Africa/Algiers"
        draft.subject = "حفظ إلياس"
        draft.message = "نود لقاءكم"
        draft.replyBy = LocalDate(year: 2026, month: 12, day: 21)
        #expect(!draft.isComplete, "proposed times need at least one time")
        draft.slots = [.init(day: LocalDate(year: 2026, month: 12, day: 22), time: "10:30")]
        let input = try #require(draft.input(confirmNoRecipient: false))
        #expect(input.replyBy == "2026-12-21" && input.slots?.count == 1 && input.slotPolicy == .slots)
        #expect(input.slots?.first?.startsAt == Presence.instant(day: LocalDate(year: 2026, month: 12, day: 22)!, time: "10:30", zone: "Africa/Algiers"))
        draft.slots[0].time = "25:00"
        #expect(!draft.isComplete)
        draft.slotPolicy = .guardianProposes
        #expect(draft.input(confirmNoRecipient: false)?.slots?.isEmpty == true)
        draft.slots = Array(repeating: .init(day: LocalDate(year: 2026, month: 12, day: 22), time: "10:30"), count: 5)
        #expect(!draft.canAddSlot)
    }

    @Test func slotTimesAreReadInTheSchoolsZone() {
        let day = LocalDate(year: 2026, month: 12, day: 22)!
        let algiers = Presence.instant(day: day, time: "10:30", zone: "Africa/Algiers")
        #expect(algiers.map { Int($0.timeIntervalSince1970) } == 1797931800)
        #expect(Presence.instant(day: day, time: "1030", zone: nil) == nil)
        #expect(Presence.iso(day) == "2026-12-22")
    }

    @Test func aGuardianRowAsksThatGuardianAlone() async throws {
        let model = PresenceComposeModel(service: FakeService(.success(try Self.detail())), studentId: "s1", urgency: .urgent, guardianId: "g2")
        await model.loadRecipients()
        #expect(model.draft.selected == ["g2"])
        let unknown = PresenceComposeModel(service: FakeService(.success(try Self.detail())), studentId: "s1", urgency: .urgent, guardianId: "gx")
        await unknown.loadRecipients()
        #expect(unknown.draft.selected == ["g1"], "a guardian no longer linked falls back to the school's selection")
    }

    // MARK: Child's page outcome (FR-019)

    private func item() throws -> ChildItem {
        let json = #"{"noticeId":"r1","studentId":"s1","itemType":"presence_request","urgent":true,"state":"closed","title":"طلب حضور عاجل","sentAt":"2026-12-20T10:05:00Z","closedAt":null,"acknowledgementRequested":false,"acknowledged":false,"lastRemindedAt":null}"#
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return try decoder.decode(ChildItem.self, from: Data(json.utf8))
    }

    private func outcome(_ json: String) async throws -> String? {
        let states = PresenceItemStates(service: FakeService(.success(try Self.detail(json))))
        let item = try item()
        await states.load([item])
        return states.outcome(item, l10n: L10n(.en), zone: "Africa/Algiers", digits: SchoolDigits())
    }

    @Test func eachRowSaysHowTheRequestEnded() async throws {
        let handed = Self.detailJSON
            .replacingOccurrences(of: "\"state\":\"open\"", with: "\"state\":\"handedOver\"")
            .replacingOccurrences(of: "\"handover\":null", with: #""handover":{"collector":"زينب خليفي","at":"2026-12-20T10:40:00Z","recordedBy":"سمير"}"#)
        #expect(try await outcome(handed)?.contains("زينب خليفي") == true)
        let cancelled = Self.detailJSON
            .replacingOccurrences(of: "\"state\":\"open\"", with: "\"state\":\"cancelled\"")
            .replacingOccurrences(of: "\"stateLabel\":\"جارٍ\"", with: "\"stateLabel\":\"أُلغي الطلب\"")
        #expect(try await outcome(cancelled) == "أُلغي الطلب")
        #expect(try await outcome(Self.detailJSON)?.contains("قادمة · خلال 30 د") == true)
        let waiting = Self.detailJSON.replacingOccurrences(of: #""myAnswer":{"kind":"coming","label":"قادمة · خلال 30 د","etaMin":30,"at":"2026-12-20T10:07:00Z"},"#, with: "")
        #expect(try await outcome(waiting) == "ينتظر ردّكِ")
    }

    // MARK: Hand-over (FR-025)

    @Test func theHandOverNamesWhoCollected() {
        #expect(HandoverSheet.input(kind: .guardian, guardianId: nil, named: nil, name: "", relationship: "") == nil)
        #expect(HandoverSheet.input(kind: .guardian, guardianId: "g1", named: nil, name: "", relationship: "")?.guardianId == "g1")
        let named = PresenceWire.Answer(kind: .someoneElse, label: "سيأتي: يوسف", otherName: "يوسف", otherRelationship: "العم", at: Date())
        #expect(HandoverSheet.input(kind: .namedPerson, guardianId: nil, named: named, name: "", relationship: "")?.collectorName == "يوسف")
        #expect(HandoverSheet.input(kind: .other, guardianId: nil, named: nil, name: " ", relationship: "") == nil)
        #expect(HandoverSheet.input(kind: .other, guardianId: nil, named: nil, name: "سعاد", relationship: "")?.collectorRelationship == nil)
    }

    // MARK: Routing (FR-020, 037 FR-021)

    @Test func aPresencePushOpensTheRequestOverHomeForEachRole() {
        let pending = PendingNotice(membershipId: "a", noticeId: "r1", childItem: true, itemType: Presence.itemType)
        let deep = SchoolNavigation(scope: "s").push(SchoolRoute(.Inbox))
        let guardian = pending.opening(in: deep, access: SchoolAccess(role: "guardian", permissions: []))
        #expect(guardian?.current.route == SchoolRoute(.PresenceRequest, id: "r1") && guardian?.path.count == 1)
        let office = pending.opening(in: deep, access: SchoolAccess(role: "administrator", permissions: []))
        #expect(office?.current.route == SchoolRoute(.PresenceRequest, id: "r1"))
        #expect(pending.opening(in: deep, access: SchoolAccess(role: "teacher", permissions: [])) == nil)
        #expect(pending.opening(in: deep, access: SchoolAccess(role: "finance_officer", permissions: [])) == nil)
    }

    @Test func anEscalationStaffAlertOpensTheOfficeTracking() {
        let alert = PendingStaffAlert(membershipId: "a", route: "presence_request", id: "r1")
        let deep = SchoolNavigation(scope: "s").push(SchoolRoute(.Inbox))
        let opened = alert.opening(in: deep, access: SchoolAccess(role: "administrator", permissions: []))
        #expect(opened.current.route == SchoolRoute(.PresenceRequest, id: "r1") && opened.path.count == 1)
        // A teacher who was the follow-up owner never gets it (FR-005); the registry still falls back to Home.
        #expect(alert.opening(in: deep, access: SchoolAccess(role: "teacher", permissions: [])).current.route == SchoolRoute(.Home))
    }

    @Test func theLinkGateKeepsTheItemType() async {
        let gate = LinkGateModel(
            locator: "x",
            resolver: Resolver(target: .init(membershipId: "a", noticeId: "r1", childItem: .init(studentId: "s1", itemType: Presence.itemType))),
            host: Host()
        )
        await gate.resolve()
        #expect(gate.itemType == Presence.itemType)
    }

    @Test func presencePagesNeedTheirArgumentsAndTheRightRole() {
        #expect(!SchoolRoute(.PresenceRequest).hasRequiredArguments)
        #expect(SchoolRoute(.PresenceCompose, id: "s1").hasRequiredArguments)
        let teacher = SchoolAccess(role: "teacher", permissions: [])
        #expect(![SchoolPage.PresenceRequest, .PresenceCompose, .PresenceGroup].contains { teacher.allows($0) })
        #expect(!SchoolAccess(role: "guardian", permissions: []).allows(.PresenceCompose))
        #expect(SchoolAccess(role: "director", permissions: []).allows(.PresenceRequest))
        #expect(SchoolAccess(role: "guardian", permissions: []).allows(.PresenceRequest))
    }

    @Test func aPresenceLinkIsRecognised() throws {
        let router = LinkRouter()
        let id = "0193A1B2-0000-7000-8000-000000000001"
        #expect(router.route(try #require(URL(string: "https://manbitna.com/presence/\(id)"))) == .presence(requestId: id.lowercased()))
        #expect(router.route(try #require(URL(string: "https://manbitna.com/presence/not-an-id"))) == .external)
    }

    // MARK: Office cards (FR-046)

    @Test func presenceCardsOpenTrackingOrTheGroup() {
        #expect(AttentionBlock.icon(kind: "presence_escalated") == "phone")
        #expect(AttentionBlock.icon(kind: "presence_unknown") == "bell")
        #expect(PresenceCards.routes["presence_call"]?("r1") == SchoolRoute(.PresenceRequest, id: "r1"))
        #expect(PresenceCards.routes["presence_group"]?("g1") == SchoolRoute(.PresenceGroup, id: "g1"))
        #expect(PresenceCards.routes["presence_tracking"]?(nil) == nil)
    }

    @Test func countsListWhatNeedsActionFirstAndSkipZeros() {
        let counts = PresenceWire.Counts(coming: 2, someoneElse: 0, callMe: 1, noAnswer: 3, notReached: 0, handedOver: 0, answered: 3, total: 6)
        #expect(PresenceCounts.lines(counts, l10n: L10n(.en)).count == 3)
    }

    // MARK: Cover option (FR-009 to FR-011)

    @Test func theCancelOptionAsksByDefaultAndTrimsTheWaitingPlace() {
        let option = PresenceCoverOption()
        #expect(option.askGuardians && option.place == nil)
        option.waitingPlace = " الساحة "
        #expect(option.place == "الساحة")
    }

    struct Resolver: InboxLinkResolving {
        var target: InboxSchemas.LinkTarget
        func resolve(locator: String, dispatchId: String?) async throws(APIError) -> InboxSchemas.LinkTarget { target }
    }

    final class Host: LinkGateHost {
        var openMembershipId: String? = "a"
        func holds(_ membershipId: String) -> Bool { true }
        func switchContext(to membershipId: String) async {}
        func noteFailure(_ error: APIError) {}
    }
}
