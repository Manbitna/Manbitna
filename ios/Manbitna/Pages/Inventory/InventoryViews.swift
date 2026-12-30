import SwiftUI

/// Inventory list (parity I01) on the data view (046) with the add sheet (I03).
struct InventoryListView: View {
    @State var model: InventoryListModel
    let open: (SchoolRoute) -> Void

    @State private var adding = false
    @State private var editing: InvWire.Item?
    @State private var failure: APIError?
    @State private var changing: InventoryBulkSheet.Kind?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.inviter) private var inviter

    var body: some View {
        VStack(spacing: 0) {
            if let failure {
                MbBanner(kind: .error, text: failure.userMessage(l10n)).padding(.horizontal, Tokens.Space.s4)
            }
            MbDataListView(
                list: model.data, rows: model.data.page.items.map(row), emptyText: l10n.t("inventory-empty"), views: views,
                searchLabel: l10n.t("inventory-number"), filters: filters,
                onOpen: { open(SchoolRoute(.Inventory, id: $0.id)) },
                bulk: bulk,
                onFailure: { failure = $0 as? APIError },
                title: l10n.t("inventory-title"),
                document: { [service = model.service] state throws(APIError) in try await service.printList(state) }
            )
        }
        .background(theme.colors.bg)
        .toolbar { ToolbarItem(placement: .topBarTrailing) { MbIconButton(icon: "plus", label: l10n.t("inventory-add")) { adding = true } } }
        .task { await model.loadOptions() }
        .mbBottomSheet(
            isPresented: Binding(get: { changing != nil }, set: { if !$0 { changing = nil } }), title: changing.map { l10n.t($0.labelKey) } ?? ""
        ) {
            if let changing {
                InventoryBulkSheet(kind: changing, rooms: model.rooms) { change throws(APIError) in
                    let changed = try await model.service.change(change, model.data.state)
                    self.changing = nil
                    model.data.state = model.data.state.leaveSelection()
                    inviter?.toast.show(l10n.t("inventory-notice-changed", digits.format(changed)))
                    Task { await model.data.load() }
                }
            }
        }
        .sheet(isPresented: $adding) { form(nil).mbSheetRoot() }
        .sheet(isPresented: Binding(get: { editing != nil }, set: { if !$0 { editing = nil } })) {
            if let editing { form(editing).mbSheetRoot() }
        }
    }

    private func form(_ item: InvWire.Item?) -> some View {
        InventoryFormView(service: model.service, item: item) {
            (adding, editing) = (false, nil)
            Task { await model.data.load(); await model.loadOptions() }
        }
        .environment(\.mbTheme, theme).environment(\.l10n, l10n).environment(\.schoolDigits, digits)
    }

    /// Retired items are left as they are, so their own view offers nothing (021 FR-013).
    private var bulk: [MbDataAction] {
        model.data.state.view == "retired" ? [] : InventoryBulkSheet.Kind.allCases.map { kind in
            MbDataAction(label: l10n.t(kind.labelKey), icon: kind.icon, danger: kind == .retire) { changing = kind }
        }
    }

    private var views: [MbViewTab] {
        model.data.page.views.map { view in
            let key = switch view.key {
            case "good": "inventory-condition-good"
            case "repair": "inventory-condition-repair"
            case "retired": "inventory-state-retired"
            default: "inventory-state-service"
            }
            return MbViewTab(key: view.key, label: l10n.t(key), count: view.count)
        }
    }

    private var filters: [MbDataFilter] {
        var out: [MbDataFilter] = []
        if !model.rooms.isEmpty || !model.types.isEmpty {
            out.append(MbDataFilter(
                name: "room", label: l10n.t("inventory-room"),
                choices: [MbOption(id: "none", label: l10n.t("inventory-no-room"))]
                    + model.rooms.map { MbOption(id: $0.id, label: [$0.name, $0.campus].compactMap { $0 }.joined(separator: " · ")) }
            ))
            out.append(MbDataFilter(name: "type", label: l10n.t("inventory-type"), choices: model.types.map { MbOption(id: $0, label: $0) }))
        }
        return out
    }

    private func row(_ item: InvWire.Item) -> MbDataRow {
        var menu = [MbDataAction(label: l10n.t("inventory-action-edit"), icon: "pencil") {
            if item.retired { open(SchoolRoute(.Inventory, id: item.id)) } else { editing = item }
        }]
        // Retiring asks for a reason, on the item's page.
        if !item.retired {
            menu.append(MbDataAction(label: l10n.t("inventory-retire"), icon: "circle-minus", danger: true) {
                open(SchoolRoute(.Inventory, id: item.id))
            })
        }
        return MbDataRow(
            id: item.id, title: "\(digits.format(String(item.number))) · \(item._type)",
            second: [item.roomName ?? l10n.t("inventory-no-room"), item.note].compactMap { $0 }.joined(separator: " · "),
            chip: item.condition == .repair ? MbDataChip(kind: .late, label: l10n.t("inventory-condition-repair")) : nil,
            menu: menu
        )
    }
}

