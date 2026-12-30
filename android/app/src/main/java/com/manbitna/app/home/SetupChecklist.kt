package com.manbitna.app.home

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.SetupStep
import com.manbitna.app.api.Target
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.theme.LocalMbColors

/**
 * «إعداد المدرسة» (008 FR-011): the steps of a new school, in order. A step still to do opens the screen that
 * completes it when the viewer may use it; the school counts only the steps that are not optional.
 */
@Composable
internal fun SetupChecklist(steps: List<SetupStep>, onTarget: (Target) -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val digits = LocalMbDigits.current
    val required = steps.filter { !it.optional }
    Column {
        MbSectionHeader(
            stringResource(R.string.setup_title),
            count = stringResource(R.string.setup_progress, digits.format(required.count { it.done }), digits.format(required.size)),
        )
        MbListCard(modifier) {
            steps.forEachIndexed { i, step ->
                val target = step.target.takeIf { !step.done }
                MbListRow(
                    primary = step.label,
                    secondary = if (step.webOnly && !step.done) stringResource(R.string.setup_web_only) else null,
                    leading = {
                        Icon(
                            painterResource(if (step.done) R.drawable.ic_circle_check else R.drawable.ic_circle_dashed),
                            contentDescription = if (step.done) stringResource(R.string.setup_done) else null,
                            tint = if (step.done) colors.mainText else colors.fg2,
                            modifier = Modifier.size(24.dp),
                        )
                    },
                    chevron = target != null,
                    showDivider = i < steps.lastIndex,
                    onClick = target?.let { { onTarget(it) } },
                )
            }
        }
    }
}
