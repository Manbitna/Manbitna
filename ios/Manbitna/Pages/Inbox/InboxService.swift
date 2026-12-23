import Foundation
import Inbox005
import OpenAPIRuntime
import Workspace001

typealias InboxSchemas = Inbox005.Components.Schemas

/// Which notices a list shows (`listInboxNotices` `view`).
enum InboxNoticeView: String, CaseIterable, Sendable {
    case received, sent, archived

    var titleKey: String {
        switch self {
        case .received: "inbox-received"
        case .sent: "inbox-sent"
        case .archived: "inbox-archive"
        }
    }
}

/// Which private threads a list shows (`listInboxThreads` `view`).
enum InboxThreadView: String, CaseIterable, Sendable {
    case mine, office, handover

    var titleKey: String {
        switch self {
        case .mine: "inbox-threads"
        case .office: "inbox-office-queue"
        case .handover: "inbox-handover"
        }
    }
}

/// One option set of `getInboxOptions` (`kind`).
enum InboxOptionKind: String, Sendable {
    case groups, staff, families
}

/// A child a guardian may filter the inbox by (001 `ChildSummary`).
struct InboxChild: Equatable, Identifiable, Sendable {
    var id: String
    var name: String
}

enum InboxList: Equatable, Sendable {
    case drafts
    case recipients(String)
}

struct InboxPrint: DirectoryPrinting {
    let service: any InboxService
    let list: InboxList
    let state: MbDataViewState

    func document() async throws(APIError) -> Data { try await service.pdf(list, state: state) }
}

