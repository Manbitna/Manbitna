import Observation
import SwiftUI

// Child-specific items for a guardian (005 FR-033, US8; Android `ChildItems`): a Home card per open item and the
// section on the child's page. They are notices the school addressed to one pupil's guardians; the school
// re-checks the guardian's link at each read, so nothing here filters. Their types (038 presence requests, 040
// behaviour notes) fill the generic card later; today every item shows its title and opens its notice.

typealias ChildItem = InboxSchemas.ChildItem

extension ChildItem: Identifiable {
    public var id: String { noticeId }
    var isOpen: Bool { state == .open }
}

protocol ChildItemReading: Sendable {
    /// `studentId` nil lists every linked child's items; `openOnly` is the Home's `state=open`.
    func items(studentId: String?, openOnly: Bool) async throws(APIError) -> [ChildItem]
}

struct LiveChildItemReader: ChildItemReading {
    let api: API
    let membershipId: String

    func items(studentId: String?, openOnly: Bool) async throws(APIError) -> [ChildItem] {
        try await API.run {
            try await api.inbox.listInboxChildItems(
                path: .init(membershipId: membershipId),
                query: .init(studentId: studentId, state: openOnly ? .open : .all, kinds: true)
            ).ok.body.json.items
        }
    }
}

/// The items of one list: Home (every child, open only) or a child's page (that child, all). The last answer
/// stays when a refresh fails, and the section stays hidden until something is listed.
@Observable @MainActor
final class ChildItemsModel {
    private(set) var items: [ChildItem] = []
    private(set) var failure: APIError?

    private let reader: any ChildItemReading
    private let studentId: String?
    private let openOnly: Bool

    init(reader: any ChildItemReading, studentId: String?, openOnly: Bool) {
        self.reader = reader
        self.studentId = studentId
        self.openOnly = openOnly
    }

    func load() async {
        do throws(APIError) {
            let read = try await reader.items(studentId: studentId, openOnly: openOnly)
            guard !Task.isCancelled else { return }
            items = read
            failure = nil
        } catch {
            if !Task.isCancelled { failure = error }
        }
    }

    /// Open items first, then past ones, each in the school's order (the school sends open urgent, open, closed).
    var current: [ChildItem] { items.filter(\.isOpen) }
    var past: [ChildItem] { items.filter { !$0.isOpen } }
}

enum ChildItemWords {
    /// The small line under or above a title, as Android: «عاجل», the kind of a behaviour note (040 FR-014), the
    /// child (Home card), the sent date, then «تم التذكير» while a reminder is outstanding.
    @MainActor static func line(_ item: ChildItem, childName: String?, date: String?, l10n: L10n) -> String {
        [
            item.urgent ? l10n.t("child-items-urgent") : nil, item.kindLabel, childName, date,
            item.isOpen && item.lastRemindedAt != nil ? l10n.t("inbox-reminded") : nil,
        ]
        .compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · ")
    }
}

/// The Home cards: one per open item, in the school's order, under the child's day. Hidden when empty.
struct ChildItemCards: View {
    let items: [ChildItem]
    /// A linked child's name from the app's own list; nil when the child is not in it.
    let childName: (String) -> String?
    let open: (SchoolRoute) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @WrittenDates private var dates

    var body: some View {
        ForEach(items) { item in
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: item.urgent ? "triangle-alert" : "bell", size: 18, color: item.urgent ? theme.colors.late : theme.colors.mainText)
                    let line = ChildItemWords.line(item, childName: childName(item.studentId), date: dates.moment(item.sentAt), l10n: l10n)
                    if !line.isEmpty {
                        Text(verbatim: line).mbText(theme.type.small).foregroundStyle(theme.colors.fg2).mbLineLimit(2)
                    }
                }
                Text(verbatim: item.title)
                    .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg).mbLineLimit(1)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.top, 2)
                HStack {
                    Spacer(minLength: 0)
                    // 040 FR-014: «قراءة الملاحظة», or the calmer «قراءة الإشادة».
                    let praise = item.praise == true
                    let read = praise ? "behaviour-family-read-praise" : BehaviourFamily.isNote(item) ? "behaviour-family-read" : "child-items-open"
                    MbButton(l10n.t(read), variant: praise ? .secondary : .tinted) { open(childItemRoute(item)) }
                }
                .padding(.top, 10)
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.vertical, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .mbCard()
            .padding(.horizontal, Tokens.Space.s4)
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("family.child-item")
        }
    }
}

/// 040 behaviour notes: an item opens with its type, so a registered renderer can draw it.
func childItemRoute(_ item: ChildItem) -> SchoolRoute {
    if item.isActivity { return ActivityInvitation.route(noticeId: item.noticeId) }
    return SchoolRoute(.ChildItem, id: item.noticeId, relatedId: BehaviourFamily.isNote(item) ? item.itemType : nil)
}

/// The child's page section: «من المدرسة», the current items then the past ones; the whole section is hidden
/// when the child has none.
struct ChildItemsSection: View {
    let model: ChildItemsModel
    let monthNames: String?
    let timeZone: String?
    let open: (SchoolRoute) -> Void
    /// The items this section lists; an item type with its own section (038 «طلبات المدرسة») is left out.
    var shows: (ChildItem) -> Bool = { _ in true }
    /// 040 behaviour notes: «ملاحظات المعلّمين» is the same section with its own title.
    var titleKey = "child-items-title"

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        if model.items.contains(where: shows) {
            VStack(alignment: .leading, spacing: 0) {
                MbSectionHeader(text: l10n.t(titleKey))
                group(l10n.t("child-items-current"), model.current.filter(shows))
                group(l10n.t("child-items-past"), model.past.filter(shows))
            }
            .accessibilityIdentifier("family.child-items")
        }
    }

    @ViewBuilder private func group(_ title: String, _ items: [ChildItem]) -> some View {
        if !items.isEmpty {
            Text(verbatim: title)
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                .padding(.horizontal, Tokens.Space.s4).padding(.top, Tokens.Space.s2)
                .accessibilityAddTraits(.isHeader)
            ForEach(items) { item in
                MbListRow(
                    primary: item.title, secondary: ChildItemWords.line(item, childName: nil, date: sent(item), l10n: l10n), showDivider: item.id != items.last?.id,
                    onTap: { open(childItemRoute(item)) },
                    trailing: { MbChevron() }
                )
                .accessibilityIdentifier("family.child-item")
            }
        }
    }

    private func sent(_ item: ChildItem) -> String {
        let day = FamilyClock.today(zone: timeZone, now: item.sentAt)
        return formatShortDate(day, language: l10n.language.rawValue, monthNames: monthNames, digits: digits)
    }
}
