import Directories018
import SwiftUI

/// 049: marks rows of a list, or every result of its state, insured or not.
struct InsuranceMarker: Sendable {
    enum List: Sendable, Equatable {
        case students
        case staff(directory: String?)
        case people
    }

    var mark: @Sendable (List, MbDataViewState, Bool) async throws(APIError) -> Void = { _, _, _ in }

    static func live(_ client: Directories018.Client, membershipId: String) -> InsuranceMarker {
        InsuranceMarker { list, state, insured throws(APIError) in
            var filters = state.filters
            // The People list opens on the staff; the API's default is everyone.
            if list == .people && filters["show"] == nil && filters["role"] == nil { filters["show"] = "staff" }
            let body = Directories018.Components.Schemas.InsuranceMark(
                insured: insured, view: state.view, q: state.q.isEmpty ? nil : state.q, sort: state.sort,
                filters: .init(additionalProperties: filters), ids: Array(state.ids), all: state.all
            )
            try await API.run {
                switch list {
                case .students:
                    _ = try await client.markStudentInsurance(path: .init(membershipId: membershipId), body: .json(body)).ok
                case .staff(let directory):
                    _ = try await client.markStaffInsurance(
                        path: .init(membershipId: membershipId),
                        query: .init(directory: directory.flatMap { .init(rawValue: $0) }), body: .json(body)
                    ).ok
                case .people:
                    _ = try await client.markPeopleInsurance(path: .init(membershipId: membershipId), body: .json(body)).ok
                }
            }
        }
    }

    /// One row or record.
    static func one(_ id: String, filters: [String: String] = [:]) -> MbDataViewState {
        var state = MbDataViewState()
        state.ids = [id]
        state.filters = filters
        return state
    }
}

extension EnvironmentValues {
    @Entry var insuranceMarker = InsuranceMarker()
}

extension L10n {
    func insurance(_ insured: Bool) -> String { t(insured ? "insurance-yes" : "insurance-no") }

    var insuranceFilter: MbDataFilter {
        MbDataFilter(name: "insurance", label: t("insurance-col"), choices: [
            MbOption(id: "insured", label: t("insurance-yes")), MbOption(id: "not-insured", label: t("insurance-no")),
        ])
    }

    /// The two selection-bar actions.
    func insuranceBulk(_ mark: @escaping (Bool) -> Void) -> [MbDataAction] {
        [
            MbDataAction(label: t("insurance-mark"), icon: "shield-check") { mark(true) },
            MbDataAction(label: t("insurance-unmark"), icon: "circle-minus") { mark(false) },
        ]
    }

    /// A row's menu entry that flips its status.
    func insuranceAction(_ insured: Bool, _ mark: @escaping (Bool) -> Void) -> MbDataAction {
        MbDataAction(label: t(insured ? "insurance-unmark" : "insurance-mark"), icon: insured ? "circle-minus" : "shield-check") {
            mark(!insured)
        }
    }
}

/// A record's status and the button that flips it, framed as a hairline-separated card footer row.
struct InsuranceRow: View {
    let insured: Bool
    let onChange: (Bool) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        HStack(spacing: Tokens.Space.s2) {
            HStack(spacing: Tokens.Space.s2) {
                Text(verbatim: l10n.t("insurance-col"))
                    .mbText(theme.type.small).fontWeight(.semibold)
                    .foregroundStyle(theme.colors.fg2)
                MbStatusChip(kind: insured ? .present : .neutral, label: l10n.insurance(insured))
            }
            Spacer(minLength: Tokens.Space.s2)
            MbButton(l10n.t(insured ? "insurance-unmark" : "insurance-mark"), variant: .secondary) { onChange(!insured) }
                .fixedSize()
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s3)
    }
}
