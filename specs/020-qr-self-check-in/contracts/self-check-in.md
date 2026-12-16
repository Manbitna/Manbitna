# Attendance card contract amendment

POST /api/v1/m/{membershipId}/check-ins accepts scan_id, session_id and code. Server time
determines the scan window. Outcomes use the existing result envelope and include student_name
only when the card resolves to a pupil on the selected register and attendance was accepted or
already recorded. A repeated request returns the same outcome. The actor is authenticated and
bound to the selected school; unrelated roles cannot scan.

Register reads replace the legacy check_in key object with can_scan_cards, a boolean. Neither
register reads nor any print route supplies session QR data.

GET /api/v1/m/{membershipId}/me/attendance-card returns school_name, student_name and qr_rows
for an enrolled pupil in the active student context when card scanning is available. qr_rows
is a square grid of strings containing 0 for light modules and 1 for dark modules. The client
adds a four-module quiet zone when drawing it. Missing access or availability returns 404.
The response is private and does not change attendance.


## Extended by 027

027 extends FR-001, FR-005 and FR-017 for delegated staff (an explicit `card_scanning` grant), automatic register resolution at the entrance (`POST /check-ins/entrance`) and web cameras. See `specs/027-office-redesign/contracts/entrance-scan.md`. The scoped scan above is unchanged.
