import SwiftUI

/// The box (030 FR-002 to FR-005): the sender's form and entries, or the director's queue and switches.
struct SuggestionsView: View {
    let app: AppModel
    @State var model: SuggestionsListModel
    let open: (SchoolRoute) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                if let access = model.access {
                    if access.canSend {
                        compose
                    }
                    if access.canReview {
                        HStack {
                            Text(verbatim: l10n.t("suggestions-board-title")).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                                .accessibilityAddTraits(.isHeader)
                            Spacer()
                            MbStatusChip(kind: .neutral, label: l10n.t("suggestions-directors-only"), showsIcon: false)
                        }
                        .padding(.horizontal, Tokens.Space.s4).padding(.top, Tokens.Space.s4)
                        MbSegmented(
                            options: [MbOption(id: "open", label: l10n.t("suggestions-open")), MbOption(id: "answered", label: l10n.t("suggestions-answered"))],
                            selectedId: model.answered ? "answered" : "open"
                        ) { id in Task { await model.show(answered: id == "answered") } }
                        .padding(Tokens.Space.s4)
                        Text(verbatim: l10n.t(model.answered ? "suggestions-newest-first" : "suggestions-oldest-first"))
                            .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                            .padding(.horizontal, Tokens.Space.s4).padding(.bottom, Tokens.Space.s2)
                    } else {
                        MbSectionHeader(text: l10n.t("suggestions-mine"))
                    }
                }
                if let failure = model.failure {
                    MbBanner(
                        kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                        onAction: { Task { await model.reload() } }
                    )
                    .padding(Tokens.Space.s4)
                }
                if model.items.isEmpty, model.loading {
                    MbSkeleton(rows: 3).padding(Tokens.Space.s4)
                } else if model.items.isEmpty, model.failure == nil, model.access != nil {
                    MbEmptyState(text: l10n.t("suggestions-empty"), icon: "inbox").frame(maxWidth: .infinity, minHeight: 200)
                }
                if !model.items.isEmpty {
                    MbListCard {
                        ForEach(model.items, id: \.id) { item in row(item, last: item.id == model.items.last?.id) }
                    }
                    .environment(\.mbRowWraps, true)
                    .padding(.horizontal, Tokens.Space.s4)
                }
                if model.next != nil {
                    MbButton(l10n.t("suggestions-more"), variant: .secondary, size: .wide, enabled: !model.loading) { Task { await model.more() } }
                        .padding(Tokens.Space.s4)
                }
                if let access = model.access, access.canReview { participation(access) }
            }
        }
        .background(theme.colors.bg)
        .refreshable { await model.reload() }
        .task {
            model.draft.keepsContext()
            await model.reload()
        }
        .onChange(of: app.navigationScopeID) { model.draft.keepsContext() }
    }

    private var compose: some View {
        @Bindable var draft = model.draft
        let count = SuggestionText.count(draft.text)
        let sender = [
            app.context?.school.name,
            app.context.map { roleAndPerson(role: $0.role, person: app.personName, formOfAddress: app.formOfAddress, l10n) },
        ].compactMap { $0 }.joined(separator: " · ")
        let left = SuggestionText.max - count
        let tooLong = count > SuggestionText.max ? l10n.t("suggestions-error-text") : nil
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if draft.sent { MbBanner(kind: .success, text: l10n.t("suggestions-sent")) }
            Text(verbatim: l10n.t(app.formOfAddress == "f" ? "suggestions-prompt-female" : "suggestions-prompt-male"))
                .mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
            Group {
                Text(verbatim: sender)
                Text(verbatim: l10n.t("suggestions-privacy"))
                Text(verbatim: l10n.t("suggestions-warning"))
            }
            .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            if let failure = draft.failure, failure.fieldMessage("text") == nil {
                MbBanner(kind: .error, text: failure.userMessage(l10n))
            }
            MbTextArea(label: l10n.t("suggestions-field"), text: $draft.text, error: tooLong ?? draft.failure?.fieldMessage("text"))
                .accessibilityIdentifier("suggestions.text")
            Text(verbatim: l10n.t("register-remaining", isolate(digits.format(String(left)))))
                .mbText(theme.type.caption).monospacedDigit()
                .foregroundStyle(left < 0 ? theme.colors.absent : theme.colors.fg2)
            MbButton(l10n.t("suggestions-send"), size: .wide, loading: draft.sending, enabled: draft.canSend) { Task { await model.send() } }
                .accessibilityIdentifier("suggestions.send")
        }
        .padding(Tokens.Space.s4)
    }

    private func row(_ item: SugWire.Suggestion, last: Bool) -> some View {
        let author = item.authorName.map { name in
            roleAndPerson(role: item.authorRole ?? "", person: name, formOfAddress: nil, l10n)
        }
        let moment = suggestionMoment(item.sentAt, app: app, l10n: l10n, digits: digits)
        // The director's row names the author first; an author's own row leads with the text.
        let named = item.authorName != nil
        return MbListRow(
            primary: named ? isolate(item.authorName ?? "") : isolate(item.text),
            secondary: named ? "\([item.authorRole.map { roleAndPerson(role: $0, person: "", formOfAddress: nil, l10n) }, moment].compactMap { $0 }.joined(separator: " · "))\n\(isolate(item.text))" : moment,
            showDivider: !last,
            onTap: { open(SchoolRoute(.Suggestions, id: item.id)) },
            trailing: {
                VStack(alignment: .trailing, spacing: Tokens.Space.s1) {
                    if item.unseen { MbStatusChip(kind: .late, label: l10n.t("suggestions-unseen")) }
                    MbStatusChip(kind: .neutral, label: l10n.t("suggestions-state-\(item.state.rawValue)"))
                }
            }
        )
    }

    private func participation(_ access: SugWire.Access) -> some View {
        @Bindable var model = model
        let shown = model.choice ?? (access.staffEnabled, access.guardiansEnabled)
        let staff = Binding(get: { shown.0 }, set: { model.choice = ($0, shown.1) })
        let guardians = Binding(get: { shown.1 }, set: { model.choice = (shown.0, $0) })
        let reasonError = model.choiceFailure?.fieldMessage("reason")
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbSectionHeader(text: l10n.t("suggestions-who"))
            Text(verbatim: l10n.t("suggestions-who-teachers")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            MbSwitch(label: l10n.t("suggestions-who-staff"), isOn: staff)
            MbSwitch(label: l10n.t("suggestions-who-guardians"), isOn: guardians)
            MbTextField(label: l10n.t("suggestions-reason"), text: $model.reason)
            if let failure = model.choiceFailure { MbBanner(kind: .error, text: reasonError ?? failure.userMessage(l10n)) }
            if model.choiceSaved { MbBanner(kind: .success, text: l10n.t("suggestions-who-saved")) }
            MbButton(
                l10n.t("suggestions-who-save"), variant: .secondary, size: .wide, loading: model.saving,
                enabled: SuggestionText.valid(model.reason)
            ) { Task { await model.saveParticipation() } }
        }
        .padding(Tokens.Space.s4)
    }
}

