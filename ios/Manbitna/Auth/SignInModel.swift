import Foundation
import Observation

/// The sign-in flow (feature 001 US1; port of Android `SignInViewModel`): an email, the one-time code the
/// school mails, and the invitation a link opened. All validation and rate limits live on the school's
/// side; the model only keeps what the screen needs.
///
/// Resend is neutral (015 FR-008): the words after a request are the same whether or not the address
/// has an account, and the cooldown is the school's own `resend_after_seconds`.
@Observable @MainActor
final class SignInModel {
    enum Step: Equatable {
        case email, code, invitation
    }

    private(set) var step: Step = .email
    private(set) var email = ""
    private(set) var code = ""
    private(set) var invitationToken: String?
    private(set) var loading = false
    /// Why the last request failed, from the school's problem or the transport.
    private(set) var error: APIError?
    /// A code was just asked for: the neutral sentence shows (web `sign-in-code-requested`).
    private(set) var codeRequested = false
    private(set) var resendSecondsLeft = 0

    @ObservationIgnored private let service: any AccountService
    @ObservationIgnored private let deviceLabel: String
    @ObservationIgnored private let onSignedIn: (SignInResult) async -> Void
    @ObservationIgnored private var countdown: Task<Void, Never>?

    init(
        service: any AccountService, deviceLabel: String,
        onSignedIn: @escaping (SignInResult) async -> Void
    ) {
        self.service = service
        self.deviceLabel = deviceLabel
        self.onSignedIn = onSignedIn
    }

    // MARK: - What the screen reads

    var problem: APIProblem? {
        if case .problem(let p) = error { p } else { nil }
    }

    /// The school's per-field sentence (`validation_failed`), for `email` or `code`.
    func fieldError(_ field: String) -> String? {
        problem?.errors?[field]
    }

    var attemptsLeft: Int? { problem?.attemptsLeft }

    /// `invitation_unavailable`: the link is expired, used or revoked; the office sends a new one.
    var invitationGone: Bool { problem?.code == "invitation_unavailable" }

    var canRequestCode: Bool { !loading && !email.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    var canVerify: Bool { !loading && code.count == 6 }
    var canResend: Bool { !loading && resendSecondsLeft == 0 }

    // MARK: - Input

    func setEmail(_ value: String) {
        email = value
        clearError()
    }

    func setCode(_ value: String) {
        code = value
        clearError()
    }

    func openInvitation(token: String) {
        step = .invitation
        invitationToken = token
        clearError()
        codeRequested = false
    }

    func backToEmail() {
        countdown?.cancel()
        step = .email
        code = ""
        invitationToken = nil
        codeRequested = false
        resendSecondsLeft = 0
        clearError()
    }

    // MARK: - Requests

    /// Asks for a code (first time or resend). Always lands on the code step when the school accepted it.
    func requestCode() async {
        guard canRequestCode else { return }
        loading = true
        clearError()
        defer { loading = false }
        do throws(APIError) {
            let wait = try await service.requestCode(email: email.trimmingCharacters(in: .whitespacesAndNewlines))
            step = .code
            code = ""
            codeRequested = true
            startCountdown(wait)
        } catch {
            self.error = error
        }
    }

    /// Asks for another code on the code step, once the cooldown ran out.
    func resend() async {
        guard canResend else { return }
        await requestCode()
    }

    func verifyCode() async {
        guard canVerify else { return }
        loading = true
        clearError()
        defer { loading = false }
        do throws(APIError) {
            let result = try await service.verifyCode(
                email: email.trimmingCharacters(in: .whitespacesAndNewlines), code: code, deviceLabel: deviceLabel
            )
            countdown?.cancel()
            await onSignedIn(result)
        } catch {
            self.error = error
        }
    }

    func acceptInvitation() async {
        guard !loading, let token = invitationToken else { return }
        loading = true
        clearError()
        defer { loading = false }
        do throws(APIError) {
            let result = try await service.acceptInvitation(token: token, deviceLabel: deviceLabel)
            invitationToken = nil
            await onSignedIn(result)
        } catch {
            self.error = error
        }
    }

    /// Stops the resend countdown when the screen goes away.
    func stop() {
        countdown?.cancel()
    }

    private func clearError() {
        error = nil
    }

    private func startCountdown(_ seconds: Int) {
        countdown?.cancel()
        resendSecondsLeft = max(0, seconds)
        guard resendSecondsLeft > 0 else { return }
        countdown = Task { [weak self] in
            while let self, self.resendSecondsLeft > 0 {
                try? await Task.sleep(for: .seconds(1))
                if Task.isCancelled { return }
                self.resendSecondsLeft -= 1
            }
        }
    }
}
