package com.manbitna.api

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject

/** RFC 9457 problem details returned by the Manbitna API. */
@Serializable
data class Problem(
    val type: String = "about:blank",
    val title: String,
    val status: Int,
    val code: String,
    @SerialName("attempts_left") val attemptsLeft: Int? = null,
    val errors: Map<String, String> = emptyMap(),
)

/** Exception carrying the server's localised problem details. */
/** [requestId] is the server `X-Request-ID` of the refused call (032 FR-014). */
class ProblemException(val problem: Problem, val requestId: String? = null) : Exception(problem.title)

@Serializable
data class CodeRequest(val email: String)

@Serializable
data class CodeRequestAccepted(
    @SerialName("resend_after_seconds") val resendAfterSeconds: Int,
)

@Serializable
data class CodeVerify(
    val email: String,
    val code: String,
    @SerialName("device_label") val deviceLabel: String,
)

@Serializable
data class InvitationAccept(
    val token: String,
    @SerialName("device_label") val deviceLabel: String,
)

@Serializable
data class PaletteColours(
    val main: String,
    @SerialName("main_pressed") val mainPressed: String,
    @SerialName("main_tint") val mainTint: String,
    @SerialName("main_text") val mainText: String,
    val second: String,
    @SerialName("second_ui") val secondUi: String,
)

@Serializable
data class PaletteDto(
    val id: String,
    @SerialName("name_ar") val nameAr: String,
    @SerialName("name_en") val nameEn: String,
    val status: String,
    val light: PaletteColours,
    val dark: PaletteColours,
)

@Serializable
data class BrandingCatalog(
    val palettes: List<PaletteDto>,
    val typefaces: List<String>,
)

@Serializable
data class SchoolIdentity(
    @SerialName("school_id") val schoolId: String,
    val slug: String,
    @SerialName("name_ar") val nameAr: String,
    @SerialName("name_latin") val nameLatin: String? = null,
    @SerialName("logo_url") val logoUrl: String? = null,
    val palette: PaletteDto,
    val typeface: String,
    @SerialName("contact_phone") val contactPhone: String? = null,
)

@Serializable
data class MembershipSummary(
    @SerialName("membership_id") val membershipId: String,
    val role: String,
    @SerialName("person_name") val personName: String,
    val school: SchoolIdentity,
    /** 012 FR-019: `f` or `m`; null until set, which reads as the masculine form. */
    @SerialName("form_of_address") val formOfAddress: String? = null,
)

@Serializable
data class SessionResponse(
    val token: String,
    @SerialName("expires_at") val expiresAt: String,
    val memberships: List<MembershipSummary>,
    @SerialName("invited_membership_id") val invitedMembershipId: String? = null,
)

@Serializable
data class Me(
    val email: String,
    @SerialName("preferred_language") val preferredLanguage: String? = null,
    val appearance: String = "system",
    val memberships: List<MembershipSummary> = emptyList(),
    @SerialName("account_id") val accountId: String? = null,
)

/** One live session of the signed-in account (001 `GET /auth/sessions`, FR-010a, 015 FR-016). */
@Serializable
data class AccountSession(
    @SerialName("session_id") val sessionId: String,
    val client: String,
    @SerialName("device_label") val deviceLabel: String? = null,
    @SerialName("created_at") val createdAt: String,
    @SerialName("last_seen_at") val lastSeenAt: String,
    @SerialName("is_current") val isCurrent: Boolean,
)

@Serializable
data class SessionList(val sessions: List<AccountSession>)

@Serializable
data class PreferencesUpdate(
    @SerialName("preferred_language") val preferredLanguage: String? = null,
    val appearance: String? = null,
)

@Serializable
data class DisplaySettings(
    val timezone: String,
    val currency: String,
    @SerialName("digit_system") val digitSystem: String,
    @SerialName("month_names") val monthNames: String,
    @SerialName("calendar_display") val calendarDisplay: String,
    @SerialName("weekend_days") val weekendDays: List<Int>,
    val language: String,
    @SerialName("phone_region") val phoneRegion: String = "DZ",
    /** Decimals of the school currency (2026-12-12); null from older servers, which reads as the ISO default. */
    @SerialName("currency_minor_units") val currencyMinorUnits: Int? = null,
)

@Serializable
data class MembershipContext(
    @SerialName("membership_id") val membershipId: String,
    val role: String,
    @SerialName("person_name") val personName: String,
    val school: SchoolIdentity,
    val settings: DisplaySettings,
    val permissions: List<String>,
    @SerialName("office_web_url") val officeWebUrl: String,
    /** Optional since 012 (research R18); older servers omit it. */
    val person: ContextPerson? = null,
    /** 053: set when an operator is behind the session. */
    val support: ContextSupport? = null,
)

/** The signed-in person as the context carries them (012 FR-019). */
@Serializable
data class ContextPerson(
    /** `f` or `m`; null until set, which reads as the masculine form (FR-019). */
    @SerialName("form_of_address") val formOfAddress: String? = null,
)

