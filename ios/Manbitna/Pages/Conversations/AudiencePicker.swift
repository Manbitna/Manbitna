import SwiftUI
import Conversations031

/// The audiences chosen for a new group room (031 FR-004, FR-013): any mix of segments.
struct RoomAudience: Equatable {
    var allStaff = false
    var teachersOnly = false
    var groupTeachers: Set<String> = []
    var groupGuardians: Set<String> = []
    var committee: Set<String> = []

    /// One removable chip at the top of the picker. A fully chosen class section is one chip.
    enum Chip: Hashable {
        case allStaff, teachersOnly, allGuardians, allTeachers
        case guardians(String), teachers(String), member(String)
    }

    var count: Int { (allStaff ? 1 : 0) + (teachersOnly ? 1 : 0) + groupTeachers.count + groupGuardians.count + committee.count }

    /// Segments in the order the server previews them (unchanged from the earlier sheet).
    var segments: [(kind: String, groupId: String?, membershipId: String?)] {
        var result: [(kind: String, groupId: String?, membershipId: String?)] = []
        if allStaff { result.append(("all_staff", nil, nil)) }
        if teachersOnly { result.append(("teachers_only", nil, nil)) }
        for id in groupTeachers.sorted() { result.append(("group_teachers", id, nil)) }
        for id in groupGuardians.sorted() { result.append(("group_guardians", id, nil)) }
        for id in committee.sorted() { result.append(("committee_member", nil, id)) }
        return result
    }

    /// Chips in the picker's order: school, guardians, teachers, named staff.
    func chips(groupIds: [String], staffIds: [String]) -> [Chip] {
        var result: [Chip] = []
        if allStaff { result.append(.allStaff) }
        if teachersOnly { result.append(.teachersOnly) }
        let all = Set(groupIds)
        if !all.isEmpty && all.isSubset(of: groupGuardians) {
            result.append(.allGuardians)
        } else {
            result += groupIds.filter(groupGuardians.contains).map(Chip.guardians)
        }
        if !all.isEmpty && all.isSubset(of: groupTeachers) {
            result.append(.allTeachers)
        } else {
            result += groupIds.filter(groupTeachers.contains).map(Chip.teachers)
        }
        result += staffIds.filter(committee.contains).map(Chip.member)
        return result
    }

    mutating func remove(_ chip: Chip) {
        switch chip {
        case .allStaff: allStaff = false
        case .teachersOnly: teachersOnly = false
        case .allGuardians: groupGuardians = []
        case .allTeachers: groupTeachers = []
        case .guardians(let id): groupGuardians.remove(id)
        case .teachers(let id): groupTeachers.remove(id)
        case .member(let id): committee.remove(id)
        }
    }

    /// Select all when any visible class is missing, otherwise clear the visible ones.
    static func toggleAll(_ set: inout Set<String>, visible: [String]) {
        if Set(visible).isSubset(of: set) { set.subtract(visible) } else { set.formUnion(visible) }
    }
}

/// اختيار المستلمين: chosen chips on top, one search, sections by audience type (031 FR-013).
struct RoomAudiencePicker: View {
    @Binding var audience: RoomAudience
    let options: ConvWire.ConversationOptions

    @State private var query = ""
    @State private var expanded: Set<String> = []
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var searching: Bool { !query.trimmingCharacters(in: .whitespaces).isEmpty }
    private func matches(_ label: String) -> Bool { !searching || ArabicSearch.matches(label, query) }
    private var groups: [(id: String, label: String)] {
        options.groups.map { ($0.id, $0.label) }.filter { matches($0.label) }
    }
    private var staff: [(id: String, label: String)] {
        options.staff.map { ($0.membershipId, $0.label) }.filter { matches($0.label) }
    }
    private var schoolRows: [(id: String, label: String)] {
        var rows: [(String, String)] = []
        if options.canTargetAllStaff { rows.append(("all_staff", l10n.t("conversations-seg-all-staff"))) }
        if options.canTargetTeachersOnly { rows.append(("teachers_only", l10n.t("conversations-seg-teachers-only"))) }
        return rows.filter { matches($0.1) }
    }

