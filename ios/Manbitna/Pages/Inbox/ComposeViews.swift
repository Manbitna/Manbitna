import QuickLook
import Inbox005
import Observation
import SwiftUI

// Drafts and the compose screen. Ported from `inbox/ComposeNoticeScreen.kt`; the durable, encrypted
// copy of an unsent notice is `DraftRecovery` (research R14, 005).

extension NoticeDraftContent {
    init(_ content: InboxSchemas.DraftContent) {
        let selection = content.selection
        self.init(
            body: content.body,
            selection: NoticeDraftSelection(
                mode: NoticeDraftSelection.Mode(rawValue: selection.mode.rawValue) ?? .groups,
                staffMembershipIds: selection.staffMembershipIds,
                groupIds: selection.groupIds,
                groupRecipients: selection.groupRecipients.flatMap { NoticeDraftSelection.GroupRecipients(rawValue: $0.rawValue) },
                studentIds: selection.studentIds
            ),
            flags: NoticeDraftFlags(
                important: content.flags.important, requestAcknowledgement: content.flags.requestAcknowledgement,
                pinUntil: content.flags.pinUntil, discussionEnabled: content.flags.discussionEnabled
            ),
            title: content.title
        )
    }

    /// What the school receives. A blank list stays absent, so a mode that needs none sends none.
    var generated: InboxSchemas.DraftContent {
        InboxSchemas.DraftContent(
            title: title,
            body: body,
            selection: InboxSchemas.Selection(
                mode: .init(rawValue: selection.mode.rawValue) ?? .groups,
                staffMembershipIds: selection.staffMembershipIds,
                groupIds: selection.groupIds,
                groupRecipients: selection.groupRecipients.flatMap { .init(rawValue: $0.rawValue) },
                studentIds: selection.studentIds
            ),
            flags: InboxSchemas.Flags(
                important: flags.important, requestAcknowledgement: flags.requestAcknowledgement, pinUntil: flags.pinUntil,
                discussionEnabled: flags.discussionEnabled
            )
        )
    }

    /// A new notice for a group: nothing chosen yet.
    static let blank = NoticeDraftContent(
        body: "", selection: NoticeDraftSelection(mode: .groups),
        flags: NoticeDraftFlags(important: false, requestAcknowledgement: false, pinUntil: nil)
    )

    /// A blank notice addressed as a Spotlight `compose` target says (044 FR-017): `groups` with `recipients`, or one
    /// pupil's guardians (`student`). Nil when the query names no audience.
    static func spotlight(_ query: [String: String]) -> NoticeDraftContent? {
        var content = blank
        if let groups = query["groups"]?.split(separator: ",").map(String.init), !groups.isEmpty {
            content.selection = NoticeDraftSelection(
                mode: .groups, groupIds: groups, groupRecipients: query["recipients"].flatMap(NoticeDraftSelection.GroupRecipients.init)
            )
        } else if let student = query["student"] {
            content.selection = NoticeDraftSelection(mode: .pupils, studentIds: [student])
        } else if query["discussion"] != "1" {
            return nil
        }
        if query["discussion"] == "1" { content.flags.discussionEnabled = true }
        return content
    }
}

/// The notice being composed: its content, the school's draft (id and revision) once the first save
/// reached it, and what is in flight. Saves are retry-safe: a save keeps its command key until the school
/// answers, so a lost answer never makes two drafts.
@Observable @MainActor
final class ComposeModel {
    struct PendingSave: Equatable {
        var content: NoticeDraftContent
        var key: String
    }

    struct Edit: Equatable {
        var content: NoticeDraftContent
        var id: String?
        var revision: Int?
        var dirty = false
        var pendingSave: PendingSave?
        var publishKey: String?
        var preview: InboxSchemas.Preview?
    }

