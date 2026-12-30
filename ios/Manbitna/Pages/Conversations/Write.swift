import SwiftUI
import Conversations031

/// 054 FR-014: how a page anywhere in the school writes to a person it shows.
struct Writer {
    let service: any ConversationsService
    /// The second value is a draft put in the message field for the person to change; never sent by itself (166).
    let open: @MainActor (String, String?) -> Void

    /// Those of `ids` that may be written to, keyed by the id asked for, with the person behind each.
    /// Nothing is offered when the server refuses.
    func people(_ ids: [String], _ audience: ConvRecipient.AsPayload) async -> [String: String] {
        guard !ids.isEmpty, let found = try? await service.writable(ids: ids) else { return [:] }
        return Dictionary(
            found.filter { $0._as == audience && $0.joined }.compactMap { r in r.requestedId.map { ($0, r.personId) } },
            uniquingKeysWith: { first, _ in first }
        )
    }

    @MainActor
    func write(_ personId: String, _ audience: ConvRecipient.AsPayload, draft: String? = nil) {
        Task {
            if let id = try? await service.openDirect(personId: personId, audience: audience) { open(id, draft) }
        }
    }

    /// A search row's «مراسلة»: `id` may be a person, staff or guardian id.
    @MainActor
    func open(recordId id: String, _ audience: ConvRecipient.AsPayload) async {
        if let person = await people([id], audience)[id] { write(person, audience) }
    }
}

private struct WriterKey: EnvironmentKey {
    static let defaultValue: Writer? = nil
}

extension EnvironmentValues {
    var writer: Writer? {
        get { self[WriterKey.self] }
        set { self[WriterKey.self] = newValue }
    }
}

/// «مراسلة» for one person, staff or guardian record; nothing until the server allows it.
struct WriteButton: View {
    let id: String
    let audience: ConvRecipient.AsPayload

    @Environment(\.writer) private var writer
    @Environment(\.l10n) private var l10n
    @State private var person: String?

    var body: some View {
        Group {
            if let writer, let person {
                MbButton(l10n.t("conversations-write"), variant: .tinted, icon: "message-circle") {
                    writer.write(person, audience)
                }
            } else {
                // Keeps a view in the tree for `.task` to run on.
                Color.clear.frame(height: 0)
            }
        }
        .task(id: id) { person = await writer?.people([id], audience)[id] }
    }
}

extension View {
    /// The rows of a list: `people` holds those that may be written to.
    func writable(_ ids: [String], _ audience: ConvRecipient.AsPayload, into people: Binding<[String: String]>) -> some View {
        modifier(WritableRows(ids: ids, audience: audience, people: people))
    }
}

private struct WritableRows: ViewModifier {
    let ids: [String]
    let audience: ConvRecipient.AsPayload
    @Binding var people: [String: String]
    @Environment(\.writer) private var writer

    func body(content: Content) -> some View {
        content.task(id: ids) { people = await writer?.people(ids, audience) ?? [:] }
    }
}
