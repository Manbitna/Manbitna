import Changes064
import Observation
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

// MARK: - 064 change cards

/// The guardian's Home cards of changed lessons (064 FR-032 to FR-032b): the school says which show and writes the times.
protocol FamilyChangeService: Sendable {
    func cards() async throws -> [LessonWire.FamilyCard]
    func dismiss(studentId: String, items: [LessonWire.ItemRef]) async throws
}

struct LiveFamilyChangeService: FamilyChangeService {
    let api: API
    let membershipId: String

    func cards() async throws -> [LessonWire.FamilyCard] {
        try await api.lessonChanges.listFamilyChangeCards(path: .init(membershipId: membershipId)).ok.body.json.cards
    }

    func dismiss(studentId: String, items: [LessonWire.ItemRef]) async throws {
        _ = try await api.lessonChanges.dismissFamilyChangeCard(
            path: .init(membershipId: membershipId), body: .json(.init(studentId: studentId, items: items))
        ).noContent
    }
}

@Observable @MainActor
final class FamilyChangeCardsModel {
    private(set) var cards: [LessonWire.FamilyCard] = []
    private(set) var failure: APIError?
    private let service: any FamilyChangeService

    init(service: any FamilyChangeService) { self.service = service }

    /// Beside Home: without an answer the last cards stay.
    func load() async {
        cards = (try? await service.cards()) ?? cards
    }

    /// «فهمت», for the changes the card showed; it stays until the school has it.
    func seen(_ card: LessonWire.FamilyCard) async {
        failure = nil
        do {
            try await service.dismiss(studentId: card.studentId, items: card.items.map(\.value1))
            cards.removeAll { $0.studentId == card.studentId }
        } catch {
            failure = APIError.from(error)
        }
    }
}

struct FamilyChangeCards: View {
    let model: FamilyChangeCardsModel
    let monthNames: String?
    let open: (SchoolRoute) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        let format = PageFormat(l10n: l10n, monthNames: monthNames, digits: digits)
        ForEach(model.cards, id: \.studentId) { card in
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                Text(verbatim: l10n.t("change-card-title", card.childName))
                    .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    .accessibilityAddTraits(.isHeader)
                ForEach(card.items, id: \.value1.id) { item in
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(Self.lines(item, format), id: \.self) { SchedBody(text: $0) }
                    }
                }
                if card.more > 0 { SchedBody(text: digits.format(l10n.t("change-card-more", card.more))) }
                FailureBanner(failure: model.failure) {}
                MbButtonRow {
                    MbButton(l10n.t("change-card-open", card.childName), variant: .secondary, size: .wide) {
                        open(SchoolRoute(.FamilyWeek, id: card.studentId, date: card.items.first?.value2.from))
                    }
                    MbButton(l10n.t("change-card-seen"), size: .wide) { Task { await model.seen(card) } }
                }
            }
            .padding(Tokens.Space.s4)
            .mbCard()
            .padding(.horizontal, Tokens.Space.s4)
            .accessibilityIdentifier("family.change-card")
        }
    }

    /// The change, its room when it moved, then once or from which date.
    static func lines(_ item: LessonWire.FamilyCard.ItemsPayloadPayload, _ format: PageFormat) -> [String] {
        let change = item.value2
        return [
            change.before.map { format.t("change-card-moved", change.group, change.now, $0) }
                ?? format.t("change-card-new", change.group, change.now),
            change.room.map { format.t("change-card-room", $0) },
            change.scope == .once ? format.t("change-card-once") : change.from.map { format.t("change-card-weekly", format.date($0)) },
        ].compactMap { $0 }
    }
}
