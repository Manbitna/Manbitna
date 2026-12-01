package com.manbitna.app

import android.content.Intent
import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.Person
import com.manbitna.api.PersonMembership
import com.manbitna.app.admin.audit.AuditTrailScreen
import com.manbitna.app.admin.grants.GrantsScreen
import com.manbitna.app.admin.memberships.AccountScreen
import com.manbitna.app.admin.memberships.ManageMembershipScreen
import com.manbitna.app.admin.people.PeopleAdminScreen
import com.manbitna.app.admin.people.PeopleViewModel
import com.manbitna.app.admin.settings.CampusesScreen
import com.manbitna.app.admin.settings.SchoolSettingsScreen
import com.manbitna.app.admin.settings.SettingsViewModel
import com.manbitna.app.admin.support.SupportGrantsScreen
import com.manbitna.app.auth.AndroidSessionStore
import com.manbitna.app.auth.SignInFlow
import com.manbitna.app.auth.SignInViewModel
import com.manbitna.app.auth.extractInvitationToken
import com.manbitna.app.context.ContextChooserScreen
import com.manbitna.app.context.ContextViewModel
import com.manbitna.app.context.SchoolRoleTopBar
import com.manbitna.app.home.AdminDestination
import com.manbitna.app.home.StaffRoleHomeScreen
import com.manbitna.app.home.family.GuardianHomeScreen
import com.manbitna.app.home.family.StudentHomeScreen
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.theme.MbTypefaceId
import io.ktor.client.engine.okhttp.OkHttp
import kotlinx.coroutines.flow.MutableStateFlow

private sealed interface ActiveScreen {
    data object Home : ActiveScreen
    data object Account : ActiveScreen
    data class Admin(val destination: AdminDestination) : ActiveScreen
    data class MembershipManage(val person: Person, val membership: PersonMembership) : ActiveScreen
}

/**
 * Single-activity Compose entry point for Manbitna Android (feature 001; research R11).
 *
 * Handles invitation App Links (`https://manbitna.com/i/{token}`), applies the active school's
 * palette and typeface from the 009 catalog (or ink outside any school), and switches contexts
 * explicitly across roles and schools.
 */
class MainActivity : AppCompatActivity() {
    private val pendingInvitationToken = MutableStateFlow<String?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        extractInvitationToken(intent?.data)?.let { pendingInvitationToken.value = it }

        val store = AndroidSessionStore(applicationContext)
        val api = KtorManbitnaApi(
            baseUrl = BuildConfig.API_BASE_URL,
            engine = OkHttp.create(),
            tokenProvider = { store.readToken() },
        )

        setContent {
            ManbitnaAppRoot(
                api = api,
                store = store,
                invitationTokens = pendingInvitationToken,
                onConsumeInvitation = { pendingInvitationToken.value = null },
            )
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        extractInvitationToken(intent.data)?.let { pendingInvitationToken.value = it }
    }
}

