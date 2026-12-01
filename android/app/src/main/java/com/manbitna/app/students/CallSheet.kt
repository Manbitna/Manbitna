package com.manbitna.app.students

import android.content.Intent
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.GuardianLinkView
import com.manbitna.api.students.Sex
import com.manbitna.app.ui.MbCallSheet

/**
 * Two-tap guardian call sheet for student records (002 T065; US2-2, FR-011, SC-004).
 * Renders nothing unless the link carries a revealed number (`contact_visibility`).
 */
@Composable
fun CallSheet(
    guardian: GuardianLinkView,
    studentSex: Sex?,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    onBeforeDial: (() -> Unit)? = null,
    onDial: ((Intent) -> Unit)? = null,
) {
    val contact = guardian.contact ?: return
    val e164 = contact.phoneE164 ?: return
    val display = contact.phoneDisplay ?: e164
    MbCallSheet(
        guardianName = guardian.displayName,
        relationshipLabel = stringResource(StudentLabels.relationship(guardian.relationship, studentSex)),
        phoneE164 = e164,
        phoneDisplay = display,
        phoneVerified = contact.phoneVerified,
        onDismiss = onDismiss,
        modifier = modifier,
        onBeforeDial = onBeforeDial,
        onDial = onDial,
    )
}
