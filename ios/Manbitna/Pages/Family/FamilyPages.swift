import SwiftUI

/// School pages FamilyAttendance, FamilyWeek, FamilyProfiles, ChildProfile, OwnStudentProfile (US2; parity P24,
/// P25, P41; Android `family/` and `home/family/`). Every page names the child (or the student) it is about,
/// and every read goes through the school, which decides from the verified relationship (015 FR-002, FR-035).
@MainActor
enum FamilyPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        switch context.route.page {
        case .FamilyAttendance: AnyView(FamilySubjectPage(context: context) { FamilyAttendanceContent(subject: $0, several: $1, context: context) })
        case .FamilyWeek: AnyView(FamilySubjectPage(context: context) { subject, _ in FamilyWeekContent(subject: subject, context: context) })
        case .FamilyProfiles: AnyView(FamilyProfilesPage(context: context))
        case .ChildProfile: context.route.id.map { AnyView(FamilyProfilePage(context: context, studentId: $0)) }
        case .OwnStudentProfile: AnyView(FamilyProfilePage(context: context, studentId: nil))
        default: nil
        }
    }
}

extension PageContext {
    /// The family reads of this membership.
    @MainActor var familyReader: FamilyService {
        FamilyService(api: app.api, membershipId: app.context?.membershipId ?? "")
    }

    /// A failed read is told to the app, so a refused session or role is handled in one place.
    @MainActor var familyFailure: @MainActor (APIError) -> Void {
        { [app] error in app.noteFailure(error) }
    }

    var familyMembershipId: String { app.context?.membershipId ?? "" }
}

/// A family page that is about one person: the guardian's selected child, or the student themself. It names
/// that person at the top (with the switcher when the guardian has more than one child) and tells loading,
/// no children and unavailable apart before it shows `content`, which starts afresh for each person.
struct FamilySubjectPage<Content: View>: View {
    /// The person, and whether the guardian has several children.
    let content: (FamilySubject, Bool) -> Content

    /// Kept with the bottom bar tab (028 FR-036).
    @MbKept private var model: FamilySubjectModel
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(context: PageContext, @ViewBuilder content: @escaping (FamilySubject, Bool) -> Content) {
        self.content = content
        _model = MbKept(wrappedValue: FamilySubjectModel(
            reader: context.familyReader, membershipId: context.familyMembershipId,
            isGuardian: context.app.context?.role == "guardian", routeChild: context.route.id,
            onFailure: context.familyFailure
        ), "family.subject")
    }

    var body: some View {
        VStack(spacing: 0) {
            if let subject = model.subject { FamilyBand(model: model, subject: subject) }
            if let subject = model.subject {
                content(subject, model.children.count > 1).id(subject.id)
            } else {
                ScrollView { state.padding(Tokens.Space.s4) }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(theme.colors.bg)
        // A bottom-bar destination, as on Android: no top bar and no back above the band.
        .toolbar(.hidden, for: .navigationBar)
        // Reaches the page's scroll view, the child's own (which runs this after its load) or the waiting state's.
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .onAppear { model.followChoice() }
    }

    @ViewBuilder private var state: some View {
        if let failure = model.failure {
            MbBanner(
                kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                onAction: { Task { await model.load() } }
            )
        } else if model.settled {
            MbEmptyState(text: l10n.t("empty-child-chooser"), icon: "users")
                .frame(maxWidth: .infinity, minHeight: 280)
        } else {
            MbSkeleton(rows: 4)
        }
    }
}

/// The selected child's name, whole, in the header band; the guardian's children as a switcher when there
/// are several (015 FR-035: the selected child is distinguishable on every destination).
private struct FamilyBand: View {
    let model: FamilySubjectModel
    let subject: FamilySubject

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        MbHeaderBand(bottomPadding: Tokens.Space.s4) {
            if model.isGuardian, model.children.count > 1 {
                MbBandMeta(text: l10n.t("section-child-chooser"))
                MbChildSwitcher(
                    children: model.children.map { MbChild(id: $0.id, name: $0.trimmedName) },
                    selectedId: subject.id, onSelect: { model.select($0) }
                )
                .accessibilityIdentifier("family.children")
                .padding(.top, Tokens.Space.s2)
            } else {
                Text(verbatim: subject.name)
                    .mbText(theme.type.heading)
                    .foregroundStyle(theme.colors.onMain)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityAddTraits(.isHeader)
                    .accessibilityIdentifier("family.subject")
            }
        }
    }
}