    private(set) var edit: Edit?
    private(set) var saved = false
    /// The person wrote or chose something here.
    @ObservationIgnored private var touched = false
    /// The pupils' names of a selected-pupils draft, from the preview (`pupils[].label`); nil until read.
    private(set) var pupilNames: [String]?
    /// The id of the notice, once published.
    private(set) var publishedId: String?
    let actions: InboxActions
    let routeId: String?
    /// A new notice's audience chosen in Spotlight (044 FR-017); applied only to a blank new notice.
    let initial: NoticeDraftContent?
    @ObservationIgnored private let service: any InboxService
    @ObservationIgnored private let recovery: DraftRecovery

    /// `routeId` is the draft being edited, or nil for a new notice (its own slot in `recovery`).
    init(service: any InboxService, recovery: DraftRecovery, routeId: String?, actions: InboxActions, initial: NoticeDraftContent? = nil) {
        self.service = service
        self.recovery = recovery
        self.routeId = routeId
        self.actions = actions
        self.initial = initial
    }

    nonisolated static func isValidPin(_ pin: String?) -> Bool {
        guard let pin, !pin.isEmpty else { return true }
        return LocalDate(iso: pin) != nil
    }

    var canEdit: Bool { (quiet || !actions.busy) && edit?.publishKey == nil }
    /// A save on its own is under way: it never takes the field from someone still typing.
    private(set) var quiet = false
    /// FR-037: a notice is never sent to nobody; selected pupils have a refusal of their own (FR-030).
    var reachesNobody: Bool { edit?.preview?.recipientCount == 0 && edit?.content.selection.mode != .pupils }
    var pinIsValid: Bool { Self.isValidPin(edit?.content.flags.pinUntil) }

    /// What is on this phone for the slot, else a blank (or Spotlight-prefilled) notice, else the school's draft. Unsent
    /// edits on this phone win over a prefill (FR-002); a prefill is not an edit, so nothing is saved until one is made.
    func start() async {
        guard edit == nil else { return }
        if let draft = recovery.load(routeId: routeId) {
            edit = Edit(content: draft.content, id: draft.noticeId, revision: draft.revision, dirty: draft.dirty)
            await loadPupilNames()
        } else if routeId == nil {
            edit = Edit(content: initial ?? .blank)
        } else {
            await loadExisting()
        }
    }

    func loadExisting() async {
        guard let routeId else { return }
        await actions.perform { [self] in
            let draft = try await service.draft(routeId)
            update(Edit(content: NoticeDraftContent(draft.content), id: draft.id, revision: draft.revision))
        }
        await loadPupilNames()
    }

    /// A selected-pupils draft shows its pupils read-only; the names come from the saved draft's preview, the same
    /// read for a teacher and the office. Without them the count alone is shown.
    func loadPupilNames() async {
        guard let current = edit, current.content.selection.mode == .pupils, let id = current.id, pupilNames == nil else { return }
        if let preview = try? await service.preview(draft: id) { pupilNames = preview.pupils?.map(\.label) }
    }

    /// The person changed the content: it is dirty, the preview no longer matches, and the copy on this
    /// phone is rewritten.
    func change(_ content: NoticeDraftContent) {
        // A text field echoes the value it was given: that is not an edit, and counting it as one would
        // re-save the draft after every save.
        guard var current = edit, content != current.content else { return }
        saved = false
        touched = true
        current.content = content
        current.dirty = true
        current.preview = nil
        update(current)
    }

