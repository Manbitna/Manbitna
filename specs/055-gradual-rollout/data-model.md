# Data model: 055

No new table, no personal data, no seed data. Releases live in Flagship.

## Migration

`voice_lessons.close_reason` gains `withdrawn`, so a release withdrawal is not recorded as a director opt-out or lost authority (constitution IV). It is set with `closed_at` and audited as `voice.lesson_ended` with that reason.

## Release decision

| Value | Meaning | Start, join, offer | Live lesson |
|---|---|---|---|
| On | both flags on | allowed, subject to 052 checks | continues |
| Off | either flag explicitly off | refused | closed by the sweep |
| Unknown | error, missing flag, wrong type, no binding | no start offered or accepted, no director setting or notification category; a live lesson's card, alerts and join stay | continues |
