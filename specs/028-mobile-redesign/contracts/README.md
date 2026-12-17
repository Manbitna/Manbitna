# Contracts

No new endpoint (research R1).

- `POST /m/{membershipId}/check-ins` and the register's `can_scan_cards` change behaviour: see [027 entrance-scan.md](../../027-office-redesign/contracts/entrance-scan.md), amended for FR-012 and FR-013.
- New read-only fields in `specs/004-attendance-and-cover/contracts/openapi.yaml`: `arrival_alert_until` on the register and class scan session (R2); `marked` and `total` per session on today (R7). Run `ios/ManbitnaAPI/sync-contracts.sh` after.
- Suggestions: `specs/030-suggestion-box/contracts/openapi.yaml`, unchanged.
- Screen behaviour is contracted in [screens.md](../screens.md).
