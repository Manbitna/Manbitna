package com.manbitna.app.checkin

import java.time.LocalDate
import java.time.LocalTime
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.ZonedDateTime

/** [late]: the class is over, so the scanner explains. [noAlert]: the arrival-alert deadline has passed too (FR-027). */
internal data class LateScan(val late: Boolean, val noAlert: Boolean)

/**
 * Before the class ends nothing is said. After it ends the late context shows; it says no arrival alert will be sent only
 * once [now] is past [arrivalAlertUntil], and says nothing about alerts before that instant, never promising delivery.
 */
internal fun lateScan(date: String, endTime: String, arrivalAlertUntil: String?, now: ZonedDateTime, zone: ZoneId): LateScan {
    val end = runCatching { LocalDate.parse(date).atTime(LocalTime.parse(endTime)).atZone(zone) }.getOrNull()
        ?: return LateScan(false, false)
    val until = arrivalAlertUntil?.let { runCatching { OffsetDateTime.parse(it) }.getOrNull() }
    return LateScan(late = now.isAfter(end), noAlert = until != null && now.toInstant().isAfter(until.toInstant()))
}
