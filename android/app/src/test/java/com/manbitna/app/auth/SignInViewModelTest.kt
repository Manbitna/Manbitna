package com.manbitna.app.auth

import com.manbitna.api.*
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Unit tests for sign-in code flow, errors, Arabic-Indic digits and token storage (feature 001 T039). */
@OptIn(ExperimentalCoroutinesApi::class)
class SignInViewModelTest {
    @Test
    fun codeFlowNormalisesArabicIndicDigitsAndStoresToken() = runTest {
        val store = InMemorySessionStore()
        var verifiedCode: String? = null
        val api = FakeAuthApi(
            onVerify = { _, code ->
                verifiedCode = code
                SessionResponse(
                    token = "tok-123",
                    expiresAt = "2027-01-01T00:00:00Z",
                    memberships = listOf(sampleMembership("m-teacher", "teacher")),
                )
            },
        )
        val vm = SignInViewModel(api, store, this, deviceLabel = "Pixel 7")

        vm.setEmail("amina@sidr.example")
        vm.requestCode()
        advanceUntilIdle()
        assertEquals(SignInStep.Code, vm.state.value.step)
        assertEquals(60, vm.state.value.resendAfterSeconds)

        // Arabic-Indic digits typed by the user are converted to ASCII 0-9.
        vm.setCode("١٢٣٤٥٦")
        vm.verifyCode()
        advanceUntilIdle()

        assertEquals("123456", verifiedCode)
        assertEquals("tok-123", store.readToken())
        assertEquals("m-teacher", store.readActiveMembershipId())
        assertEquals(1, vm.state.value.signedInMemberships?.size)
    }

    @Test
    fun anAddressThatCannotBeOneIsRefusedUnderTheFieldAndNothingIsSent() = runTest {
        // 001 FR-028.
        for (bad in listOf("امينة@مدرسة.جزائر", "amina", "amina@sidr", "@sidr.example", "a b@sidr.example", "a@b@sidr.example", "amina@.example", "amina@sidr.")) {
            val vm = SignInViewModel(FakeAuthApi(), InMemorySessionStore(), this, deviceLabel = "Pixel 7")
            vm.setEmail(bad)
            vm.requestCode()
            advanceUntilIdle()
            assertEquals(bad, SignInStep.Email, vm.state.value.step)
            assertEquals(bad, true, vm.state.value.emailInvalid)
            vm.setEmail("amina@sidr.example ")
            assertEquals(false, vm.state.value.emailInvalid)
            vm.requestCode()
            advanceUntilIdle()
            assertEquals(SignInStep.Code, vm.state.value.step)
            assertEquals(false, vm.state.value.resent)
        }
    }

    @Test
    fun wrongCodeSurfacesServerTitleAndAttemptsLeftWithoutStoringToken() = runTest {
        val store = InMemorySessionStore()
        val api = FakeAuthApi(
            onVerify = { _, _ ->
                throw ProblemException(
                    Problem(
                        title = "الرمز غير صحيح. أعد إدخاله.",
                        status = 400,
                        code = "code_invalid",
                        attemptsLeft = 4,
                    ),
                )
            },
        )
        val vm = SignInViewModel(api, store, this, deviceLabel = "Pixel 7")
        vm.setEmail("amina@sidr.example")
        vm.setCode("000000")
        vm.verifyCode()
        advanceUntilIdle()

        assertNull(store.readToken())
        assertEquals("code_invalid", vm.state.value.errorCode)
        assertEquals(4, vm.state.value.attemptsLeft)
        assertEquals("الرمز غير صحيح. أعد إدخاله.", vm.state.value.errorTitle)
    }

    @Test
    fun invitationAppLinkExtractsTokenAndHandlesUnavailableInvitation() = runTest {
        assertEquals("abc_123-XYZ", extractInvitationToken("https://manbitna.com/i/abc_123-XYZ"))
        assertEquals("tok99", extractInvitationToken("https://staging.manbitna.com/i/tok99?utm=1"))
        assertNull(extractInvitationToken("https://manbitna.com/sign-in"))

        val store = InMemorySessionStore()
        val api = FakeAuthApi(
            onAccept = {
                throw ProblemException(
                    Problem(
                        title = "هذه الدعوة غير متاحة",
                        status = 410,
                        code = "invitation_unavailable",
                    ),
                )
            },
        )
        val vm = SignInViewModel(api, store, this, deviceLabel = "Pixel 7")
        vm.openInvitationLink("revoked-token")
        vm.acceptInvitation()
        advanceUntilIdle()

        assertNull(store.readToken())
        assertEquals("invitation_unavailable", vm.state.value.errorCode)
    }
}

internal class InMemorySessionStore : SessionStore {
    private val token = MutableStateFlow<String?>(null)
    private val membership = MutableStateFlow<String?>(null)
    override val tokenFlow: Flow<String?> = token
    override val activeMembershipIdFlow: Flow<String?> = membership
    override suspend fun readToken(): String? = token.value
    override suspend fun saveToken(token: String) { this.token.value = token }
    override suspend fun readActiveMembershipId(): String? = membership.value
    override suspend fun saveActiveMembershipId(membershipId: String?) { this.membership.value = membershipId }
    override suspend fun clear() { token.value = null; membership.value = null }
}