    /// Saves everything not yet at the school, then optionally asks for the audience preview.
    func persist(preview wantsPreview: Bool) async {
        await actions.perform { [self] in
            quiet = !wantsPreview
            guard var value = edit else { return }
            while value.id == nil || value.dirty || value.pendingSave != nil {
                let pending = value.pendingSave ?? PendingSave(content: value.content, key: InboxActions.commandKey())
                var marked = value
                marked.pendingSave = pending
                update(marked)
                let draft: InboxSchemas.Draft
                do {
                    if let id = value.id, let revision = value.revision {
                        draft = try await service.saveDraft(
                            id, InboxSchemas.DraftUpdate(expectedRevision: revision, content: pending.content.generated), key: pending.key
                        )
                    } else {
                        draft = try await service.createDraft(pending.content.generated, key: pending.key)
                    }
                } catch {
                    // A refusal is final for this command: the next save starts a new one.
                    if case .problem(let problem) = APIError.from(error), (400...499).contains(problem.status) {
                        var cleared = edit ?? value
                        cleared.pendingSave = nil
                        update(cleared)
                    }
                    throw error
                }
                // What was typed while the save was under way is in the model, not in `value`.
                let latest = edit?.content ?? value.content
                let hasNewEdits = latest != pending.content
                var saved = NoticeDraftContent(draft.content)
                saved.title = latest.title
                value = Edit(
                    content: hasNewEdits ? latest : saved,
                    id: draft.id, revision: draft.revision, dirty: hasNewEdits
                )
                update(value)
            }
            saved = true
            if wantsPreview, let id = value.id {
                var previewed = value
                previewed.preview = try await service.preview(draft: id)
                update(previewed)
            }
        }
    }

    /// Saves the pending edits 850 ms after the last change, as Android does.
    func autosaveWhenQuiet(delay: Duration = .milliseconds(850)) async {
        // FR-038: an empty new composer saves nothing by itself.
        guard let current = edit, current.id != nil || current.content.isWritten, current.dirty, pinIsValid, current.pendingSave == nil, !actions.busy else { return }
        try? await Task.sleep(for: delay)
        guard !Task.isCancelled else { return }
        await persist(preview: false)
    }

    /// Publishes the previewed audience. The command key is kept, so a lost answer is retried safely.
    func publish() async {
        guard let value = edit, let preview = value.preview, let id = value.id, !reachesNobody else { return }
        TelemetryHub.current.action("send")
        var pending = value
        let key = value.publishKey ?? InboxActions.commandKey()
        pending.publishKey = key
        await actions.perform { [self] in
            quiet = false
            update(pending)
            do {
                let ref = try await service.publish(
                    draft: id, InboxSchemas.Publish(draftRevision: preview.draftRevision, audienceDigest: preview.audienceDigest), key: key
                )
                recovery.clear(routeId: routeId)
                recovery.clear(routeId: id)
                if recovery.load(routeId: nil)?.noticeId == id { recovery.clear(routeId: nil) }
                publishedId = ref.id
            } catch {
                if case .problem(let problem) = APIError.from(error), (400...499).contains(problem.status) {
                    var cleared = pending
                    cleared.preview = nil
                    cleared.publishKey = nil
                    update(cleared)
                }
                throw error
            }
        }
    }

    /// Back to editing from the review: the text stays, the preview goes.
    func discardPreview() {
        guard var current = edit, current.preview != nil else { return }
        current.preview = nil
        update(current)
    }

    /// After a revision conflict: the school's latest revision, keeping what the person typed.
    func reloadLatestKeepingEdits() async {
        guard let value = edit, let id = value.id else { return }
        await actions.perform { [self] in
            let current = try await service.draft(id)
            update(Edit(content: value.content, id: current.id, revision: current.revision, dirty: true))
        }
    }

    /// Leaving the screen. A new notice that already has a draft at the school is listed with the drafts, so
    /// its copy on this phone goes unless it holds edits the school has not seen.
    ///
    /// Text the school has not seen is saved after the screen is gone; until it answers, the text stays on this phone.
    /// True when what was written is in the drafts (005 FR-003, the message of FR-038).
    func close() async -> Bool {
        guard publishedId == nil, let current = edit, current.publishKey == nil else { return false }
        if current.id == nil, !current.content.isWritten {
            // An audience alone is not a notice: the next composer starts without one.
            recovery.clear(routeId: nil)
            return false
        }
        if current.dirty || current.pendingSave != nil {
            // The save the screen had under way ends with it.
            while actions.busy { try? await Task.sleep(for: .milliseconds(20)) }
            await persist(preview: false)
            return actions.error == nil && edit?.dirty == false
        }
        if routeId == nil { recovery.clear(routeId: nil) }
        return touched && current.content.isWritten
    }

