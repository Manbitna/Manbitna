import Observation
import SwiftUI

// Port of Android `ui/components/Feedback.kt` (009 components 33 to 39) and the field message (40):
// banners, toasts, dialogs, bottom sheets, empty and loading states and the sync indicator.

/// Tells VoiceOver about a message that has just appeared (the equivalent of a polite live region).
@MainActor
private func announce(_ message: String, urgent: Bool = false) {
    guard !message.isEmpty else { return }
    var text = AttributedString(message)
    text.accessibilitySpeechAnnouncementPriority = urgent ? .high : .default
    AccessibilityNotification.Announcement(text).post()
}

// MARK: - 33 Banner

enum MbBannerKind: Sendable, CaseIterable {
    case info, success, warning, error

    var iconName: String {
        switch self {
        case .info: "info"
        case .success: "circle-check"
        case .warning: "triangle-alert"
        case .error: "circle-x"
        }
    }

    func accent(in colors: MbColors) -> Color {
        switch self {
        case .info: colors.excused
        case .success: colors.present
        case .warning: colors.late
        case .error: colors.absent
        }
    }
}

/// #33 Banner · تنبيه. A 1-point border and a 4-point start bar in the kind's colour, the kind's
/// shape, the text, an optional quiet action and an optional close. An error is announced at once,
/// the others politely.
struct MbBanner: View {
    let kind: MbBannerKind
    let text: String
    var actionLabel: String?
    var onAction: (() -> Void)?
    var onClose: (() -> Void)?
    var closeLabel: String?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.dynamicTypeSize) private var typeSize

    init(
        kind: MbBannerKind, text: String, actionLabel: String? = nil, onAction: (() -> Void)? = nil,
        onClose: (() -> Void)? = nil, closeLabel: String? = nil
    ) {
        self.kind = kind
        self.text = text
        self.actionLabel = actionLabel
        self.onAction = onAction
        self.onClose = onClose
        self.closeLabel = closeLabel
    }

    private var hasAction: Bool { !(actionLabel ?? "").isEmpty && onAction != nil }
    /// At large text the action drops under the sentence so both stay readable (015 FR-035).
    private var stacksAction: Bool { typeSize >= .xxLarge && hasAction }

    var body: some View {
        let colors = theme.colors
        let accent = kind.accent(in: colors)
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        HStack(spacing: Tokens.Space.s2) {
            MbIconImage(name: kind.iconName, size: Tokens.Size.iconMd, color: accent)
            if stacksAction {
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    message
                    actionButton
                }
            } else {
                message
                actionButton
            }
            if let onClose {
                MbIconButton(icon: "x", label: closeLabel ?? l10n.t("action-close"), action: onClose)
            }
        }
        .padding(.horizontal, Tokens.Space.s3)
        .padding(.vertical, Tokens.Space.s3)
        .padding(.leading, 4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(colors.bg, in: shape)
        .overlay(alignment: .leading) {
            Rectangle().fill(accent).frame(width: 4)
        }
        .clipShape(shape)
        .overlay(shape.strokeBorder(accent, lineWidth: Tokens.Size.hair))
        .accessibilityElement(children: .contain)
        .onAppear { announce(text, urgent: kind == .error) }
        .onChange(of: text) { _, new in announce(new, urgent: kind == .error) }
    }

    private var message: some View {
        Text(verbatim: text)
            .mbText(theme.type.small)
            .foregroundStyle(theme.colors.fg)
            .frame(maxWidth: .infinity, alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
    }

    @ViewBuilder private var actionButton: some View {
        if let actionLabel, let onAction, hasAction {
            MbButton(actionLabel, variant: .quiet, action: onAction).fixedSize()
        }
    }
}

// MARK: - 34 Toast

/// The one toast on screen. Android drives `MbToastHost` from a snackbar state; this is its
/// counterpart: call `show` and the host draws it for 4 seconds, 8 when it carries an action.
@MainActor
@Observable
final class MbToastState {
    struct Toast: Equatable, Identifiable, Sendable {
        let id = UUID()
        var message: String
        var actionLabel: String?
    }

