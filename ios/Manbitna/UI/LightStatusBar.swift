import SwiftUI
import UIKit

extension View {
    /// While `active` and this view sits right under the status bar (no navigation bar or other bar between), the
    /// status bar's content is light, for the green drawn there; the default look returns when it leaves the screen
    /// (port of Android `LightStatusBarIcons`).
    func mbLightStatusBar(_ active: Bool = true) -> some View {
        background {
            GeometryReader { proxy in
                // The top inset is the status bar's alone only when nothing else sits above this view. A hidden
                // navigation bar under the demo bar still reports that inset, so the view's place counts too.
                let inset = proxy.safeAreaInsets.top
                let reaches = active && inset > 0 && inset <= LightStatusBar.statusBarHeight + 1
                    && proxy.frame(in: .global).minY <= LightStatusBar.statusBarHeight + 1
                Color.clear.task(id: reaches) {
                    guard reaches else { return }
                    LightStatusBar.requests += 1
                    // Held until SwiftUI cancels the task: the view left the screen or no longer reaches the bar.
                    try? await Task.sleep(nanoseconds: .max)
                    LightStatusBar.requests -= 1
                }
            }
        }
    }
}

/// SwiftUI asks the top page of the navigation stack for the status bar style and offers no way to set it while the
/// navigation bar is hidden. The topmost visible window decides instead, so a window that lets every touch through
/// is shown above the app's while at least one band asks, and hidden after (the app's own look returns).
@MainActor
private enum LightStatusBar {
    static var requests = 0 {
        didSet { overlay()?.isHidden = requests == 0 }
    }

    private static var window: UIWindow?

    /// The window's own top inset: the status bar area (taller than the status bar's frame on Dynamic Island phones).
    static var statusBarHeight: CGFloat { scene?.keyWindow?.safeAreaInsets.top ?? 0 }

    private static var scene: UIWindowScene? {
        UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first
    }

    private static func overlay() -> UIWindow? {
        if window == nil, let scene {
            let created = PassThroughWindow(windowScene: scene)
            created.rootViewController = LightContentController()
            created.isUserInteractionEnabled = false
            created.accessibilityElementsHidden = true
            window = created
        }
        return window
    }

    private final class PassThroughWindow: UIWindow {
        override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? { nil }
    }

    private final class LightContentController: UIViewController {
        override var preferredStatusBarStyle: UIStatusBarStyle { .lightContent }
    }
}
