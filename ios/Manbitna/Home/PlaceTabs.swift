import SwiftUI

/// What waits behind each entry, by tab id (051 FR-015; Android `api/OfficeApi.kt` `MenuCounts`). A figure the
/// person may not have is absent; `messages` is announcements and chat.
struct MenuCounts: Equatable, Sendable {
    var tabs: [String: Int] = [:]
    var messages = 0

    /// The figure of an entry: the sum of its tabs'.
    func entry(_ tabIds: [String]) -> Int { tabIds.reduce(0) { $0 + (tabs[$1] ?? 0) } }

    init(tabs: [String: Int] = [:], messages: Int = 0) {
        self.tabs = tabs
        self.messages = messages
    }

    init?(json: Data) {
        guard let o = try? JSONSerialization.jsonObject(with: json) as? [String: Any] else { return nil }
        let today = o["today"] as? [String: Any]
        let figures: [(String, Any?)] = [
            ("notification-center", o["notifications"]), ("late-registers", today?["lateRegisters"]),
            ("absent", today?["absentToCall"]), ("cover", today?["uncovered"]),
            ("behaviour-notes", o["behaviourNotes"]), ("registers", o["myRegisters"]),
        ]
        self.init(
            tabs: Dictionary(uniqueKeysWithValues: figures.compactMap { id, value in (value as? Int).map { (id, $0) } }),
            messages: o["messages"] as? Int ?? 0
        )
    }
}

extension EnvironmentValues {
    @Entry var menuCounts = MenuCounts()
}

/// The tab row of an entry (051 FR-014): one row, the tab of the page shown selected.
struct PlaceTabs: View {
    let tabs: [SchoolSections.PlaceTab]
    let page: SchoolPage
    let onSelect: (SchoolSections.PlaceTab) -> Void

    @Environment(\.menuCounts) private var counts
    @Environment(\.l10n) private var l10n

    var body: some View {
        MbTabs(
            tabs: tabs.map { tab in
                MbTabItem(id: tab.id, label: l10n.t(tab.labelKey), badgeCount: counts.tabs[tab.id].flatMap { $0 > 0 ? $0 : nil })
            },
            selectedId: tabs.first { $0.page == SchoolSections.viewOwner(page) }?.id ?? ""
        ) { id in
            if let tab = tabs.first(where: { $0.id == id }), tab.page != page { onSelect(tab) }
        }
    }
}

/// 051 FR-022: the note that the menu changed, on the home of the office, teachers and finance officers, until it
/// is closed on this device or the date passes. Guardians and students never see it: their phone menu did not change.
struct MenuNote: View {
    @AppStorage("manbitna:menu-note:051") private var closed = false
    @Environment(\.l10n) private var l10n

    var body: some View {
        if !closed, Date.now < Self.until {
            MbBanner(kind: .info, text: l10n.t("menu-note"), onClose: { closed = true }, closeLabel: l10n.t("action-close"))
        }
    }

    /// The end of 31 January 2027.
    private static let until = DateComponents(calendar: Calendar(identifier: .gregorian), year: 2027, month: 2, day: 1).date ?? .distantPast
}
