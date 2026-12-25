import SwiftUI

/// The box (030 FR-002 to FR-005): the sender's form and entries, or the director's queue and switches.
struct SuggestionsView: View {
    let app: AppModel
    let source: any QueueSource
    /// Kept with the Messages segment (028 FR-036).
    @MbKept private var model: SuggestionsListModel
    let open: (SchoolRoute) -> Void

    init(app: AppModel, source: any QueueSource, model: SuggestionsListModel, open: @escaping (SchoolRoute) -> Void) {
        self.app = app
        self.source = source
        _model = MbKept(wrappedValue: model, "suggestions")
        self.open = open
    }

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    @State private var settingsOpen = false

    var body: some View {
        VStack(spacing: 0) {
            // The Messages segment names the box, so a reviewer's list starts with the settings (028 FR-033).
            if model.access?.canReview == true {
                MessagesFilterBar(chips: [], selectedId: nil, onSelect: { _ in }) {
                    Button { settingsOpen = true } label: { MessagesSettingsIcon() }
                        .buttonStyle(.plain)
                        .accessibilityLabel(l10n.t("suggestions-who"))
                        .accessibilityIdentifier("suggestions.settings")
                }
                MbHairline()
            }
            // Which view the list opens on depends on who asks, so it waits for the school's answer.
            if let access = model.access {
                list(access)
            } else {
                ScrollView {
                    if let failure = model.failure {
                        MbBanner(
                            kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                            onAction: { Task { await model.reload() } }
                        )
                        .padding(Tokens.Space.s4)
                    } else {
                        MbSkeleton(rows: 3).padding(Tokens.Space.s4)
                    }
                }
            }
        }
        .background(theme.colors.bg)
        .mbBottomSheet(isPresented: $settingsOpen, title: l10n.t("suggestions-who"), detents: [.medium]) {
            if let access = model.access { participation(access) }
        }
        .mbLoad(owner: model, refreshable: false) {
            model.draft.keepsContext()
            await model.reload()
            return model.failure == nil
        }
        .onChange(of: app.navigationScopeID) { model.draft.keepsContext() }
    }

    private func list(_ access: SugWire.Access) -> some View {
        var views = [
            ("open", l10n.t("suggestions-open")), ("answered", l10n.t("suggestions-answered")),
            ("all", l10n.t("behaviour-filter-all")),
        ]
        // A sender's own entries open on all.
        if !access.canReview { views.insert(views.removeLast(), at: 0) }
        return QueueView<SugWire.Suggestion>(
            source: source, path: "/suggestions", views: views, filters: [],
            searchLabel: l10n.t("suggestions-search"), emptyText: l10n.t("suggestions-empty"),
            printName: l10n.t("suggestions-title"),
            onOpen: { open(SchoolRoute(.Suggestions, id: $0.id)) },
            header: { _ in
                guard access.canSend || !access.canReview else { return nil }
                return AnyView(VStack(alignment: .leading, spacing: 0) {
                    if access.canSend { compose }
                    if !access.canReview { MbSectionHeader(text: l10n.t("suggestions-mine")) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                // The data view insets its header; these blocks bring their own inset.
                .padding(.horizontal, -Tokens.Space.s3))
            },
            onRefresh: { await model.reload() },
            refresh: model.sends,
            row: { item, _ in
                let moment = suggestionMoment(item.sentAt, app: app, l10n: l10n, digits: digits)
                return (item.id, MbDataRow(
                    id: item.id, title: isolate(item.title ?? item.text),
                    second: [moment, item.authorName.map(isolate)].compactMap { $0 }.joined(separator: " · "),
                    chip: item.unseen
                        ? MbDataChip(kind: .late, label: l10n.t("suggestions-unseen"))
                        : MbDataChip(kind: .neutral, label: l10n.t("suggestions-state-\(item.state.rawValue)")),
                    menu: [MbDataAction(label: l10n.t("suggestions-open-one"), icon: "eye") {
                        open(SchoolRoute(.Suggestions, id: item.id))
                    }]
                ))
            }
        )
    }

    private var compose: some View {
        @Bindable var draft = model.draft
        let count = SuggestionText.count(draft.text)
        let left = SuggestionText.max - count
        let tooLong = count > SuggestionText.max ? l10n.t("suggestions-error-text") : nil
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if draft.sent { MbBanner(kind: .success, text: l10n.t("suggestions-sent")) }
            Text(verbatim: l10n.t(app.formOfAddress == "f" ? "suggestions-prompt-female" : "suggestions-prompt-male"))
                .mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
            Group {
                Text(verbatim: l10n.t("suggestions-privacy"))
                Text(verbatim: l10n.t("suggestions-warning"))
            }
            .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            if let failure = draft.failure, failure.fieldMessage("text") == nil {
                MbBanner(kind: .error, text: failure.userMessage(l10n))
            }
            InboxTitleField(text: $draft.title)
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

    private func participation(_ access: SugWire.Access) -> some View {
        @Bindable var model = model
        let shown = model.choice ?? (access.staffEnabled, access.guardiansEnabled)
        let staff = Binding(get: { shown.0 }, set: { model.choice = ($0, shown.1) })
        let guardians = Binding(get: { shown.1 }, set: { model.choice = (shown.0, $0) })
        let reasonError = model.choiceFailure?.fieldMessage("reason")
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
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
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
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
                if let title = item.title { typed(title) }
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
        return AnyView(SuggestionsView(
            app: app, source: LiveQueueSource(api: app.api, membershipId: id), model: model, open: context.open
        ))
    }
}