/// The one question a change of the selection asks: which room, which condition, or why (021 FR-013).
struct InventoryBulkSheet: View {
    enum Kind: String, CaseIterable {
        case move, condition, retire

        var labelKey: String { "inventory-bulk-\(rawValue)" }
        var icon: String {
            switch self {
            case .move: "arrow-right"
            case .condition: "pencil"
            case .retire: "circle-minus"
            }
        }
    }

    let kind: Kind
    let rooms: [InvWire.Room]
    let change: (InventoryChange) async throws(APIError) -> Void

    @State private var roomId = ""
    @State private var repair = false
    @State private var reason = ""
    @State private var saving = false
    @State private var failure: APIError?
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            switch kind {
            case .move:
                MbSelect(
                    label: l10n.t("inventory-room"),
                    options: [MbOption(id: "", label: l10n.t("inventory-no-room"))]
                        + rooms.map { MbOption(id: $0.id, label: [$0.name, $0.campus].compactMap { $0 }.joined(separator: " · ")) },
                    selectedId: roomId
                ) { roomId = $0 }
            case .condition:
                MbSegmented(
                    options: [MbOption(id: "good", label: l10n.t("inventory-condition-good")), MbOption(id: "repair", label: l10n.t("inventory-condition-repair"))],
                    selectedId: repair ? "repair" : "good"
                ) { repair = $0 == "repair" }
            case .retire:
                MbTextField(label: l10n.t("inventory-reason"), text: $reason)
            }
            if let failure { MbBanner(kind: .error, text: failure.userMessage(l10n)) }
            MbButton(
                l10n.t(kind.labelKey), variant: kind == .retire ? .danger : .primary, size: .wide, loading: saving,
                enabled: !saving && (kind != .retire || InventoryForm.validReason(reason))
            ) { Task { await send() } }
        }
        .padding(Tokens.Space.s4)
    }

    private func send() async {
        (saving, failure) = (true, nil)
        defer { saving = false }
        do throws(APIError) {
            switch kind {
            case .move: try await change(.move(roomId: roomId.isEmpty ? nil : roomId))
            case .condition: try await change(.condition(repair: repair))
            case .retire: try await change(.retire(reason: reason.trimmingCharacters(in: .whitespacesAndNewlines)))
            }
        } catch { failure = error }
    }
}

/// The add (batch) and change form: type, room, condition, note, and for a batch the quantity and first number.
struct InventoryFormView: View {
    let service: any InventoryService
    let item: InvWire.Item?
    let done: () -> Void

    @State private var number = ""
    @State private var quantity = ""
    @State private var type = ""
    @State private var roomId = ""
    @State private var repair = false
    @State private var note = ""
    @State private var rooms: [InvWire.Room] = []
    @State private var next = 1
    @State private var failure: String?
    @State private var saving = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let failure { MbBanner(kind: .error, text: failure) }
                MbTextField(label: l10n.t("inventory-number"), text: $number, kind: .ltr)
                if item == nil { MbTextField(label: l10n.t("inventory-quantity"), text: $quantity, kind: .ltr) }
                MbTextField(label: l10n.t("inventory-type"), text: $type)
                MbSelect(
                    label: l10n.t("inventory-room"),
                    options: [MbOption(id: "", label: l10n.t("inventory-no-room"))] + rooms.map { MbOption(id: $0.id, label: [$0.name, $0.campus].compactMap { $0 }.joined(separator: " · ")) },
                    selectedId: roomId
                ) { roomId = $0 }
                MbSegmented(
                    options: [MbOption(id: "good", label: l10n.t("inventory-condition-good")), MbOption(id: "repair", label: l10n.t("inventory-condition-repair"))],
                    selectedId: repair ? "repair" : "good"
                ) { repair = $0 == "repair" }
                MbTextField(label: l10n.t("inventory-note"), text: $note)
                MbButton(l10n.t("inventory-save"), size: .wide, loading: saving, enabled: !type.trimmingCharacters(in: .whitespaces).isEmpty) { Task { await save() } }
                    .accessibilityIdentifier("inventory.save")
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        // A form: filled once, never again on a return or a pull (028 FR-036, FR-037).
        .mbLoad(refreshable: false) { () async -> Void in
            if let options = try? await service.options() { rooms = options.rooms; next = options.next }
            if let item {
                number = String(item.number); type = item._type; roomId = item.roomId ?? ""
                repair = item.condition == .repair; note = item.note ?? ""
            }
        }
    }

    private func save() async {
        guard let parsed = InventoryForm.number(number), item != nil ? parsed != nil : true else { failure = l10n.t("inventory-error-number", 1, 999_999); return }
        let condition: InvWire.ItemFields.ConditionPayload = repair ? .repair : .good
        let noteValue = note.trimmingCharacters(in: .whitespaces).isEmpty ? nil : note
        saving = true
        defer { saving = false }
        do throws(APIError) {
            if let item {
                _ = try await service.save(item.id, .init(number: parsed ?? item.number, _type: type, roomId: roomId.isEmpty ? nil : roomId, condition: condition, note: noteValue))
            } else {
                guard let count = InventoryForm.quantity(quantity) else { failure = l10n.t("inventory-error-quantity", 1, 50); return }
                _ = try await service.add(.init(number: parsed, quantity: count, _type: type, roomId: roomId.isEmpty ? nil : roomId, condition: repair ? .repair : .good, note: noteValue))
            }
            done()
        } catch {
            if case .problem(let problem) = error, let first = problem.errors?.values.first { failure = first } else { failure = error.userMessage(l10n) }
        }
    }
}