    private(set) var current: Toast?
    @ObservationIgnored private var action: (() -> Void)?
    @ObservationIgnored private var hideTask: Task<Void, Never>?

    /// How long a toast stays: long enough to reach its action.
    nonisolated static func duration(hasAction: Bool) -> Duration {
        hasAction ? .seconds(8) : .seconds(4)
    }

    /// Shows `message`, replacing any toast already there (one at a time).
    func show(_ message: String, actionLabel: String? = nil, onAction: (() -> Void)? = nil) {
        hideTask?.cancel()
        let label = (actionLabel ?? "").isEmpty || onAction == nil ? nil : actionLabel
        let toast = Toast(message: message, actionLabel: label)
        current = toast
        action = label == nil ? nil : onAction
        announce(message)
        hideTask = Task { [weak self] in
            try? await Task.sleep(for: Self.duration(hasAction: label != nil))
            guard !Task.isCancelled else { return }
            self?.dismiss(toast.id)
        }
    }

    /// Runs the toast's action, then hides it.
    func perform() {
        let run = action
        dismiss()
        run?()
    }

    func dismiss(_ id: UUID? = nil) {
        if let id, current?.id != id { return }
        hideTask?.cancel()
        current = nil
        action = nil
    }
}

/// #34 Toast · رسالة عابرة. Place it at the bottom of the screen, above the tab bar:
/// `.overlay(alignment: .bottom) { MbToastHost(state: toasts) }`.
struct MbToastHost: View {
    let state: MbToastState
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    init(state: MbToastState) {
        self.state = state
    }

