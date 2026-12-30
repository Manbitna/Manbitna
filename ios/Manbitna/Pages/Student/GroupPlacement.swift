import Observation
import SwiftUI

/// The group chosen in a form, and why when it is full (002 FR-024). An empty id is no group.
struct GroupPick: Hashable, Sendable {
    var groupId = ""
    var reason = ""
    var label = ""

    var id: String? { groupId.isEmpty ? nil : groupId }
    var overrideReason: String? {
        let text = reason.trimmingCharacters(in: .whitespacesAndNewlines)
        return text.isEmpty ? nil : text
    }
}

enum GroupChoices {
    /// Whether `adding` more pupils go over the places of the picked group.
    static func needsReason(_ groups: [Sched.Group], _ groupId: String, adding: Int) -> Bool {
        guard let group = groups.first(where: { $0.id == groupId }), let capacity = group.capacity else { return false }
        return group.studentCount + adding > capacity
    }

    /// «الصف الثالث · 14/14 · ممتلئة»; the programme and the period too when another group has the same label.
    static func label(_ group: Sched.Group, among all: [Sched.Group], full: String) -> String {
        var parts = [group.label]
        if all.contains(where: { $0.id != group.id && $0.label == group.label }) { parts += [group.programmeName, group.periodLabel] }
        if let capacity = group.capacity {
            parts.append("\(group.studentCount)/\(capacity)")
            if group.studentCount >= capacity { parts.append(full) }
        }
        return parts.filter { !$0.isEmpty }.joined(separator: " · ")
    }

    @MainActor static func options(_ groups: [Sched.Group], _ l10n: L10n, _ digits: SchoolDigits) -> [MbOption] {
        groups.map { MbOption(id: $0.id, label: digits.format(label($0, among: groups, full: l10n.t("groups-full-chip")))) }
    }
}

/// The group select shared by enrolment, approval, the pupil's page and a selection (002 FR-024, 003 FR-010a).
/// Every choice says its places; a full one asks for the reason at once. `required` when the group is the point
/// of the form.
struct GroupField: View {
    let service: any GroupsService
    @Binding var pick: GroupPick
    var errors: [String: String] = [:]
    var required = false
    var adding = 1

    @State private var groups: [Sched.Group]?
    @State private var failed = false
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        let known = groups ?? []
        let none = required ? [] : [MbOption(id: "", label: l10n.t("students-filter-no-group"))]
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            MbSelect(
                label: l10n.t(required ? "import-field-student-group" : "students-field-group"),
                options: none + GroupChoices.options(known, l10n, digits),
                selectedId: required && pick.groupId.isEmpty ? nil : pick.groupId,
                error: errors["group_id"] ?? (failed ? l10n.t("android-school-work-unavailable") : nil), enabled: groups != nil
            ) { id in
                pick.groupId = id
                pick.label = known.first { $0.id == id }?.label ?? ""
            }
            .accessibilityIdentifier("group.field")
            if !required && pick.groupId.isEmpty { MbFieldMessage(text: l10n.t("students-group-help")) }
            if !pick.groupId.isEmpty, errors["capacity_override_reason"] != nil || GroupChoices.needsReason(known, pick.groupId, adding: adding) {
                MbTextField(
                    label: l10n.t("groups-override-reason"), text: $pick.reason, help: l10n.t("groups-override-help"),
                    error: errors["capacity_override_reason"], required: true
                )
            }
        }
        .task {
            do {
                groups = try await service.listGroups(query: nil).filter { !$0.archived }
            } catch {
                if !Task.isCancelled { failed = true }
            }
        }
    }
}

/// Adds the pupils of a record or of a selection to one group (003 FR-010a).
@Observable @MainActor
final class AddToGroupModel {
    var pick = GroupPick()
    private(set) var busy = false
    private(set) var failure: APIError?

    private let service: any GroupsService
    private let studentIds: @MainActor () async throws -> [String]

    init(service: any GroupsService, studentIds: @escaping @MainActor () async throws -> [String]) {
        self.service = service
        self.studentIds = studentIds
    }

    /// The server refused the size after all when somebody took the last place.
    var errors: [String: String] {
        guard case .problem(let problem) = failure else { return [:] }
        if problem.code == "capacity_exceeded", problem.canOverride == true { return ["capacity_override_reason": problem.title] }
        return problem.errors ?? [:]
    }

    /// What no field of the sheet shows.
    func banner(_ l10n: L10n) -> String? {
        guard let failure, errors.keys.allSatisfy({ !["group_id", "starts_on", "capacity_override_reason"].contains($0) }) else { return nil }
        return errors.values.first ?? failure.userMessage(l10n)
    }

    func submit(startsOn: String) async -> Sched.Placement? {
        guard !busy, let groupId = pick.id else { return nil }
        busy = true
        failure = nil
        defer { busy = false }
        do {
            return try await service.addStudents(
                groupId: groupId, studentIds: try await studentIds(), startsOn: startsOn, capacityOverrideReason: pick.overrideReason
            )
        } catch {
            failure = (error as? StudentFailure)?.api ?? APIError.from(error)
            return nil
        }
    }
}

struct AddToGroupSheet: View {
    let service: any GroupsService
    /// The pupil's name, or how many are selected.
    let who: String
    let count: Int
    let today: String
    let onAdded: (Sched.Placement, String) -> Void

    @State private var model: AddToGroupModel
    @State private var startsOn = ""
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(
        service: any GroupsService, who: String, count: Int, today: String,
        studentIds: @escaping @MainActor () async throws -> [String], onAdded: @escaping (Sched.Placement, String) -> Void
    ) {
        self.service = service
        self.who = who
        self.count = count
        self.today = today
        self.onAdded = onAdded
        _model = State(initialValue: AddToGroupModel(service: service, studentIds: studentIds))
    }

    var body: some View {
        StudentSheetBody {
            Text(verbatim: who).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
            if let text = model.banner(l10n) { MbBanner(kind: .error, text: text) }
            GroupField(service: service, pick: $model.pick, errors: model.errors, required: true, adding: count)
            MbDateField(
                label: l10n.t("groups-add-from"), iso: $startsOn, help: l10n.t("groups-add-from-help"),
                error: model.errors["starts_on"], required: true
            )
        } footer: {
            MbSheetButtons(
                confirm: l10n.t("students-add-to-group"), loading: model.busy, enabled: !model.pick.groupId.isEmpty && !startsOn.isEmpty
            ) {
                Task { if let placed = await model.submit(startsOn: startsOn) { onAdded(placed, model.pick.label) } }
            }
        }
        .onAppear { if startsOn.isEmpty { startsOn = today } }
    }
}

extension Sched.Placement {
    /// How many were added to which group, and how many were in it already.
    func message(_ label: String, _ l10n: L10n) -> String {
        [l10n.t("students-grouped-count", added, label), already > 0 ? l10n.t("groups-notice-already", already) : nil]
            .compactMap { $0 }.joined(separator: " ")
    }
}
