package com.manbitna.app.attendance

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.attendance.sync.OfflineRegisters
import com.manbitna.app.auth.OfflineScope
import kotlinx.coroutines.launch

/**
 * The register view model for the signed-in owner (015 T003): marks are stored on the phone under
 * [scope] (account, school, membership, role), delivered to the school as drafts shortly after
 * each tap (and by a background job if the app closes), merged back when a register opens, and
 * sent as that owner only. Each time the app comes back to the foreground the open register's
 * waiting marks are sent again. Without a [scope] (no verified context), registers work online
 * only and nothing is stored.
 *
 * [api] must be the attendance client of `scope.membershipId` with the session [scope] was
 * verified for; a new scope or client gives a new view model. [onSignInExpired] runs when the
 * school answers 401 (pass `contextVm::retry`: it ends the session and shows sign-in, keeping
 * the unsent marks for the same account).
 */
@Composable
fun rememberRegisterViewModel(
    api: AttendanceApi,
    scope: OfflineScope?,
    onSignInExpired: () -> Unit = {},
    behaviour: com.manbitna.app.api.BehaviourNotesApi? = null, // 040 behaviour notes
): RegisterViewModel {
    val app = LocalContext.current.applicationContext
    val expired by rememberUpdatedState(onSignInExpired)
    // Draft deliveries run here while the signed-in school is on screen; the scheduler covers the rest.
    val coroutines = rememberCoroutineScope()
    val vm = remember(api, scope) {
        OfflineRegisters.registerViewModel(app, api, scope, deliveryScope = coroutines, onSignInExpired = { expired() }, behaviour = behaviour)
    }
    LifecycleResumeEffect(vm) {
        coroutines.launch { vm.onResume() }
        onPauseOrDispose { }
    }
    return vm
}