internal fun samplePalette(id: String = "sidr") = PaletteDto(
    id = id,
    nameAr = if (id == "sidr") "السدر" else "النور",
    nameEn = if (id == "sidr") "Sidr" else "Nour",
    status = "offered",
    light = PaletteColours("#1D5C4A", "#105241", "#E8EFED", "#1D5C4A", "#C9A227", "#B38E14"),
    dark = PaletteColours("#2D6A57", "#215F4D", "#111919", "#57947F", "#C9A227", "#C9A227"),
)

internal fun sampleMembership(id: String, role: String, schoolSlug: String = "sidr") = MembershipSummary(
    membershipId = id,
    role = role,
    personName = "أمينة بن علي",
    school = SchoolIdentity(
        schoolId = "school-$schoolSlug",
        slug = schoolSlug,
        nameAr = if (schoolSlug == "sidr") "مدرسة السدر" else "مدرسة النور",
        palette = samplePalette(if (schoolSlug == "sidr") "sidr" else "nour"),
        typeface = if (schoolSlug == "sidr") "readex_pro" else "rubik",
    ),
)

internal open class StubManbitnaApi : ManbitnaApi {
    override suspend fun requestCode(email: String) = CodeRequestAccepted(60)
    override suspend fun verifyCode(email: String, code: String, deviceLabel: String): SessionResponse = error("unused")
    override suspend fun acceptInvitation(token: String, deviceLabel: String): SessionResponse = error("unused")
    override suspend fun signOut() {}
    override suspend fun signOutAll() {}
    override suspend fun listMySessions(): List<com.manbitna.api.AccountSession> = emptyList()
    override suspend fun me(): Me = error("unused")
    override suspend fun updatePreferences(update: PreferencesUpdate): Me = error("unused")
    override suspend fun context(membershipId: String): MembershipContext = error("unused")
    override suspend fun home(membershipId: String): Home = error("unused")
    override suspend fun children(membershipId: String): List<ChildSummary> = emptyList()
    override suspend fun brandingCatalog(): BrandingCatalog = error("unused")
    override suspend fun settings(membershipId: String): SchoolSettings = error("unused")
    override suspend fun updateSettings(membershipId: String, update: SettingsUpdate): SchoolSettings = error("unused")
    override suspend fun uploadLogo(membershipId: String, bytes: ByteArray, contentType: String): SchoolIdentity = error("unused")
    override suspend fun deleteLogo(membershipId: String): SchoolIdentity = error("unused")
    override suspend fun campuses(membershipId: String): List<Campus> = emptyList()
    override suspend fun createCampus(membershipId: String, name: String): Campus = error("unused")
    override suspend fun archiveCampus(membershipId: String, campusId: String, reason: String): Campus = error("unused")
    override suspend fun people(membershipId: String, q: String?, role: String?, status: String?, cursor: String?): PeoplePage = PeoplePage(emptyList())
    override suspend fun createPerson(membershipId: String, body: PersonCreate): Person = error("unused")
    override suspend fun updatePersonEmail(membershipId: String, personId: String, email: String?): Person = error("unused")
    override suspend fun createInvitation(membershipId: String, body: InvitationCreate): Invitation = error("unused")
    override suspend fun revokeInvitation(membershipId: String, invitationId: String, reason: String): Invitation = error("unused")
    override suspend fun resendInvitation(membershipId: String, invitationId: String): Invitation = error("unused")
    override suspend fun endMembership(membershipId: String, targetMembershipId: String, endsOn: String, reason: String): PersonMembership = error("unused")
    override suspend fun endMemberSessions(membershipId: String, targetMembershipId: String, reason: String) {}
    override suspend fun grants(membershipId: String): List<Grant> = emptyList()
    override suspend fun createGrant(membershipId: String, body: GrantCreate): Grant = error("unused")
    override suspend fun revokeGrant(membershipId: String, grantId: String, reason: String): Grant = error("unused")
    override suspend fun audit(membershipId: String, personId: String?, action: String?, from: String?, to: String?, cursor: String?): AuditPage = AuditPage(emptyList())
    override suspend fun schoolAccesses(membershipId: String): List<com.manbitna.api.SchoolAccessRecord> = emptyList()
    override suspend fun endSchoolAccess(membershipId: String, accessId: String): Unit = error("unused")
    override suspend fun operatorAccesses(): List<com.manbitna.api.OperatorAccess> = emptyList()
    override suspend fun operatorMembers(accessId: String, search: String?): List<com.manbitna.api.OperatorMember> = emptyList()
    override suspend fun enterAccess(accessId: String, membershipId: String?): com.manbitna.api.OperatorSession = error("unused")
    override suspend fun endOperatorAccess(accessId: String): Unit = error("unused")
}

private class FakeAuthApi(
    private val onVerify: suspend (String, String) -> SessionResponse = { _, _ -> error("unused") },
    private val onAccept: suspend (String) -> SessionResponse = { error("unused") },
) : StubManbitnaApi() {
    override suspend fun verifyCode(email: String, code: String, deviceLabel: String) = onVerify(email, code)
    override suspend fun acceptInvitation(token: String, deviceLabel: String) = onAccept(token)
}