    private var hasConflict: Bool {
        if case .problem(let problem) = actions.error { problem.status == 409 } else { false }
    }

    var offersReload: Bool { hasConflict && edit?.id != nil }

    private func update(_ new: Edit) {
        let pending = new.dirty || new.pendingSave != nil || new.publishKey != nil
        var slots: [String?] = [routeId]
        if let id = new.id, id != routeId { slots.append(id) }
        for slot in slots {
            if pending {
                _ = try? recovery.save(
                    content: new.content, noticeId: new.id, revision: new.revision, dirty: true, routeId: slot
                )
            } else {
                recovery.clear(routeId: slot)
            }
        }
        edit = new
    }
}

extension NoticeDraftContent {
    var isWritten: Bool { !(body + (title ?? "")).trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
}

extension NoticeDraftSelection {
    /// Groups are written to their guardians unless the person says otherwise (FR-038).
    var withRecipients: NoticeDraftSelection {
        guard mode == .groups, groupRecipients == nil else { return self }
        var next = self
        next.groupRecipients = .guardians
        return next
    }

    /// Whether an audience is picked: a new notice starts with none, and a restricted choice needs its targets (FR-015).
    var isChosen: Bool {
        switch mode {
        case .allStaff, .teachersOnly, .allGuardians: true
        case .selectedStaff: !(staffMembershipIds ?? []).isEmpty
        case .groups: groupRecipients != nil && !(groupIds ?? []).isEmpty
        case .pupils: !(studentIds ?? []).isEmpty
        }
    }
}

// MARK: Drafts list

struct DraftsView: View {
    let env: InboxEnv
    let onOpen: (String?) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        DraftsList(env: env, newDraft: true, onOpen: onOpen)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(theme.colors.bg)
            .navigationTitle(l10n.t("inbox-drafts"))
            .navigationBarTitleDisplayMode(.inline)
    }
}

// MARK: Options (groups, staff, families)

/// The school's choices for one audience part (`getInboxOptions`), page by page; `content` draws one
/// page and is called once per page loaded (Android `InboxOptions`).
struct InboxOptionsView<Content: View>: View {
    @State private var pager: InboxPager<InboxSchemas.Options>
    private let content: (InboxSchemas.Options) -> Content
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, kind: InboxOptionKind, @ViewBuilder content: @escaping (InboxSchemas.Options) -> Content) {
        self.content = content
        _pager = State(initialValue: InboxPager(actions: InboxActions(onFailure: env.onFailure)) { cursor in
            let page = try await env.service.options(kind, cursor: cursor)
            return ([page], page.nextCursor)
        })
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            InboxFeedback(actions: pager.actions, fallback: pager.loaded ? nil : { Task { await pager.reload() } })
            ForEach(Array(pager.items.enumerated()), id: \.offset) { _, page in content(page) }
            InboxMoreButton(pager: pager)
        }
        // The audience choices of a form: no pull (FR-037).
        .mbLoad(owner: pager, refreshable: false) { await pager.reload(); return pager.actions.error == nil }
    }
}

// MARK: Compose

struct ComposeNoticeView: View {
    let env: InboxEnv
    let onBack: () -> Void
    /// FR-037: where the office verifies the guardians a notice leaves out.
    let onVerify: () -> Void
    /// The text left behind reached the drafts.
    let onKept: () -> Void
    let onPublished: (String) -> Void

    @State private var model: ComposeModel
    @State private var picking = false
    /// The names of the groups and staff, for the audience in words.
    @State private var names: [String: String] = [:]
    @Environment(\.inviter) private var inviter
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    init(
        env: InboxEnv, routeId: String?, initial: NoticeDraftContent? = nil, onBack: @escaping () -> Void,
        onVerify: @escaping () -> Void = {}, onKept: @escaping () -> Void = {}, onPublished: @escaping (String) -> Void
    ) {
        self.env = env
        self.onBack = onBack
        self.onVerify = onVerify
        self.onKept = onKept
        self.onPublished = onPublished
        _model = State(initialValue: ComposeModel(
            service: env.service, recovery: env.recovery, routeId: routeId, actions: InboxActions(onFailure: env.onFailure),
            initial: initial
        ))
    }

