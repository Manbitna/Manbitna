# Quickstart: validating 028

## Build and checks

```bash
cargo test -p domain check_in
cargo test -p access-tests --test access -- check_in
cargo run -p tokens -- parity
ios/ManbitnaAPI/sync-contracts.sh --check
```

Android and iPhone unit and UI tests as described in `android/` and `ios/TESTING.md`, on the demo school.

## Late scan (slice S0)

On an ended session, with a fictional flagged guardian:

| Actor and moment | Expected |
| --- | --- |
| Teacher, 10 minutes after end | accepted, one alert |
| Teacher, 2 hours after end | accepted, no alert |
| Teacher, after the correction window | `closed` |
| Director, a week later, register unsubmitted | accepted, no alert |
| Submitted or cancelled session | `closed` |
| `card_scanning` grant only, inside a register | refused |
| Entrance scan of the same card after the end | no match |
| Confirmed entrance choice sent after the end | `closed` |
| Cover teacher whose cover ended | refused |
| Another school's card or session | refused, no identity shown |

## Screens

Run the four user stories of [spec.md](spec.md) on both platforms from the reference day in [screens.md](screens.md). M11 lists the device, size, text-scale and failure matrix. Physical cameras and staff trials are recorded as run or not run.
