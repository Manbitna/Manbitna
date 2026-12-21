import Observation
import SwiftUI

// 040 behaviour notes US3/US6 (FR-019, FR-024, FR-031a): the director's feed «ملاحظات السلوك» with its summary,
// one filter at a time and 50 notes per page; the same uniform rows serve «ملاحظاتي» and the student tab.

@Observable @MainActor
final class BehaviourFeedModel {
    private(set) var items: [BehaviourWire.Note] = []
    private(set) var next: String?
    private(set) var summary: BehaviourWire.NotePage.SummaryPayload?
    private(set) var loaded = false
    private(set) var loading = false
    private(set) var failure: APIError?
    var filter = BehaviourFilter()

    private let read: @MainActor (BehaviourFilter, String?) async throws(APIError) -> BehaviourWire.NotePage

    init(read: @escaping @MainActor (BehaviourFilter, String?) async throws(APIError) -> BehaviourWire.NotePage) {
        self.read = read
    }

    /// The first page for the current filter; the last answer stays when a refresh fails.
    func reload() async {
        await page(nil)
    }

    func more() async {
        guard let next, !loading else { return }
        await page(next)
    }

    private func page(_ cursor: String?) async {
        loading = true
        defer { loading = false }
        do throws(APIError) {
            let answer = try await read(filter, cursor)
            items = cursor == nil ? answer.items : items + answer.items
            next = answer.next
            if cursor == nil { summary = answer.summary }
            failure = nil
            loaded = true
        } catch {
            failure = error
        }
    }
}

/// One note in a list: the pupil, the kind with its word, at most two motive chips (the school sends at most two),
/// then author, date and state. Uniform rows, no text (FR-019).
struct BehaviourNoteRow: View {
    let note: BehaviourWire.Note
    var showsAuthor = true
    let date: String
    var showDivider = true
    let onTap: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let colors = theme.colors
        Button(action: onTap) {
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                HStack(spacing: Tokens.Space.s2) {
                    Text(verbatim: note.studentName).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg).mbLineLimit(1)
                    if note.unread == true {
                        MbStatusChip(kind: .neutral, label: l10n.t("behaviour-unread"), showsIcon: false)
                    }
                    Spacer(minLength: 0)
                    MbChevron()
                }
                MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                    BehaviourKindChip(kind: note.kind)
                    ForEach(Array(note.motiveLabels.prefix(2).enumerated()), id: \.offset) { _, label in
                        MbStatusChip(kind: .neutral, label: label, showsIcon: false)
                    }
                }
                Text(verbatim: line).mbText(theme.type.small).foregroundStyle(colors.fg2).mbLineLimit(2)
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.vertical, Tokens.Space.s3)
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(alignment: .bottom) {
                if showDivider { MbHairline(inset: Tokens.Space.s4) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("behaviour.row")
    }

    private var line: String {
        var parts = [String]()
        if showsAuthor, let author = note.authorName { parts.append(author) }
        parts.append(date)
        parts.append(BehaviourWords.status(note.status, l10n))
        if let on = note.followUpOn { parts.append(l10n.t("behaviour-state-follow-up", on)) }
        return parts.joined(separator: " · ")
    }
}

/// The rows of a list with the school's dates.
struct BehaviourNoteList: View {
    let notes: [BehaviourWire.Note]
    var showsAuthor = true
    let open: (BehaviourWire.Note) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.behaviourSchool) private var school

    var body: some View {
        VStack(spacing: 0) {
            ForEach(notes, id: \.id) { note in
                BehaviourNoteRow(
                    note: note, showsAuthor: showsAuthor,
                    date: BehaviourWords.day(note.sentAt, zone: school.zone, monthNames: school.monthNames, l10n: l10n, digits: digits),
                    showDivider: note.id != notes.last?.id
                ) { open(note) }
            }
        }
    }
}

/// The school's zone and month names for list dates.
struct BehaviourSchool: Sendable {
    var zone: String?
    var monthNames: String?
}

extension EnvironmentValues {
    @Entry var behaviourSchool = BehaviourSchool()
}

extension PageContext {
    var behaviourSchool: BehaviourSchool {
        BehaviourSchool(zone: app.context?.school.timezone, monthNames: app.context?.school.monthNames)
    }
}

/// The director's feed.
struct FeedView: View {
    let context: PageContext
    let service: BehaviourService
    /// «ملاحظاتي»: the same list of the teacher's own notes, without summary, filters or export.
    var mine = false

    @State private var model: BehaviourFeedModel
    @State private var exporting = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(context: PageContext, service: BehaviourService, mine: Bool = false) {
        self.context = context
        self.service = service
        self.mine = mine
        _model = State(initialValue: BehaviourFeedModel { filter, cursor throws(APIError) in
            try await service.list(filter, cursor: cursor)
        })
    }

