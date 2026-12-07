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
                groupRecipients: selection.groupRecipients.flatMap { NoticeDraftSelection.GroupRecipients(rawValue: $0.rawValue) }
            ),
            flags: NoticeDraftFlags(
                important: content.flags.important, requestAcknowledgement: content.flags.requestAcknowledgement,
                pinUntil: content.flags.pinUntil
            )
        )
    }

    /// What the school receives. A blank list stays absent, so a mode that needs none sends none.
    var generated: InboxSchemas.DraftContent {
        InboxSchemas.DraftContent(
            body: body,
            selection: InboxSchemas.Selection(
                mode: .init(rawValue: selection.mode.rawValue) ?? .groups,
                staffMembershipIds: selection.staffMembershipIds,
                groupIds: selection.groupIds,
                groupRecipients: selection.groupRecipients.flatMap { .init(rawValue: $0.rawValue) }
            ),
            flags: InboxSchemas.Flags(
                important: flags.important, requestAcknowledgement: flags.requestAcknowledgement, pinUntil: flags.pinUntil
            )
        )
    }

    /// A new notice for a group: nothing chosen yet.
    static let blank = NoticeDraftContent(
        body: "", selection: NoticeDraftSelection(mode: .groups),
        flags: NoticeDraftFlags(important: false, requestAcknowledgement: false, pinUntil: nil)
    )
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
    /// The id of the notice, once published.
    private(set) var publishedId: String?
    let actions: InboxActions
    let routeId: String?
    @ObservationIgnored private let service: any InboxService
    @ObservationIgnored private let recovery: DraftRecovery

    /// `routeId` is the draft being edited, or nil for a new notice (its own slot in `recovery`).
    init(service: any InboxService, recovery: DraftRecovery, routeId: String?, actions: InboxActions) {
        self.service = service
        self.recovery = recovery
        self.routeId = routeId
        self.actions = actions
    }

    nonisolated static func isValidPin(_ pin: String?) -> Bool {
        guard let pin, !pin.isEmpty else { return true }
        return LocalDate(iso: pin) != nil
    }

    var canEdit: Bool { !actions.busy && edit?.publishKey == nil }
    var pinIsValid: Bool { Self.isValidPin(edit?.content.flags.pinUntil) }

    /// What is on this phone for the slot, else a blank notice, else the school's draft.
    func start() async {
        guard edit == nil else { return }
        if let draft = recovery.load(routeId: routeId) {
            edit = Edit(content: draft.content, id: draft.noticeId, revision: draft.revision, dirty: draft.dirty)
        } else if routeId == nil {
            edit = Edit(content: .blank)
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
    }

    /// The person changed the content: it is dirty, the preview no longer matches, and the copy on this
    /// phone is rewritten.
    func change(_ content: NoticeDraftContent) {
        // A text field echoes the value it was given: that is not an edit, and counting it as one would
        // re-save the draft after every save.
        guard var current = edit, content != current.content else { return }
        saved = false
        current.content = content
        current.dirty = true
        current.preview = nil
        update(current)
    }

    /// Saves everything not yet at the school, then optionally asks for the audience preview.
    func persist(preview wantsPreview: Bool) async {
        await actions.perform { [self] in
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
                        var cleared = value
                        cleared.pendingSave = nil
                        update(cleared)
                    }
                    throw error
                }
                // What was typed while the save was under way is in the model, not in `value`.
                let latest = edit?.content ?? value.content
                let hasNewEdits = latest != pending.content
                value = Edit(
                    content: hasNewEdits ? latest : NoticeDraftContent(draft.content),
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
        guard let current = edit, current.dirty, pinIsValid, current.pendingSave == nil, !actions.busy else { return }
        try? await Task.sleep(for: delay)
        guard !Task.isCancelled else { return }
        await persist(preview: false)
    }

    /// Publishes the previewed audience. The command key is kept, so a lost answer is retried safely.
    func publish() async {
        guard let value = edit, let preview = value.preview, let id = value.id else { return }
        var pending = value
        let key = value.publishKey ?? InboxActions.commandKey()
        pending.publishKey = key
        await actions.perform { [self] in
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
    func close() {
        if routeId == nil, let current = edit, current.id != nil, !current.dirty, current.pendingSave == nil {
            recovery.clear(routeId: nil)
        }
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

// MARK: Drafts list

struct DraftsView: View {
    let env: InboxEnv
    let onOpen: (String?) -> Void
    let onBack: () -> Void

    @State private var pager: InboxPager<InboxSchemas.Draft>
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, onOpen: @escaping (String?) -> Void, onBack: @escaping () -> Void) {
        self.env = env
        self.onOpen = onOpen
        self.onBack = onBack
        _pager = State(initialValue: InboxPager(actions: InboxActions(onFailure: env.onFailure), identity: { $0.id }) { cursor in
            let page = try await env.service.drafts(cursor: cursor)
            return (page.items, page.nextCursor)
        })
    }

    var body: some View {
        InboxPage(title: l10n.t("inbox-drafts"), onBack: onBack) {
            InboxButton(l10n.t("inbox-new-draft")) { onOpen(nil) }
            InboxFeedback(actions: pager.actions, fallback: pager.loaded ? nil : { Task { await pager.reload() } })
            if pager.loaded {
                if pager.items.isEmpty { InboxText(text: l10n.t("inbox-no-drafts")) }
                VStack(spacing: 0) {
                    ForEach(pager.items, id: \.id) { draft in
                        MbListRow(
                            primary: draft.content.body.isEmpty ? l10n.t("inbox-empty-draft") : draft.content.body,
                            onTap: { onOpen(draft.id) }
                        )
                    }
                }
                InboxMoreButton(pager: pager)
            }
        }
        .task { await pager.reload() }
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
        .task { await pager.reload() }
    }
}

// MARK: Compose

struct ComposeNoticeView: View {
    let env: InboxEnv
    let onBack: () -> Void
    let onPublished: (String) -> Void

    @State private var model: ComposeModel
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, routeId: String?, onBack: @escaping () -> Void, onPublished: @escaping (String) -> Void) {
        self.env = env
        self.onBack = onBack
        self.onPublished = onPublished
        _model = State(initialValue: ComposeModel(
            service: env.service, recovery: env.recovery, routeId: routeId, actions: InboxActions(onFailure: env.onFailure)
        ))
    }

    /// The audience choices of an office role, in the school's order.
    private static let modes: [NoticeDraftSelection.Mode] = [.allStaff, .teachersOnly, .selectedStaff, .allGuardians, .groups]

    private struct AutosaveKey: Equatable {
        var content: NoticeDraftContent?
        var dirty: Bool
    }

    var body: some View {
        InboxPage(title: l10n.t("inbox-compose"), onBack: close) {
            InboxFeedback(actions: model.actions, fallback: model.edit == nil ? { Task { await model.loadExisting() } } : nil)
            if let edit = model.edit { form(edit) }
        }
        .task { await model.start() }
        .task(id: AutosaveKey(content: model.edit?.content, dirty: model.edit?.dirty ?? false)) {
            await model.autosaveWhenQuiet()
        }
        .onChange(of: model.publishedId) { _, id in
            if let id { onPublished(id) }
        }
    }

    private func close() {
        model.close()
        onBack()
    }

    @ViewBuilder private func form(_ edit: ComposeModel.Edit) -> some View {
        let content = edit.content
        let canEdit = model.canEdit
        MbTextArea(
            label: l10n.t("inbox-body"),
            text: Binding(get: { content.body }, set: { var next = content; next.body = $0; model.change(next) }),
            maxChars: 4000, enabled: canEdit
        )
        InboxHeading(text: l10n.t("inbox-audience"))
        if env.office {
            MbRadioGroup(
                legend: l10n.t("inbox-audience"),
                options: Self.modes.map { MbOption(id: $0.rawValue, label: modeLabel($0)) },
                selectedId: content.selection.mode.rawValue, enabled: canEdit
            ) { id in
                guard let mode = NoticeDraftSelection.Mode(rawValue: id) else { return }
                var next = content
                next.selection = NoticeDraftSelection(mode: mode)
                model.change(next)
            }
        }
        if content.selection.mode == .groups { groups(content, canEdit: canEdit) }
        if content.selection.mode == .selectedStaff { staff(content, canEdit: canEdit) }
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
        MbTextField(
            label: l10n.t("inbox-pin-until"),
            text: Binding(
                get: { content.flags.pinUntil ?? "" },
                set: {
                    var next = content
                    let digits = inboxNormaliseDigits($0)
                    next.flags.pinUntil = digits.isEmpty ? nil : digits
                    model.change(next)
                }
            ),
            kind: .ltr, help: l10n.t("inbox-pin-format"),
            error: model.pinIsValid ? nil : l10n.t("problem-validation-failed"), enabled: canEdit
        )
        if model.saved && !edit.dirty {
            InboxText(text: l10n.t("inbox-saved"))
        } else if edit.dirty {
            InboxText(text: l10n.t("inbox-pending"))
        }
        InboxButton(l10n.t("inbox-save"), enabled: canEdit && model.pinIsValid) { Task { await model.persist(preview: false) } }
        InboxButton(
            l10n.t("inbox-preview"),
            enabled: canEdit && model.pinIsValid && !content.body.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        ) { Task { await model.persist(preview: true) } }
        if let preview = edit.preview { previewSection(preview) }
        if model.offersReload {
            InboxButton(l10n.t("inbox-reload-draft"), enabled: !model.actions.busy) { Task { await model.reloadLatestKeepingEdits() } }
        }
    }

    @ViewBuilder private func previewSection(_ preview: InboxSchemas.Preview) -> some View {
        InboxHeading(text: l10n.t("inbox-preview"))
        InboxText(text: preview.schoolName)
        ForEach(preview.classLabels, id: \.self) { InboxText(text: $0) }
        InboxText(text: l10n.t("inbox-preview-count", preview.recipientCount))
        InboxButton(l10n.t("inbox-publish"), enabled: !model.actions.busy && !model.actions.canRetry) {
            Task { await model.publish() }
        }
    }

    private func groups(_ content: NoticeDraftContent, canEdit: Bool) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbRadioGroup(
                legend: l10n.t("inbox-group-recipients"),
                options: [
                    MbOption(id: "guardians", label: l10n.t("inbox-guardians")),
                    MbOption(id: "students", label: l10n.t("inbox-students")),
                    MbOption(id: "both", label: l10n.t("inbox-both")),
                ],
                selectedId: content.selection.groupRecipients?.rawValue, enabled: canEdit
            ) { id in
                var next = content
                next.selection.groupRecipients = NoticeDraftSelection.GroupRecipients(rawValue: id)
                model.change(next)
            }
            InboxOptionsView(env: env, kind: .groups) { options in
                ForEach(options.groups, id: \.id) { group in
                    let selected = content.selection.groupIds ?? []
                    MbCheckbox(
                        label: group.label,
                        isOn: Binding(
                            get: { selected.contains(group.id) },
                            set: { checked in
                                var next = content
                                next.selection.groupIds = checked ? selected + [group.id] : selected.filter { $0 != group.id }
                                model.change(next)
                            }
                        ),
                        enabled: canEdit
                    )
                }
            }
        }
    }

    private func staff(_ content: NoticeDraftContent, canEdit: Bool) -> some View {
        InboxOptionsView(env: env, kind: .staff) { options in
            ForEach(options.staff, id: \.membershipId) { member in
                let selected = content.selection.staffMembershipIds ?? []
                MbCheckbox(
                    label: member.label,
                    isOn: Binding(
                        get: { selected.contains(member.membershipId) },
                        set: { checked in
                            var next = content
                            next.selection.staffMembershipIds = checked
                                ? selected + [member.membershipId] : selected.filter { $0 != member.membershipId }
                            model.change(next)
                        }
                    ),
                    enabled: canEdit
                )
            }
        }
    }

    private func modeLabel(_ mode: NoticeDraftSelection.Mode) -> String {
        switch mode {
        case .groups: l10n.t("inbox-groups")
        case .allStaff: l10n.t("inbox-all-staff")
        case .teachersOnly: l10n.t("inbox-teachers-only")
        case .selectedStaff: l10n.t("inbox-selected-staff")
        case .allGuardians: l10n.t("inbox-all-guardians")
        }
    }
}