    /// The audience choices of an office role, in the school's order.
    fileprivate static let modes: [NoticeDraftSelection.Mode] = [.allStaff, .teachersOnly, .selectedStaff, .allGuardians, .groups]

    private struct AutosaveKey: Equatable {
        var content: NoticeDraftContent?
        var dirty: Bool
    }

    var body: some View {
        InboxPage(title: l10n.t("inbox-compose"), onBack: onBack, pull: false) {
            if !model.quiet || model.actions.error != nil {
                InboxFeedback(actions: model.actions, fallback: model.edit == nil ? { Task { await model.loadExisting() } } : nil)
            }
            if let edit = model.edit { form(edit) }
        }
        .sheet(isPresented: $picking) {
            if let edit = model.edit {
                RecipientPicker(view: self, selection: edit.content.selection) { selection in
                    var next = edit.content
                    next.selection = selection
                    model.change(next)
                }
                .mbSheetRoot()
            }
        }
        .mbBottomSheet(
            isPresented: Binding(get: { model.edit?.preview != nil }, set: { if !$0 { model.discardPreview() } }),
            title: l10n.t("inbox-review-notice-title"), detents: [.fraction(0.9)]
        ) {
            if let preview = model.edit?.preview { review(preview, body: model.edit?.content.body ?? "") }
        } footer: {
            if let preview = model.edit?.preview { reviewButtons(preview) }
        }
        .mbLoad(owner: model, refreshable: false) { await model.start() }
        .task(id: AutosaveKey(content: model.edit?.content, dirty: model.edit?.dirty ?? false)) {
            await model.autosaveWhenQuiet()
        }
        .task(id: "\(model.edit?.content.selection.mode.rawValue ?? "")") { await loadNames() }
        .onChange(of: model.publishedId) { _, id in
            guard let id else { return }
            let count = model.edit?.preview?.recipientCount ?? 0
            inviter?.toast.show(digits.format(l10n.t("inbox-sent-to", count)))
            onPublished(id)
        }
        // Closed, swiped away or left by the back button alike.
        .onDisappear {
            Task { [model, inviter, onKept, l10n] in
                guard await model.close() else { return }
                inviter?.toast.show(l10n.t("inbox-draft-kept"))
                onKept()
            }
        }
    }

    private func loadNames() async {
        guard let mode = model.edit?.content.selection.mode, mode == .groups || mode == .selectedStaff else { return }
        var cursor: String?
        repeat {
            guard let page = try? await env.service.options(mode == .groups ? .groups : .staff, cursor: cursor) else { return }
            for group in page.groups { names[group.id] = group.label }
            for member in page.staff { names[member.membershipId] = member.label }
            cursor = page.nextCursor
        } while cursor != nil
    }

