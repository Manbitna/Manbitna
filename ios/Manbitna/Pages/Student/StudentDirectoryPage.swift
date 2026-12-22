import Observation
import SwiftUI
import Students002

/// State holder of the student directory (port of Android `StudentDirectoryViewModel`; FR-009, FR-010):
/// the text goes to the school as typed (Arabic-tolerant matching is the school's), with the status and
/// office attention filters and cursor paging.
@Observable @MainActor
final class StudentDirectoryModel {
    struct Key: Hashable {
        var query: String
        var statusFilter: String
        var attention: StudentSchemas.Attention?
    }

    var query = ""
    var statusFilter = "current"
    var attention: StudentSchemas.Attention?
    private(set) var items: [StudentSchemas.StudentSummary] = []
    private(set) var nextCursor: String?
    private(set) var loading = false
    private(set) var loaded = false
    private(set) var failure: StudentFailure?

    let isOffice: Bool
    let hasContactVisibility: Bool
    private let service: StudentsService
    private var generation = 0

    init(service: StudentsService, isOffice: Bool, hasContactVisibility: Bool) {
        self.service = service
        self.isOffice = isOffice
        self.hasContactVisibility = hasContactVisibility
    }

    var key: Key { Key(query: query, statusFilter: statusFilter, attention: isOffice ? attention : nil) }

    var statuses: [StudentSchemas.StudentStatus] {
        switch statusFilter {
        case "archived": [.withdrawn, .graduated]
        case "all": StudentSchemas.StudentStatus.allCases
        default: []
        }
    }

    func refresh() async { await fetch(cursor: nil) }

    func loadMore() async {
        guard let cursor = nextCursor else { return }
        await fetch(cursor: cursor)
    }

    private func fetch(cursor: String?) async {
        generation += 1
        let mine = generation
        let requested = key
        loading = true
        failure = nil
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        do {
            let page = try await service.listStudents(
                query: text.isEmpty ? nil : text, statuses: statuses, attention: isOffice ? attention : nil,
                cursor: cursor
            )
            guard !Task.isCancelled, mine == generation, requested == key else { return }
            items = cursor == nil ? page.items : items + page.items
            nextCursor = page.nextCursor
            loading = false
            loaded = true
        } catch {
            guard !Task.isCancelled, mine == generation, requested == key else { return }
            loading = false
            if !error.cancelled { failure = error }
        }
    }
}

/// Student directory (002 T065; US2, FR-009, FR-010): search, filters, list rows.
struct StudentDirectoryPage: View {
    let page: StudentPageContext

    @State private var model: StudentDirectoryModel
    @State private var printing = DirectoryPrintModel()
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(page: StudentPageContext) {
        self.page = page
        _model = State(initialValue: StudentDirectoryModel(
            service: page.service, isOffice: page.access.office, hasContactVisibility: page.access.contacts
        ))
    }

    var body: some View {
        VStack(spacing: 0) {
            controls
            if model.items.isEmpty && !model.loading && model.failure == nil {
                ScrollView { emptyState.frame(maxWidth: .infinity, minHeight: 320) }
            } else {
                ScrollView {
                    LazyVStack(spacing: Tokens.Space.s3) {
                        MbListCard {
                            ForEach(model.items, id: \.studentId) { item in row(item, last: item.studentId == model.items.last?.studentId) }
                        }
                        if model.nextCursor != nil {
                            MbButton(l10n.t("students-more"), variant: .secondary, size: .wide, enabled: !model.loading) {
                                Task { await model.loadMore() }
                            }
                        }
                    }
                    .padding(.horizontal, Tokens.Space.s4)
                    .padding(.vertical, Tokens.Space.s2)
                }
            }
        }
        .background(theme.colors.bg)
        .mbLoad(id: model.key, owner: model) {
            // The first load is at once; a changed filter or a keystroke waits for the next one.
            if model.loaded { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled else { return false }
            await model.refresh()
            if let failure = model.failure { page.report(failure) }
            return model.failure == nil
        }
        .onChange(of: printing.failure) { _, failure in if let failure { page.report(StudentFailure(api: failure)) } }
        .directoryPrintNext(printing)
        .toolbar {
            if model.isOffice {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    DirectoryPrintButton(model: printing, source: {
                        StudentDirectoryPrint(
                            api: page.app.api, membershipId: page.membershipId,
                            query: model.query.trimmingCharacters(in: .whitespacesAndNewlines),
                            status: model.statusFilter, attention: model.attention?.rawValue
                        )
                    }, title: l10n.t("students-directory-title"))
                    MbIconButton(icon: "plus", label: l10n.t("students-new-title")) { page.open(.Enrol) }
                    // Three buttons and the print one made the bar overflow at large text.
                    Menu {
                        Button(l10n.t("import-action")) { page.open(.Import) }
                        Button(l10n.t("duplicates-title")) { page.open(.Duplicates) }
                    } label: {
                        MbIconImage(name: "ellipsis", size: Tokens.Size.iconLg, color: theme.colors.fg)
                            .frame(width: Tokens.Size.touchTarget, height: Tokens.Size.touchTarget)
                    }
                    .accessibilityLabel(Text(verbatim: l10n.t("nav-more")))
                }
            }
        }
    }