    var body: some View {
        ZStack {
            if let toast = state.current {
                MbToastBar(message: toast.message, actionLabel: toast.actionLabel) { state.perform() }
                    .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(reduceMotion ? nil : .easeOut(duration: 0.2), value: state.current)
    }
}

/// The toast's look: `fg` fill, `bg` text, the style's control radius.
struct MbToastBar: View {
    let message: String
    var actionLabel: String?
    var onAction: (() -> Void)?

    @Environment(\.mbTheme) private var theme

    init(message: String, actionLabel: String? = nil, onAction: (() -> Void)? = nil) {
        self.message = message
        self.actionLabel = actionLabel
        self.onAction = onAction
    }

    var body: some View {
        let colors = theme.colors
        HStack(spacing: Tokens.Space.s3) {
            Text(verbatim: message)
                .mbText(theme.type.small)
                .foregroundStyle(colors.bg)
                .frame(maxWidth: .infinity, alignment: .leading)
            if let actionLabel, !actionLabel.isEmpty, let onAction {
                // `bg` on `fg`: the link colour of the page would not reach 4.5:1 on this fill.
                Button(action: onAction) {
                    Text(verbatim: actionLabel)
                        .mbText(theme.type.bodyStrong)
                        .underline()
                        .foregroundStyle(colors.bg)
                        .frame(minWidth: 44, minHeight: 44)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s3)
        .background(colors.fg, in: RoundedRectangle(cornerRadius: theme.radius.control))
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s2)
        .accessibilityElement(children: .contain)
    }
}

// MARK: - 35 Dialog

/// #35 Dialog · نافذة تأكيد. A `raised` panel (the style's panel radius, at most 440 wide) over the
/// scrim. When `reasonRequired`, confirm stays disabled until the reason has 3 characters (FR-025).
/// Show it over a screen: `.overlay { if asking { MbDialog(…) } }`, or use `mbDialog(isPresented:…)`.
/// Back (VoiceOver escape) or a tap on the scrim cancels.
struct MbDialog: View {
    let title: String
    let message: String
    let confirmLabel: String
    var cancelLabel: String?
    var destructive = false
    var reasonRequired = false
    var reason: Binding<String>?
    var reasonLabel: String?
    let onConfirm: () -> Void
    let onDismiss: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(
        title: String, message: String, confirmLabel: String, cancelLabel: String? = nil,
        destructive: Bool = false, reasonRequired: Bool = false, reason: Binding<String>? = nil,
        reasonLabel: String? = nil, onConfirm: @escaping () -> Void, onDismiss: @escaping () -> Void
    ) {
        self.title = title
        self.message = message
        self.confirmLabel = confirmLabel
        self.cancelLabel = cancelLabel
        self.destructive = destructive
        self.reasonRequired = reasonRequired
        self.reason = reason
        self.reasonLabel = reasonLabel
        self.onConfirm = onConfirm
        self.onDismiss = onDismiss
    }

    /// The reason a record change needs: at least 3 characters once trimmed.
    static let minimumReasonLength = 3

    static func canConfirm(reasonRequired: Bool, reason: String) -> Bool {
        !reasonRequired || reason.trimmingCharacters(in: .whitespacesAndNewlines).count >= minimumReasonLength
    }

    var body: some View {
        let canConfirm = Self.canConfirm(reasonRequired: reasonRequired, reason: reason?.wrappedValue ?? "")
        ZStack {
            theme.colors.scrim
                .ignoresSafeArea()
                .onTapGesture(perform: onDismiss)
                .accessibilityHidden(true)
            ViewThatFits(in: .vertical) {
                panel(canConfirm: canConfirm)
                ScrollView { panel(canConfirm: canConfirm) }
            }
            .accessibilityAddTraits(.isModal)
            .accessibilityAction(.escape, onDismiss)
        }
    }

    private func panel(canConfirm: Bool) -> some View {
        let colors = theme.colors
        let shape = RoundedRectangle(cornerRadius: theme.radius.panel)
        return VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            Text(verbatim: title)
                .mbText(theme.type.title)
                .foregroundStyle(colors.fg)
                .accessibilityAddTraits(.isHeader)
            if !message.isEmpty {
                Text(verbatim: message)
                    .mbText(theme.type.body)
                    .foregroundStyle(colors.fg)
            }
            if reasonRequired, let reason {
                MbTextArea(label: reasonLabel ?? l10n.t("field-reason-required"), text: reason, required: true)
            }
            HStack(spacing: Tokens.Space.s2) {
                Spacer(minLength: 0)
                MbButton(cancelLabel ?? l10n.t("action-cancel"), variant: .secondary, action: onDismiss)
                MbButton(
                    confirmLabel, variant: destructive ? .dangerFill : .primary, enabled: canConfirm,
                    action: onConfirm
                )
            }
        }
        .padding(Tokens.Space.s5)
        .frame(maxWidth: 440)
        .background(colors.raised, in: shape)
        .overlay(shape.strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s4)
        .frame(maxWidth: .infinity)
    }
}

extension View {
    /// Shows an `MbDialog` over this view while `isPresented`; both buttons close it.
    func mbDialog(
        isPresented: Binding<Bool>, title: String, message: String, confirmLabel: String,
        cancelLabel: String? = nil, destructive: Bool = false, reasonRequired: Bool = false,
        reason: Binding<String>? = nil, reasonLabel: String? = nil, onConfirm: @escaping () -> Void
    ) -> some View {
        overlay {
            if isPresented.wrappedValue {
                MbDialog(
                    title: title, message: message, confirmLabel: confirmLabel, cancelLabel: cancelLabel,
                    destructive: destructive, reasonRequired: reasonRequired, reason: reason,
                    reasonLabel: reasonLabel,
                    onConfirm: {
                        isPresented.wrappedValue = false
                        onConfirm()
                    },
                    onDismiss: { isPresented.wrappedValue = false }
                )
                .transition(.opacity)
            }
        }
    }
}

// MARK: - 36 Bottom sheet

/// The inside of a bottom sheet: a title, content that scrolls, and a sticky footer under a hairline.
struct MbBottomSheetSurface<Content: View, Footer: View>: View {
    var title: String?
    let content: Content
    let footer: Footer
    var hasFooter: Bool
    /// The height that shows everything without scrolling.
    var onHeight: ((CGFloat) -> Void)?

    @Environment(\.mbTheme) private var theme
    @State private var heights: [String: CGFloat] = [:]

    init(title: String? = nil, hasFooter: Bool = true, onHeight: ((CGFloat) -> Void)? = nil, @ViewBuilder content: () -> Content, @ViewBuilder footer: () -> Footer) {
        self.title = title
        self.hasFooter = hasFooter
        self.onHeight = onHeight
        self.content = content()
        self.footer = footer()
    }

    var body: some View {
        VStack(spacing: 0) {
            if let title, !title.isEmpty {
                Text(verbatim: title)
                    .mbText(theme.type.heading)
                    .foregroundStyle(theme.colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, Tokens.Space.s4)
                    .padding(.top, Tokens.Space.s4)
                    .padding(.bottom, Tokens.Space.s2)
                    .accessibilityAddTraits(.isHeader)
                    .modifier(measured("title"))
            }
            ScrollView { content.frame(maxWidth: .infinity, alignment: .leading).modifier(measured("content")) }
                .scrollBounceBehavior(.basedOnSize)
            if hasFooter {
                MbHairline()
                footer
                    .padding(Tokens.Space.s4)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .modifier(measured("footer"))
            }
        }
        .background(theme.colors.raised)
    }

    private func measured(_ part: String) -> MbMeasuredHeight {
        MbMeasuredHeight { height in
            heights[part] = height
            // The title has room for the grab handle above it; content alone needs some.
            onHeight?(heights.values.reduce(0, +) + Tokens.Space.s2)
        }
    }
}

private struct MbMeasuredHeight: ViewModifier {
    let report: (CGFloat) -> Void

    func body(content: Content) -> some View {
        content.onGeometryChange(for: CGFloat.self) { $0.size.height.rounded(.up) } action: { report($0) }
    }
}

/// What a system sheet does not take from the page under it, or takes and should not: the app's direction is
/// lost on a phone set to another language, and the page's pull to refresh comes along.
private struct MbSheetRoot: ViewModifier {
    @Environment(\.l10n) private var l10n

    func body(content: Content) -> some View {
        content.environment(\.layoutDirection, l10n.language.layoutDirection).mbNoPull()
    }
}

extension View {
    /// Put it on the content of every plain `.sheet`; `mbBottomSheet` has it.
    func mbSheetRoot() -> some View { modifier(MbSheetRoot()) }

    /// Scroll views inside do not take the pull to refresh of the page around them.
    @ViewBuilder func mbNoPull() -> some View {
        // SwiftUI publishes `refresh` as read-only, though its key path can be written.
        if let key = \EnvironmentValues.refresh as? WritableKeyPath<EnvironmentValues, RefreshAction?> {
            environment(key, nil)
        } else {
            self
        }
    }
}

/// #36 Bottom sheet · لوحة سفلية. A system sheet as tall as its content, up to 90% of the screen, with the
/// grab handle, the style's panel corners and the `raised` fill; swipe down or back closes it.
/// Use it through `mbBottomSheet(isPresented:…)`.
struct MbBottomSheet<SheetContent: View, Footer: View>: ViewModifier {
    @Binding var isPresented: Bool
    var title: String?
    /// Nil fits the content. Name them for a sheet whose content keeps changing height, such as a live search.
    var detents: Set<PresentationDetent>?
    var hasFooter: Bool
    /// The content draws its own `MbBottomSheetSurface`, for a footer that follows the content's state.
    var ownSurface = false
    let sheetContent: SheetContent
    let footer: Footer

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.schoolCalendar) private var calendar
    @State private var height: CGFloat = 0

    /// The height of a sheet that fits its content: at most 90% of the screen, as the contract says.
    static func fitted(_ height: CGFloat, screen: CGFloat) -> PresentationDetent {
        height <= 0 ? .medium : height >= screen * 0.9 ? .fraction(0.9) : .height(height)
    }

    private var screen: CGFloat {
        UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.screen.bounds.height }.first ?? 800
    }

