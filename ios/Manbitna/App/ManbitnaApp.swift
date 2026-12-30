import SwiftUI

@main
struct ManbitnaApp: App {
    // 017 US2: the APNs token and the notification delegate need an app delegate.
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @State private var model: AppModel
    @State private var inbox: InboxCoordinator

    init() {
        TelemetryHub.start() // 032: crash reports only when this build has a DSN and is not the demo
        let model = AppModel()
        // 017 US1: background task, path monitoring, sign-out question, account lifecycle hooks.
        model.offline.install()
        // 017 US2: alert registrations, links and notification taps. After the offline install, so its
        // sign-out hook chains the sign-out question instead of replacing it.
        let inbox = InboxCoordinator(app: model)
        inbox.install()
        _model = State(initialValue: model)
        _inbox = State(initialValue: inbox)
    }

    var body: some Scene {
        WindowGroup {
            RootView(model: model)
                .scrollIndicators(.hidden) // 009 FR-034: keep scrolling without visible indicators.
        }
    }
}

/// The app's root flow (port of Android `ManbitnaAppRoot`): the language and the school's look from the
/// active context (ink outside a school), and one screen per `AppModel.Phase`.
struct RootView: View {
    let model: AppModel

    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        content
            .inboxWiring(model: model)  // 017 US2: links, notification taps, alert registrations
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            // 017 US1: the unsent-registers question at sign-out, under the environment below so it has the school's
            // words and dates. While it is shown, VoiceOver reads it and nothing behind it.
            .accessibilityHidden(model.offline.signOutPrompt != nil)
            .overlay { UnsentSignOutOverlay(offline: model.offline) }
            .environment(\.schoolDigits, SchoolDigits(digitSystem: model.context?.school.digitSystem))
            .environment(\.schoolCalendar, SchoolCalendar(
                monthNames: model.context?.school.monthNames, zone: model.context?.school.timezone
            ))
            .environment(\.schoolName, model.context.map { model.effectiveLanguage == .ar ? $0.school.name : $0.school.nameLatin ?? $0.school.name } ?? "")
            .environment(\.columnScope, model.context?.membershipId ?? "")
            .environment(\.insuranceMarker, model.context.map { .live(model.api.directories, membershipId: $0.membershipId) } ?? InsuranceMarker())
            .mbTheme(paletteId: model.themePaletteId, styleId: model.themeStyleId, appearance: model.appearance)
            .appLanguage(model.effectiveLanguage)
            .task { await model.launch() }
            .onChange(of: scenePhase) { _, phase in
                if phase == .active { Task { await model.appBecameActive() } }
                model.offline.scenePhaseChanged(phase)
            }
            // 017 US1: the prefetch once a school is open.
            .task(id: model.context?.membershipId) { if model.context != nil { await model.offline.contextOpened() } }
    }

    @ViewBuilder private var content: some View {
        switch model.phase {
        case .launching:
            BusyView()
        case .signedOut:
            #if DEMO
            // The demo build enters through the fictional school's entrance (010, research R15).
            DemoEntranceView(
                api: model.api,
                onEntered: { entry in
                    Task {
                        // Demo sessions end server-side with the visit copy; a 401 then returns here.
                        let session = Session(token: entry.sessionToken, expiresAt: .distantFuture, accountId: nil)
                        await model.signIn(session: session, membershipId: entry.membershipId)
                    }
                },
                onLanguageChosen: { model.chooseSignedOutLanguage($0) }
            )
            #else
            SignInHost(app: model)
            #endif
        case .unreachable(let issue):
            ConnectionIssueView(issue: issue) { Task { await model.refresh() } }
        case .choosingContext:
            VStack(spacing: 0) {
                banners
                // 053: an operator belongs to no school; theirs is the list of open accesses.
                // shortcut: an operator who is also a school member sees only the chooser.
                if model.memberships.isEmpty, !model.inSupport {
                    OperatorView(app: model) { chooser }
                } else {
                    chooser
                }
            }
        case .inSchool:
            // 053 FR-006: a support session says so on every screen.
            SupportFrame(app: model) {
                banners
                RoleShell(app: model)
            }
        }
    }

    private var chooser: some View {
        ContextChooserView(
            memberships: model.memberships, activeMembershipId: model.context?.membershipId,
            formOfAddress: model.formOfAddress, denied: deniedNotice,
            onSelect: { id in Task { await model.switchContext(to: id) } },
            onSignOut: { Task { await model.signOut() } }
        )
    }

    @ViewBuilder private var banners: some View {
        if case .outage(let issue) = model.banner {
            OfflineBanner(issue: issue) { Task { await model.refresh() } }
        }
    }

    private var deniedNotice: AppModel.Denied? {
        if case .denied(let title) = model.banner { AppModel.Denied(title: title) } else { nil }
    }
}

private struct BusyView: View {
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(spacing: Tokens.Space.s3) {
            MbSpinner(size: 32)
            Text(verbatim: l10n.t("loading")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(theme.colors.bg)
        .accessibilityElement(children: .combine)
    }
}

/// Owns the sign-in flow's model for as long as nobody is signed in, and hands a finished sign-in to
/// the app. An invitation link opened meanwhile (P02) lands on its step.
private struct SignInHost: View {
    let app: AppModel
    @State private var signIn: SignInModel

    init(app: AppModel) {
        self.app = app
        _signIn = State(initialValue: SignInModel(service: app.service, deviceLabel: AppModel.deviceLabel) { result in
            await app.signIn(session: result.session, membershipId: Self.membership(of: result))
        })
    }

    var body: some View {
        SignInView(model: signIn, sessionEnded: app.banner == .expired)
            .task(id: app.pendingInvitationToken) {
                guard let token = app.pendingInvitationToken else { return }
                signIn.openInvitation(token: token)
                app.pendingInvitationToken = nil
            }
    }

    /// The invited role, or the only one; several roles ask the person (Android `SignInViewModel`).
    private static func membership(of result: SignInResult) -> String? {
        result.invitedMembershipId ?? (result.memberships.count == 1 ? result.memberships[0].id : nil)
    }
}
