# Contracts

No new endpoint or field (research R1, R2).

- `POST /m/{membershipId}/check-ins` and the register's `can_scan_cards` change behaviour only: see [027 entrance-scan.md](../../027-office-redesign/contracts/entrance-scan.md), amended for FR-012 and FR-013. The server slice updates the descriptions in `specs/004-attendance-and-cover/contracts/openapi.yaml` and runs `ios/ManbitnaAPI/sync-contracts.sh`.
- Screen behaviour is contracted in [screens.md](../screens.md).
