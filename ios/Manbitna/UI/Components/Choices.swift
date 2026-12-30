import SwiftUI

// Port of Android `ui/components/Choices.kt` (009 components 10 to 13).

struct MbOption: Identifiable, Equatable, Sendable {
    let id: String
    let label: String
    var detail: String?
    var enabled = true

    init(id: String, label: String, detail: String? = nil, enabled: Bool = true) {
        self.id = id
        self.label = label
        self.detail = detail
        self.enabled = enabled
    }
}

extension [MbOption] {
    /// The choices, then `more` under their own heading, which cannot be chosen; nothing more, no heading.
    func grouped(_ heading: String, _ more: [MbOption]) -> [MbOption] {
        more.isEmpty ? self : self + [MbOption(id: "heading:\(heading)", label: heading, enabled: false)] + more
    }
}

/// #10 Checkbox · مربع اختيار. The whole row is the (at least 48-point) target.
struct MbCheckbox: View {
    let label: String
    @Binding var isOn: Bool
    var indeterminate = false
    var enabled = true
    var error: String?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.isEnabled) private var environmentEnabled
    @ScaledMetric(relativeTo: .body) private var target = Tokens.Size.touchTarget

    private var isActive: Bool { enabled && environmentEnabled }

    var body: some View {
        let colors = theme.colors
        let filled = isOn || indeterminate
        let hasError = !(error ?? "").isEmpty
        let boxFill: Color = !isActive && filled ? colors.stone : !isActive ? colors.surface : filled ? colors.main : colors.bg
        let boxBorder: Color = hasError ? colors.absent : filled ? boxFill : colors.stone
        VStack(alignment: .leading, spacing: 0) {
            Button { isOn.toggle() } label: {
                HStack(spacing: Tokens.Space.s3) {
                    RoundedRectangle(cornerRadius: 4)
                        .fill(boxFill)
                        .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(boxBorder, lineWidth: Tokens.Size.hair))
                        .overlay {
                            if indeterminate {
                                MbIconImage(name: "minus", size: 14, color: colors.onMain)
                            } else if isOn {
                                MbIconImage(name: "check", size: 14, color: colors.onMain)
                            }
                        }
                        .frame(width: 20, height: 20)
                    Text(verbatim: label)
                        .mbText(theme.type.body)
                        .foregroundStyle(isActive ? colors.fg : colors.stone)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.vertical, Tokens.Space.s2)
                .frame(minHeight: target)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(!isActive)
            // No `.accessibilityElement(children: .ignore)` on a Button: it wraps the button's own element in a second one
            // at the same frame, and VoiceOver meets the control twice. Label, value and traits go on the button itself.
            .accessibilityLabel(label)
            .accessibilityValue(isOn && !indeterminate ? l10n.t("android-selected") : "")
            .accessibilityAddTraits(isOn || indeterminate ? [.isButton, .isSelected] : .isButton)
            .accessibilityHint(hasError ? (error ?? "") : "")
            if hasError, let error { MbFieldMessage(text: error, isError: true) }
        }
    }
}

