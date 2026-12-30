import SwiftUI

// 040 behaviour notes FR-021: the director forwards a direction-only note to the family. The recipients follow
// 005 FR-030 (name and relationship, no contact details), each can be unticked; the author's text goes unchanged
// with the direction's optional signed word, and the family may be asked to acknowledge.

struct ForwardSheet: View {
    let model: NoteDetailModel
    let onDone: () -> Void

    @State private var preview: BehaviourWire.ForwardPreview?
    @State private var failure: APIError?
    @State private var unticked: Set<String> = []
    @State private var word = ""
    @State private var ack = true
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolName) private var schoolName

    private var chosen: [String] {
        (preview?.recipients ?? []).map(\.guardianId).filter { !unticked.contains($0) }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let failure, preview == nil { MbBanner(kind: .error, text: BehaviourWords.failure(failure, l10n)) }
            if let preview {
                Text(verbatim: l10n.t("behaviour-forward-recipients")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                if preview.recipients.isEmpty { MbBanner(kind: .warning, text: l10n.t("behaviour-compose-no-recipient")) }
                ForEach(preview.recipients, id: \.guardianId) { r in
                    MbCheckbox(
                        label: "\(r.name) · \(r.relationship)",
                        isOn: Binding(
                            get: { !unticked.contains(r.guardianId) },
                            set: { on in if on { unticked.remove(r.guardianId) } else { unticked.insert(r.guardianId) } }
                        )
                    )
                }
                FamilyCopyCard(copy: preview.copy)
                Text(verbatim: l10n.t("behaviour-forward-unchanged")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                Text(verbatim: l10n.t("behaviour-compose-push-line", schoolName)).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                MbTextArea(label: l10n.t("behaviour-forward-word"), text: $word, maxChars: 280)
                    .accessibilityIdentifier("behaviour.forward.word")
                MbSwitch(label: l10n.t("behaviour-forward-ack"), isOn: $ack)
                if let failure = model.actionFailure { MbBanner(kind: .error, text: BehaviourWords.failure(failure, l10n)) }
                MbButton(
                    l10n.t("behaviour-forward-send"), icon: "send", size: .wide, loading: model.busy,
                    enabled: !chosen.isEmpty && word.count <= 280
                ) {
                    let ids = chosen
                    let text = word.trimmingCharacters(in: .whitespacesAndNewlines)
                    let ask = ack
                    Task {
                        let done = await model.run("behaviour-event-forwarded") { [model] () throws(APIError) in
                            try await model.service.forward(model.noteId, guardianIds: ids, word: text.isEmpty ? nil : text, ack: ask)
                        }
                        if done { onDone() }
                    }
                }
                .accessibilityIdentifier("behaviour.forward.send")
            } else if failure == nil {
                MbSkeleton(rows: 3)
            }
        }
        .padding(Tokens.Space.s4)
        .task {
            do throws(APIError) {
                let answer = try await model.service.forwardPreview(model.noteId)
                unticked = Set(answer.recipients.filter { !$0.ticked }.map(\.guardianId))
                preview = answer
            } catch {
                failure = error
            }
        }
        .accessibilityIdentifier("behaviour.forward")
    }
}