@Composable
private fun ManbitnaAppRoot(
    api: KtorManbitnaApi,
    store: AndroidSessionStore,
    invitationTokens: MutableStateFlow<String?>,
    onConsumeInvitation: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val contextVm = remember { ContextViewModel(api, store, scope) }
    val signInVm = remember { SignInViewModel(api, store, scope) }
    val appState by contextVm.state.collectAsState()
    val signInState by signInVm.state.collectAsState()
    val incomingInvite by invitationTokens.collectAsState()
    var screen by remember(appState.activeContext?.membershipId) { mutableStateOf<ActiveScreen>(ActiveScreen.Home) }

    LaunchedEffect(Unit) { contextVm.bootstrap() }

    LaunchedEffect(incomingInvite) {
        val tok = incomingInvite ?: return@LaunchedEffect
        signInVm.openInvitationLink(tok)
        onConsumeInvitation()
    }

    LaunchedEffect(signInState.signedInMemberships) {
        if (signInState.signedInMemberships != null) {
            contextVm.onSignedIn()
        }
    }

    val activeContext = appState.activeContext
    val typefaceId = MbTypefaceId.entries.firstOrNull { it.id == activeContext?.school?.typeface }
        ?: MbTokens.defaultTypeface
    val layoutDirection = if (appState.effectiveLanguage == "ar") LayoutDirection.Rtl else LayoutDirection.Ltr

    MbTheme(
        paletteId = activeContext?.school?.palette?.id,
        typefaceId = typefaceId,
        appearance = MbAppearance.fromApi(appState.appearance),
        layoutDirection = layoutDirection,
    ) {
        when {
            appState.loading && !appState.authenticated -> {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator()
                }
            }
            !appState.authenticated || signInState.invitationToken != null && signInState.signedInMemberships == null -> {
                SignInFlow(signInVm)
            }
            appState.showChooser || activeContext == null -> {
                ContextChooserScreen(
                    memberships = appState.memberships,
                    activeMembershipId = activeContext?.membershipId,
                    onSelect = { id ->
                        screen = ActiveScreen.Home
                        contextVm.switchContext(id)
                    },
                    onSignOut = { contextVm.signOut(allDevices = false) },
                )
            }
            else -> {
                Scaffold(
                    topBar = {
                        SchoolRoleTopBar(
                            context = activeContext,
                            hasMultipleMemberships = appState.memberships.size > 1,
                            onSwitchContext = contextVm::openChooser,
                            onOpenAccount = { screen = ActiveScreen.Account },
                            onBack = if (screen == ActiveScreen.Home) null else {
                                {
                                    screen = when (screen) {
                                        is ActiveScreen.MembershipManage -> ActiveScreen.Admin(AdminDestination.People)
                                        else -> ActiveScreen.Home
                                    }
                                }
                            },
                        )
                    },
                ) { padding ->
                    val mod = Modifier.padding(padding)
                    when (val current = screen) {
                        ActiveScreen.Home -> when (activeContext.role) {
                            "guardian" -> GuardianHomeScreen(api, activeContext, mod)
                            "student" -> StudentHomeScreen(api, activeContext, mod)
                            else -> StaffRoleHomeScreen(
                                api = api,
                                context = activeContext,
                                onOpenAdmin = { dest -> screen = ActiveScreen.Admin(dest) },
                                modifier = mod,
                            )
                        }
                        ActiveScreen.Account -> {
                            val me = appState.me
                            if (me != null) {
                                AccountScreen(
                                    me = me,
                                    errorTitle = appState.errorTitle,
                                    onSavePreferences = contextVm::updatePreferences,
                                    onSignOut = contextVm::signOut,
                                    modifier = mod,
                                )
                            }
                        }
                        is ActiveScreen.Admin -> {
                            val mId = activeContext.membershipId
                            when (current.destination) {
                                AdminDestination.People -> {
                                    val vm = remember(mId) { PeopleViewModel(api, mId, scope) }
                                    PeopleAdminScreen(
                                        viewModel = vm,
                                        onManageMembership = { person, m ->
                                            screen = ActiveScreen.MembershipManage(person, m)
                                        },
                                        modifier = mod,
                                    )
                                }
                                AdminDestination.Settings -> {
                                    val vm = remember(mId) {
                                        SettingsViewModel(api, mId, scope, onBrandingChanged = contextVm::refreshActiveContext)
                                    }
                                    SchoolSettingsScreen(viewModel = vm, modifier = mod)
                                }
                                AdminDestination.Campuses -> {
                                    val vm = remember(mId) { SettingsViewModel(api, mId, scope) }
                                    CampusesScreen(viewModel = vm, modifier = mod)
                                }
                                AdminDestination.Grants -> GrantsScreen(api, mId, mod)
                                AdminDestination.Audit -> AuditTrailScreen(api, mId, mod)
                                AdminDestination.Support -> SupportGrantsScreen(api, mId, mod)
                            }
                        }
                        is ActiveScreen.MembershipManage -> ManageMembershipScreen(
                            api = api,
                            actorMembershipId = activeContext.membershipId,
                            person = current.person,
                            target = current.membership,
                            onDone = { screen = ActiveScreen.Admin(AdminDestination.People) },
                            modifier = mod,
                        )
                    }
                }
            }
        }
    }
}