/// The school's local date and time of a server moment, in the school's digits.
@MainActor
private func suggestionMoment(_ date: Date, app: AppModel, l10n: L10n, digits: SchoolDigits) -> String {
    formatMoment(
        date.ISO8601Format(), zone: app.context?.school.timezone ?? "", language: l10n.language.rawValue,
        monthNames: app.context?.school.monthNames, digits: digits
    )
}

/// One suggestion with every dated action; opening it marks an author's answer seen (FR-004 to FR-006).
struct SuggestionDetailView: View {
    let app: AppModel
    @State var model: SuggestionDetailModel

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @State private var deciding = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let failure = model.failure {
                    MbBanner(
                        kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                        onAction: { Task { await model.load() } }
                    )
                }
                if model.stale { MbBanner(kind: .warning, text: l10n.t("suggestions-stale")) }
                if model.saved { MbBanner(kind: .success, text: l10n.t("suggestions-decision-saved")) }
                if let item = model.item {
                    entry(item)
                    if model.canReview { actions(item) }
                } else if model.failure == nil {
                    MbSkeleton(rows: 3)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .task { await model.load() }
        .onChange(of: model.saved) { _, saved in if saved { deciding = false } }
        .mbBottomSheet(isPresented: $deciding, title: l10n.t(sheetTitle), detents: [.fraction(0.9)]) {
            decisionForm
        } footer: {
            MbButton(
                l10n.t("suggestions-save"), size: .wide, loading: model.acting,
                enabled: SuggestionText.valid(model.explanation) && (!model.decided || SuggestionText.valid(model.reason))
            ) { Task { await model.decide() } }
            .accessibilityIdentifier("suggestions.confirm")
        }
    }

    private var sheetTitle: String {
        model.decided ? "suggestions-correct" : model.decision == "adopted" ? "suggestions-action-adopt" : "suggestions-action-defer"
    }

