package com.manbitna.app.attendance

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.attendance.sync.OfflineRegisters
import com.manbitna.app.auth.OfflineScope
import kotlinx.coroutines.launch

/**
 * The register view model for the signed-in owner (015 T003): marks are stored on the phone under
 * [scope] (account, school, membership, role), merged back when a register opens, and sent in the
 * background as that owner only. Each time the app comes back to the foreground the open
 * register's queued marks are sent again. Without a [scope] (no verified context), registers work
 * online only and nothing is stored.
 *
 * [api] must be the attendance client of `scope.membershipId` with the session [scope] was
 * verified for; a new scope or client gives a new view model.
 */
@Composable
fun rememberRegisterViewModel(api: AttendanceApi, scope: OfflineScope?): RegisterViewModel {
    val app = LocalContext.current.applicationContext
    val vm = remember(api, scope) { OfflineRegisters.registerViewModel(app, api, scope) }
    val coroutines = rememberCoroutineScope()
    LifecycleResumeEffect(vm) {
        coroutines.launch { vm.onResume() }
        onPauseOrDispose { }
    }
    return vm
}
