import SwiftUI

/// Sign-in with the one-time email code, and the invitation a link opened (P01; port of Android
/// `SignInFlow`). The form scrolls and keeps clear of the keyboard, so at the largest text size the
/// field, the button and the hint stay reachable (015 FR-034).
struct SignInView: View {
    @Bindable var model: SignInModel
    /// The sign-in ended (401): said once above the email field.
    var sessionEnded = false

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let colors = theme.colors
        // Short content sits in the middle of the screen; long content scrolls from the top (017 FR-003).
        GeometryReader { geo in
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                MbMark(kind: l10n.language == .ar ? .lockupAr : .lockupLat, size: 40)
                    .frame(maxWidth: .infinity)
                    .padding(.bottom, Tokens.Space.s4)
                switch model.step {
                case .email: emailStep
                case .code: codeStep
                case .invitation: invitationStep
                }
                if model.loading {
                    HStack {
                        MbSpinner(size: 24)
                        Text(verbatim: l10n.t("loading")).mbText(theme.type.small).foregroundStyle(colors.fg2)
                    }
                    .accessibilityElement(children: .combine)
                }
            }
            .padding(Tokens.Space.s6)
            .frame(maxWidth: 520, alignment: .leading)
            .frame(maxWidth: .infinity, minHeight: geo.size.height)
        }
        .scrollDismissesKeyboard(.interactively)
        }
        .background(colors.bg)
        .onDisappear { model.stop() }
    }

    // MARK: - Steps

    @ViewBuilder private var emailStep: some View {
        heading(l10n.t("sign-in-title"))
        paragraph(l10n.t("sign-in-intro"))
        if sessionEnded, model.error == nil {
            MbBanner(kind: .info, text: l10n.t("android-failure-session"))
        }
        errorBanner
        MbTextField(
            label: l10n.t("sign-in-email-label"),
            text: Binding(get: { model.email }, set: { model.setEmail($0) }),
            kind: .ltr, error: model.fieldError("email"), labelCentered: true
        )
        .textContentType(.emailAddress)
        .submitLabel(.go)
        .onSubmit { Task { await model.requestCode() } }
        MbButton(
            l10n.t("sign-in-submit"), size: .wide, loading: model.loading, enabled: model.canRequestCode
        ) { Task { await model.requestCode() } }
        paragraph(l10n.t("sign-in-no-account-hint"))
        PrivacyPolicyLink()
    }

    @ViewBuilder private var codeStep: some View {
        heading(l10n.t("sign-in-code-title"))
        paragraph(l10n.t("sign-in-code-intro", 10))
        // The same words whether or not the address has an account (015 FR-008).
        if model.codeRequested, model.error == nil {
            MbBanner(kind: .info, text: l10n.t("sign-in-code-requested"))
        }
        errorBanner
        MbCodeInput(
            code: Binding(get: { model.code }, set: { model.setCode($0) }),
            error: model.fieldError("code") ?? attemptsText, locked: model.loading,
            onComplete: { Task { await model.verifyCode() } }
        )
        // Six 42 pt boxes and five gaps: the row's own width, so the boxes sit centred like the rest.
        .frame(width: 6 * 42 + 5 * Tokens.Space.s2)
        .frame(maxWidth: .infinity)
        MbButton(
            l10n.t("sign-in-code-submit"), size: .wide, loading: model.loading, enabled: model.canVerify
        ) { Task { await model.verifyCode() } }
        MbButton(
            l10n.t("sign-in-code-resend"), variant: .secondary, size: .wide, enabled: model.canResend
        ) { Task { await model.resend() } }
        if model.resendSecondsLeft > 0 {
            Text(verbatim: l10n.t("sign-in-code-resend-wait", model.resendSecondsLeft))
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                .accessibilityElement(children: .combine)
        }
        MbLink(l10n.t("sign-in-change-email")) { model.backToEmail() }
            .frame(maxWidth: .infinity)
    }

    @ViewBuilder private var invitationStep: some View {
        if model.invitationGone {
            Text(verbatim: l10n.t("invitation-gone-title"))
                .mbText(theme.type.title).foregroundStyle(theme.colors.absent)
                .accessibilityAddTraits(.isHeader)
            paragraph(l10n.t("invitation-gone-body"))
            MbButton(l10n.t("sign-in-title"), variant: .secondary, size: .wide) { model.backToEmail() }
        } else {
            heading(l10n.t("invitation-title"))
            paragraph(l10n.t("invitation-accept-note"))
            errorBanner
            MbButton(
                l10n.t("invitation-accept"), size: .wide, loading: model.loading, enabled: !model.loading
            ) { Task { await model.acceptInvitation() } }
            MbLink(l10n.t("action-cancel")) { model.backToEmail() }
                .frame(maxWidth: .infinity)
        }
    }

    // MARK: - Pieces

    private var attemptsText: String? {
        guard let left = model.attemptsLeft, model.problem?.code == "code_invalid" else { return nil }
        return l10n.t("problem-code-attempts-left", left)
    }

    /// The school's own sentence, or a translated one when it sent none; never exception text (015 FR-039).
    @ViewBuilder private var errorBanner: some View {
        if let error = model.error {
            MbBanner(kind: .error, text: error.userMessage(l10n))
        }
    }

    private func heading(_ text: String) -> some View {
        Text(verbatim: text).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
            .multilineTextAlignment(.center).frame(maxWidth: .infinity)
            .accessibilityAddTraits(.isHeader)
    }

    private func paragraph(_ text: String) -> some View {
        Text(verbatim: text).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
            .multilineTextAlignment(.center).frame(maxWidth: .infinity)
    }
}

/// 035 FR-009: the public privacy policy in the app's language, opened in the phone's browser.
struct PrivacyPolicyLink: View {
    @Environment(\.l10n) private var l10n
    @Environment(\.openURL) private var openURL

    var body: some View {
        MbButton(l10n.t("privacy-link"), variant: .quiet) {
            guard var parts = API.webURL(path: "/privacy").flatMap({ URLComponents(url: $0, resolvingAgainstBaseURL: false) }) else { return }
            parts.queryItems = [URLQueryItem(name: "lang", value: l10n.language.rawValue)]
            if let url = parts.url { openURL(url) }
        }
    }
}
