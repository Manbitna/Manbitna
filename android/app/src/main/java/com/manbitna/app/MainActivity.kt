package com.manbitna.app

import android.app.NotificationManager
import android.content.Intent
import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.app.AppCompatDelegate
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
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
import com.manbitna.app.context.SchoolLogo
import com.manbitna.app.demo.DemoBar
import com.manbitna.app.demo.DemoEntranceScreen
import com.manbitna.app.demo.DemoMailboxScreen
import com.manbitna.app.demo.DemoViewModel
import com.manbitna.app.home.AdminDestination
import com.manbitna.app.home.StaffRoleHomeScreen
import com.manbitna.app.home.RoleShell
import com.manbitna.app.home.SHELL_ROLES
import com.manbitna.app.inbox.DraftRecovery
import com.manbitna.app.inbox.InboxButton
import com.manbitna.app.inbox.InboxLinkGate
import com.manbitna.app.inbox.InboxScreen
import com.manbitna.app.inbox.inboxLocatorFromUri
import com.manbitna.app.inbox.refreshInboxPush
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import com.manbitna.app.ui.theme.MbTokens
import io.ktor.client.engine.okhttp.OkHttp
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch

private sealed interface ActiveScreen {
    data object Home : ActiveScreen
    data object Account : ActiveScreen
    data object DemoMailbox : ActiveScreen
    data class Inbox(val noticeId: String? = null) : ActiveScreen
    data class Admin(val destination: AdminDestination) : ActiveScreen
    data class MembershipManage(val person: Person, val membership: PersonMembership) : ActiveScreen
}

/**
 * Single-activity Compose entry point for Manbitna Android (feature 001; research R11).
 *
 * Handles invitation App Links (`https://manbitna.com/i/{token}`), applies the active school's
 * palette from the 009 catalog and the default style (012) (or ink outside any school), and switches contexts
 * explicitly across roles and schools.
 */
class MainActivity : AppCompatActivity() {
    private val pendingInvitationToken = MutableStateFlow<String?>(null)
    private val pendingInboxLocator = MutableStateFlow<String?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        openLink(intent)

        val store = AndroidSessionStore(applicationContext)
        val api = KtorManbitnaApi(
            baseUrl = BuildConfig.API_BASE_URL,
            engine = OkHttp.create(),
            tokenProvider = { store.readToken() },
            languageProvider = { AppCompatDelegate.getApplicationLocales()[0]?.language ?: "ar" },
        )

        setContent {
            ManbitnaAppRoot(
                api = api,
                store = store,
                invitationTokens = pendingInvitationToken,
                inboxLocators = pendingInboxLocator,
                onConsumeInvitation = { pendingInvitationToken.value = null },
                onConsumeInboxLink = {
                    pendingInboxLocator.value = null
                    intent?.data = null
                },
            )
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        openLink(intent)
    }

    private fun openLink(intent: Intent?) {
        val uri = intent?.data ?: return
        val locator = inboxLocatorFromUri(uri.toString(), BuildConfig.API_BASE_URL)
        if (locator != null) {
            pendingInboxLocator.value = locator
        } else if (uri.scheme == "https" && uri.host in setOf("manbitna.com", "staging.manbitna.com") &&
            uri.path?.startsWith("/i/") == true) {
            extractInvitationToken(uri)?.let { pendingInvitationToken.value = it }
        }
    }
}

