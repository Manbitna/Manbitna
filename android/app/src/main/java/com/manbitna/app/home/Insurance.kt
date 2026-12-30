package com.manbitna.app.home

import android.widget.Toast
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataFilter
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.failureTitle
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

/** 049: `POST /{path}/insurance` with the rows (`ids`, or `all` with the list's state) and `insured`. */
fun interface InsuranceMarker {
    suspend fun mark(path: String, body: JSONObject)
}

val LocalInsurance = staticCompositionLocalOf { InsuranceMarker { _, _ -> } }

/** Sends a mark, then `then`; a refusal is told in the school's own sentence. */
@Composable
fun rememberInsuranceMark(path: String, then: suspend () -> Unit): (JSONObject, Boolean) -> Unit {
    val marker = LocalInsurance.current
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val failed = stringResource(R.string.android_school_work_unavailable)
    return { body, insured ->
        scope.launch {
            try {
                marker.mark(path, body.put("insured", insured))
                then()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: Exception) {
                Toast.makeText(context, failureTitle(error) ?: failed, Toast.LENGTH_LONG).show()
            }
        }
    }
}

/** One row or record. */
fun oneForInsurance(id: String): JSONObject = JSONObject().put("ids", JSONArray(listOf(id)))

@Composable
fun insuranceLabel(insured: Boolean): String = stringResource(if (insured) R.string.insurance_yes else R.string.insurance_no)

@Composable
fun insuranceFilter(): MbDataFilter = MbDataFilter(
    "insurance",
    stringResource(R.string.insurance_col),
    listOf(MbOption("insured", stringResource(R.string.insurance_yes)), MbOption("not-insured", stringResource(R.string.insurance_no))),
)

/** The two selection-bar actions; `body` is read at the tap. */
@Composable
fun insuranceBulk(mark: (JSONObject, Boolean) -> Unit, body: () -> JSONObject): List<MbDataAction> = listOf(
    MbDataAction(stringResource(R.string.insurance_mark), R.drawable.ic_shield_check) { mark(body(), true) },
    MbDataAction(stringResource(R.string.insurance_unmark), R.drawable.ic_circle_minus) { mark(body(), false) },
)

/** A record's status and the button that flips it, framed as a card footer row. */
@Composable
fun InsuranceRow(insured: Boolean, onChange: (Boolean) -> Unit, modifier: Modifier = Modifier) {
    val space = com.manbitna.app.ui.theme.LocalMbSpacing.current
    val colors = com.manbitna.app.ui.theme.LocalMbColors.current
    val type = com.manbitna.app.ui.theme.LocalMbType.current
    androidx.compose.foundation.layout.Row(
        modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s3),
        Arrangement.SpaceBetween,
        Alignment.CenterVertically,
    ) {
        androidx.compose.foundation.layout.Row(
            horizontalArrangement = Arrangement.spacedBy(space.s2),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            androidx.compose.foundation.text.BasicText(
                stringResource(R.string.insurance_col),
                style = type.small.copy(color = colors.fg2, fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold),
            )
            MbStatusChip(if (insured) MbStatusKind.Present else MbStatusKind.Neutral, insuranceLabel(insured))
        }
        MbButton(
            stringResource(if (insured) R.string.insurance_unmark else R.string.insurance_mark),
            { onChange(!insured) },
            variant = MbButtonVariant.Secondary,
        )
    }
}
