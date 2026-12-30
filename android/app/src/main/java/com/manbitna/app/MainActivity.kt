package com.manbitna.app

import androidx.compose.foundation.layout.imePadding
import com.manbitna.app.ui.MbDateSettings
import android.app.NotificationManager
import android.content.Intent
import android.os.Bundle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.app.AppCompatDelegate
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.rememberScrollableState
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.statusBars
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.pullToRefresh
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.core.os.LocaleListCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.MembershipContext
import com.manbitna.api.students.HttpStudentsApi
import com.manbitna.app.admin.audit.AuditTrailScreen
import com.manbitna.app.admin.grants.GrantsScreen
import com.manbitna.app.account.AccountAppearancePage
import com.manbitna.app.account.AccountDetailsPage
import com.manbitna.app.account.AccountDevicesPage
import com.manbitna.app.account.AccountLanguagePage
import com.manbitna.app.account.AccountPage
import com.manbitna.app.account.AccountScreen
import com.manbitna.app.admin.memberships.ManageMembershipScreen
import com.manbitna.app.admin.people.PeopleAdminScreen
import com.manbitna.app.admin.people.PeopleViewModel
import com.manbitna.app.admin.settings.CampusesScreen
import com.manbitna.app.admin.settings.SchoolSettingsScreen
import com.manbitna.app.admin.settings.SettingsViewModel
import com.manbitna.app.admin.support.SupportGrantsScreen
import com.manbitna.app.api.SchoolClients
import com.manbitna.app.attendance.CorrectionSheet
import com.manbitna.app.attendance.RegisterScreen
import com.manbitna.app.attendance.rememberRegisterViewModel
import com.manbitna.app.attendance.sync.OfflineRegisters
import com.manbitna.app.auth.AndroidSessionStore
import com.manbitna.app.operator.OperatorScreen
import com.manbitna.app.operator.SupportBar
import com.manbitna.app.operator.SupportOfflineWork
import com.manbitna.app.operator.SupportSessionStore
import com.manbitna.app.auth.SignInFlow
import com.manbitna.app.auth.SignInViewModel
import com.manbitna.app.auth.extractInvitationToken
import com.manbitna.app.auth.tokenFingerprint
import com.manbitna.app.context.AppContextState
import com.manbitna.app.context.ConnectionIssueScreen
import com.manbitna.app.context.ContextChooserScreen
import com.manbitna.app.context.ContextViewModel
import com.manbitna.app.context.EndedRoleUnsentNotice
import com.manbitna.app.context.OfflineBanner
import com.manbitna.app.context.SchoolLogo
import com.manbitna.app.context.roleLabel
import com.manbitna.app.context.UnsentSignOutDialog
import com.manbitna.app.context.LegacyRegisterDataNotice
import com.manbitna.app.demo.DemoBar
import com.manbitna.app.demo.DemoEntranceScreen
import com.manbitna.app.demo.DemoMailboxScreen
import com.manbitna.app.demo.DemoState
import com.manbitna.app.demo.DemoViewModel
import com.manbitna.app.home.AdminDestination
import com.manbitna.app.home.staffAlertRoute
import com.manbitna.app.home.AttendanceWorkDestination
import com.manbitna.app.home.KeptOwner
import com.manbitna.app.home.KeptScreens
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.LoadForRoute
import com.manbitna.app.home.LocalKept
import com.manbitna.app.home.pullable
import com.manbitna.app.home.rememberKept
import com.manbitna.app.home.LocalScreenDraft
import com.manbitna.app.home.OfficeWorkShortcuts
import com.manbitna.app.home.RoleShell
import com.manbitna.app.home.SHELL_ROLES
import com.manbitna.app.home.InventoryScreen
import com.manbitna.app.conversations.ConversationDetailScreen
import com.manbitna.app.conversations.ConversationsListScreen
import com.manbitna.app.suggestions.SuggestionIdentity
import com.manbitna.app.suggestions.SuggestionsScreen
import com.manbitna.app.home.RecordPaymentScreen
import com.manbitna.app.home.StatementScreen
import com.manbitna.app.home.TuitionChargeScreen
import com.manbitna.app.home.ReversePaymentScreen
import com.manbitna.app.home.TuitionPayerScreen
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.Row
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.layout.widthIn
import com.manbitna.app.home.DRAWER_ROLES
import com.manbitna.app.home.AdminScreen
import com.manbitna.app.home.LocalMenuCounts
import com.manbitna.app.home.PlaceTabs
import com.manbitna.app.home.adminGroups
import com.manbitna.app.home.barBadge
import com.manbitna.app.home.placeTabs
import com.manbitna.app.home.schoolList
import com.manbitna.app.home.sheetEntries
import com.manbitna.app.home.sheetOwner
import com.manbitna.app.api.MenuCounts
import com.manbitna.app.home.OfficeDrawerSheet
import com.manbitna.app.home.OfficeHomeScreen
import com.manbitna.app.home.SearchScreen
import com.manbitna.app.home.SchoolHubScreen
import com.manbitna.app.home.MessagesSegmentRow
import com.manbitna.app.home.rememberMessagesSummary
import com.manbitna.app.home.selectedTab
import com.manbitna.app.home.messagesRoot
import com.manbitna.app.home.officeTabs
import com.manbitna.app.ui.components.MbBottomBar
import com.manbitna.app.ui.components.MbNavItem
import com.manbitna.app.home.SchedulingDestination
import com.manbitna.app.home.upcomingLesson
import com.manbitna.app.home.SchoolAccess
import com.manbitna.app.home.schoolNavigator
import com.manbitna.app.home.SchoolNavigation
import com.manbitna.app.obs.Obs
import com.manbitna.app.obs.screen
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute
import com.manbitna.app.home.framedPageTitle
import com.manbitna.app.home.ScreenDraftOwner
import com.manbitna.app.home.ScreenDrafts
import com.manbitna.app.home.StaffRoleHomeScreen
import com.manbitna.app.home.navigationScope
import com.manbitna.app.home.schedulingPages
import com.manbitna.app.home.shellPages
import com.manbitna.app.home.studentRequest
import com.manbitna.app.inbox.DraftRecovery
import com.manbitna.app.inbox.EnquiryScreen
import com.manbitna.app.inbox.InboxButton
import com.manbitna.app.inbox.ChildItemScreen
import com.manbitna.app.inbox.ChildItemsSource
import com.manbitna.app.inbox.InboxLinkGate
import com.manbitna.app.inbox.InboxScreen
import com.manbitna.app.inbox.ThreadScreen
import com.manbitna.app.inbox.inboxDispatchIdFromUri
import com.manbitna.app.inbox.inboxLocatorFromUri
import com.manbitna.app.inbox.refreshInboxPush
import com.manbitna.app.students.StudentsNavGraph
import com.manbitna.app.students.studentPages
import com.manbitna.app.ui.components.LocalMbShell
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbShell
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import io.ktor.client.engine.okhttp.OkHttp
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch

/** Single-activity entry point; Android APIs stay on the configured native host (014 FR-005). */
class MainActivity : AppCompatActivity() {
    private val pendingInvitationToken = MutableStateFlow<String?>(null)
    private val pendingInboxLocator = MutableStateFlow<String?>(null)
    private val pendingInboxDispatchId = MutableStateFlow<String?>(null)
    /** 038: a `/presence/{requestId}` link, opened in the current school once signed in. */
    private val pendingPresence = MutableStateFlow<String?>(null)
    private val pendingSheet = MutableStateFlow<String?>(null)
    private lateinit var api: KtorManbitnaApi

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // AppCompat has an Activity delegate now, so it can read and persist the choice on API 33+.
        // Plain "ar" (saved by older versions) would show Arabic-Indic digits before any school says otherwise.
        val saved = AppCompatDelegate.getApplicationLocales()
        if (saved.isEmpty || saved.toLanguageTags() == "ar") {
            AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags(appLocaleTag("ar", null)))
        }
        enableEdgeToEdge()
        openLink(intent)

        val store = SupportSessionStore(AndroidSessionStore(applicationContext))
        val drafts = ViewModelProvider(this)[ScreenDrafts::class.java]
        api = KtorManbitnaApi(
            baseUrl = BuildConfig.API_BASE_URL,
            engine = OkHttp.create(),
            tokenProvider = { store.readToken() },
            languageProvider = { AppCompatDelegate.getApplicationLocales()[0]?.language ?: "ar" },
            observer = com.manbitna.app.obs.apiObserver,
        )
        setContent {
            ManbitnaAppRoot(
                api = api,
                store = store,
                drafts = drafts,
                invitationTokens = pendingInvitationToken,
                inboxLocators = pendingInboxLocator,
                inboxDispatchIds = pendingInboxDispatchId,
                presenceLinks = pendingPresence,
                sheetLinks = pendingSheet,
                onConsumeInvitation = { pendingInvitationToken.value = null },
                onConsumeInboxLink = {
                    pendingInboxLocator.value = null
                    pendingInboxDispatchId.value = null
                    intent?.data = null
                },
            )
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        api.close()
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
            pendingInboxDispatchId.value = inboxDispatchIdFromUri(uri.toString())
        } else if (uri.scheme == "https" && com.manbitna.app.inbox.isVerifiedSchoolHost(uri.host) &&
            com.manbitna.app.presence.presenceIdFromPath(uri.path) != null) {
            pendingPresence.value = com.manbitna.app.presence.presenceIdFromPath(uri.path)
        } else if (uri.scheme == "https" && uri.path?.startsWith("/p/") == true) {
            pendingSheet.value = uri.toString()
        } else if (uri.scheme == "https" && com.manbitna.app.inbox.isVerifiedSchoolHost(uri.host) &&
            uri.path?.startsWith("/i/") == true) {
            extractInvitationToken(uri)?.let { pendingInvitationToken.value = it }
        }
    }
}

