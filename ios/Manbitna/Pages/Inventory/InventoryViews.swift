import SwiftUI

/// Inventory list (parity I01) with the add sheet (I03).
struct InventoryListView: View {
    @State var model: InventoryListModel
    let open: (SchoolRoute) -> Void

    @State private var adding = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    MbSegmented(
                        options: [MbOption(id: "service", label: l10n.t("inventory-state-service")), MbOption(id: "retired", label: l10n.t("inventory-state-retired"))],
                        selectedId: model.retired ? "retired" : "service"
                    ) { model.retired = $0 == "retired" }
                    MbTextField(label: l10n.t("inventory-number"), text: $model.numberQuery, kind: .ltr)
                    Text(verbatim: l10n.t("inventory-count", model.total)).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    if let failure = model.failure { MbBanner(kind: .error, text: failure.userMessage(l10n)) }
                }
                .padding(Tokens.Space.s4)
                if model.items.isEmpty && !model.loading {
                    MbEmptyState(text: l10n.t("inventory-empty"), icon: "layout-grid").frame(maxWidth: .infinity, minHeight: 240)
                }
                ForEach(model.items, id: \.id) { item in
                    row(item)
                }
                if model.next != nil {
                    MbButton(l10n.t("students-more"), variant: .secondary, size: .wide, enabled: !model.loading) { Task { await model.more() } }
                        .padding(Tokens.Space.s4)
                }
            }
        }
        .background(theme.colors.bg)
        .toolbar { ToolbarItem(placement: .topBarTrailing) { MbIconButton(icon: "plus", label: l10n.t("inventory-add")) { adding = true } } }
        .mbLoad(id: model.numberQuery, owner: model) {
            // The first load is at once; typing a number waits for a pause.
            if !model.numberQuery.isEmpty { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled else { return false }
            await model.reload()
            return model.failure == nil
        }
        .sheet(isPresented: $adding) {
            InventoryFormView(service: model.service, item: nil) { adding = false; Task { await model.reload() } }
                .environment(\.mbTheme, theme).environment(\.l10n, l10n).environment(\.schoolDigits, digits)
        }
    }
}

extension InventoryListView {
    @ViewBuilder func row(_ item: InvWire.Item) -> some View {
        let title = "\(digits.format(String(item.number))) · \(item._type)"
        let repair: String? = item.condition == .repair ? l10n.t("inventory-condition-repair") : nil
        let detail = [item.roomName, repair].compactMap { $0 }.joined(separator: " · ")
        MbListRow(primary: title, secondary: detail, onTap: { open(SchoolRoute(.Inventory, id: item.id)) })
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
                    } else {
                        MbButton(l10n.t("inventory-save"), variant: .secondary, size: .wide) { editing = true }
                    }
                    if askingReason {
                        MbTextField(label: l10n.t("inventory-reason"), text: $reason)
                        MbButton(l10n.t(item.retired ? "inventory-restore" : "inventory-retire"), variant: item.retired ? .primary : .danger, size: .wide, enabled: InventoryForm.validReason(reason)) { Task { await toggle(item) } }
                    } else {
                        MbButton(l10n.t(item.retired ? "inventory-restore" : "inventory-retire"), variant: item.retired ? .primary : .danger, size: .wide) { askingReason = true }
                        if !item.retired { Text(verbatim: l10n.t("inventory-retire-effect")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2) }
                    }
                    MbSectionHeader(text: l10n.t("inventory-history"))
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