    init(
        isPresented: Binding<Bool>, title: String?, detents: Set<PresentationDetent>?, hasFooter: Bool, ownSurface: Bool = false,
        sheetContent: SheetContent, footer: Footer
    ) {
        _isPresented = isPresented
        self.title = title
        self.detents = detents
        self.hasFooter = hasFooter
        self.ownSurface = ownSurface
        self.sheetContent = sheetContent
        self.footer = footer
    }

    func body(content: Content) -> some View {
        content.sheet(isPresented: $isPresented) {
            Group {
                if ownSurface {
                    sheetContent.environment(\.mbSheetSurface, MbSheetSurface(title: title) { height = $0 })
                } else {
                    MbBottomSheetSurface(title: title, hasFooter: hasFooter) { height = $0 } content: { sheetContent } footer: { footer }
                }
            }
                .presentationDetents(detents ?? [Self.fitted(height, screen: screen)])
                .presentationDragIndicator(.visible)
                .presentationBackground(theme.colors.raised)
                .presentationCornerRadius(theme.radius.panel)
                .mbSheetRoot()
                .environment(\.mbTheme, theme)
                .environment(\.l10n, l10n)
                .environment(\.schoolDigits, digits)
                .environment(\.schoolCalendar, calendar)
        }
    }
}

/// What a sheet gives a content that draws its own surface: the title, and where to say how tall it is.
struct MbSheetSurface {
    var title: String?
    var onHeight: (CGFloat) -> Void = { _ in }
}