/// The 005 operations the inbox screens use, scoped to one membership, in the generated types (they
/// are plain `Sendable` structs). `LiveInboxService` talks to the school; tests use a stub. Writes
/// take the client's idempotency key so a retry after a lost answer repeats the same command.
protocol InboxService: Sendable {
    func notices(view: InboxNoticeView, childId: String?, cursor: String?) async throws(APIError) -> InboxSchemas.NoticePage
    /// Read only: it records no receipt (015 FR-026).
    func notice(_ id: String) async throws(APIError) -> InboxSchemas.NoticeDetail
    func history(_ id: String, cursor: String?) async throws(APIError) -> InboxSchemas.History
    /// The notice was displayed to its recipient.
    func opened(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.Receipt
    func acknowledge(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.Receipt
    func recipients(_ id: String, cursor: String?, view: String?) async throws(APIError) -> InboxSchemas.StatusPage
    /// The PDF of a list (046 FR-023).
    func pdf(_ list: InboxList, state: MbDataViewState) async throws(APIError) -> Data
    func remind(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.ReminderResult
    func correct(_ id: String, _ correction: InboxSchemas.Correction, key: String) async throws(APIError) -> InboxSchemas.NoticeRef
    func archive(_ id: String, _ archive: InboxSchemas.Archive, key: String) async throws(APIError) -> InboxSchemas.NoticeRef

    func drafts(cursor: String?) async throws(APIError) -> InboxSchemas.Drafts
    func draft(_ id: String) async throws(APIError) -> InboxSchemas.Draft
    func createDraft(_ content: InboxSchemas.DraftContent, key: String) async throws(APIError) -> InboxSchemas.Draft
    func saveDraft(_ id: String, _ update: InboxSchemas.DraftUpdate, key: String) async throws(APIError) -> InboxSchemas.Draft
    func preview(draft id: String) async throws(APIError) -> InboxSchemas.Preview
    func publish(draft id: String, _ publish: InboxSchemas.Publish, key: String) async throws(APIError) -> InboxSchemas.NoticeRef
    func options(_ kind: InboxOptionKind, cursor: String?) async throws(APIError) -> InboxSchemas.Options

    func threads(view: InboxThreadView, cursor: String?) async throws(APIError) -> InboxSchemas.ThreadPage
    func thread(_ id: String, cursor: String?) async throws(APIError) -> InboxSchemas.ThreadDetail
    func startThread(_ input: InboxSchemas.ThreadInput, key: String) async throws(APIError) -> InboxSchemas.ThreadRef
    func message(_ thread: String, _ message: InboxSchemas.Message, key: String) async throws(APIError) -> InboxSchemas.ThreadRef
    func review(_ thread: String, _ review: InboxSchemas.Review, key: String) async throws(APIError) -> InboxSchemas.ThreadDetail
    func assign(_ thread: String, _ assignment: InboxSchemas.Assignment, key: String) async throws(APIError) -> InboxSchemas.ThreadRef
    func resolve(_ thread: String, key: String) async throws(APIError) -> InboxSchemas.ThreadRef

    func preferences() async throws(APIError) -> InboxSchemas.NotificationPreferences
    func setEmail(enabled: Bool, key: String) async throws(APIError)
    func settings() async throws(APIError) -> InboxSchemas.Settings
    func setSettings(_ settings: InboxSchemas.Settings, key: String) async throws(APIError) -> InboxSchemas.Settings

    /// The guardian's linked children, for the child filter (001 `listChildren`).
    func children() async throws(APIError) -> [InboxChild]
}

/// Resolves the account's own alert locator (005 `resolveInboxLink`): no grant, no content, no receipt.
protocol InboxLinkResolving: Sendable {
    func resolve(locator: String) async throws(APIError) -> InboxSchemas.LinkTarget
}

struct LiveInboxLinkResolver: InboxLinkResolving {
    let api: API

    func resolve(locator: String) async throws(APIError) -> InboxSchemas.LinkTarget {
        try await API.run {
            try await api.inbox.resolveInboxLink(path: .init(locator: locator)).ok.body.json
        }
    }
}

struct LiveInboxService: InboxService {
    let api: API
    let membershipId: String

    func notices(view: InboxNoticeView, childId: String?, cursor: String?) async throws(APIError) -> InboxSchemas.NoticePage {
        try await API.run {
            try await api.inbox.listInboxNotices(
                path: .init(membershipId: membershipId),
                query: .init(cursor: cursor, childId: childId, view: .init(rawValue: view.rawValue))
            ).ok.body.json
        }
    }

    func notice(_ id: String) async throws(APIError) -> InboxSchemas.NoticeDetail {
        try await API.run {
            try await api.inbox.getInboxNotice(path: .init(membershipId: membershipId, noticeId: id)).ok.body.json
        }
    }

    func history(_ id: String, cursor: String?) async throws(APIError) -> InboxSchemas.History {
        try await API.run {
            try await api.inbox.listInboxNoticeHistory(
                path: .init(membershipId: membershipId, noticeId: id), query: .init(cursor: cursor)
            ).ok.body.json
        }
    }

    func opened(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.Receipt {
        try await API.run {
            try await api.inbox.openInboxNotice(
                path: .init(membershipId: membershipId, noticeId: id), headers: .init(idempotencyKey: key),
                body: .json(.init(sequence: sequence))
            ).ok.body.json
        }
    }

    func acknowledge(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.Receipt {
        try await API.run {
            try await api.inbox.acknowledgeInboxNotice(
                path: .init(membershipId: membershipId, noticeId: id), headers: .init(idempotencyKey: key),
                body: .json(.init(sequence: sequence))
            ).ok.body.json
        }
    }

    func recipients(_ id: String, cursor: String?, view: String?) async throws(APIError) -> InboxSchemas.StatusPage {
        try await API.run {
            try await api.inbox.listInboxRecipientStatus(
                path: .init(membershipId: membershipId, noticeId: id),
                query: .init(cursor: cursor, view: view.flatMap { .init(rawValue: $0) })
            ).ok.body.json
        }
    }

    func pdf(_ list: InboxList, state: MbDataViewState) async throws(APIError) -> Data {
        let body = InboxSchemas.ListPrint(
            view: state.view, q: state.q.isEmpty ? nil : state.q, sort: state.sort,
            filters: .init(additionalProperties: state.filters), ids: Array(state.ids), all: state.all
        )
        return try await API.run {
            let pdf = switch list {
            case .drafts:
                try await api.inbox.printInboxDrafts(path: .init(membershipId: membershipId), body: .json(body)).ok.body.pdf
            case .recipients(let id):
                try await api.inbox.printInboxRecipientStatus(path: .init(membershipId: membershipId, noticeId: id), body: .json(body)).ok.body.pdf
            }
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func remind(_ id: String, sequence: Int, key: String) async throws(APIError) -> InboxSchemas.ReminderResult {
        try await API.run {
            try await api.inbox.remindInboxRecipients(
                path: .init(membershipId: membershipId, noticeId: id), headers: .init(idempotencyKey: key),
                body: .json(.init(sequence: sequence))
            ).created.body.json
        }
    }

    func correct(_ id: String, _ correction: InboxSchemas.Correction, key: String) async throws(APIError) -> InboxSchemas.NoticeRef {
        try await API.run {
            try await api.inbox.correctInboxNotice(
                path: .init(membershipId: membershipId, noticeId: id), headers: .init(idempotencyKey: key),
                body: .json(correction)
            ).created.body.json
        }
    }

    func archive(_ id: String, _ archive: InboxSchemas.Archive, key: String) async throws(APIError) -> InboxSchemas.NoticeRef {
        try await API.run {
            try await api.inbox.archiveInboxNotice(
                path: .init(membershipId: membershipId, noticeId: id), headers: .init(idempotencyKey: key),
                body: .json(archive)
            ).ok.body.json
        }
    }

    func drafts(cursor: String?) async throws(APIError) -> InboxSchemas.Drafts {
        try await API.run {
            try await api.inbox.listInboxDrafts(path: .init(membershipId: membershipId), query: .init(cursor: cursor)).ok.body.json
        }
    }

    func draft(_ id: String) async throws(APIError) -> InboxSchemas.Draft {
        try await API.run {
            try await api.inbox.getInboxDraft(path: .init(membershipId: membershipId, draftId: id)).ok.body.json
        }
    }

    func createDraft(_ content: InboxSchemas.DraftContent, key: String) async throws(APIError) -> InboxSchemas.Draft {
        try await API.run {
            try await api.inbox.createInboxDraft(
                path: .init(membershipId: membershipId), headers: .init(idempotencyKey: key), body: .json(content)
            ).created.body.json
        }
    }

    func saveDraft(_ id: String, _ update: InboxSchemas.DraftUpdate, key: String) async throws(APIError) -> InboxSchemas.Draft {
        try await API.run {
            try await api.inbox.saveInboxDraft(
                path: .init(membershipId: membershipId, draftId: id), headers: .init(idempotencyKey: key), body: .json(update)
            ).ok.body.json
        }
    }

    func preview(draft id: String) async throws(APIError) -> InboxSchemas.Preview {
        try await API.run {
            try await api.inbox.previewInboxAudience(path: .init(membershipId: membershipId, draftId: id)).ok.body.json
        }
    }

    func publish(draft id: String, _ publish: InboxSchemas.Publish, key: String) async throws(APIError) -> InboxSchemas.NoticeRef {
        try await API.run {
            try await api.inbox.publishInboxNotice(
                path: .init(membershipId: membershipId, draftId: id), headers: .init(idempotencyKey: key), body: .json(publish)
            ).created.body.json
        }
    }

    func options(_ kind: InboxOptionKind, cursor: String?) async throws(APIError) -> InboxSchemas.Options {
        try await API.run {
            try await api.inbox.getInboxOptions(
                path: .init(membershipId: membershipId), query: .init(cursor: cursor, kind: .init(rawValue: kind.rawValue))
            ).ok.body.json
        }
    }

    func threads(view: InboxThreadView, cursor: String?) async throws(APIError) -> InboxSchemas.ThreadPage {
        try await API.run {
            try await api.inbox.listInboxThreads(
                path: .init(membershipId: membershipId), query: .init(cursor: cursor, view: .init(rawValue: view.rawValue))
            ).ok.body.json
        }
    }

    func thread(_ id: String, cursor: String?) async throws(APIError) -> InboxSchemas.ThreadDetail {
        try await API.run {
            try await api.inbox.getInboxThread(
                path: .init(membershipId: membershipId, threadId: id), query: .init(cursor: cursor)
            ).ok.body.json
        }
    }

    func startThread(_ input: InboxSchemas.ThreadInput, key: String) async throws(APIError) -> InboxSchemas.ThreadRef {
        try await API.run {
            try await api.inbox.createInboxThread(
                path: .init(membershipId: membershipId), headers: .init(idempotencyKey: key), body: .json(input)
            ).created.body.json
        }
    }

    func message(_ thread: String, _ message: InboxSchemas.Message, key: String) async throws(APIError) -> InboxSchemas.ThreadRef {
        try await API.run {
            try await api.inbox.postInboxMessage(
                path: .init(membershipId: membershipId, threadId: thread), headers: .init(idempotencyKey: key),
                body: .json(message)
            ).created.body.json
        }
    }

    func review(_ thread: String, _ review: InboxSchemas.Review, key: String) async throws(APIError) -> InboxSchemas.ThreadDetail {
        try await API.run {
            try await api.inbox.reviewInboxThread(
                path: .init(membershipId: membershipId, threadId: thread), headers: .init(idempotencyKey: key),
                body: .json(review)
            ).ok.body.json
        }
    }

    func assign(_ thread: String, _ assignment: InboxSchemas.Assignment, key: String) async throws(APIError) -> InboxSchemas.ThreadRef {
        try await API.run {
            try await api.inbox.assignInboxThread(
                path: .init(membershipId: membershipId, threadId: thread), headers: .init(idempotencyKey: key),
                body: .json(assignment)
            ).ok.body.json
        }
    }

    func resolve(_ thread: String, key: String) async throws(APIError) -> InboxSchemas.ThreadRef {
        try await API.run {
            try await api.inbox.resolveInboxThread(
                path: .init(membershipId: membershipId, threadId: thread), headers: .init(idempotencyKey: key)
            ).ok.body.json
        }
    }

    func preferences() async throws(APIError) -> InboxSchemas.NotificationPreferences {
        try await API.run {
            try await api.inbox.getInboxPreferences(path: .init(membershipId: membershipId)).ok.body.json
        }
    }

    func setEmail(enabled: Bool, key: String) async throws(APIError) {
        _ = try await API.run {
            try await api.inbox.setInboxEmailPreference(
                path: .init(membershipId: membershipId), headers: .init(idempotencyKey: key), body: .json(.init(enabled: enabled))
            ).noContent
        }
    }

    func settings() async throws(APIError) -> InboxSchemas.Settings {
        try await API.run {
            try await api.inbox.getInboxSettings(path: .init(membershipId: membershipId)).ok.body.json
        }
    }

    func setSettings(_ settings: InboxSchemas.Settings, key: String) async throws(APIError) -> InboxSchemas.Settings {
        try await API.run {
            try await api.inbox.setInboxSettings(
                path: .init(membershipId: membershipId), headers: .init(idempotencyKey: key), body: .json(settings)
            ).ok.body.json
        }
    }

    func children() async throws(APIError) -> [InboxChild] {
        try await API.run {
            try await api.workspace.listChildren(path: .init(membershipId: membershipId)).ok.body.json
                .map { InboxChild(id: $0.studentId, name: $0.name) }
        }
    }
}
