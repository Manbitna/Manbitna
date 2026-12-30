import SwiftUI
import Workspace001

// Operator access on the phone (053 T030; Android `operator/OperatorScreens.kt`). Accesses are opened on
// the web console; here the operator picks one, then who to be.

private func levelLabel(_ level: String, _ l10n: L10n) -> String {
    l10n.t(level == "read" ? "support-level-read" : "support-level-act")
}

/// The bar every screen of a support session wears (FR-006): where, who, what, since when, and the ways out.
/// It wraps the school's screens so that its confirmation covers them, not just the bar.
struct SupportFrame<Content: View>: View {
    let app: AppModel
    @ViewBuilder let content: () -> Content

    @State private var confirming = false
    @WrittenDates private var dates
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(spacing: 0) {
            bar
            content()
        }
        .mbDialog(
            isPresented: $confirming, title: l10n.t("support-end"), message: l10n.t("support-end-body"),
            confirmLabel: l10n.t("support-end"), destructive: true
        ) {
            guard let id = app.support?.accessId else { return }
            let api = app.api
            Task {
                await app.leaveSupport {
                    _ = try? await api.workspace.endOperatorAccess(path: .init(accessId: id)).noContent
                }
            }
        }
    }

    @ViewBuilder private var bar: some View {
        if app.inSupport, let support = app.support, let context = app.context {
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                Text(verbatim: "\(context.school.name) · " + l10n.t(
                    "support-bar-as", app.personName ?? "", levelLabel(support.level, l10n),
                    "\(dates.day(String(support.openedAt.prefix(10)))) \(isolate(dates.digits.format(String(support.openedAt.dropFirst(11).prefix(5)))))"
                ))
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg)
                HStack(spacing: Tokens.Space.s2) {
                    MbButton(l10n.t("support-bar-switch"), variant: .quiet) { Task { await app.leaveSupport() } }
                    MbButton(l10n.t("support-bar-end"), variant: .quiet) { confirming = true }
                }
            }
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.top, Tokens.Space.s2)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(theme.colors.raised)
            .overlay(alignment: .bottom) { Rectangle().fill(theme.colors.absent).frame(height: 2) }
        }
    }
}

/// What a signed-in account with no school sees when it is an operator's. `fallback` is what anyone else sees.
struct OperatorView<Fallback: View>: View {
    let app: AppModel
    @ViewBuilder let fallback: () -> Fallback

    @State private var accesses: [Components.Schemas.OperatorAccess]?
    @State private var members: [Components.Schemas.OperatorMember] = []
    @State private var chosen: Components.Schemas.OperatorAccess?
    @State private var search = ""
    @State private var failure: APIError?
    @State private var notOperator = false
    @State private var attempt = 0

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        if notOperator {
            fallback()
        } else {
            list
        }
    }

    private var list: some View {
        VStack(spacing: 0) {
            MbTopBar(title: chosen?.schoolNameAr ?? l10n.t("ops-access-title")) {
                if chosen != nil {
                    MbIconButton(icon: "x", label: l10n.t("action-cancel")) {
                        chosen = nil
                        search = ""
                        members = []
                    }
                }
                MbIconButton(icon: "log-out", label: l10n.t("action-sign-out")) { Task { await app.signOut() } }
            }
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    if failure != nil {
                        MbBanner(kind: .error, text: l10n.t("sync-failed"))
                        MbButton(l10n.t("sync-retry"), variant: .secondary) { attempt += 1 }
                    }
                    if let chosen {
                        picker(chosen)
                    } else if let accesses {
                        if accesses.isEmpty { MbEmptyState(text: l10n.t("ops-access-app-empty"), icon: "school") }
                        ForEach(accesses, id: \.accessId) { access in
                            MbListRow(
                                primary: access.schoolNameAr,
                                secondary: "\(levelLabel(access.level.rawValue, l10n)) · \(access.reason)",
                                onTap: { self.chosen = access }
                            )
                        }
                    }
                }
                .padding(Tokens.Space.s4)
            }
        }
        .background(theme.colors.bg)
        .task(id: attempt) { await ask { accesses = try await app.api.workspace.listOperatorAccesses().ok.body.json } }
        .task(id: "\(chosen?.accessId ?? "") \(attempt) \(search)") {
            guard let id = chosen?.accessId else { return }
            if !search.isEmpty { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled else { return }
            let q = search.trimmingCharacters(in: .whitespacesAndNewlines)
            await ask {
                members = try await app.api.workspace.listOperatorMembers(
                    path: .init(accessId: id), query: .init(q: q.isEmpty ? nil : q)
                ).ok.body.json
            }
        }
    }

    @ViewBuilder private func picker(_ access: Components.Schemas.OperatorAccess) -> some View {
        MbButton(l10n.t("ops-access-as-support"), size: .wide) { enter(access, nil) }
        MbTextField(label: l10n.t("ops-access-search"), text: $search)
        ForEach(members, id: \.membershipId) { member in
            let note: String? = member.status == "invited" ? l10n.t("ops-access-member-invited")
                : member.hasAccount ? nil : l10n.t("ops-access-member-no-account")
            MbListRow(
                primary: member.name,
                secondary: [roleTitle(member.role, formOfAddress: nil, l10n), note].compactMap { $0 }.joined(separator: " · "),
                onTap: { enter(access, member.membershipId) }
            )
        }
    }

    private func enter(_ access: Components.Schemas.OperatorAccess, _ membershipId: String?) {
        let id = access.accessId
        Task {
            await ask {
                let session = try await app.api.workspace.enterOperatorAccess(
                    path: .init(accessId: id), body: .json(.init(membershipId: membershipId, client: .ios))
                ).created.body.json
                await app.enterSupport(token: session.token, membershipId: session.membershipId)
            }
        }
    }

    /// `403` means this account is nobody's operator: show what anyone without a school sees.
    private func ask(_ call: @MainActor () async throws -> Void) async {
        failure = nil
        do {
            try await call()
        } catch {
            guard !Task.isCancelled else { return }
            let apiError = APIError.from(error)
            if case .problem(let problem) = apiError, problem.status == 403 {
                notOperator = true
            } else {
                failure = apiError
            }
        }
    }
}
