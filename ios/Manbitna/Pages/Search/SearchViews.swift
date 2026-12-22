import SwiftUI

/// Global search (parity P48; 017 FR-037): one field, results grouped by students, families and staff,
/// each with a "show all" into its directory. The query waits 300 ms after the last key.
struct GlobalSearchView: View {
    @State var model: GlobalSearchModel
    let open: (SchoolRoute) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @FocusState private var focused: Bool

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                MbSearchField(
                    label: l10n.t("search-label"), query: $model.query,
                    loading: model.phase == .loading, clearLabel: l10n.t("action-close")
                )
                .padding(Tokens.Space.s4)
                content
            }
        }
        .scrollDismissesKeyboard(.interactively)
        .background(theme.colors.bg)
        .mbLoad(id: model.query, owner: model) { () async -> Void in
            model.prepare()
            if model.effectiveQuery != nil { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled else { return }
            await model.run {
                if let failure = $0 as? StudentFailure { return failure.message(l10n) }
                if let error = $0 as? APIError { return AbsenceWords.message(error, l10n) }
                return l10n.t("server-error-title")
            }
        }
    }

    @ViewBuilder private var content: some View {
        switch model.phase {
        case .idle:
            MbEmptyState(text: l10n.t("search-hint"), icon: "search")
                .frame(maxWidth: .infinity, minHeight: 240)
        case .loading:
            MbSkeleton(rows: 4).padding(Tokens.Space.s4)
        case .failed(let message):
            MbBanner(kind: .error, text: message).padding(.horizontal, Tokens.Space.s4)
        case .done(let results):
            if results.isEmpty {
                MbEmptyState(text: l10n.t("search-none"), icon: "search")
                    .frame(maxWidth: .infinity, minHeight: 240)
            } else {
                group("students-directory-title", results.students, all: .Students)
                group("search-guardians", results.guardians, all: .Guardians)
                group("staff-title", results.staff, all: .Staff)
            }
        }
    }

    @ViewBuilder private func group(_ title: String, _ hits: [SearchHit], all: SchoolPage) -> some View {
        if !hits.isEmpty {
            MbSectionHeader(
                text: l10n.t(title), actionLabel: hits.count >= SearchRules.perGroup ? l10n.t("search-all") : nil,
                onAction: { open(SchoolRoute(all)) }
            )
            ForEach(hits) { hit in
                MbListRow(primary: hit.title, secondary: hit.detail, onTap: { open(route(hit)) })
            }
        }
    }

    private func route(_ hit: SearchHit) -> SchoolRoute {
        switch hit.kind {
        case .student: SchoolRoute(.StudentRecord, id: hit.id)
        case .guardian: SchoolRoute(.GuardianRecord, id: hit.id)
        case .staff: SchoolRoute(.StaffDetail, id: hit.id)
        }
    }
}