@Composable
private fun ManbitnaAppRoot(
    api: KtorManbitnaApi,
    store: AndroidSessionStore,
    invitationTokens: MutableStateFlow<String?>,
    inboxLocators: MutableStateFlow<String?>,
    onConsumeInvitation: () -> Unit,
    onConsumeInboxLink: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val contextVm = remember { ContextViewModel(api, store, scope) }
    val signInVm = remember { SignInViewModel(api, store, scope) }
    val demoVm = remember { DemoViewModel(api.demo, store, scope) }
    val appState by contextVm.state.collectAsState()
    val signInState by signInVm.state.collectAsState()
    val demoState by demoVm.state.collectAsState()
    val incomingInvite by invitationTokens.collectAsState()
    val locator by inboxLocators.collectAsState()
    val token by store.tokenFlow.collectAsState(initial = null)
    val androidContext = LocalContext.current.applicationContext
    var pendingTarget by remember(locator, token) { mutableStateOf<Pair<String, String>?>(null) }
    var screen by remember(appState.activeContext?.membershipId, token) { mutableStateOf<ActiveScreen>(ActiveScreen.Home) }

    LaunchedEffect(Unit) {
        demoVm.probe()
        contextVm.bootstrap()
    }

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
    LaunchedEffect(pendingTarget, activeContext?.membershipId, appState.loading) {
        val (membership, notice) = pendingTarget ?: return@LaunchedEffect
        if (!appState.loading && activeContext?.membershipId == membership) {
            screen = ActiveScreen.Inbox(notice)
            pendingTarget = null
            onConsumeInboxLink()
        }
    }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        scope.launch { store.readToken()?.let { refreshInboxPush(androidContext, api.inbox, it) } }
    }
    var previousToken by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(token) {
        val ended = previousToken?.takeUnless { it == token }
        if (ended != null) {
            androidContext.getSystemService(NotificationManager::class.java).cancelAll()
            runCatching { DraftRecovery.clearSession(androidContext, ended) }
        }
        previousToken = token
    }
    val layoutDirection = if (appState.effectiveLanguage == "ar") LayoutDirection.Rtl else LayoutDirection.Ltr

    MbTheme(
        paletteId = activeContext?.school?.palette?.id,
        appearance = MbAppearance.fromApi(appState.appearance),
        layoutDirection = layoutDirection,
    ) {
        when {
            (appState.loading || !demoState.probed) && !appState.authenticated -> {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator()
                }
            }
            !appState.authenticated && demoState.isDemoServer -> {
                DemoEntranceScreen(
                    state = demoState,
                    onPickPersona = { key ->
                        demoVm.enter(key) {
                            screen = ActiveScreen.Home
                            contextVm.onSignedIn()
                        }
                    },
                    onLanguageSelected = { demoVm.probe() },
                )
            }
            !appState.authenticated || signInState.invitationToken != null && signInState.signedInMemberships == null -> {
                SignInFlow(signInVm)
            }
            else -> Column(Modifier.fillMaxSize()) {
                if (demoState.isDemoServer) {
                    DemoBar(
                        state = demoState,
                        onSwitchRole = { key ->
                            demoVm.switchRole(
                                personaKey = key,
                                onSwitched = {
                                    screen = ActiveScreen.Home
                                    contextVm.onSignedIn()
                                },
                                onCopyEnded = { contextVm.bootstrap() },
                            )
                        },
                        onOpenMailbox = { screen = ActiveScreen.DemoMailbox },
                        onStartOver = {
                            demoVm.startOver(
                                onRestarted = {
                                    screen = ActiveScreen.Home
                                    contextVm.onSignedIn()
                                },
                                onCopyEnded = { contextVm.bootstrap() },
                            )
                        },
                    )
                }
                // The demo strip already pads the status bar; screens below must not pad it again.
                val belowStrip = if (demoState.isDemoServer) Modifier.consumeWindowInsets(WindowInsets.statusBars) else Modifier
                Box(Modifier.weight(1f).then(belowStrip)) {
                    when {
                        locator != null && token != null -> {
                            val link = requireNotNull(locator)
                            val session = requireNotNull(token)
                            key(link, session) {
                                InboxLinkGate(
                                    api = remember(session) { api.inbox.withSession(session) },
                                    locator = link,
                                    onOpen = { membership, notice ->
                                        pendingTarget = membership to notice
                                        if (activeContext?.membershipId != membership) contextVm.switchContext(membership)
                                    },
                                    onSignOut = { contextVm.signOut(allDevices = false) },
                                    onDismiss = onConsumeInboxLink,
                                )
                            }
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
                                formOfAddress = activeContext?.person?.formOfAddress,
                            )
                        }
                        // 012 T049: teachers, guardians and students get the Waha shell with a bottom bar.
                        activeContext.role in SHELL_ROLES && token != null &&
                            (screen == ActiveScreen.Home || screen is ActiveScreen.Inbox) -> {
                            RoleShell(
                                api = api,
                                context = activeContext,
                                session = requireNotNull(token),
                                apiBaseUrl = BuildConfig.API_BASE_URL,
                                language = appState.effectiveLanguage,
                                openNotice = (screen as? ActiveScreen.Inbox)?.noticeId,
                                onOpenAccount = { screen = ActiveScreen.Account },
                                onSwitchContext = contextVm::openChooser.takeIf { appState.memberships.size > 1 },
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
                                        logo = { SchoolLogo(api, activeContext.school) },
                                        onBack = if (screen == ActiveScreen.Home || screen is ActiveScreen.Inbox) null else {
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
                                    ActiveScreen.Home -> Column(mod.fillMaxSize()) {
                                        if (activeContext.role != "operator") {
                                            Box(Modifier.padding(horizontal = 16.dp, vertical = 4.dp)) {
                                                InboxButton(R.string.inbox_title) { screen = ActiveScreen.Inbox() }
                                            }
                                        }
                                        Box(Modifier.weight(1f)) {
                                            when (activeContext.role) {
                                                else -> StaffRoleHomeScreen(
                                                    api = api,
                                                    context = activeContext,
                                                    onOpenAdmin = { dest -> screen = ActiveScreen.Admin(dest) },
                                                )
                                            }
                                        }
                                    }
                                    ActiveScreen.DemoMailbox -> DemoMailboxScreen(
                                        state = demoState,
                                        onRefresh = { demoVm.loadMailbox(reset = true) },
                                        onLoadMore = { demoVm.loadMailbox(reset = false) },
                                        modifier = mod,
                                    )
                                    is ActiveScreen.Inbox -> {
                                        token?.let { session ->
                                            InboxScreen(api, activeContext, session, current.noticeId, { screen = ActiveScreen.Home }, mod)
                                        }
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
        }
    }
}
