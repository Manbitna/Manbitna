import Foundation
import Testing
@testable import Manbitna

/// Sign-in with the email code (P01; 001 US1, 015 FR-008 resend neutrality, FR-039 words for failures).
@MainActor
struct SignInModelTests {
    private final class Script: AccountService, @unchecked Sendable {
        private let lock = NSLock()
        private var _requests: [String] = []
        private var _resend = 60
        private var _requestFailure: APIError?
        private var _verifyFailure: APIError?
        private var _verified: [(String, String, String)] = []

        var requests: [String] { lock.withLock { _requests } }
        var verified: [(String, String, String)] { lock.withLock { _verified } }
        func configure(resend: Int = 60, requestFailure: APIError? = nil, verifyFailure: APIError? = nil) {
            lock.withLock {
                _resend = resend
                _requestFailure = requestFailure
                _verifyFailure = verifyFailure
            }
        }

        func requestCode(email: String) async throws(APIError) -> Int {
            lock.withLock { _requests.append(email) }
            if let failure = lock.withLock({ _requestFailure }) { throw failure }
            return lock.withLock { _resend }
        }

        func verifyCode(email: String, code: String, deviceLabel: String) async throws(APIError) -> SignInResult {
            lock.withLock { _verified.append((email, code, deviceLabel)) }
            if let failure = lock.withLock({ _verifyFailure }) { throw failure }
            return SignInResult(
                session: Session(token: "t", expiresAt: Date(timeIntervalSince1970: 4_000_000_000), accountId: nil),
                memberships: [], invitedMembershipId: nil
            )
        }

        func acceptInvitation(token: String, deviceLabel: String) async throws(APIError) -> SignInResult {
            throw .problem(APIProblem(status: 410, code: "invitation_unavailable", title: "", errors: nil))
        }

        func me() async throws(APIError) -> AccountProfile { throw .transport(.offline) }
        func updatePreferences(language: LanguageChange, appearance: MbAppearance?) async throws(APIError) -> AccountProfile { throw .transport(.offline) }
        func context(membershipId: String) async throws(APIError) -> ContextSnapshot { throw .transport(.offline) }
        func home(membershipId: String) async throws(APIError) -> Data { throw .transport(.offline) }
        func signOut(everywhere: Bool) async throws(APIError) {}
    }

    private final class Done: @unchecked Sendable {
        private let lock = NSLock()
        private var _count = 0
        var count: Int { lock.withLock { _count } }
        func bump() { lock.withLock { _count += 1 } }
    }

    private func model(_ script: Script, done: Done = Done()) -> SignInModel {
        SignInModel(service: script, deviceLabel: "iPhone (test)") { _ in done.bump() }
    }

    @Test func askingForACodeMovesToTheCodeStepWithTheNeutralSentence() async {
        let script = Script()
        let model = model(script)
        model.setEmail("  amina@example.test ")
        await model.requestCode()
        #expect(script.requests == ["amina@example.test"], "the address is trimmed")
        #expect(model.step == .code)
        #expect(!model.codeRequested, "the page's own neutral sentence says it once (001 FR-028)")
        #expect(model.error == nil)
        #expect(model.resendSecondsLeft == 60, "the school's own cooldown")
        #expect(!model.canResend)
        model.stop()
    }

    @Test func resendWaitsForTheCooldownAndThenAsksAgainWithTheSameWords() async {
        let script = Script()
        script.configure(resend: 0)
        let model = model(script)
        model.setEmail("a@example.test")
        await model.requestCode()
        #expect(model.canResend)
        model.setCode("123")
        await model.resend()
        #expect(script.requests.count == 2)
        #expect(model.step == .code)
        #expect(model.code.isEmpty, "a new code replaces the old entry")
        #expect(model.codeRequested)

        script.configure(resend: 30)
        await model.resend()
        #expect(!model.canResend)
        await model.resend()
        #expect(script.requests.count == 3, "no request while the cooldown runs")
        model.stop()
    }

