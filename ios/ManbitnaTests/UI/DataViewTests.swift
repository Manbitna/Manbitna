import SwiftUI
import Testing
import UIKit
@testable import Manbitna

/// 046 FR-021, FR-022: selection and list state, as Android `DataViewStateTest`.
struct DataViewStateTests {
    private let loaded = ["a", "b", "c"]
    private var picked: MbDataViewState { MbDataViewState().startSelecting("a").toggle("b", loaded: loaded) }

    @Test func holdingARowStartsSelectingAndATapTicksAndUnticks() {
        #expect(picked.selecting)
        #expect(picked.ids == ["a", "b"])
        let none = picked.toggle("a", loaded: loaded).toggle("b", loaded: loaded)
        #expect(none.selecting, "unticking the last row stays in selection")
        #expect(none.selectedCount(total: 96) == 0)
    }

    @Test func aNewViewSearchOrFilterClearsTheSelection() {
        for next in [picked.withView("archived"), picked.withQuery("x"), picked.withFilters(["group": "g1"])] {
            #expect(!next.selecting)
            #expect(next.ids.isEmpty)
        }
    }

    @Test func theSameViewSearchOrFilterAndANewOrderKeepIt() {
        for next in [picked.withView(nil), picked.withQuery(""), picked.withFilters([:]), picked.withFilters([:], order: "-name")] {
            #expect(next.ids == picked.ids)
        }
    }

    @Test func everyResultIsAFlagThatCoversRowsNotLoaded() {
        let all = picked.selectAll()
        #expect(all.ids.isEmpty)
        #expect(all.isSelected("not loaded yet"))
        #expect(all.selectedCount(total: 96) == 96)
    }

    @Test func untickingOneOfEveryResultKeepsTheOtherLoadedRows() {
        let next = picked.selectAll().toggle("b", loaded: loaded)
        #expect(!next.all)
        #expect(next.ids == ["a", "c"])
    }

    @Test func emptyFilterValuesAreNoFilterAndClearingKeepsViewAndOrder() {
        let state = MbDataViewState(view: "v", sort: "name").withQuery("x").withFilters(["group": "g1", "kind": ""])
        #expect(state.filters == ["group": "g1"])
        #expect(state.cleared() == MbDataViewState(view: "v", sort: "name"))
    }

    @Test func leavingSelectionForgetsIt() {
        #expect(picked.leaveSelection() == MbDataViewState())
    }

    @Test func dangerActionFlagRoundTrips() {
        let neutral = MbDataAction(label: "Accept", icon: "check")
        let danger = MbDataAction(label: "Decline", icon: "x", danger: true)
        #expect(!neutral.danger)
        #expect(danger.danger)
    }
}

/// Serializes tests that attach a key `UIWindow` to the shared simulator scene so parallel Swift Testing
/// suites do not steal first-responder focus or starve each other's runloop.
@MainActor enum TestWindowLock {
    private static var busy = false
    private static var waiters: [CheckedContinuation<Void, Never>] = []

    static func withWindow<T>(_ body: @MainActor () async throws -> T) async rethrows -> T {
        if busy {
            await withCheckedContinuation { waiters.append($0) }
        }
        busy = true
        defer {
            if !waiters.isEmpty {
                waiters.removeFirst().resume()
            } else {
                busy = false
            }
        }
        return try await body()
    }

    static func waitUntil(timeout: Duration = .seconds(10), _ condition: @MainActor () -> Bool) async throws -> Bool {
        let deadline = ContinuousClock.now + timeout
        while !condition() {
            if ContinuousClock.now >= deadline { return false }
            try await Task.sleep(for: .milliseconds(50))
        }
        return true
    }
}

/// 046 T012: every state drawn in a window, right to left, at the default and the largest text size.
/// The pictures are written to `MB_SHOTS_DIR` when it is set, for looking at beside the mockup.
@MainActor
struct DataViewGalleryTests {
    private func draw(_ view: some View, name: String, size: DynamicTypeSize) async throws {
        try await TestWindowLock.withWindow {
            let root = view
                .mbTheme(paletteId: nil, styleId: nil, appearance: .light)
                .appLanguage(.ar)
                .dynamicTypeSize(size)
            let scene = try #require(UIApplication.shared.connectedScenes.first as? UIWindowScene)
            let window = UIWindow(windowScene: scene)
            window.frame = CGRect(x: 0, y: 0, width: 390, height: 844)
            window.rootViewController = UIHostingController(rootView: root)
            window.makeKeyAndVisible()
            defer { window.isHidden = true }
            try await Task.sleep(for: .milliseconds(400))
            let image = UIGraphicsImageRenderer(bounds: window.bounds).image { _ in
                window.drawHierarchy(in: window.bounds, afterScreenUpdates: true)
            }
            #expect(image.size.width == 390)
            if let dir = ProcessInfo.processInfo.environment["MB_SHOTS_DIR"] {
                try image.pngData()?.write(to: URL(filePath: dir).appending(path: "\(name).png"))
            }
        }
    }

    @Test(arguments: DataViewDemo.allCases)
    func everyStateDraws(_ demo: DataViewDemo) async throws {
        try await draw(DataViewDemoScreen(demo), name: demo.rawValue, size: .large)
        try await draw(DataViewDemoScreen(demo), name: "\(demo.rawValue)-largest", size: .accessibility5)
    }

    @Test func theSheetsDraw() async throws {
        let row = DataViewDemo.directory.rows[0]
        let menu = MbBottomSheetSurface(title: row.title, hasFooter: false) { MbRowMenu(row: row) {} } footer: { EmptyView() }
        try await draw(menu, name: "menu-sheet", size: .large)
        let filter = MbBottomSheetSurface {
            MbFilterFields(
                draft: .constant(DataViewDemo.filtered.state), filters: DataViewDemo.filters,
                sorts: DataViewDemo.sorts, showsTitle: true
            )
        } footer: {
            MbFilterFooter(resultCount: 24, onApply: {}, onClear: {})
        }
        try await draw(filter, name: "filter-sheet", size: .large)
    }

    /// 009 FR-038, FR-040: the time picker open, a row whose chip and button sit under the name, one row of buttons.
    @Test func thePickersTheCrowdedRowAndTheButtonRowDraw() async throws {
        let row = MbDataRow(
            id: "1", title: "إبراهيم بن عبد الرحمن المزغراني", second: "الأولى أ · \(timeRange("08:00", "09:00")) · أمينة بوزيد",
            chip: MbDataChip(kind: .absent, label: "لم يُتّصل"), button: MbDataAction(label: "اتصال", icon: "phone"),
            menu: [MbDataAction(label: "فتح", icon: "calendar-days")]
        )
        let view = ScrollView {
            VStack(spacing: 16) {
                MbDateField(label: "تاريخ الميلاد", iso: .constant("2016-05-12"), optional: true)
                MbTimePicker(label: "البداية", time: .constant("08:10"), expandedInitially: true)
                MbDataView(state: .constant(MbDataViewState()), rows: [row], total: 1, emptyText: "", printTitle: "", onPrint: { _ in })
                    .frame(height: 260)
                MbButtonRow(more: [MbDataAction(label: "إلغاء", icon: "x", danger: true)]) {
                    MbButton("تذكير من لم يردّ", variant: .secondary, size: .wide) {}
                    MbButton("سُلِّم", size: .wide) {}
                }
            }
            .padding()
        }
        try await draw(view, name: "pickers", size: .large)
        try await draw(view, name: "pickers-largest", size: .accessibility5)
    }
}
