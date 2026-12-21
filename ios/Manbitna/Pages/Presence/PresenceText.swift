/// Fluent ids of the presence screens shared with Android (`presence-app-*`, block «038 … (apps)») and the few the
/// iPhone adds (`presence-ios-*`). Server-sent labels (states, answers, reasons, buttons) are shown as sent.
enum PresenceText {
    static let handover = "presence-app-handover"
    static let handoverTitle = "presence-app-handover-title"
    static let handoverGuardian = "presence-app-collector-guardian"
    static let handoverNamed = "presence-app-collector-named"
    static let handoverOther = "presence-app-collector-other"
    static let collectorName = "presence-app-collector-name"
    static let collectorRelationship = "presence-app-collector-relationship"
    static let handoverConfirm = "presence-app-handover"
    static let cancel = "presence-app-cancel"
    static let cancelTitle = "presence-app-cancel"
    static let cancelMessage = "presence-ios-cancel-message"
    static let cancelReason = "presence-app-cancel-reason"
    static let close = "presence-app-close"
    static let remind = "presence-app-remind"
    static let history = "presence-app-history"
    static let trackingTitle = "presence-app-tracking-title"
    static let groupTitle = "presence-ios-group-title"
}
