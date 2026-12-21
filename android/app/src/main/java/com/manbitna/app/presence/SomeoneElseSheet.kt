package com.manbitna.app.presence

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** «سيأتي شخص آخر» (FR-013, FR-035): name, relationship to the child and arrival time, with the ID warning. */
@Composable
fun SomeoneElseSheet(vm: GuardianRequestViewModel, onDismiss: () -> Unit) {
    val scope = rememberCoroutineScope()
    MbBottomSheet(
        onDismiss = onDismiss,
        title = vm.detail?.labels?.someoneElse,
        footer = {
            MbButton(stringResource(R.string.presence_app_send_answer), {
                scope.launch { if (vm.someoneElse()) onDismiss() }
            }, Modifier.fillMaxWidth(), loading = vm.busy)
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s3)) {
            MbTextField(vm.otherName, { vm.otherName = it.take(80) }, stringResource(R.string.presence_app_other_name))
            MbTextField(vm.otherRelationship, { vm.otherRelationship = it.take(40) }, stringResource(R.string.presence_app_other_relationship))
            PresenceText(stringResource(R.string.presence_app_eta), quiet = true)
            EtaChoice(vm.eta) { vm.eta = it }
            PresenceText(stringResource(R.string.presence_app_other_id), quiet = true)
            PresenceProblem(vm.problem)
        }
    }
}