@Composable
private fun ManbitnaAppRoot(
    api: KtorManbitnaApi,
    store: SupportSessionStore,
    drafts: ScreenDrafts,
    invitationTokens: MutableStateFlow<String?>,
    inboxLocators: MutableStateFlow<String?>,
    inboxDispatchIds: MutableStateFlow<String?>,
    presenceLinks: MutableStateFlow<String?>,
    sheetLinks: MutableStateFlow<String?>,
    onConsumeInvitation: () -> Unit,
    onConsumeInboxLink: () -> Unit,
) {
    // Read for the whole life of the app: when the last reader leaves while the keyboard is closing (sign-in does),
    // Compose stops listening and the keyboard's height stays, which hides the bottom bar for good.
    @Suppress("UNUSED_VARIABLE")
    val keyboard = WindowInsets.ime
    val scope = rememberCoroutineScope()
    val androidContext = LocalContext.current.applicationContext
    val contextVm = remember { ContextViewModel(api, store, scope, offline = SupportOfflineWork(OfflineRegisters.work(androidContext), store)) }
    var signInGeneration by remember { mutableIntStateOf(0) }
    val signInVm = remember(signInGeneration) { SignInViewModel(api, store, scope) }
    val demoVm = remember { DemoViewModel(api.demo, store, scope) }
    val state by contextVm.state.collectAsState()
    val signInState by signInVm.state.collectAsState()
    val demoState by demoVm.state.collectAsState()
    val invite by invitationTokens.collectAsState()
    val locator by inboxLocators.collectAsState()
    val dispatchId by inboxDispatchIds.collectAsState()
    val token by store.tokenFlow.collectAsState(initial = null)
    val screenStates = rememberSaveableStateHolder()
    var savedNavigation by rememberSaveable { mutableStateOf<ArrayList<String>?>(null) }
    // Never saved: the pushed stack with its prefills (044 FR-020).
    var liveNavigation by remember { mutableStateOf<SchoolNavigation?>(null) }
    fun keep(next: SchoolNavigation) {
        liveNavigation = next
        savedNavigation = next.save()
    }
    var pendingMembership by remember { mutableStateOf<String?>(null) }
    var pendingAlert by remember { mutableStateOf<SchoolRoute?>(null) }
    var pendingLink by remember { mutableStateOf<String?>(null) }
    var pendingStaffAlert by remember { mutableStateOf<Pair<String, String?>?>(null) }
    // A Spotlight row of another role, waiting for the switch to it (044 FR-023).
    var spotlightHandoff by remember { mutableStateOf<com.manbitna.app.home.SpotlightHandoff?>(null) }
    var selectionScope by rememberSaveable { mutableStateOf<String?>(null) }
    var selectedChild by rememberSaveable { mutableStateOf<String?>(null) }

    fun clearNavigation() {
        val old = savedNavigation
        val oldScope = old?.firstOrNull()
        if (old != null && oldScope != null) {
            SchoolNavigation.restore(oldScope, old).entries.forEach { screenStates.removeState("$oldScope/${it.key}") }
        }
        savedNavigation = null
        liveNavigation = null
        selectionScope = null
        selectedChild = null
        drafts.entries.selectScope(null)
    }

    fun switchContext(id: String) {
        if (state.activeContext?.membershipId != id) clearNavigation()
        contextVm.switchContext(id)
    }

    LaunchedEffect(Unit) {
        demoVm.probe()
        contextVm.bootstrap()
    }
    LaunchedEffect(invite) {
        val invitation = invite ?: return@LaunchedEffect
        signInVm.openInvitationLink(invitation)
        onConsumeInvitation()
    }
    LaunchedEffect(signInState.signedInMemberships) {
        if (signInState.signedInMemberships != null) contextVm.onSignedIn()
    }

    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        contextVm.onAppResumed()
        if (!state.offline && !store.inSupport) scope.launch {
            store.readToken()?.let { refreshInboxPush(androidContext, api.inbox, it) }
        }
    }
    // 053: leaving a support session, however it ended, goes back to the operator's own.
    val inSupport by store.active.collectAsState(initial = store.inSupport)
    var wasInSupport by remember { mutableStateOf(store.inSupport) }
    LaunchedEffect(inSupport) {
        if (wasInSupport && !inSupport) contextVm.onSignedIn()
        wasInSupport = inSupport
    }
    var previousToken by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(token) {
        val ended = previousToken?.takeUnless { it == token }
        if (ended != null) {
            clearNavigation()
            pendingMembership = null
            pendingAlert = null
            pendingLink = null
            pendingStaffAlert = null
            spotlightHandoff = null
            if (token == null) {
                signInGeneration++
                onConsumeInboxLink()
            }
            androidContext.getSystemService(NotificationManager::class.java).cancelAll()
            runCatching { DraftRecovery.clearSession(androidContext, ended) }
        }
        previousToken = token
    }

    val liveSession = token
    val sessionKey = remember(liveSession) { liveSession?.let(::tokenFingerprint) }
    val verifiedSession = sessionKey != null && sessionKey == state.sessionKey
    val context = state.activeContext.takeIf { verifiedSession }
    LaunchedEffect(state.loading, state.authenticated, state.sessionExpired, verifiedSession, context?.membershipId) {
        val signedOut = !state.authenticated && (state.sessionExpired || liveSession == null)
        val noLongerInSchool = verifiedSession && context == null && state.showChooser
        if (!state.loading && (signedOut || noLongerInSchool)) clearNavigation()
    }
    val scopeId = remember(context?.school?.schoolId, context?.membershipId, context?.role, liveSession) {
        if (context != null && liveSession != null) {
            navigationScope(liveSession, context.school.schoolId, context.membershipId, context.role)
        } else null
    }
    val language = if (context != null) state.effectiveLanguage
    else AppCompatDelegate.getApplicationLocales()[0]?.language ?: "ar"
    val configuredLanguage = LocalConfiguration.current.locales[0]?.language
    val changingLanguage = configuredLanguage != language
    val localeTag = appLocaleTag(language, context?.settings?.digitSystem)
    LaunchedEffect(context != null, state.loading, localeTag) {
        if (context != null && !state.loading && AppCompatDelegate.getApplicationLocales().toLanguageTags() != localeTag) {
            AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags(localeTag))
        }
    }

    val navigation = scopeId?.let { SchoolNavigation.restore(it, savedNavigation.orEmpty(), liveNavigation) }
    val expectedLink = pendingLink != null && pendingLink == locator
    LaunchedEffect(expectedLink, pendingAlert, context?.membershipId, state.loading, scopeId) {
        val alert = pendingAlert ?: return@LaunchedEffect
        if (expectedLink && !state.loading && context?.membershipId == pendingMembership && navigation != null) {
            val stack = when (alert.page) {
                SchoolPage.PresenceRequest, SchoolPage.ChildItem -> navigation.jump(SchoolRoute(SchoolPage.Home))
                else -> navigation
            }
            keep(stack.push(alert))
            pendingMembership = null
            pendingAlert = null
            pendingLink = null
            onConsumeInboxLink()
        }
    }
    // Not keyed on the handoff itself: it is read once the switch it asked for has loaded. A role that
    // ended loads another one, and nothing opens (044 FR-023).
    LaunchedEffect(context?.membershipId, state.loading, scopeId) {
        val handoff = spotlightHandoff ?: return@LaunchedEffect
        if (state.loading || context == null || navigation == null) return@LaunchedEffect
        if (context.membershipId != handoff.membershipId) {
            spotlightHandoff = null
            return@LaunchedEffect
        }
        val access = SchoolAccess(context.role, context.permissions)
        // A note form opens over search, which takes the handoff itself.
        if (handoff.target.screen == "behaviour_compose") {
            keep(navigation.push(SchoolRoute(SchoolPage.Search)))
            return@LaunchedEffect
        }
        com.manbitna.app.home.spotlightOpen(handoff.target, context.role, access::allows)?.let { keep(navigation.push(it)) }
        spotlightHandoff = null
    }
    val presenceLink by presenceLinks.collectAsState()
    LaunchedEffect(presenceLink, navigation != null, state.loading) {
        val id = presenceLink ?: return@LaunchedEffect
        if (!state.loading && navigation != null) {
            keep(navigation.push(SchoolRoute(SchoolPage.PresenceRequest, id)))
            presenceLinks.value = null
        }
    }
    // 061: a sheet scanned by the phone's own camera opens in the office's current school.
    val sheetLink by sheetLinks.collectAsState()
    LaunchedEffect(sheetLink, navigation != null, state.loading) {
        val code = sheetLink ?: return@LaunchedEffect
        if (!state.loading && navigation != null) {
            keep(navigation.push(SchoolRoute(SchoolPage.Paper, prefill = mapOf("sheet" to code))))
            sheetLinks.value = null
        }
    }
    // A staff alert opens the page its route names in the registry, over Home; an unknown route opens Home (037 T054).
    LaunchedEffect(expectedLink, pendingStaffAlert, context?.membershipId, state.loading, scopeId) {
        val (alertRoute, alertId) = pendingStaffAlert ?: return@LaunchedEffect
        if (expectedLink && !state.loading && context != null && context.membershipId == pendingMembership && navigation != null) {
            val access = SchoolAccess(context.role, context.permissions)
            val target = staffAlertRoute(alertRoute, alertId, com.manbitna.app.extrasessions.staffAlertRoutes(access.office), access::allows)
            val home = navigation.jump(SchoolRoute(SchoolPage.Home))
            keep(if (target != null) home.push(target) else home)
            pendingStaffAlert = null
            pendingMembership = null
            pendingLink = null
            onConsumeInboxLink()
        }
    }
    val showInvite = signInState.invitationToken != null && signInState.signedInMemberships == null

    MbTheme(
        paletteId = context?.school?.palette?.id,
        appearance = MbAppearance.fromApi(state.appearance),
        layoutDirection = if (language == "ar") LayoutDirection.Rtl else LayoutDirection.Ltr,
        digitSystem = context?.settings?.digitSystem,
        dates = MbDateSettings(context?.settings?.monthNames, context?.settings?.timezone),
    ) {
        when {
            state.loading && (liveSession != null || !state.authenticated) || changingLanguage -> BusyScreen()
            !state.authenticated && state.connectionIssue != null && liveSession != null && !showInvite ->
                ConnectionIssueScreen(requireNotNull(state.connectionIssue), onRetry = contextVm::retry)
            !demoState.probed && !state.authenticated && !showInvite -> BusyScreen()
            !state.authenticated && demoState.isDemoServer && !showInvite -> DemoEntranceScreen(
                state = demoState,
                onPickPersona = { persona -> demoVm.enter(persona) { clearNavigation(); contextVm.onSignedIn() } },
                onLanguageSelected = { demoVm.probe() },
            )
            !state.authenticated || showInvite -> SignInFlow(signInVm)
            liveSession == null || !verifiedSession -> BusyScreen()
            else -> {
                var choosing by rememberSaveable(scopeId) { mutableStateOf(false) }
                if (choosing && context != null) BackHandler { choosing = false }
                var legacyDismissed by rememberSaveable(scopeId) { mutableStateOf(false) }
                val showLegacy = state.legacyRegisterData && !legacyDismissed && !choosing && !state.showChooser &&
                    navigation?.current?.route?.page in setOf(SchoolPage.Registers, SchoolPage.Register, SchoolPage.Outstanding)
                val showSessionBanner = state.offline || state.unsentForEndedRoles.isNotEmpty() || showLegacy
                Column(Modifier.fillMaxSize()) {
                    if (demoState.isDemoServer) {
                        DemoBar(
                            state = demoState,
                            onSwitchRole = { persona ->
                                demoVm.switchRole(persona, { clearNavigation(); contextVm.onSignedIn() }, contextVm::onDemoReset)
                            },
                            onOpenMailbox = { navigation?.let { keep(it.push(SchoolRoute(SchoolPage.DemoMailbox))) } },
                            onStartOver = { demoVm.startOver({ clearNavigation(); contextVm.onDemoReset() }, contextVm::onDemoReset) },
                        )
                    }
                    // 053 FR-006: a support session says so on every screen.
                    val support = context?.support
                    if (context != null && support != null) {
                        SupportBar(
                            context,
                            onSwitch = { scope.launch { runCatching { api.signOut() }; store.leave() } },
                            onEnd = {
                                scope.launch {
                                    store.leave()
                                    runCatching { api.endOperatorAccess(support.accessId) }
                                }
                            },
                        )
                    }
                    val underStrip = demoState.isDemoServer || support != null
                    if (showSessionBanner) {
                        val bannerInsets = if (underStrip) Modifier else Modifier.windowInsetsPadding(WindowInsets.statusBars)
                        Column(bannerInsets) {
                            if (state.offline) OfflineBanner(state.connectionIssue, onRetry = contextVm::retry)
                            if (showLegacy) LegacyRegisterDataNotice(onClose = { legacyDismissed = true })
                            if (state.unsentForEndedRoles.isNotEmpty()) {
                                EndedRoleUnsentNotice(state.unsentForEndedRoles, onDiscard = contextVm::discardUnsentForEndedRole)
                            }
                        }
                    }
                    val belowStrip = if (underStrip || showSessionBanner) {
                        Modifier.consumeWindowInsets(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))
                    } else Modifier
                    // The one keyboard inset of the school pages (009 FR-039); sheets and dialogs are windows of their own.
                    Box(Modifier.weight(1f).then(belowStrip).imePadding()) {
                        when {
                            locator != null -> {
                                val link = requireNotNull(locator)
                                key(link, liveSession) {
                                    BackHandler(onBack = onConsumeInboxLink)
                                    InboxLinkGate(
                                        api = remember(liveSession) { api.inbox.withSession(liveSession) },
                                        locator = link,
                                        dispatchId = dispatchId,
                                        onOpen = { membership, route ->
                                            pendingMembership = membership
                                            pendingAlert = route
                                            pendingLink = link
                                            choosing = false
                                            if (context?.membershipId != membership) switchContext(membership)
                                        },
                                        onSignOut = { contextVm.signOut(false) },
                                        onDismiss = onConsumeInboxLink,
                                        onOpenStaffAlert = { membership, route, id ->
                                            pendingMembership = membership
                                            pendingStaffAlert = route to id
                                            pendingLink = link
                                            choosing = false
                                            if (context?.membershipId != membership) switchContext(membership)
                                        },
                                        activeMembershipId = context?.membershipId,
                                        onOpenWebPath = { _, webPath ->
                                            val origin = BuildConfig.API_BASE_URL.removeSuffix("/api/v1").trimEnd('/')
                                            runCatching {
                                                androidContext.startActivity(
                                                    Intent(Intent.ACTION_VIEW, android.net.Uri.parse(origin + webPath))
                                                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                                                )
                                            }
                                            onConsumeInboxLink()
                                        },
                                    )
                                }
                            }
                            choosing || state.showChooser || context == null || scopeId == null || navigation == null -> {
                                val chooser: @Composable () -> Unit = {
                                    ContextChooserScreen(
                                        memberships = state.memberships,
                                        activeMembershipId = context?.membershipId,
                                        onSelect = { id ->
                                            choosing = false
                                            if (id != context?.membershipId || state.showChooser) switchContext(id)
                                        },
                                        onSignOut = { contextVm.signOut(false) },
                                        errorTitle = state.errorTitle,
                                    )
                                }
                                // 053: an operator belongs to no school; theirs is the list of open accesses.
                                // shortcut: an operator who is also a school member sees only the chooser.
                                if (state.showChooser && state.memberships.isEmpty()) {
                                    OperatorScreen(
                                        api = api,
                                        onEnter = { token, membershipId ->
                                            store.enter(token, membershipId)
                                            contextVm.onSignedIn()
                                        },
                                        onSignOut = { contextVm.signOut(false) },
                                        fallback = chooser,
                                    )
                                } else {
                                    chooser()
                                }
                            }
                            else -> key(scopeId) {
                                // 049: every list and record below marks through this one client.
                                androidx.compose.runtime.CompositionLocalProvider(
                                    com.manbitna.app.home.LocalInsurance provides com.manbitna.app.home.InsuranceMarker { path, body ->
                                        com.manbitna.app.api.HttpDirectoryPrintApi(
                                            BuildConfig.API_BASE_URL, context.membershipId, liveSession,
                                            { AppCompatDelegate.getApplicationLocales()[0]?.language ?: "ar" },
                                        ).insure(path, body)
                                    },
                                ) {
                                SignedInSchool(
                                    api = api,
                                    context = context,
                                    session = liveSession,
                                    state = state,
                                    navigation = navigation,
                                    stateKey = scopeId,
                                    drafts = drafts,
                                    updateNavigation = ::keep,
                                    removeState = { screenStates.removeState("$scopeId/$it") },
                                    provideState = { entry, content -> screenStates.SaveableStateProvider("$scopeId/$entry", content) },
                                    selectedChildId = selectedChild.takeIf { selectionScope == scopeId },
                                    onSelectChild = { selectionScope = scopeId; selectedChild = it },
                                    onSwitchContext = { choosing = true },
                                    spotlightResume = spotlightHandoff?.takeIf { it.membershipId == context.membershipId }?.target,
                                    onSpotlightResumed = { spotlightHandoff = null },
                                    onOpenAs = { handoff -> spotlightHandoff = handoff; switchContext(handoff.membershipId) },
                                    onSignOut = contextVm::signOut,
                                    refreshContext = contextVm::refreshActiveContext,
                                    onSignInExpired = contextVm::retry,
                                    updatePreferences = contextVm::updatePreferences,
                                    demoState = demoState,
                                    onRefreshMailbox = { reset -> demoVm.loadMailbox(reset) },
                                )
                                }
                            }
                        }
                        state.signOutPending?.takeIf { verifiedSession }?.let {
                            UnsentSignOutDialog(it, onConfirm = contextVm::confirmSignOut, onDismiss = contextVm::cancelSignOut)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun BusyScreen() {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
}

@Composable
private fun SignedInSchool(
    api: KtorManbitnaApi,
    context: MembershipContext,
    session: String,
    state: AppContextState,
    navigation: SchoolNavigation,
    stateKey: String,
    drafts: ScreenDrafts,
    updateNavigation: (SchoolNavigation) -> Unit,
    removeState: (Int) -> Unit,
    provideState: @Composable (Int, @Composable () -> Unit) -> Unit,
    selectedChildId: String?,
    onSelectChild: (String) -> Unit,
    onSwitchContext: () -> Unit,
    spotlightResume: com.manbitna.app.api.Target?,
    onSpotlightResumed: () -> Unit,
    onOpenAs: (com.manbitna.app.home.SpotlightHandoff) -> Unit,
    onSignOut: (Boolean) -> Unit,
    refreshContext: () -> Unit,
    onSignInExpired: () -> Unit,
    updatePreferences: (String?, String?) -> Unit,
    demoState: DemoState,
    onRefreshMailbox: (Boolean) -> Unit,
) {
    val membership = context.membershipId
    if (context.support == null) com.manbitna.app.inbox.FirstLoginPushPrompt(api, membership, session, state.offline)
    val application = LocalContext.current.applicationContext
    val language = remember { { AppCompatDelegate.getApplicationLocales()[0]?.language ?: "ar" } }
    val clients = remember(stateKey) { SchoolClients(BuildConfig.API_BASE_URL, membership, session, language) }
    val students = remember(stateKey) {
        HttpStudentsApi(
            BuildConfig.API_BASE_URL,
            bearerTokenProvider = { session },
            language = language,
            unavailableTitle = { ContextCompat.getContextForLanguage(application).getString(R.string.android_school_work_unavailable) },
        )
    }
    val zone = remember(context.settings.timezone) {
        runCatching { ZoneId.of(context.settings.timezone) }.getOrDefault(ZoneId.systemDefault())
    }
    var today by remember(zone) { mutableStateOf(LocalDate.now(zone)) }
    var coordinator by remember(stateKey) { mutableStateOf<Boolean?>(null) }
    var suggestionBox by remember(stateKey) { mutableStateOf(false) }
    var scanCaps by remember(stateKey) { mutableStateOf<com.manbitna.app.api.ScanCapabilitiesDto?>(null) }
    val scope = rememberCoroutineScope()
    LifecycleResumeEffect(zone, clients, state.offline) {
        today = LocalDate.now(zone)
        val verify = if (context.role == "teacher" && !state.offline) scope.launch {
            coordinator = null
            coordinator = try {
                // This exact GET checks the active CoverCoordinator relationship server-side.
                clients.attendance.getCoverDesk()
                true
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                false
            }
        } else null
        val box = if (context.role != "student" && !state.offline) scope.launch {
            try {
                suggestionBox = clients.suggestions.access().visible
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                // Keep the last answer: a dropped request is not a withdrawn box.
            }
        } else null
        val caps = if (context.role in listOf("director", "administrator", "teacher") && !state.offline) scope.launch {
            try {
                scanCaps = clients.attendance.scanCapabilities()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (e: com.manbitna.app.api.ProblemException) {
                // The school says no (a grant ended): the entry goes away at once.
                scanCaps = null
            } catch (_: Exception) {
                // Keep the last answer: a dropped request is not a withdrawn grant.
            }
        } else null
        onPauseOrDispose { verify?.cancel(); box?.cancel(); caps?.cancel() }
    }
    // 051 FR-015: what waits behind each entry, asked again as the page changes.
    val counts by androidx.compose.runtime.produceState(MenuCounts(), stateKey, navigation.current.route.page) {
        if (context.role != "guardian" && context.role != "student") {
            value = try {
                clients.office.menuCounts()
            } catch (cancelled: kotlinx.coroutines.CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                value // The last answer stays; a count is never worth an error.
            }
        }
    }
    val access = SchoolAccess(context.role, context.permissions, coordinator == true && !state.offline, suggestionBox,
        scanEntrance = scanCaps?.entrance == true, scanSession = scanCaps?.sessionScope == true,
        paperTeachers = "sheets" in counts.tabs)
    val draftScope = "$stateKey/${context.permissions.sorted().joinToString(",")}"
    SideEffect { drafts.entries.selectScope(draftScope) }
    val registerVm = if (access.allows(SchoolPage.Register)) {
        rememberRegisterViewModel(clients.attendance, state.offlineScope, onSignInExpired, behaviour = clients.behaviour) // 040 behaviour notes
    } else null
    val browser = androidx.compose.ui.platform.LocalUriHandler.current
    val current = navigation.current
    val route = current.route
    LaunchedEffect(route.page) { Obs.telemetry.screen(route.page.name) }
    val detailInsets = Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
    // The record pages draw their green header band under the status bar themselves (048).
    val recordInsets = Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))
    val insetsFor = { page: SchoolPage -> if (page == SchoolPage.StudentRecord || page == SchoolPage.StaffDetail || page == SchoolPage.OwnStaff) recordInsets else detailInsets }
    val navigator = schoolNavigator(
        navigation, access, updateNavigation, removeState,
        dropDraft = { drafts.entries.drop(it) },
    )
    val messages by rememberMessagesSummary(api, clients, membership, session, access, route.page)
    val open = navigator.open
    val back = navigator.back
    val replace = navigator.replace

    var tuitionVersion by remember(stateKey) { mutableIntStateOf(0) }
    // What each page loaded, kept while this school shell lives (028 FR-036).
    val kept = remember(stateKey) { KeptScreens() }
    val identity = "${context.school.nameAr} · ${roleLabel(context.role, context.person?.formOfAddress)}"
    val hasDrawer = context.role in DRAWER_ROLES
    // Tablets, unfolded foldables and landscape tablets: the drawer stays open beside the page (022 FR-014).
    val twoPane = hasDrawer && LocalConfiguration.current.screenWidthDp >= TWO_PANE_DP
    // Phones have the bottom bar and المزيد (028 M01); a wide screen keeps the menu beside the page (022 FR-014).
    // A teacher's pages outside the role shell keep the bar when they were reached from it.
    val hasBar = hasDrawer && !twoPane || context.role == "teacher" && navigation.current.root && route.page !in shellPages
    // Sub-pages carry no school · role line: the home's green band names the school once (the drawer still does).
    // 051 FR-017: a saved «المدرسة» of a role that lost the tab falls back to the home.
    LaunchedEffect(route.page, access) {
        if (route.page == SchoolPage.School && !access.allows(SchoolPage.School)) navigator.top(SchoolRoute(SchoolPage.Home))
    }
    // The entry's tab row shows on its pages reached from the bar, «المدرسة» or another tab.
    val entryTabs = placeTabs(access, route.page).takeIf { navigation.current.root }.orEmpty()
    val shell = MbShell(
        rootBack = back.takeIf { navigation.atTop },
        tabs = if (entryTabs.isEmpty()) null else ({ PlaceTabs(entryTabs, route.page, counts, navigator.within) }),
    )
    val masterDetail = twoPane && masterOf(route.page) != null && access.allows(masterOf(route.page)!!)
    val childItemsSource = remember(api, session, membership, context.settings.timezone) {
        val inbox = api.inbox.withSession(session).forMembership(membership)
        ChildItemsSource(
            context.settings.timezone,
            outcome = { item -> com.manbitna.app.presence.rememberPresenceOutcome(clients.presence, item, zone) },
            activities = clients.activities.takeIf { context.role == "guardian" },
            monthNames = context.settings.monthNames,
        ) { child ->
            inbox.childItems(child)
        }
    }
    val studentBalance: @Composable (String) -> Unit = { id ->
        com.manbitna.app.home.StudentBalanceBlock(
            clients.tuition, id, context.settings.currency,
            { open(SchoolRoute(SchoolPage.TuitionPayer, it)) }, { open(SchoolRoute(SchoolPage.RecordPayment, it)) },
        )
    }
    val pageFor: @Composable (SchoolRoute, Modifier) -> Unit = { r, _ ->
        if (r.page in studentPages) {
            StudentsNavGraph(students, clients.scheduling, membership, access, r, open, back, replace, insetsFor(r.page), childItemsSource, clients.presence, behaviour = clients.behaviour, timezone = context.settings.timezone, print = clients.directories::list, source = clients.attendance, balance = studentBalance, absences = clients.absenceNotices, currency = context.settings.currency) // 040
        } else {
            SchedulingDestination(
                clients.scheduling, students, membership, r, access, today, context.settings.digitSystem == "arab", open, back, insetsFor(r.page),
                weekendDays = context.settings.weekendDays, attendance = clients.attendance, zone = zone,
                monthNames = context.settings.monthNames, behaviour = clients.behaviour, // 040 behaviour notes
                print = clients.directories::list, paper = clients.paper,
            )
        }
    }
    val inviteScope = rememberCoroutineScope()
    val inviter = remember(api, membership) { com.manbitna.app.ui.Inviter(api, membership, inviteScope) }
    // Side by side, the list keeps its state while rows open: its key is the list page, not the route (022 FR-014).
    val screen: @Composable () -> Unit = { key(if (masterDetail) masterOf(route.page) else current.key, if (masterDetail) null else route) {
        provideState(if (masterDetail) -1 - masterOf(route.page)!!.ordinal else current.key) {
            CompositionLocalProvider(
                LocalScreenDraft provides ScreenDraftOwner(drafts.entries, draftScope, current.key),
                LocalKept provides KeptOwner(kept, route),
                com.manbitna.app.home.LocalLeaveGuard provides navigator.guard,
                LocalMbShell provides shell,
                LocalMenuCounts provides counts,
                com.manbitna.app.ui.LocalMinorUnits provides context.settings.currencyMinorUnits,
                com.manbitna.app.ui.LocalInviter provides inviter,
                com.manbitna.app.behaviour.LocalSchoolName provides (context.school.nameLatin?.takeIf { state.effectiveLanguage != "ar" } ?: context.school.nameAr),
                com.manbitna.app.ui.components.LocalColumnScope provides context.membershipId,
                com.manbitna.app.conversations.LocalWriter provides com.manbitna.app.conversations.Writer(clients.conversations) { id, draft ->
                    open(SchoolRoute(SchoolPage.ConversationDetail, id = id, prefill = draft?.let { mapOf("draft" to it) }.orEmpty()))
                },
            ) {
                val backAction = back.takeIf { navigation.hasPrevious }
                when {
                    !access.allows(route.page) && !state.offline && coordinator == null && access.awaitsCoordinator(route.page) -> BusyScreen()
                    !access.allows(route.page) -> SchoolFrame(route, backAction, detailInsets) { modifier ->
                        MbEmptyState(text = stringResource(R.string.problem_forbidden), modifier = modifier)
                    }
                    context.role in SHELL_ROLES && route.page in shellPages -> RoleShell(
                        api, clients, context, session, access, route, registerVm, today, zone,
                        state.effectiveLanguage, context.settings.digitSystem == "arab", selectedChildId,
                        onSelectChild = onSelectChild, open = open, back = back,
                        onSwitchContext = onSwitchContext.takeIf { state.memberships.size > 1 },
                        replace = replace,
                        top = { navigator.top(it) },
                    )
                    hasDrawer && route.page == SchoolPage.Home -> OfficeHomeScreen(
                        office = clients.office,
                        scheduling = clients.scheduling,
                        attendance = clients.attendance,
                        context = context,
                        logo = { SchoolLogo(api, context.school) },
                        onSwitch = onSwitchContext.takeIf { state.memberships.size > 1 },
                        onOpen = open,
                        allows = access::allows,
                        duties = { com.manbitna.app.activities.SupervisionCards(clients.activities, context.settings.monthNames, { id -> open(SchoolRoute(SchoolPage.Supervision, id)) }, it) },
                    )
                    route.page == SchoolPage.Scan && hasDrawer -> com.manbitna.app.checkin.EntranceScanPage(
                        clients.attendance, stateKey, onSignInExpired, back, { navigator.top(SchoolRoute(SchoolPage.Today)) }, detailInsets,
                        paper = clients.paper.takeIf { access.allows(SchoolPage.Paper) },
                        onSheet = { open(SchoolRoute(SchoolPage.Paper, prefill = mapOf("open" to it))) },
                    )
                    masterDetail -> {
                        // List and detail side by side (022 FR-014): the list keeps its place while a row is open.
                        val listPage = requireNotNull(masterOf(route.page))
                        val master = if (listPage == route.page) route else SchoolRoute(listPage)
                        Row(Modifier.fillMaxSize()) {
                            Box(Modifier.weight(0.4f).fillMaxHeight()) {
                                // The list keeps its filters while rows open beside it: its drafts are the list's, not the row's.
                                CompositionLocalProvider(
                                    LocalScreenDraft provides ScreenDraftOwner(drafts.entries, draftScope, -1 - listPage.ordinal),
                                    LocalKept provides KeptOwner(kept, master),
                                ) { pageFor(master, Modifier) }
                            }
                            Box(Modifier.width(1.dp).fillMaxHeight().background(LocalMbColors.current.line))
                            Box(Modifier.weight(0.6f).fillMaxHeight()) {
                                if (listPage == route.page) {
                                    MbEmptyState(text = stringResource(R.string.master_detail_choose), modifier = Modifier.fillMaxSize())
                                } else {
                                    key(current.key, route) { pageFor(route, Modifier) }
                                }
                            }
                        }
                    }
                    route.page == SchoolPage.StudentProgress -> com.manbitna.app.students.progress.StudentProgressScreen(
                        clients.progress, clients.attendance, route.requiredId, back, detailInsets,
                    )
                    route.page == SchoolPage.Recitation -> com.manbitna.app.students.progress.RecitationScreen(
                        clients.progress, route.requiredId, back, detailInsets,
                    )
                    route.page in studentPages -> StudentsNavGraph(students, clients.scheduling, membership, access, route, open, back, replace, insetsFor(route.page), childItemsSource, clients.presence, behaviour = clients.behaviour, timezone = context.settings.timezone, print = clients.directories::list, source = clients.attendance, balance = studentBalance, absences = clients.absenceNotices, currency = context.settings.currency) // 040
                    route.page in com.manbitna.app.extrasessions.extraSessionPages -> com.manbitna.app.extrasessions.ExtraSessionsDestination(
                        clients.scheduling, clients.attendance, route, access.office, today, context.settings.timezone, context.settings.monthNames,
                        open, back, detailInsets,
                    )
                    route.page in schedulingPages -> SchedulingDestination(
                        clients.scheduling, students, membership, route, access, today, context.settings.digitSystem == "arab", open, back, insetsFor(route.page),
                        weekendDays = context.settings.weekendDays, attendance = clients.attendance, zone = zone,
                        monthNames = context.settings.monthNames,
                        print = clients.directories::list,
                        campuses = {
                            try {
                                api.campuses(membership).filter { it.archivedAt == null }.map { com.manbitna.app.api.NamedRef(it.campusId, it.name) }
                            } catch (cancelled: kotlinx.coroutines.CancellationException) {
                                throw cancelled
                            } catch (_: Exception) {
                                emptyList()
                            }
                        },
                        onNewGroup = {
                            // No browser: nothing more can be offered.
                            runCatching { browser.openUri(context.officeWebUrl.trimEnd('/') + "/office/groups") }
                        },
                        paper = clients.paper,
                    )
                    route.page == SchoolPage.Register -> RegisterScreen(
                        vm = requireNotNull(registerVm), sessionId = route.requiredId,
                        onCorrectPupil = { id, _ -> open(SchoolRoute(SchoolPage.Correction, route.requiredId, id)) },
                        onBack = back, language = state.effectiveLanguage, monthNames = context.settings.monthNames,
                        timezone = context.settings.timezone, scanAllowed = access.scanSession,
                        loadUpcoming = upcomingLesson(clients.scheduling, route, context.role, today),
                        sessionActions = { id ->
                            com.manbitna.app.sessioncancel.SessionCancelEntry(clients.sessionCancel, id, { open(SchoolRoute(SchoolPage.SessionCancellation, id)) })
                        },
                        sessionMenu = { id ->
                            com.manbitna.app.sessioncancel.SessionCancelMenu(clients.sessionCancel, id) { open(SchoolRoute(SchoolPage.SessionCancellation, id)) }
                        },
                        extraActions = { s ->
                            com.manbitna.app.extrasessions.ExtraSessionActions(clients.scheduling, s.id, onEdit = {
                                open(com.manbitna.app.extrasessions.extraSessionEditRoute(it.sessionId, it.group.id))
                            })
                        },
                        onOpenStudent = if (access.allows(SchoolPage.StudentRecord)) ({ open(SchoolRoute(SchoolPage.StudentRecord, it)) }) else null,
                        behaviour = clients.behaviour.takeIf { context.role == "teacher" || context.role == "director" }, // 040 behaviour notes
                        highlight = route.prefill["student"].takeIf { route.prefill["mark"] == "absent" }, // 044 FR-014
                        officePrint = if (access.office) ({ clients.directories.list("sessions/${route.requiredId}/register", it) }) else null,
                        onHistory = if (access.allows(SchoolPage.PupilAttendance)) ({ open(SchoolRoute(SchoolPage.PupilAttendance, it)) }) else null,
                    )
                    // 040 behaviour notes: the director's feed or the teacher's notes; with an id, one note.
                    route.page == SchoolPage.BehaviourNotes || route.page == SchoolPage.MyBehaviourNotes ->
                        com.manbitna.app.behaviour.BehaviourNotesPage(
                            api = clients.behaviour,
                            source = clients.attendance,
                            noteId = route.id,
                            director = context.role == "director",
                            timezone = context.settings.timezone,
                            onOpenNote = { open(SchoolRoute(route.page, it)) },
                            onBack = back,
                            modifier = detailInsets,
                            callGuardians = if (access.contacts) com.manbitna.app.behaviour.CallGuardians { id ->
                                (studentRequest { students.getStudent(membership, id) } as? com.manbitna.api.students.ApiResult.Ok)?.value
                            } else null,
                        )
                    route.page == SchoolPage.Enquiry -> EnquiryScreen(
                        api, context, session, route.id, back,
                        onOpenThread = { replace(SchoolRoute(SchoolPage.FamilyThread, it)) },
                        modifier = detailInsets,
                    )
                    route.page == SchoolPage.ChildItem -> {
                        val inbox = remember(api, session, membership) { api.inbox.withSession(session).forMembership(membership) }
                        val notice: @Composable () -> Unit = {
                            ChildItemScreen(
                                inbox, route.requiredId, context.settings.timezone, detailInsets, back,
                                onThread = { open(SchoolRoute(SchoolPage.FamilyThread, it)) },
                                behaviour = clients.behaviour, // 040 behaviour notes
                            )
                        }
                        // 038: the child's page opens every item by its notice; a presence request shows its own page.
                        if (route.relatedId == com.manbitna.app.presence.NOTICE_VIEW) notice()
                        // 047: an activity invitation opens the activity; anything else goes on to 038 and 005.
                        else com.manbitna.app.activities.ActivityOrNotice(clients.activities, route.requiredId, context.settings.monthNames, detailInsets, back) {
                            com.manbitna.app.presence.PresenceOrNotice(clients.presence, route.requiredId, zone, open, notice) { content ->
                                SchoolFrame(route.copy(page = SchoolPage.PresenceRequest), backAction, detailInsets) { content(it) }
                            }
                        }
                    }
                    route.page == SchoolPage.Supervision ->
                        com.manbitna.app.activities.SupervisionPage(clients.activities, route.requiredId, context.settings.monthNames, detailInsets, back)
                    route.page == SchoolPage.FamilyThread -> {
                        val inbox = remember(api, session, membership) { api.inbox.withSession(session).forMembership(membership) }
                        ThreadScreen(
                            inbox, route.requiredId, false, false, false, context.settings.timezone, detailInsets,
                            onNotice = { open(SchoolRoute(if (context.role == "guardian") SchoolPage.ChildItem else SchoolPage.Inbox, it)) },
                            back = back,
                        )
                    }
                    route.page == SchoolPage.Inbox -> InboxScreen(
                        api, context, session, route.id, back, detailInsets, queue = clients.attendance,
                        initialDestination = route.relatedId, initialSelection = com.manbitna.app.inbox.composeSelection(route.prefill),
                        onVerifyGuardians = { open(com.manbitna.app.inbox.unverifiedGuardians()) }.takeIf { access.office },
                        onOpenCoverDesk = { open(SchoolRoute(SchoolPage.CoverDesk, date = it)) },
                        onOpenChildItem = { open(SchoolRoute(SchoolPage.ChildItem, it)) },
                        segments = { if (route.id == com.manbitna.app.inbox.COMPOSE_ID || route.id == null && route.relatedId == null) MessagesSegmentRow(access, messages, route.page, { navigator.top(SchoolRoute(it)) }) },
                    )
                    route.page == SchoolPage.ConversationDetail -> ConversationDetailScreen(
                        api = clients.conversations,
                        schoolId = context.school.slug,
                        role = context.role,
                        conversationId = route.requiredId,
                        onBack = backAction,
                        onProfile = { kind, id -> open(SchoolRoute(if (kind == "staff") SchoolPage.StaffDetail else SchoolPage.GuardianRecord, id)) },
                        modifier = detailInsets,
                        initialDraft = route.prefill["draft"],
                    )
                    else -> SchoolFrame(route, backAction, detailInsets, bare = route.page == SchoolPage.PeopleAdmin || route.page == SchoolPage.Search || route.page == SchoolPage.Conversations || route.page == SchoolPage.Suggestions || route.page == SchoolPage.Activities || route.page == SchoolPage.Paper || (route.page == SchoolPage.Account && route.id == AccountPage.NOTIFICATIONS)) { modifier ->
                        when (route.page) {
                            SchoolPage.Home -> Column(modifier.fillMaxSize()) {
                                StaffRoleHomeScreen(
                                    api, context, { open(SchoolRoute(it.page)) }, Modifier.weight(1f),
                                    workShortcuts = {
                                        if (access.allows(SchoolPage.Inbox)) {
                                            InboxButton(R.string.inbox_title) { open(SchoolRoute(SchoolPage.Inbox)) }
                                        }
                                        OfficeWorkShortcuts(access, open)
                                        com.manbitna.app.activities.SupervisionCards(clients.activities, context.settings.monthNames, { open(SchoolRoute(SchoolPage.Supervision, it)) })
                                    },
                                )
                            }
                            // 059: a link names the pupil by id only.
                            SchoolPage.PupilAbsences -> com.manbitna.app.absencenotices.AbsenceNoticesPage(
                                clients.absenceNotices, route.requiredId, access.office,
                                loadName = {
                                    if (access.office) (studentRequest { students.getStudent(membership, route.requiredId) } as? com.manbitna.api.students.ApiResult.Ok)?.value?.displayName
                                    else (studentRequest { students.getChildProfile(membership, route.requiredId) } as? com.manbitna.api.students.ApiResult.Ok)?.value?.displayName
                                },
                                modifier, start = route.prefill["start"],
                            )
                            SchoolPage.NotificationCenter -> com.manbitna.app.notifications.NotificationCenterScreen(
                                remember(api, session, membership) { api.inbox.withSession(session).forMembership(membership) },
                                clients.attendance,
                                open,
                                modifier,
                            )
                            SchoolPage.Tuition -> com.manbitna.app.followup.FeeFollowUpList(
                                clients.attendance, context.settings.currency,
                                onOpenCharge = { open(SchoolRoute(SchoolPage.TuitionCharge, it)) },
                                onPay = { open(SchoolRoute(SchoolPage.RecordPayment, it)) },
                                onAccount = { open(SchoolRoute(SchoolPage.TuitionPayer, it)) },
                                modifier = modifier, version = tuitionVersion,
                            )
                            SchoolPage.TuitionPayer -> TuitionPayerScreen(
                                clients.tuition, route.requiredId, context.settings.currency, tuitionVersion,
                                { open(SchoolRoute(SchoolPage.RecordPayment, route.requiredId)) },
                                { open(SchoolRoute(SchoolPage.TuitionCharge, it)) },
                                { open(SchoolRoute(SchoolPage.ReversePayment, it, route.requiredId)) },
                                { tuitionVersion++ },
                                modifier,
                            )
                            SchoolPage.TuitionCharge -> TuitionChargeScreen(
                                clients.tuition, route.requiredId, context.settings.currency, tuitionVersion, modifier,
                                onOpenPayer = { open(SchoolRoute(SchoolPage.TuitionPayer, it)) },
                                onRecord = { open(SchoolRoute(SchoolPage.RecordPayment, it)) },
                            )
                            SchoolPage.ReversePayment -> ReversePaymentScreen(
                                clients.tuition, requireNotNull(route.relatedId), route.requiredId, context.settings.currency,
                                { tuitionVersion++; back() }, modifier, { tuitionVersion++ },
                            )
                            SchoolPage.RecordPayment -> RecordPaymentScreen(
                                clients.tuition, route.requiredId, context.settings.currency, today,
                                // The desk lands on the payer's account, which shows the payment, as on iPhone.
                                { tuitionVersion++; replace(SchoolRoute(SchoolPage.TuitionPayer, route.requiredId)) }, modifier,
                                initialAmount = route.prefill["amount"], // 044 FR-016
                                onUnanswered = { tuitionVersion++ },
                            )
                            SchoolPage.Paper -> com.manbitna.app.paper.PaperScreen(clients.paper, today, modifier, backAction, scanned = route.prefill["sheet"], opened = route.prefill["open"], printNow = route.prefill["print"] != null, printTeacher = route.prefill["teacher"])
                            SchoolPage.Inventory -> InventoryScreen(clients.inventory, modifier, print = clients.directories::list)
                            SchoolPage.Activities -> com.manbitna.app.home.ActivitiesScreen(clients.activities, access.contacts, today, context.settings.monthNames, backAction, modifier, onOpenConversation = { open(SchoolRoute(SchoolPage.ConversationDetail, id = it)) }, openId = route.id, onManageGuardians = { open(SchoolRoute(SchoolPage.StudentRecord, it, "guardians")) })
                            SchoolPage.PresenceRequest, SchoolPage.PresenceGroup, SchoolPage.PresenceCompose ->
                                com.manbitna.app.presence.PresenceDestination(route, clients.presence, clients.attendance, access.office, zone, open, replace, modifier)
                            SchoolPage.SessionCancellation -> {
                                val vm = com.manbitna.app.home.rememberScreenDraft("session-cancellation") {
                                    com.manbitna.app.sessioncancel.SessionCancelViewModel(clients.sessionCancel, route.requiredId, access.office)
                                }
                                com.manbitna.app.sessioncancel.SessionCancelScreen(vm, { open(SchoolRoute(SchoolPage.PresenceGroup, it)) }, modifier)
                            }
                            SchoolPage.Suggestions -> Column(modifier) {
                                com.manbitna.app.ui.components.MbTopBar(stringResource(R.string.nav_messages), onBack = backAction)
                                MessagesSegmentRow(access, messages, route.page, { navigator.top(SchoolRoute(it)) })
                                SuggestionsScreen(
                                    clients.suggestions, clients.attendance,
                                    SuggestionIdentity(
                                        context.school.nameAr, context.role, context.personName, context.person?.formOfAddress,
                                        context.settings.timezone, context.settings.monthNames,
                                    ),
                                    Modifier.weight(1f),
                                )
                            }
                            SchoolPage.Conversations -> {
                                ConversationsListScreen(
                                    api = clients.conversations,
                                    schoolId = context.school.slug,
                                    role = context.role,
                                    onOpenConversation = { id -> open(SchoolRoute(SchoolPage.ConversationDetail, id = id)) },
                                    onOpenThread = { id, handover -> open(com.manbitna.app.home.threadRoute(context.role, id, handover)) },
                                    onBack = backAction,
                                    segments = { MessagesSegmentRow(access, messages, route.page, { navigator.top(SchoolRoute(it)) }) },
                                    modifier = modifier,
                                    onNewNotice = { discussion: Boolean -> open(SchoolRoute(SchoolPage.Inbox, com.manbitna.app.inbox.COMPOSE_ID, com.manbitna.app.inbox.COMPOSE_DISCUSSION.takeIf { discussion })) }
                                        .takeIf { context.role in setOf("director", "administrator", "teacher") },
                                )
                            }
                            SchoolPage.Statement -> StatementScreen(clients.tuition, context.settings.currency, modifier)
                            SchoolPage.School -> SchoolHubScreen(
                                remember(access) { schoolList(access) },
                                // A row of «المدرسة» is a destination of its own, so its tabs show; Back returns here.
                                { if (it.page == SchoolPage.Search) open(it) else navigator.within(it) },
                                onSwitchContext.takeIf { state.memberships.size > 1 },
                                modifier,
                                counts,
                            )
                            SchoolPage.Admin -> AdminScreen(remember(access) { adminGroups(access) }, open, modifier)
                            SchoolPage.Search -> SearchScreen(
                                clients.office, context.role, access::allows, open, modifier,
                                behaviour = clients.behaviour.takeIf { context.role == "teacher" || context.role == "director" },
                                timezone = context.settings.timezone,
                                onClose = back,
                                onOpenAs = onOpenAs,
                                resume = spotlightResume,
                                onResumed = onSpotlightResumed,
                            )
                            // 028 FR-032 (M12): حسابي is a menu; each row is its own page, named by the route id.
                            SchoolPage.Account -> state.me?.let {
                                when (route.id) {
                                    AccountPage.NOTIFICATIONS -> com.manbitna.app.inbox.NotificationPreferencesScreen(
                                        remember(api, membership, session) { api.inbox.withSession(session).forMembership(membership) },
                                        membership, session, modifier, back,
                                    )
                                    AccountPage.DETAILS -> AccountDetailsPage(it, modifier)
                                    AccountPage.LANGUAGE -> AccountLanguagePage(it, state.errorTitle, updatePreferences, modifier)
                                    AccountPage.APPEARANCE -> AccountAppearancePage(it, state.errorTitle, updatePreferences, modifier)
                                    AccountPage.DEVICES -> AccountDevicesPage(
                                        load = { api.listMySessions() },
                                        language = state.effectiveLanguage, monthNames = context.settings.monthNames,
                                        timezone = context.settings.timezone,
                                        onSignOutAll = { onSignOut(true) }, modifier = modifier,
                                        signOutAllUnconfirmed = state.signOutAllUnconfirmed,
                                    )
                                    else -> {
                                        var sessionCount by rememberKept("session-count", api) { mutableStateOf<Int?>(null) }
                                        LoadEffect("session-count", api) {
                                            runCatching { api.listMySessions().size }.getOrNull()?.let { sessionCount = it }
                                        }
                                        AccountScreen(it, { page -> open(SchoolRoute(SchoolPage.Account, page)) }, { onSignOut(false) }, modifier, sessionCount,
                                            onOwnRecord = { open(SchoolRoute(SchoolPage.OwnStaff)) }.takeIf { context.role == "teacher" })
                                    }
                                }
                            }
                            SchoolPage.DemoMailbox -> DemoMailboxScreen(
                                demoState, { onRefreshMailbox(true) }, { onRefreshMailbox(false) },
                                context.settings.timezone, context.settings.monthNames, modifier,
                            )
                            SchoolPage.PeopleAdmin -> {
                                val vm = rememberKept("people", api, membership) { PeopleViewModel(api, membership, scope) }
                                PeopleAdminScreen(
                                    vm, { person, target -> open(SchoolRoute(SchoolPage.MembershipManage, person.personId, target.membershipId)) },
                                    modifier,
                                    onBack = backAction,
                                    monthNames = context.settings.monthNames,
                                    weekendDays = context.settings.weekendDays,
                                    print = clients.directories::list,
                                )
                            }
                            SchoolPage.MembershipManage -> LoadForRoute(route, {
                                var cursor: String? = null
                                do {
                                    val page = api.people(membership, cursor = cursor)
                                    val person = page.items.firstOrNull { it.personId == route.id }
                                    val target = person?.memberships?.firstOrNull { it.membershipId == route.relatedId }
                                    if (person != null && target != null) return@LoadForRoute person to target
                                    cursor = page.nextCursor
                                } while (cursor != null)
                                throw NoSuchElementException()
                            }) { (person, target) ->
                                ManageMembershipScreen(
                                    api, membership, person, target, back, modifier,
                                    monthNames = context.settings.monthNames,
                                    weekendDays = context.settings.weekendDays,
                                )
                            }
                            SchoolPage.Settings -> {
                                val vm = rememberKept("settings", api, membership) { SettingsViewModel(api, membership, scope, onBrandingChanged = refreshContext) }
                                SchoolSettingsScreen(vm, modifier)
                            }
                            SchoolPage.Campuses -> {
                                val vm = rememberKept("campuses", api, membership) { SettingsViewModel(api, membership, scope) }
                                CampusesScreen(vm, clients.attendance, modifier)
                            }
                            SchoolPage.Grants -> GrantsScreen(api, clients.attendance, membership, modifier)
                            SchoolPage.Audit -> AuditTrailScreen(clients.attendance, modifier)
                            SchoolPage.Support -> SupportGrantsScreen(api, clients.attendance, membership, modifier)
                            SchoolPage.Correction -> {
                                if (state.offline) {
                                    MbEmptyState(text = stringResource(R.string.android_school_work_unavailable), modifier = modifier)
                                    return@SchoolFrame
                                }
                                val vm = requireNotNull(registerVm)
                                val studentId = requireNotNull(route.relatedId)
                                LaunchedEffect(route.requiredId) {
                                    if (vm.register?.session?.id != route.id) vm.open(route.requiredId)
                                }
                                val register = vm.register?.takeIf { it.session.id == route.id }
                                val pupil = register?.roster?.firstOrNull { it.studentId == studentId }
                                when {
                                    register == null && vm.problem == null -> BusyScreen()
                                    pupil == null || register?.can?.correct != true -> MbEmptyState(text = stringResource(R.string.problem_forbidden), modifier = modifier)
                                    else -> CorrectionSheet(vm, route.requiredId, studentId, pupil.mark, back, modifier)
                                }
                            }
                            else -> AttendanceWorkDestination(
                                clients.attendance, clients.scheduling, context.settings.timezone,
                                route, access, open, back, replace, modifier,
                                weekendDays = context.settings.weekendDays,
                                monthNames = context.settings.monthNames,
                                loadStudentContact = { id -> studentRequest { students.getStudent(membership, id) } },
                            )
                        }
                    }
                }
            }
        }
    } }
    // Tablets, foldables and landscape: the page keeps a phone reading width, centred (022 FR-015).
    val adaptive: @Composable () -> Unit = {
        Box(Modifier.fillMaxSize().background(LocalMbColors.current.bg), contentAlignment = Alignment.TopCenter) {
            Box(
                Modifier.widthIn(max = if (masterDetail) 1200.dp else READING_WIDTH).fillMaxSize().graphicsLayer {
                    // Predictive back: the page shrinks and slides a little while the gesture is held (022 FR-002).
                    val p = navigator.backProgress()
                    scaleX = 1f - 0.06f * p
                    scaleY = 1f - 0.06f * p
                    translationX = 24.dp.toPx() * p
                },
            ) { ShellPull(kept, pullable(route)) { screen() } }
        }
    }
    Box(Modifier.fillMaxSize()) {
    if (twoPane) {
        val entries = remember(access) { sheetEntries(access) }
        Row(Modifier.fillMaxSize()) {
            OfficeDrawerSheet(
                entries, sheetOwner(access, route.page), route.page, identity,
                onSelect = { page -> navigator.top(SchoolRoute(page)) },
                onSwitchContext = onSwitchContext.takeIf { state.memberships.size > 1 },
                modifier = Modifier.width(320.dp).fillMaxHeight(),
            )
            Box(Modifier.weight(1f).fillMaxHeight()) { adaptive() }
        }
    } else if (hasBar) {
        // The register keeps its own progress footer (028 M01).
        // It also steps aside for the keyboard, so forms get the whole height.
        val typing = WindowInsets.ime.getBottom(LocalDensity.current) > 0
        val showBar = route.page != SchoolPage.Register && route.page != SchoolPage.Correction && route.page != SchoolPage.Search && !typing
        Column(Modifier.fillMaxSize()) {
            val above = if (showBar) Modifier.consumeWindowInsets(WindowInsets.navigationBars.only(WindowInsetsSides.Bottom)) else Modifier
            Box(Modifier.weight(1f).then(above)) { adaptive() }
            if (showBar) {
                val tabs = officeTabs(access)
                MbBottomBar(
                    items = tabs.map {
                        MbNavItem(
                            it.page.name, stringResource(it.label), it.icon,
                            badgeCount = messages.total.takeIf { _ -> it.page == messagesRoot(access) } ?: barBadge(access, it.page, counts),
                            emphasized = it.page == SchoolPage.Scan,
                        )
                    },
                    // The tab that owns the stack stays marked on the pages pushed above it (033 FR-001).
                    selectedId = selectedTab(navigation.entries.map { it.route.page }, tabs.map { it.page }, access).name,
                    onSelect = { navigator.top(SchoolRoute(SchoolPage.valueOf(it))) },
                )
            }
        }
    } else {
        adaptive()
    }
    // 057: one toast and one invite form, over whatever page is open.
    inviter.Host(context.settings.monthNames, context.settings.weekendDays)
    }
}

/** The list a detail page belongs to when both can show side by side; the list page itself answers for itself. */
internal fun masterOf(page: SchoolPage): SchoolPage? = when (page) {
    SchoolPage.Students, SchoolPage.StudentRecord -> SchoolPage.Students
    SchoolPage.Staff, SchoolPage.StaffDetail -> SchoolPage.Staff
    SchoolPage.Groups, SchoolPage.GroupDetail -> SchoolPage.Groups
    else -> null
}

/** Window width from which the office drawer sits beside the page. */
private const val TWO_PANE_DP = 840

/** Widest a page reads: beyond this a tablet shows margins instead of stretched rows. */
private val READING_WIDTH = 640.dp

/**
 * Pull to refresh for every page (028 FR-037): a pull reruns the loads on screen and the indicator stays until they
 * end. The catch-all scroller lets a page that does not scroll (an empty or failed state) take the pull too; a list
 * that scrolls takes the drag first. Off on forms, the scanner and the chats, which pull on their own.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ShellPull(kept: KeptScreens, enabled: Boolean, content: @Composable () -> Unit) {
    val state = rememberPullToRefreshState()
    val colors = LocalMbColors.current
    LaunchedEffect(kept.epoch) { kept.settle() }
    Box(
        Modifier
            .fillMaxSize()
            .pullToRefresh(kept.refreshing, state, enabled && kept.pullBlocks == 0, onRefresh = kept::pull)
            .scrollable(rememberScrollableState { 0f }, Orientation.Vertical, enabled = enabled && kept.pullBlocks == 0),
    ) {
        content()
        PullToRefreshDefaults.Indicator(
            state = state,
            isRefreshing = kept.refreshing,
            // Below the status bar where a green band draws under it, so the clock stays readable.
            modifier = Modifier.align(Alignment.TopCenter).windowInsetsPadding(WindowInsets.statusBars),
            containerColor = colors.raised,
            color = colors.main,
        )
    }
}

/** The one frame of every page the shell titles itself: the header (022 FR-001), then the page. */
@Composable
private fun SchoolFrame(
    route: SchoolRoute,
    back: (() -> Unit)?,
    insets: Modifier,
    bare: Boolean = false,
    content: @Composable (Modifier) -> Unit,
) {
    Column(insets.fillMaxSize().background(LocalMbColors.current.bg)) {
        // A page with the Messages segments (or the chat list, a tab root) is its own header: no title above it.
        if (!bare) {
            MbTopBar(title = stringResource(framedPageTitle(route)), onBack = back)
        }
        Box(Modifier.weight(1f).fillMaxWidth()) { content(Modifier) }
    }
}

private val AdminDestination.page: SchoolPage
    get() = when (this) {
        AdminDestination.Employees -> SchoolPage.Employees
        AdminDestination.People -> SchoolPage.PeopleAdmin
        AdminDestination.Settings -> SchoolPage.Settings
        AdminDestination.Campuses -> SchoolPage.Campuses
        AdminDestination.Grants -> SchoolPage.Grants
        AdminDestination.Audit -> SchoolPage.Audit
        AdminDestination.Support -> SchoolPage.Support
    }

/**
 * The app locale for [language]. Arabic formats numbers with Arabic-Indic digits (١٠) unless told otherwise, so
 * Arabic asks for Western digits (`-u-nu-latn`) everywhere, sign-in included, unless the school chose Arabic-Indic
 * digits (`digitSystem == "arab"`). Resources still resolve from `values-ar`.
 */
internal fun appLocaleTag(language: String, digitSystem: String?): String =
    if (language == "ar" && digitSystem != "arab") "ar-u-nu-latn" else language
