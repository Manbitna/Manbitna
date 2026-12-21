package com.manbitna.app.presence

/** The broadcast a lock-screen quick reply sends to `PresenceQuickReplyReceiver` (038 FR-031). */
internal const val ACTION_PRESENCE_REPLY = "com.manbitna.app.presence.REPLY"
internal const val EXTRA_LOCATOR = "locator"
internal const val EXTRA_ANSWER = "answer"
internal const val EXTRA_TAG = "tag"

/** The two actions, by their contract ids, with their labels. */
internal val QUICK_REPLIES = listOf(
    "presence.coming" to com.manbitna.app.R.string.presence_app_quick_coming,
    "presence.call_me" to com.manbitna.app.R.string.presence_app_quick_call_me,
)

/**
 * Quick replies show only on an urgent request sent or reminded to a guardian (never on an escalation or a cancellation),
 * and only from Android 12 (API 31), where an action can require the phone to be unlocked; below it the tap opens the app.
 */
internal fun presenceQuickReplies(event: String?, sdk: Int): Boolean =
    sdk >= 31 && event in setOf("urgent_request_sent", "urgent_request_reminded")

/** «أنا قادم/ة» from the lock screen is "coming, no arrival time"; «اتصلوا بي» escalates at once (FR-031, FR-027). */
internal fun quickReplyAnswer(action: String?): PresenceAnswerInput? = when (action) {
    "presence.coming" -> PresenceAnswerInput("coming", source = "lockScreen")
    "presence.call_me" -> PresenceAnswerInput("callMe", source = "lockScreen")
    else -> null
}