    private var page: SchoolPage { mine ? .MyBehaviourNotes : .BehaviourNotes }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if !mine {
                    summary
                    filters
                }
                if let failure = model.failure {
                    MbBanner(kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                             onAction: { Task { await model.reload() } })
                        .padding(.horizontal, Tokens.Space.s4)
                }
                if model.loaded && model.items.isEmpty {
                    MbEmptyState(text: l10n.t("behaviour-feed-empty"), icon: "thumbs-up").frame(maxWidth: .infinity)
                } else if !model.loaded && model.failure == nil {
                    MbSkeleton(rows: 5).padding(.horizontal, Tokens.Space.s4)
                }
                BehaviourNoteList(notes: model.items, showsAuthor: !mine) { note in
                    context.open(SchoolRoute(page, id: note.id))
                }
                if model.next != nil {
                    MbButton(l10n.t("inbox-more"), variant: .quiet, size: .wide, loading: model.loading) {
                        Task { await model.more() }
                    }
                    .padding(.horizontal, Tokens.Space.s4)
                }
            }
            .padding(.vertical, Tokens.Space.s3)
        }
        .background(theme.colors.bg)
        .environment(\.behaviourSchool, context.behaviourSchool)
        .task { await model.reload() }
        .refreshable { await model.reload() }
        .toolbar {
            if !mine {
                ToolbarItem(placement: .topBarTrailing) {
                    Button(l10n.t("behaviour-action-export")) { exporting = true }
                        .accessibilityIdentifier("behaviour.export")
                }
            }
        }
        .mbBottomSheet(isPresented: $exporting, title: l10n.t("behaviour-export-title")) {
            BehaviourExportSheet(service: service, studentId: nil, kind: model.filter.kind)
        }
        .accessibilityIdentifier(mine ? "behaviour.mine" : "behaviour.feed")
    }

    @ViewBuilder private var summary: some View {
        if let s = model.summary {
            let parts = [
                (l10n.t("behaviour-feed-summary-unread"), s.unread),
                (l10n.t("behaviour-feed-summary-incidents"), s.incidents),
                (l10n.t("behaviour-feed-summary-follow-ups"), s.followUpsDue),
            ].compactMap { label, count in count.map { "\(label): \(isolate(digits.format(String($0))))" } }
            if !parts.isEmpty {
                Text(verbatim: parts.joined(separator: " · "))
                    .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    .padding(.horizontal, Tokens.Space.s4)
                    .accessibilityIdentifier("behaviour.summary")
            }
        }
    }

    /// One filter at a time: all, unread, follow-up, or one kind.
    private var filters: some View {
        let options = [
            MbOption(id: "all", label: l10n.t("behaviour-filter-all")),
            MbOption(id: "unread", label: l10n.t("behaviour-filter-unread")),
            MbOption(id: "follow-up", label: l10n.t("behaviour-filter-follow-up")),
        ] + BehaviourWire.Kind.allCases.map { MbOption(id: $0.rawValue, label: BehaviourWords.kind($0, l10n)) }
        return MbSelect(label: l10n.t("behaviour-filter-kind"), options: options, selectedId: filterId) { id in
            model.filter = BehaviourFilter(unread: id == "unread", followUp: id == "follow-up", kind: BehaviourWire.Kind(rawValue: id))
            Task { await model.reload() }
        }
        .padding(.horizontal, Tokens.Space.s4)
        .accessibilityIdentifier("behaviour.filter")
    }

    private var filterId: String {
        let f = model.filter
        return f.unread ? "unread" : f.followUp ? "follow-up" : f.kind?.rawValue ?? "all"
    }
}

/// FR-031a: the director's export, with a required purpose, the confidentiality line and the share sheet. The
/// school records the export with its purpose and the note ids, never the text.
struct BehaviourExportSheet: View {
    let service: BehaviourService
    let studentId: String?
    var kind: BehaviourWire.Kind?

    @State private var purpose = ""
    @State private var tried = false
    @State private var busy = false
    @State private var failure: APIError?
    @State private var file: URL?
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    private var trimmed: String { purpose.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var invalid: Bool { trimmed.isEmpty || purpose.count > 280 }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbBanner(kind: .warning, text: l10n.t("behaviour-export-confidential"))
            MbTextField(
                label: l10n.t("behaviour-export-purpose"), text: $purpose,
                error: tried && invalid ? l10n.t("behaviour-error-purpose") : nil, required: true
            )
            .accessibilityIdentifier("behaviour.export.purpose")
            if let failure { MbBanner(kind: .error, text: BehaviourWords.failure(failure, l10n)) }
            if let file {
                ShareLink(item: file) {
                    Label(l10n.t("behaviour-action-export"), systemImage: "square.and.arrow.up")
                        .frame(maxWidth: .infinity, minHeight: Tokens.Size.touchTarget)
                }
                .accessibilityIdentifier("behaviour.export.share")
            } else {
                MbButton(l10n.t("behaviour-action-export"), icon: "download", size: .wide, loading: busy) {
                    tried = true
                    guard !invalid else { return }
                    Task { await export() }
                }
            }
        }
        .padding(Tokens.Space.s4)
        // A confidential file about minors: it leaves the phone's temporary folder with the sheet.
        .onDisappear { if let file { try? FileManager.default.removeItem(at: file.deletingLastPathComponent()) } }
    }

    private func export() async {
        busy = true
        defer { busy = false }
        do throws(APIError) {
            let data = try await service.export(studentId: studentId, kind: kind, purpose: trimmed)
            // One folder per export, so a second export never hands out an older file.
            let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)
            try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let url = folder.appending(path: l10n.t("behaviour-export-file"))
            // The file lives only in the app's temporary folder until the person shares it.
            try? data.write(to: url, options: [.atomic, .completeFileProtection])
            file = url
            failure = nil
        } catch {
            failure = error
        }
    }
}
