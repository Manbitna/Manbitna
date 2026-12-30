# 059 screens, strings and links

The phone screens follow the web ones, with the same strings (`locales/*.ftl`, Android `absence_notice_…`, iPhone `absence-notice-…`).

## Guardian

| Where | What |
|---|---|
| Home, block of the selected child | «إبلاغ عن غياب» (`absence-notice-action`), only when `canReport` of `listPupilAbsenceNotices` is true |
| Child's page | section «إبلاغات الغياب» (`absence-notice-title`): the reports in state `active`, each with «تغيير» and «إلغاء الإبلاغ»; the button; a link to all of them |
| Family attendance page | the same button |
| Sheet | child (hidden when there is one); days: «اليوم» (chosen), «غدًا», «أيام أخرى» with `absence-notice-from` and `absence-notice-until`; one reason of five; `absence-notice-hint`; «إلغاء» beside «إرسال الإبلاغ» |
| After sending | toast `absence-notice-sent`; after a change `absence-notice-changed`; after a cancellation `absence-notice-cancelled` |
| Change | the days as dates. When `started`, `absence-notice-first-fixed` replaces the first date |
| Cancel | `absence-notice-cancel-body`, or `absence-notice-cancel-started` when `started` |
| No connection | `absence-notice-not-sent`; nothing is queued. The same `clientId` on the next try |
| 409 | show `title` and the `notice` it carries, with its two actions |

Three taps from Home with one child: button, reason, send. Never write that the absence is excused.

## Teacher and office register

A row with `announced` shows `absence-notice-register-mark`, neutral, beside `activities-register-mark` and the card
origin. It has no gendered form, because a teacher is not given a pupil's sex (002). No mark is suggested.
"Mark the remaining present" skips the row, online and offline; undo is unchanged. The cached roster keeps the flag, false when missing.

## Office

| Where | What |
|---|---|
| Home | information line `home-info-announced` with the count, `home-info-announced-action`, from `announcedAbsences`; opens the absent list on its view `announced` |
| Absent list | an entry with `announced` and no call reads `contact-announced` instead of `contact-not-called`. View `announced` (`contact-view-announced`): rows of `announced`, the mark or `contact-not-marked`, the days; actions call (with `mark_id` when there is one) and `absence-notice-cancel`. No reason |
| Pupil's attendance page | `absence-notice-title`: every report with its history, reason, who, channel and the office's reason; `absence-notice-office-record` |
| Office sheet | as the guardian's, past days allowed, without `absence-notice-hint`; a new record is saved with `action-save`, a change with `absence-notice-save`; plus `absence-notice-channel` (phone or desk). A change or cancellation asks `absence-notice-office-reason` with `presence-app-note-hint` |
| Notification center | kind `pupil_absence`, title `notification-center-pupil-absence`, target screen `pupil_absences` with the pupil's id |
| Push | the general line; `staffAlert.route` is `pupil_absence`, its id is the pupil |

Labels: `absence-notice-category-{illness,appointment,family,travel,other}`, `absence-notice-state-{active,over,cancelled}`,
`absence-notice-event-{reported,changed,cancelled}`, `absence-notice-by-{you,guardian,office}`,
`absence-notice-channel-{app,web,phone,desk,assistant}`. Problems come localised in `title`; the client's own checks use
`absence-notice-problem-{category,channel,reason,order,past,too-long,too-far}`.

## Web

`/s/{slug}/{role}/child/{studentId}/absences` (guardian, director, administrator): the list; `?new=1`, `?change={id}`,
`?cancel={id}` open a sheet. POST the same path, `/{noticeId}` and `/{noticeId}/cancel`. The reason is in no address.