    private var controls: some View {
        VStack(spacing: Tokens.Space.s3) {
            MbSearchField(
                label: l10n.t(model.hasContactVisibility ? "students-directory-search-label-contact" : "students-directory-search-label"),
                query: $model.query, loading: model.loading, clearLabel: l10n.t("action-close"), showsLabel: false
            )
            MbSegmented(
                options: [
                    MbOption(id: "current", label: l10n.t("students-filter-current")),
                    MbOption(id: "archived", label: l10n.t("students-filter-archived")),
                    MbOption(id: "all", label: l10n.t("students-filter-all")),
                ],
                selectedId: model.statusFilter
            ) { model.statusFilter = $0 }
            if model.isOffice {
                MbSelect(
                    label: l10n.t("students-filter-attention-label"),
                    options: [MbOption(id: "", label: l10n.t("students-filter-attention-any"))]
                        + StudentSchemas.Attention.allCases.map { MbOption(id: $0.rawValue, label: StudentLabels.attention($0, l10n)) },
                    selectedId: model.attention?.rawValue ?? ""
                ) { model.attention = StudentSchemas.Attention(rawValue: $0) }
            }
            if let failure = model.failure {
                MbBanner(kind: .error, text: failure.message(l10n))
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s2)
    }

    private var emptyState: some View {
        let searching = !model.query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        let text: String
        if searching {
            text = l10n.t("students-empty-query", model.query)
        } else if model.statusFilter != "current" || model.attention != nil {
            text = l10n.t("students-empty-filter")
        } else {
            text = l10n.t(model.isOffice ? "students-empty-office" : "students-empty-teacher")
        }
        let offersEnrol = model.isOffice && !searching && model.statusFilter == "current"
        return MbEmptyState(
            text: text, detail: searching ? l10n.t("students-empty-hint") : nil, icon: "users",
            actionLabel: offersEnrol ? l10n.t("students-new-title") : nil,
            onAction: offersEnrol ? { page.open(.Enrol) } : nil
        )
    }

    private func row(_ item: StudentSchemas.StudentSummary, last: Bool) -> some View {
        var parts = [studentIsolate(item.schoolNumber)]
        if item.matchedVia == .guardianName, let via = item.viaGuardian {
            parts.append(l10n.t("students-via-name", relationshipWord(via.relationship), via.name))
        } else if item.matchedVia == .guardianPhone, let via = item.viaGuardian {
            parts.append(l10n.t("students-via-phone", relationshipWord(via.relationship), via.name))
        } else if let guardian = item.primaryGuardian {
            parts.append(l10n.t("students-row-guardian", relationshipWord(guardian.relationship), guardian.name))
        }
        for attention in item.attention ?? [] { parts.append(StudentLabels.attention(attention, l10n)) }
        return MbListRow(
            primary: item.displayName, secondary: parts.joined(separator: " · "), showDivider: !last,
            onTap: { page.open(.StudentRecord, id: item.studentId) },
            leading: { MbIconTile(icon: "graduation-cap") },
            trailing: { MbStatusChip(kind: .neutral, label: StudentLabels.status(item.status, l10n)) }
        )
    }

    private func relationshipWord(_ relationship: StudentSchemas.Relationship?) -> String {
        relationship.map { StudentLabels.relationship($0, l10n) } ?? ""
    }
}