@Serializable
data class EmptyState(val key: String)

@Serializable
data class HomeSection(
    val id: String,
    val items: List<JsonObject> = emptyList(),
    @SerialName("empty_state") val emptyState: EmptyState? = null,
)

@Serializable
data class Home(
    val role: String,
    val sections: List<HomeSection>,
    /** 005 FR-017, guardians and students: false hides «مراسلة المدرسة». Null from older servers. */
    @SerialName("can_message_school") val canMessageSchool: Boolean? = null,
)

@Serializable
data class ChildSummary(
    @SerialName("student_id") val studentId: String,
    val name: String,
    @SerialName("is_payer") val isPayer: Boolean = false,
    val status: String = "",
)

@Serializable
data class SchoolSettings(
    @SerialName("school_id") val schoolId: String,
    val slug: String,
    @SerialName("name_ar") val nameAr: String,
    @SerialName("name_latin") val nameLatin: String? = null,
    @SerialName("logo_url") val logoUrl: String? = null,
    val palette: PaletteDto,
    val typeface: String,
    val timezone: String,
    val currency: String,
    @SerialName("digit_system") val digitSystem: String,
    @SerialName("month_names") val monthNames: String,
    @SerialName("calendar_display") val calendarDisplay: String,
    @SerialName("weekend_days") val weekendDays: List<Int>,
    val language: String = "ar",
    @SerialName("default_language") val defaultLanguage: String = "ar",
    @SerialName("phone_region") val phoneRegion: String = "DZ",
    @SerialName("attendance_mode") val attendanceMode: String,
    @SerialName("enabled_languages") val enabledLanguages: List<String>,
    @SerialName("contact_phone") val contactPhone: String? = null,
    @SerialName("contact_email") val contactEmail: String? = null,
    @SerialName("contact_address") val contactAddress: String? = null,
)

@Serializable
data class SettingsUpdate(
    @SerialName("name_ar") val nameAr: String? = null,
    @SerialName("name_latin") val nameLatin: String? = null,
    @SerialName("palette_id") val paletteId: String? = null,
    val typeface: String? = null,
    val timezone: String? = null,
    val currency: String? = null,
    @SerialName("weekend_days") val weekendDays: List<Int>? = null,
    @SerialName("digit_system") val digitSystem: String? = null,
    @SerialName("month_names") val monthNames: String? = null,
    @SerialName("calendar_display") val calendarDisplay: String? = null,
    @SerialName("attendance_mode") val attendanceMode: String? = null,
    @SerialName("phone_region") val phoneRegion: String? = null,
    @SerialName("default_language") val defaultLanguage: String? = null,
    @SerialName("enabled_languages") val enabledLanguages: List<String>? = null,
    @SerialName("contact_phone") val contactPhone: String? = null,
    @SerialName("contact_email") val contactEmail: String? = null,
    @SerialName("contact_address") val contactAddress: String? = null,
)

@Serializable
data class Campus(
    @SerialName("campus_id") val campusId: String,
    val name: String,
    @SerialName("archived_at") val archivedAt: String? = null,
)

@Serializable
data class CampusCreate(val name: String)

@Serializable
data class Grant(
    @SerialName("grant_id") val grantId: String,
    @SerialName("membership_id") val membershipId: String,
    val permission: String,
    val reason: String? = null,
    @SerialName("granted_by_name") val grantedByName: String? = null,
    @SerialName("granted_at") val grantedAt: String,
    @SerialName("ends_at") val endsAt: String? = null,
    @SerialName("revoked_at") val revokedAt: String? = null,
    @SerialName("revoked_reason") val revokedReason: String? = null,
    val state: String? = null,
)

@Serializable
data class GrantsPage(val items: List<Grant>)

@Serializable
data class GrantScope(@SerialName("group_id") val groupId: String)

@Serializable
data class GrantCreate(
    @SerialName("membership_id") val membershipId: String,
    val permission: String,
    val reason: String,
    @SerialName("ends_at") val endsAt: String? = null,
    val scope: GrantScope? = null,
)

@Serializable
data class PersonMembership(
    @SerialName("membership_id") val membershipId: String,
    val role: String,
    val status: String,
    @SerialName("starts_on") val startsOn: String? = null,
    @SerialName("ends_on") val endsOn: String? = null,
    /** The permissions that mean something for this role (057 FR-016). */
    @SerialName("applicable_permissions") val applicablePermissions: List<String> = emptyList(),
    val grants: List<Grant> = emptyList(),
)

/** 057: whether someone can sign in; the server sends it only to those who may invite. */
@Serializable
data class InviteAccount(
    /** `account`, `sent`, `no_email` or `none`. */
    val state: String,
    @SerialName("invitation_id") val invitationId: String? = null,
    /** The person's one kind, when there is one. */
    val role: String? = null,
)

