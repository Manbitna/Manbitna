# Quickstart · 033

Prerequisites: the demo school with the roles of FR-013 (`tools/seed/src/demo/`), Android emulator `pixel8` (see the project notes), an iPhone simulator.

1. Android unit tests: `cd android && ./gradlew :app:testDebugUnitTest --tests '*LayoutTable*' --tests '*SchoolSections*' --tests '*MessagesHub*'`.
2. Run the demo build, sign in as each role, and check against `contracts/layouts.md`: bar, School tab, favourites, sections, Messages segments, badge.
3. Negative checks (constitution III): a teacher without a cover grant sees no cover desk; a guardian has no School tab; after switching school the expanded sections and search are cleared; suggestions never appear in search or the badge.
4. Deep links: open a notice, a room and the suggestion box link; Back lands on the Messages hub.
5. RTL and 200% text on the director and teacher bars.
6. Parity: `cargo run -p tokens -- parity`.
7. Then the same on iPhone: `xcodebuild test -scheme Manbitna -only-testing:ManbitnaTests/Navigation`.
