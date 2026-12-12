# Performance (017 FR-042, T080, T102)

Status: not measured. The simulator was shared with other sessions while this was built, so cold-launch and
scroll numbers taken there would not be trustworthy.

What is in place:
- Lists use `LazyVStack` (follow-up, search, inventory, registers, drawer); no work on the main thread beyond drawing.
- The office home asks the school once per 300 s while on screen, and again when the app becomes active.
- Search waits 300 ms after the last key and ignores answers of an older query.

To record on the reference iPhone: cold launch until the first register or home block is hittable
(`LaunchTests` with `XCTApplicationLaunchMetric`), and scroll hitches on the follow-up list and the
inventory list (`XCTOSSignpostMetric.scrollingAndDecelerationMetric`). Not done in this change.
