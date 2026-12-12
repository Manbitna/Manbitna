# Attendance card contract amendment

POST /api/v1/m/{membershipId}/check-ins accepts scan_id, session_id and code. Server time
determines the scan window. Outcomes use the existing result envelope and include student_name
only when the card resolves to a pupil on the selected register and attendance was accepted or
already recorded. A repeated request returns the same outcome. The actor is authenticated and
bound to the selected school; unrelated roles cannot scan.

Register reads replace the legacy check_in key object with can_scan_cards, a boolean. Neither
register reads nor any print route supplies session QR data.