/// #11 Radio group · اختيار واحد. Two to five visible options under a legend.
struct MbRadioGroup: View {
    let legend: String
    let options: [MbOption]
    var selectedId: String?
    var enabled = true
    var error: String?
    var required = false
    let onSelect: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.isEnabled) private var environmentEnabled
    @ScaledMetric(relativeTo: .body) private var target = Tokens.Size.touchTarget

    var body: some View {
        let colors = theme.colors
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(verbatim: required ? "\(legend) *" : legend).mbText(theme.type.caption).foregroundStyle(colors.fg)
                .padding(.bottom, Tokens.Space.s1)
                .accessibilityAddTraits(.isHeader)
            ForEach(options) { option in
                row(option)
            }
            if let error, !error.isEmpty { MbFieldMessage(text: error, isError: true) }
        }
        .accessibilityElement(children: .contain)
    }

    private func row(_ option: MbOption) -> some View {
        let colors = theme.colors
        let selected = option.id == selectedId
        let active = enabled && environmentEnabled && option.enabled
        return Button { onSelect(option.id) } label: {
            HStack(spacing: Tokens.Space.s3) {
                Circle()
                    .fill(active ? colors.bg : colors.surface)
                    .overlay(Circle().strokeBorder(selected && active ? colors.main : colors.stone, lineWidth: selected ? 2 : Tokens.Size.hair))
                    .overlay { if selected { Circle().fill(active ? colors.main : colors.stone).frame(width: 6, height: 6) } }
                    .frame(width: 20, height: 20)
                VStack(alignment: .leading, spacing: 0) {
                    Text(verbatim: option.label).mbText(theme.type.body)
                        .foregroundStyle(active ? colors.fg : colors.stone)
                    if let detail = option.detail, !detail.isEmpty {
                        Text(verbatim: detail).mbText(theme.type.small)
                            .foregroundStyle(active ? colors.fg2 : colors.stone)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.vertical, Tokens.Space.s2)
            .frame(minHeight: target)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!active)
        .accessibilityLabel(option.detail.map { "\(option.label)، \($0)" } ?? option.label)
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }
}

/// #12 Switch · مفتاح تشغيل. A 44 by 24 track with a 20-point thumb; the thumb sits at the end when
/// on (left in Arabic). VoiceOver sees a native switch.
struct MbSwitch: View {
    let label: String
    @Binding var isOn: Bool
    var enabled = true
    /// False in a table of switches: the label is then only read by VoiceOver.
    var showsLabel = true

    @Environment(\.mbTheme) private var theme

    var body: some View {
        Toggle(isOn: $isOn) { Text(verbatim: label) }
            .toggleStyle(MbSwitchStyle(theme: theme, showsLabel: showsLabel))
            .disabled(!enabled)
    }
}

/// Four distinct token states (009 amendment 2026-12-30; 037 FR-002):
/// ON enabled = main/onMain, ON disabled = main@50%/onMain,
/// OFF enabled = lineStrong/raised, OFF disabled = sunken+lineStrong border/surface.
func mbSwitchTrack(on: Bool, enabled: Bool, _ colors: MbColors) -> Color {
    if on { return colors.main.opacity(enabled ? 1 : 0.5) }
    return enabled ? colors.neutrals.lineStrong : colors.neutrals.sunken
}

func mbSwitchThumb(on: Bool, enabled: Bool, _ colors: MbColors) -> Color {
    if on { return colors.onMain }
    return enabled ? colors.raised : colors.surface
}

private struct MbSwitchStyle: ToggleStyle {
    let theme: MbTheme
    let showsLabel: Bool
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ScaledMetric(relativeTo: .body) private var target = Tokens.Size.touchTarget

    func makeBody(configuration: Configuration) -> some View {
        let colors = theme.colors
        let on = configuration.isOn
        let track = mbSwitchTrack(on: on, enabled: isEnabled, colors)
        let thumb = mbSwitchThumb(on: on, enabled: isEnabled, colors)
        let border: Color = on ? .clear : colors.neutrals.lineStrong
        return Button { configuration.isOn.toggle() } label: {
            HStack(spacing: Tokens.Space.s3) {
                if showsLabel {
                    configuration.label
                        .mbText(theme.type.body)
                        .foregroundStyle(isEnabled ? colors.fg : colors.stone)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                ZStack(alignment: on ? .trailing : .leading) {
                    Capsule()
                        .fill(track)
                        .overlay(Capsule().strokeBorder(border, lineWidth: on ? 0 : Tokens.Size.hair))
                    Circle()
                        .fill(thumb)
                        .shadow(color: colors.fg.opacity(on || !isEnabled ? 0 : 0.14), radius: 1, y: 1)
                        .frame(width: 18, height: 18)
                        .padding(3)
                }
                .frame(width: 44, height: 24)
                .animation(reduceMotion ? nil : Tokens.Motion.ease.animation(duration: Double(Tokens.Motion.fastMs) / 1000), value: on)
            }
            .padding(.vertical, Tokens.Space.s2)
            .frame(minWidth: showsLabel ? nil : target, minHeight: target)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityRepresentation { Toggle(isOn: configuration.$isOn) { configuration.label } }
    }
}

/// #13 Segmented control · مفاتيح مجزّأة. Two to four equal segments; the selected one fills with `fg`.
struct MbSegmented: View {
    let options: [MbOption]
    let selectedId: String
    var enabled = true
    let onSelect: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.isEnabled) private var environmentEnabled
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .body) private var control = Tokens.Size.control

    var body: some View {
        let colors = theme.colors
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        // At the accessibility sizes the segments stack: three equal columns of a phone's width cut words in the middle
        // ("Engli" / "sh").
        let stacked = typeSize.isAccessibilitySize
        let layout = stacked ? AnyLayout(VStackLayout(spacing: 0)) : AnyLayout(HStackLayout(spacing: 0))
        layout {
            ForEach(Array(options.enumerated()), id: \.element.id) { index, option in
                segment(option)
                if index < options.count - 1 {
                    Rectangle().fill(colors.stone)
                        .frame(width: stacked ? nil : Tokens.Size.hair, height: stacked ? Tokens.Size.hair : nil)
                }
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .clipShape(shape)
        .overlay(shape.strokeBorder(colors.stone, lineWidth: Tokens.Size.hair))
        .accessibilityElement(children: .contain)
    }

    private func segment(_ option: MbOption) -> some View {
        let colors = theme.colors
        let selected = option.id == selectedId
        let active = enabled && environmentEnabled && option.enabled
        let ink: Color = !active ? colors.stone : selected ? colors.mainText : colors.fg
        return Button { onSelect(option.id) } label: {
            Text(verbatim: option.label)
                .mbText(theme.type.bodyStrong)
                .foregroundStyle(ink)
                .lineLimit(2)
                .multilineTextAlignment(.center)
                .padding(.horizontal, Tokens.Space.s2)
                .padding(.vertical, Tokens.Space.s2)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .frame(minHeight: control)
                .background(selected ? colors.mainTint : colors.surface)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!active)
        .accessibilityLabel(option.label)
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }
}

#Preview("Choices · RTL · Waha") {
    @Previewable @State var checked = true
    @Previewable @State var on = true
    @Previewable @State var pick: String? = "a"
    @Previewable @State var seg = "day"
    let options = [MbOption(id: "a", label: "حاضر", detail: "الافتراضي"), MbOption(id: "b", label: "غائب")]
    return VStack(spacing: 8) {
        MbCheckbox(label: "أوافق", isOn: $checked)
        MbCheckbox(label: "بعض العناصر", isOn: $checked, indeterminate: true, error: "مطلوب")
        MbRadioGroup(legend: "الحالة", options: options, selectedId: pick) { pick = $0 }
        MbSwitch(label: "التنبيهات", isOn: $on)
        MbSegmented(options: [MbOption(id: "day", label: "يوم"), MbOption(id: "week", label: "أسبوع")], selectedId: seg) { seg = $0 }
    }
    .padding()
    .mbTheme(paletteId: nil, styleId: "waha", appearance: .light)
    .environment(\.layoutDirection, .rightToLeft)
}

#Preview("Choices · RTL · Daftar dark") {
    @Previewable @State var on = false
    return MbSwitch(label: "التنبيهات", isOn: $on)
        .padding()
        .background(Color.black)
        .mbTheme(paletteId: nil, styleId: "daftar", appearance: .dark)
        .environment(\.layoutDirection, .rightToLeft)
}
