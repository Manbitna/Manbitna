#if DEMO
import SwiftUI

// The demo bar (feature 017 T073; Android `demo/DemoScreens.kt` `DemoBar`, 010 US1, FR-006, FR-009): shown
// above every signed-in screen of the demo build, it says this is the demo school and not to type real data,
// and offers change role, the demo mailbox and start over (with a confirmation). It leaves the school's
// palette untouched. Compiled in the `Demo` configuration only (FR-030).

extension AppModel {
    /// Uses the session the demo school issued for a persona (entrance, change role, start over).
    func signIn(demo entry: DemoEntry) async {
        let session = Session(token: entry.sessionToken, expiresAt: .distantFuture, accountId: nil)
        await signIn(session: session, membershipId: entry.membershipId)
    }
}

struct DemoBar: View {
    @State private var model: DemoModel
    private let openMailbox: () -> Void

    @State private var choosingRole = false
    @State private var confirmingStartOver = false

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.layoutDirection) private var direction

    /// `openMailbox` pushes the `DemoMailbox` page of the shell's navigation.
    init(app: AppModel, openMailbox: @escaping () -> Void) {
        self.init(
            model: DemoModel(
                service: APIDemoService(api: app.api),
                onEntered: { entry in Task { await app.signIn(demo: entry) } },
                // The old copy is gone: nothing the phone cached of it is valid any more (Android `onDemoReset`).
                onRestarted: { entry in
                    Task {
                        await app.offline.store.deleteAll()
                        await app.signIn(demo: entry)
                    }
                },
                // Back to the entrance, which asks for a role again.
                onCopyEnded: {
                    Task {
                        await app.offline.store.deleteAll()
                        await app.sessionRejected()
                    }
                }
            ),
            openMailbox: openMailbox
        )
    }

    init(model: DemoModel, openMailbox: @escaping () -> Void) {
        _model = State(initialValue: model)
        self.openMailbox = openMailbox
    }

    var body: some View {
        let colors = theme.colors
        VStack(spacing: 0) {
            HStack(spacing: Tokens.Space.s2) {
                VStack(alignment: .leading, spacing: 0) {
                    // Whole at the largest size and in French, where the words are longer: the bar takes the lines it needs.
                    Text(verbatim: l10n.t("demo-bar-label"))
                        .mbText(theme.type.bodyStrong).foregroundStyle(colors.fg)
                    Text(verbatim: l10n.t("demo-bar-warning"))
                        .mbText(theme.type.small).foregroundStyle(colors.fg2)
                }
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityElement(children: .combine)
                MbButton(
                    l10n.t("demo-bar-role"), variant: .secondary,
                    enabled: !model.isBusy && !model.personas.isEmpty
                ) { choosingRole = true }
                .accessibilityIdentifier("demo-bar.role")
                menu
            }
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.vertical, Tokens.Space.s2)
            if let notice = model.notice {
                MbBanner(
                    kind: notice.isError ? .error : .info, text: text(of: notice.message),
                    onClose: model.dismissNotice, closeLabel: l10n.t("action-close")
                )
                .padding(.horizontal, Tokens.Space.s3)
                .padding(.vertical, Tokens.Space.s1)
            }
            MbHairline()
        }
        // The bar sits above every demo screen: at the accessibility sizes it would take half the phone (a third
        // in French, whose words are longer), so it stops growing at xxxLarge, like the shell's own header and
        // bottom bar. The school's screens, the role sheet and the dialog keep the full size.
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        // A soft tint says "demo"; the one hairline is at the bottom edge, not clashing with the school header.
        .background(colors.late.opacity(0.08).background(colors.surface))
        .task(id: l10n.language) { await model.load(showProgress: false) }
        .mbBottomSheet(isPresented: $choosingRole, title: l10n.t("demo-bar-role")) { roles }
        // The bar is a strip: the confirmation covers the whole screen, so it is presented from a clear cover.
        .fullScreenCover(isPresented: $confirmingStartOver) {
            MbDialog(
                title: l10n.t("demo-start-over-title"), message: l10n.t("demo-start-over-body"),
                confirmLabel: l10n.t("demo-start-over-confirm"), cancelLabel: l10n.t("action-cancel"),
                destructive: true,
                onConfirm: {
                    confirmingStartOver = false
                    Task { await model.startOver() }
                },
                onDismiss: { confirmingStartOver = false }
            )
            .presentationBackground(.clear)
            .environment(\.mbTheme, theme)
            .environment(\.l10n, l10n)
            .environment(\.schoolDigits, digits)
            .environment(\.layoutDirection, direction)
        }
    }

    private var menu: some View {
        Menu {
            Button(l10n.t("demo-bar-mailbox"), action: openMailbox)
            Button(l10n.t("demo-bar-start-over")) { confirmingStartOver = true }
        } label: {
            MbIconImage(name: "ellipsis-vertical", size: Tokens.Size.iconLg, color: model.isBusy ? theme.colors.stone : theme.colors.fg)
                .frame(minWidth: Tokens.Size.touchTarget, minHeight: Tokens.Size.touchTarget)
                .contentShape(Rectangle())
        }
        .disabled(model.isBusy)
        .accessibilityLabel(l10n.t("demo-bar-menu"))
    }

    private var roles: some View {
        LazyVStack(spacing: 0) {
            ForEach(model.personas) { persona in
                MbListRow(
                    primary: "\(persona.role) — \(persona.name)", secondary: persona.summary,
                    selected: persona.key == model.activePersona,
                    onTap: {
                        choosingRole = false
                        Task { await model.switchRole(persona.key) }
                    }
                )
            }
        }
    }

    private func text(of message: DemoMessage) -> String {
        switch message {
        case .fluent(let id): l10n.t(id)
        case .sentence(let sentence): sentence
        }
    }
}
#endif
