import SwiftUI
import UIKit

/// Keeps the swipe-back gesture of the shell's `NavigationStack` working. Pages that draw their own top bar hide the
/// navigation bar, and UIKit then turns the interactive pop gesture off. In a right-to-left language the gesture
/// starts at the right edge: UIKit mirrors it with the layout direction (FR-024).
struct SwipeBackEnabler: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> Probe { Probe() }
    func updateUIViewController(_ controller: Probe, context: Context) {}

    final class Probe: UIViewController {
        private let popDelegate = PopDelegate()

        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            guard let navigation = navigationController else { return }
            popDelegate.navigation = navigation
            navigation.interactivePopGestureRecognizer?.delegate = popDelegate
        }
    }

    final class PopDelegate: NSObject, UIGestureRecognizerDelegate {
        weak var navigation: UINavigationController?

        func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
            (navigation?.viewControllers.count ?? 0) > 1
        }
    }
}