private struct MbSheetSurfaceKey: EnvironmentKey { static var defaultValue: MbSheetSurface { MbSheetSurface() } }

extension EnvironmentValues {
    var mbSheetSurface: MbSheetSurface {
        get { self[MbSheetSurfaceKey.self] }
        set { self[MbSheetSurfaceKey.self] = newValue }
    }
}

extension View {
    /// A sheet whose content draws its own `MbBottomSheetSurface` from `mbSheetSurface`.
    func mbBottomSheetForm<SheetContent: View>(
        isPresented: Binding<Bool>, title: String?, @ViewBuilder content: () -> SheetContent
    ) -> some View {
        modifier(MbBottomSheet(
            isPresented: isPresented, title: title, detents: nil, hasFooter: false, ownSurface: true,
            sheetContent: content(), footer: EmptyView()
        ))
    }

    func mbBottomSheet<SheetContent: View>(
        isPresented: Binding<Bool>, title: String? = nil,
        detents: Set<PresentationDetent>? = nil,
        @ViewBuilder content: () -> SheetContent
    ) -> some View {
        modifier(MbBottomSheet(
            isPresented: isPresented, title: title, detents: detents, hasFooter: false,
            sheetContent: content(), footer: EmptyView()
        ))
    }

    func mbBottomSheet<SheetContent: View, Footer: View>(
        isPresented: Binding<Bool>, title: String? = nil,
        detents: Set<PresentationDetent>? = nil,
        @ViewBuilder content: () -> SheetContent, @ViewBuilder footer: () -> Footer
    ) -> some View {
        modifier(MbBottomSheet(
            isPresented: isPresented, title: title, detents: detents, hasFooter: true,
            sheetContent: content(), footer: footer()
        ))
    }
}

// MARK: - 37 Empty state

/// #37 Empty state · حالة فارغة. The mark (or an icon) in a school-tinted disc, one line, an optional
/// second line and an optional action (012).
struct MbEmptyState: View {
    let text: String
    var detail: String?
    /// An icon name from `Icons.xcassets`; the Manbitna mark without one.
    var icon: String?
    var actionLabel: String?
    var onAction: (() -> Void)?

    @Environment(\.mbTheme) private var theme

    init(text: String, detail: String? = nil, icon: String? = nil, actionLabel: String? = nil, onAction: (() -> Void)? = nil) {
        self.text = text
        self.detail = detail
        self.icon = icon
        self.actionLabel = actionLabel
        self.onAction = onAction
    }