    @ViewBuilder private func form(_ edit: ComposeModel.Edit) -> some View {
        let content = edit.content
        let canEdit = model.canEdit
        InboxHeading(text: l10n.t("inbox-audience"))
        if content.selection.mode == .pupils {
            // Chosen on the web: shown as it is and never offered for change (005 FR-029, 028 FR-016).
            PupilsAudienceReadOnly(
                count: content.selection.studentIds?.count ?? 0, names: edit.preview?.pupils?.map(\.label) ?? model.pupilNames
            )
        } else {
            MbListCard {
                MbListRow(
                    primary: content.selection.isChosen ? summary(content.selection) : l10n.t("inbox-choose-recipients"),
                    secondary: content.selection.isChosen ? l10n.t("inbox-change-recipients") : nil,
                    showDivider: false, onTap: { picking = true },
                    leading: { MbIconTile(icon: "users") }, trailing: { MbChevron() }
                )
                .accessibilityIdentifier("compose.recipients")
            }
            .disabled(!canEdit)
        }
        // 054 FR-025: announcement or official discussion; the server refuses a discussion the school has off.
        MbSegmented(
            options: [
                MbOption(id: "notice", label: l10n.t("conversations-new-notice")),
                MbOption(id: "discussion", label: l10n.t("conversations-kind-discussion")),
            ],
            selectedId: content.flags.discussionEnabled == true ? "discussion" : "notice",
            enabled: canEdit && content.selection.mode != .pupils
        ) { id in
            var next = content
            next.flags.discussionEnabled = id == "discussion"
            model.change(next)
        }
        InboxTitleField(
            text: Binding(get: { content.title ?? "" }, set: { var next = content; next.title = $0.isEmpty ? nil : $0; model.change(next) }),
            enabled: canEdit
        )
        MbTextArea(
            label: l10n.t("inbox-body"),
            text: Binding(get: { content.body }, set: { var next = content; next.body = $0; model.change(next) }),
            maxChars: 4000, enabled: canEdit
        )
        InboxHeading(text: l10n.t("inbox-display-options"))
        MbCheckbox(
            label: l10n.t("inbox-important"),
            isOn: Binding(get: { content.flags.important }, set: { var next = content; next.flags.important = $0; model.change(next) }),
            enabled: canEdit
        )
        MbCheckbox(
            label: l10n.t("inbox-request-ack"),
            isOn: Binding(
                get: { content.flags.requestAcknowledgement },
                set: { var next = content; next.flags.requestAcknowledgement = $0; model.change(next) }
            ),
            enabled: canEdit
        )
        MbDateField(
            label: l10n.t("inbox-pin-until"),
            iso: Binding(
                get: { content.flags.pinUntil ?? "" },
                set: { var next = content; next.flags.pinUntil = $0.isEmpty ? nil : $0; model.change(next) }
            ),
            error: model.pinIsValid ? nil : l10n.t("problem-validation-failed"), optional: true
        )
        .disabled(!canEdit)
        if model.saved && !edit.dirty {
            InboxText(text: l10n.t("inbox-saved"))
        } else if edit.dirty {
            InboxText(text: l10n.t("inbox-pending"))
        }
        MbButtonRow {
            InboxButton(l10n.t("inbox-save"), enabled: canEdit && !model.actions.busy && model.pinIsValid) { Task { await model.persist(preview: false) } }
            MbButton(
                l10n.t("inbox-preview"), size: .wide,
                enabled: canEdit && !model.actions.busy && model.pinIsValid && content.selection.isChosen
                    && !content.body.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            ) { Task { await model.persist(preview: true) } }
        }
        if model.offersReload {
            InboxButton(l10n.t("inbox-reload-draft"), enabled: !model.actions.busy) { Task { await model.reloadLatestKeepingEdits() } }
        }
    }

