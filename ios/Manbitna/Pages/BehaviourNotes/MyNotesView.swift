import SwiftUI

// 040 behaviour notes US6 (FR-024, FR-026): «ملاحظاتي», a teacher's own notes with their states and unread
// markers; the student record's «السلوك» tab with the term counts the director sees.

/// The teacher's own notes: the feed's rows without summary, filters or export.
struct MyNotesView: View {
    let context: PageContext
    let service: BehaviourService

    var body: some View {
        FeedView(context: context, service: service, mine: true)
    }
}

/// The «السلوك» tab of a student record: the director sees every note and the counts per term; a teacher her own
/// notes about the pupil. The director exports the pupil's notes from here (FR-031a).
struct StudentBehaviourTab: View {
    let context: PageContext
    let studentId: String
    let director: Bool

    @State private var timeline: BehaviourWire.StudentTimeline?
    @State private var failure: APIError?
    @State private var exporting = false
    @State private var composing: BehaviourComposeModel?
    @Environment(\.inviter) private var inviter
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private var service: BehaviourService? {
        context.app.context.map { BehaviourService(api: context.app.api, membershipId: $0.membershipId) }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let failure {
                MbBanner(kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"), onAction: { Task { await load() } })
                    .padding(.horizontal, Tokens.Space.s4)
            }
            if let timeline {
                if let counts = timeline.termCounts {
                    Text(verbatim: l10n.t("behaviour-term-counts")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        .padding(.horizontal, Tokens.Space.s4)
                    if let term = counts.termLabel {
                        Text(verbatim: l10n.t(
                            "behaviour-term-row", term, number(counts.praise), number(counts.concern), number(counts.incident)
                        ))
                        .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                        .padding(.horizontal, Tokens.Space.s4)
                    }
                    MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
                        BehaviourKindChip(kind: .praise, label: count(.praise, counts.praise))
                        BehaviourKindChip(kind: .concern, label: count(.concern, counts.concern))
                        BehaviourKindChip(kind: .incident, label: count(.incident, counts.incident))
                    }
                    .padding(.horizontal, Tokens.Space.s4)
                    .accessibilityIdentifier("behaviour.term-counts")
                }
                if let service {
                    // One row: the note fills it, export is an icon beside it.
                    HStack(spacing: Tokens.Space.s2) {
                        // FR-004: a note about this pupil from the record.
                        MbButton(l10n.t("behaviour-note-action"), icon: "pencil", size: .wide) {
                            composing = BehaviourComposeModel.live(service, studentIds: [studentId], groupId: nil)
                        }
                        .accessibilityIdentifier("behaviour.student.note")
                        if director {
                            MbIconButton(icon: "download", label: l10n.t("behaviour-action-export")) { exporting = true }
                                .mbBottomSheet(isPresented: $exporting, title: l10n.t("behaviour-export-title")) {
                                    BehaviourExportSheet(service: service, studentId: studentId)
                                }
                        }
                    }
                    .padding(.horizontal, Tokens.Space.s4)
                }
                if timeline.notes.isEmpty {
                    MbEmptyState(text: l10n.t("behaviour-feed-empty"), icon: "thumbs-up").frame(maxWidth: .infinity)
                }
                BehaviourNoteList(notes: timeline.notes) { note in
                    context.open(SchoolRoute(director ? .BehaviourNotes : .MyBehaviourNotes, id: note.id))
                }
            } else if failure == nil {
                MbSkeleton(rows: 3).padding(.horizontal, Tokens.Space.s4)
            }
        }
        .padding(.vertical, Tokens.Space.s3)
        .environment(\.behaviourSchool, context.behaviourSchool)
        .mbLoad(id: studentId) { await load(); return failure == nil }
        .mbBottomSheet(
            isPresented: Binding(get: { composing != nil }, set: { if !$0 { composing = nil } }), title: l10n.t("behaviour-compose-title")
        ) {
            if let composing {
                ComposeSheet(model: composing) { _ in
                    self.composing = nil
                    inviter?.toast.show(l10n.t("behaviour-compose-sent"))
                    Task { await load() }
                }
            }
        }
        .accessibilityIdentifier("behaviour.student-tab")
    }

    private func number(_ value: Int?) -> String { isolate(digits.format(String(value ?? 0))) }

    private func count(_ kind: BehaviourWire.Kind, _ value: Int?) -> String {
        "\(BehaviourWords.kind(kind, l10n)) \(isolate(digits.format(String(value ?? 0))))"
    }

    private func load() async {
        guard let service else { return }
        do throws(APIError) {
            timeline = try await service.timeline(studentId: studentId)
            failure = nil
        } catch {
            failure = error
            context.app.noteFailure(error)
        }
    }
}