@Serializable
data class Person(
    @SerialName("person_id") val personId: String,
    @SerialName("name_ar") val nameAr: String? = null,
    @SerialName("name_latin") val nameLatin: String? = null,
    val email: String? = null,
    val memberships: List<PersonMembership> = emptyList(),
    val insured: Boolean? = null,
    val account: InviteAccount? = null,
    @SerialName("date_of_birth") val dateOfBirth: String? = null,
) {
    val displayName: String get() = nameAr?.takeIf { it.isNotBlank() } ?: nameLatin.orEmpty()
}

@Serializable
data class PersonCreate(
    @SerialName("name_ar") val nameAr: String? = null,
    @SerialName("name_latin") val nameLatin: String? = null,
    val email: String? = null,
)

@Serializable
data class EmailUpdate(val email: String?)

@Serializable
data class PeoplePage(
    val items: List<Person>,
    @SerialName("next_cursor") val nextCursor: String? = null,
    /** Each view of the list with its count (046). */
    val views: List<ViewCount> = emptyList(),
    val total: Int? = null,
)

@Serializable
data class ViewCount(val key: String, val count: Int)

@Serializable
data class Invitation(
    @SerialName("invitation_id") val invitationId: String,
    @SerialName("membership_id") val membershipId: String,
    val email: String,
    val role: String,
    val status: String,
    @SerialName("expires_at") val expiresAt: String,
    @SerialName("queued_until") val queuedUntil: String? = null,
)

@Serializable
data class InvitationCreate(
    @SerialName("person_id") val personId: String,
    val role: String,
    val grants: List<String> = emptyList(),
    @SerialName("starts_on") val startsOn: String? = null,
    @SerialName("ends_on") val endsOn: String? = null,
    val photo: String? = null,
)

/** 057 FR-010: whom a bulk invitation names, exactly one of the two; pupils mean their current guardians. */
@Serializable
data class InviteMany(
    @SerialName("person_ids") val personIds: List<String>? = null,
    @SerialName("student_ids") val studentIds: List<String>? = null,
)

/** The counts of a preview, or of what one call did; [remaining] is sent again as persons. */
@Serializable
data class InviteManyResult(
    val invited: Int = 0,
    val queued: Int = 0,
    @SerialName("no_email") val noEmail: Int = 0,
    @SerialName("already_sent") val alreadySent: Int = 0,
    @SerialName("has_account") val hasAccount: Int = 0,
    /** Of those invited, the ones with a relationship nobody verified: no notices before it is. */
    val unverified: Int = 0,
    val remaining: List<String> = emptyList(),
)

@Serializable
data class ReasonBody(val reason: String)

@Serializable
data class EndMembership(
    @SerialName("ends_on") val endsOn: String,
    val reason: String,
)

@Serializable
data class AuditEvent(
    @SerialName("occurred_at") val occurredAt: String,
    @SerialName("actor_kind") val actorKind: String,
    @SerialName("actor_name") val actorName: String? = null,
    val action: String,
    @SerialName("entity_type") val entityType: String,
    @SerialName("entity_id") val entityId: String? = null,
    val reason: String? = null,
    val changes: Map<String, JsonElement> = emptyMap(),
)

@Serializable
data class AuditPage(
    val items: List<AuditEvent>,
    @SerialName("next_cursor") val nextCursor: String? = null,
)

/** An operator's access to this school, as those who manage it read it (053 FR-017). */
@Serializable
data class SchoolAccessRecord(
    @SerialName("access_id") val accessId: String,
    @SerialName("operator_email") val operatorEmail: String,
    /** `read` or `act`. */
    val level: String,
    val reason: String,
    /** On the school's own clock, without a zone. */
    @SerialName("opened_at") val openedAt: String,
    @SerialName("ended_at") val endedAt: String? = null,
    /** The members acted as, by name. */
    val impersonated: String? = null,
)

/** One open access of the signed-in operator (053 T028). */
@Serializable
data class OperatorAccess(
    @SerialName("access_id") val accessId: String,
    @SerialName("school_name_ar") val schoolNameAr: String,
    @SerialName("school_name_latin") val schoolNameLatin: String? = null,
    val level: String,
    val reason: String,
)

/** Someone the operator can be in that school. */
@Serializable
data class OperatorMember(
    @SerialName("membership_id") val membershipId: String,
    val name: String,
    val role: String,
    val status: String,
    @SerialName("has_account") val hasAccount: Boolean,
)

@Serializable
data class OperatorEntry(
    /** Left out to enter as "Manbitna support". */
    @SerialName("membership_id") val membershipId: String? = null,
    val client: String = "android",
)

/** A session bound to one membership of the school: used like any other, never stored. */
@Serializable
data class OperatorSession(
    val token: String,
    @SerialName("membership_id") val membershipId: String,
)

/** Present on a context an operator is behind (053): the app wears the support bar from it. */
@Serializable
data class ContextSupport(
    @SerialName("access_id") val accessId: String,
    val level: String,
    /** On the school's own clock. */
    @SerialName("opened_at") val openedAt: String,
)