    /// مراجعة الإعلان: what will go out, to whom, and the count after duplicates are removed.
    private func review(_ preview: InboxSchemas.Preview, body: String) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbListCard {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    Text(verbatim: preview.schoolName).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    if let selection = model.edit?.content.selection {
                        Text(verbatim: ([audienceLabel(selection)] + [preview.classLabels.joined(separator: "، ")]).filter { !$0.isEmpty }.joined(separator: " · "))
                            .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    }
                    MbStatusChip(kind: .neutral, label: l10n.t("inbox-preview-count", preview.recipientCount), showsIcon: false)
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(Tokens.Space.s4)
            }
            if model.reachesNobody { MbBanner(kind: .error, text: l10n.t("inbox-audience-nobody")) }
            if let left = preview.excludedUnverifiedCount, left > 0 {
                MbBanner(
                    kind: .warning, text: digits.format(l10n.t("inbox-excluded-unverified", left)),
                    actionLabel: env.office ? l10n.t("inbox-verify-guardians") : nil, onAction: env.office ? onVerify : nil
                )
            }
            MbListCard {
                Text(verbatim: body).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading).padding(Tokens.Space.s4)
            }
            InboxFeedback(actions: model.actions)
        }
        .padding(Tokens.Space.s4)
    }

    private func reviewButtons(_ preview: InboxSchemas.Preview) -> some View {
        MbButtonRow {
            MbButton(l10n.t("inbox-edit-notice"), variant: .secondary, size: .wide) { model.discardPreview() }
            MbButton(l10n.t("inbox-publish"), size: .wide, enabled: !model.actions.busy && !model.actions.canRetry && !model.reachesNobody) {
                Task { await model.publish() }
            }
            .accessibilityIdentifier("compose.confirm")
        }
    }

    private func summary(_ selection: NoticeDraftSelection) -> String {
        let ids: [String] = switch selection.mode {
        case .selectedStaff: selection.staffMembershipIds ?? []
        case .groups: selection.groupIds ?? []
        default: []
        }
        let known = ids.compactMap { names[$0] }
        let chosen = ids.isEmpty ? nil : known.count == ids.count ? known.joined(separator: "، ") : digits.format("\(ids.count)")
        return [audienceLabel(selection), chosen].compactMap { $0 }.joined(separator: " · ")
    }

    /// Who receives it: the recipient type of chosen groups, how many selected pupils, else the category (FR-039).
    private func audienceLabel(_ selection: NoticeDraftSelection) -> String {
        switch selection.mode {
        case .pupils: digits.format(l10n.t("inbox-audience-pupils-readonly", selection.studentIds?.count ?? 0))
        case .groups:
            switch selection.groupRecipients {
            case .guardians: l10n.t("inbox-guardians")
            case .students: l10n.t("inbox-students")
            case .both: l10n.t("inbox-both")
            case nil: modeLabel(.groups)
            }
        default: modeLabel(selection.mode)
        }
    }

    fileprivate func groups(_ selection: Binding<NoticeDraftSelection>, search: String) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbRadioGroup(
                legend: l10n.t("inbox-group-recipients"),
                options: [
                    MbOption(id: "guardians", label: l10n.t("inbox-guardians")),
                    MbOption(id: "students", label: l10n.t("inbox-students")),
                    MbOption(id: "both", label: l10n.t("inbox-both")),
                ],
                selectedId: selection.wrappedValue.groupRecipients?.rawValue
            ) { id in selection.wrappedValue.groupRecipients = NoticeDraftSelection.GroupRecipients(rawValue: id) }
            // Who receives it and which groups are two separate choices: a rule and a heading keep them apart.
            Rectangle().fill(theme.colors.line).frame(height: Tokens.Size.hair)
                .padding(.vertical, Tokens.Space.s3)
            Text(verbatim: l10n.t("inbox-groups")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
                .padding(.bottom, Tokens.Space.s1)
            InboxOptionsView(env: env, kind: .groups) { options in
                ForEach(options.groups.filter { ArabicSearch.matches($0.label, search) }, id: \.id) { group in
                    let selected = selection.wrappedValue.groupIds ?? []
                    MbCheckbox(
                        label: group.label,
                        isOn: Binding(
                            get: { selected.contains(group.id) },
                            set: { checked in
                                selection.wrappedValue.groupIds = checked ? selected + [group.id] : selected.filter { $0 != group.id }
                            }
                        )
                    )
                }
            }
        }
    }

    fileprivate func staff(_ selection: Binding<NoticeDraftSelection>, search: String) -> some View {
        InboxOptionsView(env: env, kind: .staff) { options in
            ForEach(options.staff.filter { ArabicSearch.matches($0.label, search) }, id: \.membershipId) { member in
                let selected = selection.wrappedValue.staffMembershipIds ?? []
                MbCheckbox(
                    label: member.label,
                    isOn: Binding(
                        get: { selected.contains(member.membershipId) },
                        set: { checked in
                            selection.wrappedValue.staffMembershipIds = checked
                                ? selected + [member.membershipId] : selected.filter { $0 != member.membershipId }
                        }
                    )
                )
            }
        }
    }

    fileprivate func modeLabel(_ mode: NoticeDraftSelection.Mode) -> String {
        switch mode {
        case .groups: l10n.t("inbox-groups")
        case .allStaff: l10n.t("inbox-all-staff")
        case .teachersOnly: l10n.t("inbox-teachers-only")
        case .selectedStaff: l10n.t("inbox-selected-staff")
        case .allGuardians: l10n.t("inbox-all-guardians")
        // Shown read-only by `PupilsAudienceReadOnly`, never chosen from a list.
        case .pupils: ""
        }
    }
}