    @ViewBuilder private func entry(_ item: SugWire.Suggestion) -> some View {
        MbListCard {
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                HStack {
                    if let name = item.authorName {
                        Text(verbatim: isolate(name)).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    }
                    Spacer()
                    MbStatusChip(kind: .neutral, label: l10n.t("suggestions-state-\(item.state.rawValue)"), showsIcon: false)
                }
                small([
                    item.authorName == nil ? nil : roleAndPerson(role: item.authorRole ?? "", person: "", formOfAddress: nil, l10n),
                    suggestionMoment(item.sentAt, app: app, l10n: l10n, digits: digits),
                ].compactMap { $0 }.joined(separator: " · "))
                typed(item.text)
            }
            .frame(maxWidth: .infinity, alignment: .leading).padding(Tokens.Space.s4)
        }
        if let events = item.events, !events.isEmpty {
            MbSectionHeader(text: l10n.t("suggestions-reply"))
            ForEach(Array(events.enumerated()), id: \.offset) { _, event in
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    small("\(l10n.t("suggestions-state-\(event.state)")) · \(suggestionMoment(event.at, app: app, l10n: l10n, digits: digits))")
                    if let explanation = event.explanation { typed(explanation) }
                    if let reason = event.correctionReason {
                        small("\(l10n.t("suggestions-correction-reason")): \(isolate(reason))")
                    }
                }
                MbHairline()
            }
        }
    }

    @ViewBuilder private func actions(_ item: SugWire.Suggestion) -> some View {
        MbSectionHeader(text: l10n.t("suggestions-follow-up"))
        small(l10n.t("suggestions-private-reply"))
        if item.state == .received {
            MbButton(l10n.t("suggestions-start-review"), variant: .secondary, size: .wide, enabled: !model.acting) { Task { await model.startReview() } }
        }
        if model.decided {
            MbButton(l10n.t("suggestions-correct"), variant: .secondary, size: .wide) { deciding = true }
        } else {
            HStack(spacing: Tokens.Space.s2) {
                MbButton(l10n.t("suggestions-action-defer"), variant: .secondary, size: .wide) { choose("deferred") }
                    .accessibilityIdentifier("suggestions.defer")
                MbButton(l10n.t("suggestions-action-adopt"), size: .wide) { choose("adopted") }
                    .accessibilityIdentifier("suggestions.adopt")
            }
        }
    }

    private func choose(_ decision: String) {
        model.decision = decision
        deciding = true
    }

    /// The decision sheet (FR-030): a private explanation, and for a correction its reason. Adopting is a commitment.
    private var decisionForm: some View {
        @Bindable var model = model
        let explanationError = model.actionFailure?.fieldMessage("explanation")
        let reasonError = model.actionFailure?.fieldMessage("correctionReason")
        let left = SuggestionText.max - SuggestionText.count(model.explanation)
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            small(l10n.t(model.decision == "adopted" ? "suggestions-adopt-note" : "suggestions-defer-note"))
            if model.decided {
                MbSegmented(
                    options: ["adopted", "deferred"].map { MbOption(id: $0, label: l10n.t("suggestions-state-\($0)")) },
                    selectedId: model.decision
                ) { model.decision = $0 }
            }
            // Counted in code points, as the school does: the component's own limit counts letters with their marks as one.
            MbTextArea(
                label: l10n.t("suggestions-explanation"), text: $model.explanation,
                error: left < 0 ? l10n.t("suggestions-error-explanation") : explanationError
            )
            Text(verbatim: l10n.t("register-remaining", isolate(digits.format(String(left)))))
                .mbText(theme.type.caption).monospacedDigit().foregroundStyle(left < 0 ? theme.colors.absent : theme.colors.fg2)
            if model.decided {
                MbTextField(label: l10n.t("suggestions-correction-reason"), text: $model.reason)
                if let reasonError { MbFieldMessage(text: reasonError, isError: true) }
            }
            if let failure = model.actionFailure, explanationError == nil, reasonError == nil {
                MbBanner(kind: .error, text: failure.userMessage(l10n))
            }
        }
        .padding(Tokens.Space.s4)
    }

    private func small(_ text: String) -> some View {
        Text(verbatim: text).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
    }

    /// Typed text reads in its own direction, whatever the screen's language.
    private func typed(_ text: String) -> some View {
        Text(verbatim: isolate(text)).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

@MainActor
enum SuggestionsPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .Suggestions, let id = context.app.context?.membershipId else { return nil }
        let app = context.app
        let service = LiveSuggestionsService(client: app.api.suggestions, membershipId: id)
        if let suggestionId = context.route.id {
            return AnyView(SuggestionDetailView(app: app, model: SuggestionDetailModel(service: service, id: suggestionId)))
        }
        let model = SuggestionsListModel(service: service) { [weak app] in app?.navigationScopeID }
        return AnyView(SuggestionsView(app: app, model: model, open: context.open))
    }
}
