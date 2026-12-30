import SwiftUI

/// A child's profile (P24 ChildProfile) or the student's own (P25 OwnStudentProfile): Android
/// `family/ChildProfileScreen.kt`, 002 US2-4. Never another guardian, a contact number or a link flag: the
/// school sends none of them, and none is asked for. Loading, unavailable and a withdrawn child are different states.
struct FamilyProfilePage: View {
    let context: PageContext
    let monthNames: String?

    @State private var model: FamilyProfileModel
    /// The guardian's items about this child (005 FR-033); nil for the student's own record.
    @State private var childItems: ChildItemsModel?
    /// 038: the state of each presence request listed for this child.
    @State private var presence: PresenceItemStates?
    /// 047 FR-009: this child's invitations, past ones included.
    @State private var activities: FamilyActivitiesModel?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    /// A nil `studentId` is the signed-in student's own record.
    init(context: PageContext, studentId: String?) {
        self.context = context
        monthNames = context.app.context?.school.monthNames
        _model = State(initialValue: FamilyProfileModel(
            reader: context.familyReader, studentId: studentId, onFailure: context.familyFailure
        ))
        if let studentId, context.app.context?.role == "guardian" {
            _childItems = State(initialValue: ChildItemsModel(
                reader: LiveChildItemReader(api: context.app.api, membershipId: context.familyMembershipId),
                studentId: studentId, openOnly: false
            ))
            _presence = State(initialValue: PresenceItemStates(
                service: LivePresenceService(api: context.app.api, membershipId: context.familyMembershipId)
            ))
            _activities = State(initialValue: FamilyActivitiesModel(
                service: LiveActivitiesService(client: context.app.api.activities, membershipId: context.familyMembershipId),
                studentId: studentId, openOnly: false
            ))
        }
    }

    var body: some View {
        VStack(spacing: 0) {
            if let profile = model.profile { band(profile) }
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    if let failure = model.failure {
                        MbBanner(
                            kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                            onAction: { Task { await model.load() } }
                        )
                        .padding(.horizontal, Tokens.Space.s4)
                    }
                    if let profile = model.profile {
                        MbProfilePortrait(name: profile.displayName, photo: profile.photo).padding(.horizontal, Tokens.Space.s4)
                        details(profile)
                    } else if model.failure == nil {
                        MbSkeleton(rows: 4).padding(.horizontal, Tokens.Space.s4)
                    }
                }
                .padding(.vertical, Tokens.Space.s3)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(theme.colors.bg)
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .mbLoad(owner: childItems) { await loadChildItems() }
    }

    private func loadChildItems() async {
        await childItems?.load()
        if let childItems { await presence?.load(childItems.items) }
        await activities?.load()
    }

    private func band(_ profile: FamilyProfile) -> some View {
        MbHeaderBand(bottomPadding: Tokens.Space.s4) {
            Text(verbatim: profile.displayName)
                .mbText(theme.type.heading).foregroundStyle(theme.colors.onMain)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
                .accessibilityIdentifier("family.subject")
        }
    }

    @ViewBuilder private func details(_ profile: FamilyProfile) -> some View {
        let language = l10n.language.rawValue
        if profile.archived {
            MbBanner(kind: .info, text: l10n.t("family-child-history-only")).padding(.horizontal, Tokens.Space.s4)
        }
        MbStatusChip(kind: .neutral, label: l10n.t(profile.statusKey)).padding(.horizontal, Tokens.Space.s4)
        MbFacts(facts: facts(profile, language: language), long: latin(profile)).padding(.horizontal, Tokens.Space.s4)
        // 029 FR-031: the pupil's progress; the school answers for the link (a guardian) or the pupil's own account.
        MbButton(l10n.t("progress-open"), variant: .secondary, icon: "chart-bar", size: .wide) {
            context.open(SchoolRoute(.StudentProgress, id: profile.studentId))
        }
        .padding(.horizontal, Tokens.Space.s4)
        .accessibilityIdentifier("family.progress")
        if childItems != nil { ChildAbsencesSection(app: context.app, studentId: profile.studentId, open: context.open) }
        if let childItems {
            if let presence {
                PresenceChildSection(
                    items: childItems.items.filter(\.isPresence), states: presence, zone: context.app.context?.school.timezone,
                    open: context.open
                )
            }
            // 040 behaviour notes: «ملاحظات المعلّمين» right under «طلبات المدرسة», then the other items of the school.
            ChildItemsSection(
                model: childItems, monthNames: monthNames, timeZone: context.app.context?.school.timezone, open: context.open,
                shows: BehaviourFamily.isNote, titleKey: "behaviour-family-title"
            )
            if let activities { ChildActivitiesSection(model: activities, monthNames: monthNames, open: context.open) }
            ChildItemsSection(
                model: childItems, monthNames: monthNames, timeZone: context.app.context?.school.timezone, open: context.open,
                shows: { !$0.isPresence && !BehaviourFamily.isNote($0) && !$0.isActivity }
            )
        }
        if !profile.groups.isEmpty {
            MbSectionHeader(text: l10n.t("students-tab-groups"))
            ForEach(Array(profile.groups.enumerated()), id: \.offset) { _, group in
                MbListRow(primary: group.groupLabel, secondary: range(of: group, language: language))
            }
        }
    }

