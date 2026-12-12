# Data model · Student cards for QR attendance

Cards are derived from existing student UUIDs and the attendance signing secret. No new student
field is stored. The QR payload has a version prefix, student UUID and school-bound MAC. The existing
scan attempts table records card attempts with the operator membership, target session, known pupil
when there is an accepted roster match, receiving timestamp, idempotency key and request hash.
Legacy attempts remain readable. An unknown or out-of-roster card stores no pupil ID. Card marks are
a new attendance mark source, under the same draft, submit and correction rules.
