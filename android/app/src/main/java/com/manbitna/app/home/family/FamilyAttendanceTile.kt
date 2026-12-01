package com.manbitna.app.home.family

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbSectionHeader

/** Student home `my_attendance` tile (feature 004 US5 T132). */
@Composable
fun StudentAttendanceHomeTile(
    onOpenMyAttendance: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth()) {
        MbSectionHeader(
            text = stringResource(R.string.section_my_attendance),
            actionLabel = stringResource(R.string.action_open),
            onAction = onOpenMyAttendance,
        )
    }
}