    var body: some View {
        let colors = theme.colors
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            HStack(spacing: Tokens.Space.s2) {
                Text(verbatim: l10n.t("conversations-room-segments"))
                    .mbText(theme.type.small).fontWeight(.semibold).foregroundStyle(colors.fg2)
                Spacer()
                if audience.count > 0 {
                    Text(verbatim: l10n.t("conversations-audience-chosen", digits.format("\(audience.count)")))
                        .mbText(theme.type.caption).fontWeight(.semibold).foregroundStyle(colors.mainText)
                    Button(l10n.t("conversations-audience-clear-all")) { audience = RoomAudience() }
                        .mbText(theme.type.caption).foregroundStyle(colors.mainText)
                        .accessibilityIdentifier("audience.clear")
                }
            }
            chosenChips
            MbSearchField(label: l10n.t("conversations-audience-search"), query: $query, clearLabel: l10n.t("action-close"), showsLabel: false)
            if !schoolRows.isEmpty {
                card {
                    sectionTitle(l10n.t("conversations-audience-school"))
                    ForEach(schoolRows, id: \.id) { row in
                        MbHairline(inset: Tokens.Space.s3)
                        let on = row.id == "all_staff" ? audience.allStaff : audience.teachersOnly
                        checkRow(label: row.label, selected: on) {
                            if row.id == "all_staff" {
                                audience.allStaff.toggle()
                                if audience.allStaff { audience.teachersOnly = false; audience.committee = [] }
                            } else if !audience.allStaff {
                                audience.teachersOnly.toggle()
                            }
                        }
                    }
                }
            }
            // Under «all staff», its parent: chosen with it, and not separately (054 FR-024).
            if !staff.isEmpty {
                listSection(
                    key: "staff", title: l10n.t("conversations-seg-committee"), items: staff,
                    set: Binding(
                        get: { audience.allStaff ? Set((options.staff).map { $0.membershipId }) : audience.committee },
                        set: { if !audience.allStaff { audience.committee = $0 } }
                    ), selectAll: false
                )
            }
            if !groups.isEmpty {
                classSection(key: "guardians", title: l10n.t("conversations-audience-guardians"), set: $audience.groupGuardians)
                classSection(key: "teachers", title: l10n.t("conversations-audience-teachers"), set: $audience.groupTeachers)
            }
            if searching && schoolRows.isEmpty && groups.isEmpty && staff.isEmpty {
                MbEmptyState(text: l10n.t("conversations-search-empty"), icon: "search")
            }
        }
    }

    @ViewBuilder private var chosenChips: some View {
        let colors = theme.colors
        let chips = audience.chips(groupIds: options.groups.map(\.id), staffIds: options.staff.map(\.membershipId))
        if chips.isEmpty {
            Text(verbatim: l10n.t("conversations-audience-none"))
                .mbText(theme.type.caption).foregroundStyle(colors.fg2)
        } else {
            MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                ForEach(chips, id: \.self) { chip in
                    let label = chipLabel(chip)
                    Button { withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.15)) { audience.remove(chip) } } label: {
                        HStack(spacing: 5) {
                            Text(verbatim: label).mbText(theme.type.caption).fontWeight(.semibold)
                                .foregroundStyle(colors.mainText).lineLimit(1)
                            MbIconImage(name: "x", size: 12, color: colors.mainText)
                        }
                        .padding(.horizontal, 10)
                        .frame(minHeight: 30)
                        .background(colors.mainTint, in: Capsule())
                        .overlay(Capsule().strokeBorder(colors.main.opacity(0.3), lineWidth: Tokens.Size.hair))
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(l10n.t("conversations-audience-remove", label))
                }
            }
        }
    }

    private func chipLabel(_ chip: RoomAudience.Chip) -> String {
        let group = { (id: String) in options.groups.first { $0.id == id }?.label ?? id }
        switch chip {
        case .allStaff: return l10n.t("conversations-seg-all-staff")
        case .teachersOnly: return l10n.t("conversations-seg-teachers-only")
        case .allGuardians: return "\(l10n.t("conversations-seg-group-guardians")) · \(l10n.t("conversations-audience-all-classes"))"
        case .allTeachers: return "\(l10n.t("conversations-seg-group-teachers")) · \(l10n.t("conversations-audience-all-classes"))"
        case .guardians(let id): return "\(l10n.t("conversations-seg-group-guardians")) · \(group(id))"
        case .teachers(let id): return "\(l10n.t("conversations-seg-group-teachers")) · \(group(id))"
        case .member(let id): return options.staff.first { $0.membershipId == id }?.label ?? id
        }
    }

    private func classSection(key: String, title: String, set: Binding<Set<String>>) -> some View {
        listSection(key: key, title: title, items: groups, set: set, selectAll: true)
    }

    private func listSection(key: String, title: String, items: [(id: String, label: String)], set: Binding<Set<String>>, selectAll: Bool) -> some View {
        let colors = theme.colors
        let open = searching || expanded.contains(key)
        let total = key == "staff" ? options.staff.count : options.groups.count
        let visibleIds = items.map(\.id)
        let allOn = Set(visibleIds).isSubset(of: set.wrappedValue)
        return card {
            HStack(spacing: Tokens.Space.s2) {
                Button {
                    withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.18)) {
                        if expanded.contains(key) { expanded.remove(key) } else { expanded.insert(key) }
                    }
                } label: {
                    HStack(spacing: Tokens.Space.s2) {
                        MbIconImage(name: open ? "chevron-up" : "chevron-down", size: 15, color: colors.fg2)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(verbatim: title).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg)
                            Text(verbatim: l10n.t(
                                "conversations-audience-of",
                                digits.format("\(set.wrappedValue.count)"), digits.format("\(total)")
                            ))
                            .mbText(theme.type.caption).monospacedDigit()
                            .foregroundStyle(set.wrappedValue.isEmpty ? colors.fg2 : colors.mainText)
                        }
                        Spacer(minLength: Tokens.Space.s2)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(.isHeader)
                if selectAll {
                    Button(l10n.t(allOn ? "conversations-audience-clear-all" : "conversations-audience-select-all")) {
                        RoomAudience.toggleAll(&set.wrappedValue, visible: visibleIds)
                    }
                    .mbText(theme.type.caption).fontWeight(.semibold).foregroundStyle(colors.mainText)
                    .padding(.horizontal, 10).frame(minHeight: 30)
                    .background(colors.surface, in: Capsule())
                    .overlay(Capsule().strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
                    .accessibilityIdentifier("audience.\(key).all")
                }
            }
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.vertical, 10)
            if open {
                ForEach(items, id: \.id) { item in
                    MbHairline(inset: Tokens.Space.s3)
                    checkRow(label: item.label, selected: set.wrappedValue.contains(item.id)) {
                        if set.wrappedValue.contains(item.id) { set.wrappedValue.remove(item.id) } else { set.wrappedValue.insert(item.id) }
                    }
                }
            }
        }
    }

    private func sectionTitle(_ text: String) -> some View {
        Text(verbatim: text).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Tokens.Space.s3).padding(.vertical, 12)
            .accessibilityAddTraits(.isHeader)
    }

    private func card<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        VStack(spacing: 0, content: content)
            .background(theme.colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.card))
            .overlay(RoundedRectangle(cornerRadius: theme.radius.card).strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
            .clipShape(RoundedRectangle(cornerRadius: theme.radius.card))
    }

    private func checkRow(label: String, selected: Bool, action: @escaping () -> Void) -> some View {
        let colors = theme.colors
        return Button(action: action) {
            HStack(spacing: Tokens.Space.s3) {
                if selected {
                    MbIconImage(name: "circle-check", size: 18, color: colors.main)
                } else {
                    Circle().strokeBorder(colors.stone, lineWidth: 1.5).frame(width: 17, height: 17)
                }
                Text(verbatim: label)
                    .mbText(selected ? theme.type.bodyStrong : theme.type.body)
                    .foregroundStyle(colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, Tokens.Space.s3 - 6)
            .padding(.vertical, 9)
            // Inset tile so the selected fill reads as a deliberate shape inside the card, not a clipped band.
            .background(selected ? colors.mainTint.opacity(0.45) : Color.clear, in: RoundedRectangle(cornerRadius: 10))
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}