    var body: some View {
        let colors = theme.colors
        VStack(spacing: Tokens.Space.s2) {
            ZStack {
                Circle().fill(colors.mainTint)
                if let icon {
                    MbIconImage(name: icon, size: 28, color: colors.mainText)
                } else {
                    MarkGlyph(size: 32, bookColor: colors.mainText, pagesColor: colors.mainText)
                }
            }
            .frame(width: 64, height: 64)
            VStack(spacing: Tokens.Space.s1) {
                Text(verbatim: text)
                    .mbText(theme.type.bodyStrong)
                    .foregroundStyle(colors.fg)
                if let detail, !detail.isEmpty {
                    Text(verbatim: detail)
                        .mbText(theme.type.small)
                        .foregroundStyle(colors.fg2)
                }
            }
            .multilineTextAlignment(.center)
            .accessibilityElement(children: .combine)
            if let actionLabel, !actionLabel.isEmpty, let onAction {
                MbButton(actionLabel, action: onAction).padding(.top, Tokens.Space.s2)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(Tokens.Space.s6)
    }
}

// MARK: - 38 Loading

/// #38 Loading skeleton · هيكل تحميل. `surface` blocks in the shape of the content: a 1.2-second pulse,
/// still when Reduce Motion is on. VoiceOver hears one "loading".
struct MbSkeleton: View {
    var rows = 3

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var faded = false

    init(rows: Int = 3) {
        self.rows = rows
    }

    var body: some View {
        VStack(spacing: Tokens.Space.s3) {
            ForEach(0..<max(rows, 0), id: \.self) { _ in
                RoundedRectangle(cornerRadius: theme.radius.control)
                    .fill(theme.colors.surface)
                    .frame(height: 44)
            }
        }
        .opacity(reduceMotion ? 1 : (faded ? 1 : 0.55))
        .onAppear {
            guard !reduceMotion else { return }
            withAnimation(.linear(duration: 1.2).repeatForever(autoreverses: true)) { faded = true }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(l10n.t("loading"))
    }
}

/// #38 Loading spinner · مؤشر تحميل. A ring in `main` for buttons and fields; never full screen.
/// Still (a fixed arc) when Reduce Motion is on.
struct MbSpinner: View {
    var size: CGFloat = 20
    var color: Color?

    @Environment(\.mbTheme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var angle = 0.0

    init(size: CGFloat = 20, color: Color? = nil) {
        self.size = size
        self.color = color
    }

    var body: some View {
        let stroke = color ?? theme.colors.main
        ZStack {
            Circle().stroke(stroke.opacity(0.25), lineWidth: 2)
            Circle()
                .trim(from: 0, to: 0.25)
                .stroke(stroke, style: StrokeStyle(lineWidth: 2, lineCap: .round))
                .rotationEffect(.degrees(angle))
        }
        .padding(1)
        .frame(width: size, height: size)
        .accessibilityHidden(true)
        .onAppear {
            guard !reduceMotion else { return }
            withAnimation(.linear(duration: 0.9).repeatForever(autoreverses: false)) { angle = 360 }
        }
    }
}

// MARK: - 39 Sync indicator

/// Where the register's marks stand, exactly the states of Android `SyncIndicatorState`
/// (the sync engine's own): saved on this phone, a final register submitted from this phone,
/// sending, received by the school, failed, needs a new sign-in, role ended so nothing more can
/// be sent (the marks wait for the person to discard them).
enum MbSyncState: Sendable, CaseIterable {
    case savedLocal
    case submittedLocal
    case sending
    case sent
    case failed
    case needsSignIn
    case needsDiscardConfirm

    /// The Fluent message of the state; `.sent` takes the school's receipt time.
    var messageKey: String {
        switch self {
        case .savedLocal: "sync-saved-local"
        case .submittedLocal: "sync-submitted-local"
        case .sending: "sync-sending"
        case .sent: "sync-sent"
        case .failed: "sync-failed"
        case .needsSignIn: "register-sync-auth"
        case .needsDiscardConfirm: "android-register-role-ended"
        }
    }

    /// The sentence for the state. A received register with no time says it in the register's own
    /// words rather than printing a blank.
    func label(time: String?, l10n: L10n) -> String {
        if self == .sent {
            guard let time, !time.isEmpty else { return l10n.t("register-draft-received") }
            return l10n.t(messageKey, isolate(time))
        }
        return l10n.t(messageKey)
    }

    /// Port of Android `registerSyncLabel`: what the register's sticky bar says about delivery.
    /// "Submitted" is never said for a draft, and nothing is said before anything was sent.
    static func registerLabel(
        state: MbSyncState, submitted: Bool, receivedAt: String?, hasReceipt: Bool, l10n: L10n
    ) -> String? {
        switch state {
        case .sent:
            switch (submitted, receivedAt, hasReceipt) {
            case (true, let at?, _): return l10n.t("register-final-received-at", isolate(at))
            case (true, nil, _): return l10n.t("register-status-submitted")
            case (false, let at?, true): return l10n.t("register-draft-received-at", isolate(at))
            case (false, _, true): return l10n.t("register-draft-received")
            default: return nil
            }
        default:
            return state.label(time: nil, l10n: l10n)
        }
    }

    var iconName: String? {
        switch self {
        case .savedLocal, .submittedLocal: "clock"
        case .sending: nil
        case .sent: "check"
        case .failed: "x"
        case .needsSignIn: "lock"
        case .needsDiscardConfirm: "triangle-alert"
        }
    }

    func color(in colors: MbColors) -> Color {
        switch self {
        case .savedLocal, .submittedLocal, .needsSignIn: colors.late
        case .sending: colors.fg2
        case .sent: colors.present
        case .failed, .needsDiscardConfirm: colors.absent
        }
    }
}

/// #39 Sync indicator · حالة المزامنة (the register, feature 004; FR-026). The state's icon (or the
/// spinner) and its sentence; failures offer "try again". VoiceOver reads it as one element and
/// announces it whenever the sentence changes.
struct MbSyncIndicator: View {
    let state: MbSyncState
    var time: String?
    /// A full sentence that replaces the state's own (the register's received-at variants).
    var textOverride: String?
    var onRetry: (() -> Void)?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(state: MbSyncState, time: String? = nil, textOverride: String? = nil, onRetry: (() -> Void)? = nil) {
        self.state = state
        self.time = time
        self.textOverride = textOverride
        self.onRetry = onRetry
    }

    private var sentence: String {
        textOverride ?? state.label(time: time, l10n: l10n)
    }

    var body: some View {
        let colors = theme.colors
        let color = state.color(in: colors)
        HStack(spacing: Tokens.Space.s2) {
            HStack(spacing: Tokens.Space.s2) {
                if let icon = state.iconName {
                    MbIconImage(name: icon, size: Tokens.Size.iconSm, color: color)
                } else {
                    MbSpinner(size: Tokens.Size.iconSm, color: colors.main)
                }
                Text(verbatim: sentence)
                    .mbText(theme.type.small)
                    .monospacedDigit()
                    .foregroundStyle(color)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(sentence)
            if state == .failed, let onRetry {
                MbLink(l10n.t("sync-retry"), action: onRetry)
            }
        }
        .frame(minHeight: 32)
        .onChange(of: sentence) { _, new in announce(new) }
    }
}

// MARK: - 40 Field message

/// #40 Field message · رسالة الحقل. Help (`small`, `fg2`) or an error (`small`, `absent`, with the
/// cross shape): an error says what is wrong and how to fix it. A new error is announced.
struct MbFieldMessage: View {
    let text: String
    var isError = false

    @Environment(\.mbTheme) private var theme

    init(text: String, isError: Bool = false) {
        self.text = text
        self.isError = isError
    }

    var body: some View {
        HStack(spacing: 6) {
            if isError { MbIconImage(name: "x", size: 14, color: theme.colors.absent) }
            Text(verbatim: text)
                .mbText(theme.type.small)
                .foregroundStyle(isError ? theme.colors.absent : theme.colors.fg2)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .accessibilityElement(children: .combine)
        .onAppear { if isError { announce(text) } }
        .onChange(of: text) { _, new in if isError { announce(new) } }
    }
}