    /// The name is in the header: here only what it does not say (048).
    private func facts(_ profile: FamilyProfile, language: String) -> [(String, String)] {
        var out = [(l10n.t("students-detail-school-number"), isolate(profile.schoolNumber))]
        if let key = profile.sexKey { out.append((l10n.t("students-detail-sex"), l10n.t(key))) }
        if let born = profile.dateOfBirth { out.append((l10n.t("students-detail-dob"), date(born, language: language))) }
        if let key = profile.relationshipKey { out.append((l10n.t("guardians-field-relationship"), l10n.t(key))) }
        return out
    }

    private func latin(_ profile: FamilyProfile) -> [(String, String)] {
        guard let latin = profile.nameLatin, !latin.isEmpty, profile.nameAr?.isEmpty == false else { return [] }
        return [(l10n.t("students-detail-latin"), isolate(latin))]
    }

    private func date(_ iso: String, language: String) -> String {
        LocalDate(iso: iso).map { formatRecordDate($0, language: language, monthNames: monthNames, digits: digits) } ?? iso
    }

    private func range(of group: FamilyGroupMembership, language: String) -> String {
        let start = date(group.startsOn, language: language)
        guard let end = group.endsOn else { return l10n.t("groups-membership-open", group.programmeName, start) }
        return l10n.t("groups-membership-range", group.programmeName, start, date(end, language: language))
    }
}

/// The guardian's children (P24 FamilyProfiles; Android `FamilyHomeScreen`): only children currently linked,
/// as the school lists them. Choosing one opens that child's profile and keeps the choice for the other pages.
struct FamilyProfilesPage: View {
    let context: PageContext

    @State private var model: FamilyChildrenModel
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(context: PageContext) {
        self.context = context
        _model = State(initialValue: FamilyChildrenModel(reader: context.familyReader, onFailure: context.familyFailure))
    }

    var body: some View {
        let colors = theme.colors
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                MbSectionHeader(text: l10n.t("section-child-chooser"))
                if let failure = model.failure {
                    MbBanner(
                        kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                        onAction: { Task { await model.load() } }
                    )
                    .padding(Tokens.Space.s4)
                }
                if let children = model.children {
                    if children.isEmpty {
                        MbEmptyState(text: l10n.t("empty-child-chooser"), icon: "users")
                            .frame(maxWidth: .infinity, minHeight: 280)
                    }
                    ForEach(children) { child in row(child) }
                } else if model.failure == nil {
                    MbSkeleton(rows: 3).padding(.horizontal, Tokens.Space.s4)
                }
            }
        }
        .background(colors.bg)
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
    }

    private func row(_ child: FamilyChild) -> some View {
        let selected = FamilyChildChoice.resolve(
            children: model.children ?? [], route: nil, remembered: FamilyMemory.shared.chosen(in: context.familyMembershipId)
        )?.id == child.id
        return MbListRow(
            primary: child.trimmedName, secondary: child.isPayer ? l10n.t("guardians-flag-payer") : nil,
            selected: selected,
            onTap: {
                FamilyMemory.shared.choose(child.id, in: context.familyMembershipId)
                context.open(SchoolRoute(.ChildProfile, id: child.id))
            },
            trailing: {
                MbStatusChip(kind: .neutral, label: l10n.t(child.statusKey))
            }
        )
        .accessibilityIdentifier("family.child")
    }
}