/// اختر المستلمين: the five choices an office role has (a teacher's is groups), then the targets of the one picked.
/// Nothing is kept until تأكيد الاختيار, and إلغاء leaves the notice as it was (028 M07).
private struct RecipientPicker: View {
    let view: ComposeNoticeView
    let original: NoticeDraftSelection
    let onConfirm: (NoticeDraftSelection) -> Void

    @State private var selection: NoticeDraftSelection
    @State private var touched: Bool
    @State private var search = ""
    @Environment(\.dismiss) private var dismiss
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(view: ComposeNoticeView, selection: NoticeDraftSelection, onConfirm: @escaping (NoticeDraftSelection) -> Void) {
        self.view = view
        self.original = selection
        self.onConfirm = onConfirm
        _selection = State(initialValue: selection.withRecipients)
        _touched = State(initialValue: selection.isChosen || !view.env.office)
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text(verbatim: l10n.t("inbox-choose-recipients")).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                Button(l10n.t("action-cancel")) { dismiss() }.mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.mainText)
            }
            .padding(Tokens.Space.s4)
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    if view.env.office {
                        MbRadioGroup(
                            legend: l10n.t("inbox-audience"),
                            options: ComposeNoticeView.modes.map { MbOption(id: $0.rawValue, label: view.modeLabel($0)) },
                            selectedId: touched ? selection.mode.rawValue : nil
                        ) { id in
                            guard let mode = NoticeDraftSelection.Mode(rawValue: id) else { return }
                            touched = true
                            search = ""
                            selection = NoticeDraftSelection(mode: mode).withRecipients
                        }
                    } else {
                        InboxHeading(text: view.modeLabel(.groups))
                    }
                    if touched, selection.mode == .groups || selection.mode == .selectedStaff {
                        MbSearchField(label: l10n.t("inbox-search-recipients"), query: $search, clearLabel: l10n.t("action-close"))
                    }
                    if touched, selection.mode == .groups { view.groups($selection, search: search) }
                    if touched, selection.mode == .selectedStaff { view.staff($selection, search: search) }
                }
                .padding(Tokens.Space.s4)
            }
            MbHairline()
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                if touched, selection.mode == .groups, (selection.groupIds ?? []).isEmpty {
                    Text(verbatim: l10n.t("inbox-choose-one-class")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
                }
                MbButton(l10n.t("inbox-confirm-selection"), size: .wide, enabled: touched && selection.isChosen) {
                    onConfirm(selection)
                    dismiss()
                }
                .accessibilityIdentifier("recipients.confirm")
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.raised)
        .presentationDetents([.fraction(0.9)])
        .presentationDragIndicator(.visible)
        .presentationBackground(theme.colors.raised)
        .presentationCornerRadius(theme.radius.panel)
    }
}

/// A selected-pupils audience on a phone (T075): «تلاميذ محدّدون (n)», the pupils' names when the school gave
/// them, and where to change it. No picker.
struct PupilsAudienceReadOnly: View {
    let count: Int
    let names: [String]?

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbListCard {
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    Text(verbatim: digits.format(l10n.t("inbox-audience-pupils-readonly", count)))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    if let names, !names.isEmpty {
                        Text(verbatim: names.joined(separator: l10n.language == .ar ? "، " : ", "))
                            .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(Tokens.Space.s4)
            }
            Text(verbatim: l10n.t("inbox-audience-pupils-web-hint"))
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                .fixedSize(horizontal: false, vertical: true)
        }
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("compose.pupils")
    }
}