    @Test func aRateLimitStaysOnTheStepAndSaysSoInTheSchoolsWords() async {
        let script = Script()
        script.configure(requestFailure: .problem(APIProblem(status: 429, code: "rate_limited", title: "طلبات كثيرة", errors: nil)))
        let model = model(script)
        model.setEmail("a@example.test")
        await model.requestCode()
        #expect(model.step == .email)
        #expect(model.error?.userMessage(L10n(.ar)) == "طلبات كثيرة")
        model.setEmail("b@example.test")
        #expect(model.error == nil, "typing clears the message")
    }

    @Test func aWrongCodeShowsTheAttemptsLeftAndNeverRawText() async {
        let script = Script()
        script.configure(verifyFailure: .problem(APIProblem(status: 400, code: "code_invalid", title: "الرمز غير صحيح", errors: nil, attemptsLeft: 2)))
        let done = Done()
        let model = model(script, done: done)
        model.setEmail("a@example.test")
        await model.requestCode()
        model.setCode("000000")
        await model.verifyCode()
        #expect(model.attemptsLeft == 2)
        #expect(model.problem?.code == "code_invalid")
        #expect(done.count == 0)
        #expect(script.verified.first?.2 == "iPhone (test)", "the device name goes with the sign-in")
        model.stop()

        script.configure(verifyFailure: .transport(.unrecognized))
        await model.verifyCode()
        #expect(model.error?.userMessage(L10n(.en)) == L10n(.en).t("offline-issue-unrecognized"))
    }

    @Test func aCorrectCodeHandsTheSessionToTheApp() async {
        let script = Script()
        let done = Done()
        let model = model(script, done: done)
        model.setEmail("a@example.test")
        await model.requestCode()
        model.setCode("123456")
        #expect(model.canVerify)
        await model.verifyCode()
        #expect(done.count == 1)
        model.stop()
    }

    @Test func anInvitationThatIsGoneSendsThePersonToTheOffice() async {
        let script = Script()
        let model = model(script)
        model.openInvitation(token: "abc")
        #expect(model.step == .invitation)
        await model.acceptInvitation()
        #expect(model.invitationGone)
        model.backToEmail()
        #expect(model.step == .email && model.error == nil)
    }

    // MARK: words

    @Test func pluralsAndGenderedRolesResolveInTheEffectiveLanguage() {
        let en = L10n(.en)
        #expect(en.t("sign-in-code-resend-wait", 1) == "You can resend the code in 1 second.")
        #expect(en.t("sign-in-code-resend-wait", 5) == "You can resend the code in 5 seconds.")
        #expect(en.t("problem-code-attempts-left", 1) == "1 attempt left.")
        let ar = L10n(.ar)
        #expect(roleTitle("teacher", formOfAddress: "f", ar) != roleTitle("teacher", formOfAddress: "m", ar))
        #expect(roleTitle("teacher", formOfAddress: nil, ar) == roleTitle("teacher", formOfAddress: "m", ar), "masculine when not set")
        #expect(roleTitle("operator", formOfAddress: "f", ar) == ar.t("role-operator"))
    }

    /// 001 FR-028: an address in Arabic letters, or without the shape of one, asks for nothing.
    @Test func anImplausibleAddressIsRefusedUnderTheFieldWithoutARequest() async {
        let script = Script()
        let model = model(script)
        for wrong in ["أمينة@مدرسة.تونس", "amina@", "@example.test", "amina@example", "a@b@example.test", "a b@example.test", "a@.test", "a@test."] {
            model.setEmail(wrong)
            await model.requestCode()
            #expect(model.emailInvalid, "\(wrong)")
            #expect(model.step == .email)
        }
        #expect(script.requests.isEmpty)
        model.setEmail("amina@example.test")
        #expect(!model.emailInvalid, "typing clears the message")
        await model.requestCode()
        #expect(script.requests == ["amina@example.test"])
        model.stop()
    }
}
