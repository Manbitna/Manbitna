import SwiftUI

// Port of Android `ui/components/Messages.kt` (009 components 28 and 29): school notices and the
// private reply thread (feature 005).

struct MbNoticeData: Identifiable, Equatable, Sendable {
    var id: String
    var sender: String
    var title: String
    var time: String
    var body = ""
    var chips: [String] = []
    var unread = false
    var important = false
    var pinned = false
    var correctionNote: String?
    var requiresAck = false
    /// "اطّلعت في …", already formatted; non-nil means acknowledged.
    var acknowledgedAt: String?
}

/// The words a spoken notice starts with, so VoiceOver says what the dot and the chips show:
/// "غير مقروء، مهم، مثبّت، …".
func mbNoticeSpokenPrefix(_ notice: MbNoticeData, unreadWord: String, importantWord: String, pinnedWord: String, separator: String) -> String {
    var words: [String] = []
    if notice.unread { words.append(unreadWord) }
    if notice.important { words.append(importantWord) }
    if notice.pinned { words.append(pinnedWord) }
    return words.map { $0 + separator }.joined()
}

/// #28 Notice detail · تفاصيل الإشعار, with the correction note and the acknowledgement block. Once
/// acknowledged the block shows "اطّلعت في …" with a `present` check and no button.
struct MbNotice: View {
    let notice: MbNoticeData
    var onAcknowledge: (() -> Void)?
    var onPrivateReply: (() -> Void)?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.layoutDirection) private var direction

    init(notice: MbNoticeData, onAcknowledge: (() -> Void)? = nil, onPrivateReply: (() -> Void)? = nil) {
        self.notice = notice
        self.onAcknowledge = onAcknowledge
        self.onPrivateReply = onPrivateReply
    }

    private var isAcknowledged: Bool { !(notice.acknowledgedAt ?? "").isEmpty }

    var body: some View {
        let colors = theme.colors
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            HStack {
                Text(verbatim: notice.sender).mbText(theme.type.small).foregroundStyle(colors.fg2)
                Spacer(minLength: Tokens.Space.s2)
                Text(verbatim: notice.time).mbText(theme.type.caption).monospacedDigit().foregroundStyle(colors.fg2)
            }
            Text(verbatim: notice.title)
                .mbText(theme.type.title)
                .foregroundStyle(colors.fg)
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityAddTraits(.isHeader)
            if let note = notice.correctionNote, !note.isEmpty {
                MbBanner(kind: .info, text: note)
            }
            if !notice.chips.isEmpty {
                MbChipFlowLayout {
                    ForEach(notice.chips, id: \.self) { MbStatusChip(kind: .neutral, label: $0) }
                }
            }
            // The body follows its own language, whatever the app's.
            Text(verbatim: notice.body)
                .mbText(theme.type.body)
                .foregroundStyle(colors.fg)
                .frame(maxWidth: 680, alignment: .leading)
                .frame(maxWidth: .infinity, alignment: .leading)
                .environment(\.layoutDirection, mbContentDirection(of: notice.body, fallback: direction))
            if notice.requiresAck || isAcknowledged {
                acknowledgement
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(colors.bg)
    }

    private var acknowledgement: some View {
        let colors = theme.colors
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        return Group {
            if let acknowledgedAt = notice.acknowledgedAt, isAcknowledged {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: "check", size: Tokens.Size.iconMd, color: colors.present)
                    Text(verbatim: acknowledgedAt)
                        .mbText(theme.type.bodyStrong)
                        .foregroundStyle(colors.present)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .accessibilityElement(children: .combine)
            } else {
                HStack(spacing: Tokens.Space.s2) {
                    if let onAcknowledge {
                        MbButton(l10n.t("inbox-acknowledge"), action: onAcknowledge)
                    }
                    if let onPrivateReply {
                        MbButton(l10n.t("inbox-private-reply"), variant: .secondary, action: onPrivateReply)
                    }
                    Spacer(minLength: 0)
                }
            }
        }
        .padding(Tokens.Space.s3)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(colors.surface, in: shape)
        .overlay(shape.strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
    }
}

// MARK: - 29 Message thread

struct MbThreadMessage: Identifiable, Equatable, Sendable {
    var id: String
    var author: String
    var role: String
    var time: String
    var body: String
    var isMine = false
    var failedOffline = false
}

/// #29 Message thread · محادثة خاصة. Flat blocks with no bubbles or tails: the author's own on
/// `main_tint`, the others on `surface`; each block's text follows its own language. A message that
/// failed offline carries `notSentLabel` and "try again".
struct MbThread: View {
    let messages: [MbThreadMessage]
    let notSentLabel: String
    var onRetry: ((MbThreadMessage) -> Void)?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.layoutDirection) private var direction

    init(messages: [MbThreadMessage], notSentLabel: String, onRetry: ((MbThreadMessage) -> Void)? = nil) {
        self.messages = messages
        self.notSentLabel = notSentLabel
        self.onRetry = onRetry
    }

    var body: some View {
        VStack(spacing: Tokens.Space.s3) {
            ForEach(messages) { message in
                block(message)
            }
        }
    }

    private func block(_ message: MbThreadMessage) -> some View {
        let colors = theme.colors
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        return VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            HStack {
                Text(verbatim: "\(message.author) · \(message.role)")
                    .mbText(theme.type.caption)
                    .foregroundStyle(colors.fg2)
                Spacer(minLength: Tokens.Space.s2)
                Text(verbatim: message.time)
                    .mbText(theme.type.caption)
                    .monospacedDigit()
                    .foregroundStyle(colors.fg2)
            }
            Text(verbatim: message.body)
                .mbText(theme.type.body)
                .foregroundStyle(colors.fg)
                .frame(maxWidth: .infinity, alignment: .leading)
                .environment(\.layoutDirection, mbContentDirection(of: message.body, fallback: direction))
            if message.failedOffline {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: "x", size: 14, color: colors.absent)
                    Text(verbatim: notSentLabel)
                        .mbText(theme.type.small)
                        .foregroundStyle(colors.absent)
                    if let onRetry {
                        MbLink(l10n.t("sync-retry")) { onRetry(message) }
                    }
                }
            }
        }
        .padding(Tokens.Space.s3)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(message.isMine ? colors.mainTint : colors.surface, in: shape)
        .overlay(shape.strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
        .accessibilityElement(children: .contain)
    }
}

/// #29 Message composer · محرر الرد. A text area with the send button (its arrow mirrors) beside it;
/// send stays disabled while the text is blank.
struct MbComposer: View {
    @Binding var text: String
    let label: String
    var sendLabel: String?
    var enabled = true
    let onSend: () -> Void

    @Environment(\.l10n) private var l10n

    init(text: Binding<String>, label: String, sendLabel: String? = nil, enabled: Bool = true, onSend: @escaping () -> Void) {
        _text = text
        self.label = label
        self.sendLabel = sendLabel
        self.enabled = enabled
        self.onSend = onSend
    }

    /// Whether the send button is live.
    static func canSend(text: String, enabled: Bool) -> Bool {
        enabled && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    var body: some View {
        HStack(alignment: .bottom, spacing: Tokens.Space.s2) {
            MbTextArea(label: label, text: $text, enabled: enabled)
            MbIconButton(
                icon: "send", label: sendLabel ?? l10n.t("action-send"),
                enabled: Self.canSend(text: text, enabled: enabled), action: onSend
            )
        }
    }
}