/// One item and its history, with change, retire and restore (parity I02, I04).
struct InventoryItemView: View {
    let service: any InventoryService
    let itemId: String

    @State private var loaded: (item: InvWire.Item, history: [InvWire.HistoryEntry])?
    @State private var failure: String?
    @State private var editing = false
    @State private var reason = ""
    @State private var askingReason = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let failure { MbBanner(kind: .error, text: failure) }
                if let loaded {
                    let item = loaded.item
                    Text(verbatim: [digits.format(String(item.number)), item._type].joined(separator: " · ")).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                    MbDetails(rows: [
                        MbDetailRow(label: l10n.t("inventory-room"), value: item.roomName ?? l10n.t("inventory-no-room")),
                        MbDetailRow(label: l10n.t("inventory-condition"), value: l10n.t(item.condition == .repair ? "inventory-condition-repair" : "inventory-condition-good")),
                        MbDetailRow(label: l10n.t("inventory-note"), value: item.note ?? "—"),
                    ])
                    if item.retired {
                        MbBanner(kind: .info, text: l10n.t("inventory-retired-note"))
                    }
                    if askingReason {
                        MbTextField(label: l10n.t("inventory-reason"), text: $reason)
                        MbButtonRow {
                            MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide) { askingReason = false; reason = "" }
                            MbButton(l10n.t(item.retired ? "inventory-restore" : "inventory-retire"), variant: item.retired ? .primary : .danger, size: .wide, enabled: InventoryForm.validReason(reason)) { Task { await toggle(item) } }
                        }
                    } else {
                        MbButtonRow {
                            if !item.retired {
                                MbButton(l10n.t("inventory-save"), variant: .secondary, size: .wide) { editing = true }
                            }
                            MbButton(l10n.t(item.retired ? "inventory-restore" : "inventory-retire"), variant: item.retired ? .primary : .danger, size: .wide) { askingReason = true }
                        }
                        if !item.retired { Text(verbatim: l10n.t("inventory-retire-effect")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2) }
                    }
                    MbSectionHeader(text: l10n.t("inventory-history")).padding(.horizontal, -Tokens.Space.s4)
                    ForEach(Array(loaded.history.enumerated()), id: \.offset) { _, entry in
                        MbListRow(primary: "\(entry.action.rawValue) · \(entry.actorName ?? "")", secondary: entry.reason)
                    }
                } else {
                    MbSkeleton(rows: 3)
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .mbLoad { await load() }
        .sheet(isPresented: $editing) {
            if let item = loaded?.item {
                InventoryFormView(service: service, item: item) { editing = false; Task { await load() } }
                    .environment(\.mbTheme, theme).environment(\.l10n, l10n).environment(\.schoolDigits, digits)
            }
        }
    }

    private func load() async {
        do throws(APIError) { loaded = try await service.item(itemId); failure = nil } catch { failure = error.userMessage(l10n) }
    }

    private func toggle(_ item: InvWire.Item) async {
        do throws(APIError) {
            _ = item.retired ? try await service.restore(item.id, reason: reason) : try await service.retire(item.id, reason: reason)
            askingReason = false; reason = ""
            await load()
        } catch {
            if case .problem(let problem) = error, let first = problem.errors?.values.first { failure = first } else { failure = error.userMessage(l10n) }
        }
    }
}

@MainActor
enum InventoryPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .Inventory, let id = context.app.context?.membershipId else { return nil }
        let service = LiveInventoryService(client: context.app.api.inventory, membershipId: id)
        // Android's page names: Inventory is the list, and with an id the item.
        if let itemId = context.route.id { return AnyView(InventoryItemView(service: service, itemId: itemId)) }
        return AnyView(InventoryListView(model: InventoryListModel(service: service), open: context.open))
    }
}
