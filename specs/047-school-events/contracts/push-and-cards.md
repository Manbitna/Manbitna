# 047 pushes, cards, links

Lock-screen text never names a pupil, a place or the activity.

| Event | To | Category |
|---|---|---|
| activity_invitation, activity_reminder | recipient guardians (005) | school_notices |
| activity_changed, activity_cancelled | guardians and supervisors | essential_notices |
| supervisor_requested | the supervisor | school_notices |
| direction feed `activity_reply` | director, administrators | 041 feed, no new push |

Cards: guardian Home and child page get the child item `activity_invitation`, with agree and decline
while open. Supervisors get a Home card until they reply, then an entry until the activity day ends.
Deep links: `activities/{id}` (supervisor, office), the 005 child-item link (guardian).
