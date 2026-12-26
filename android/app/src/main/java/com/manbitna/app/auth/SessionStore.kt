package com.manbitna.app.auth

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Persistence contract for the session token and the active membership id (feature 001 T048, T068;
 * research R4, R11). Implemented on Android by [AndroidSessionStore] (DataStore + Keystore) and
 * in JVM unit tests by an in-memory fake.
 */
interface SessionStore {
    val tokenFlow: Flow<String?>
    val activeMembershipIdFlow: Flow<String?>
    /** 053: an operator is inside a school under this session. */
    val inSupport: Boolean get() = false
    suspend fun readToken(): String?
    suspend fun saveToken(token: String)
    suspend fun readActiveMembershipId(): String?
    suspend fun saveActiveMembershipId(membershipId: String?)
    suspend fun readDemoVisitToken(): String? = null
    suspend fun saveDemoVisitToken(token: String?) = Unit
    suspend fun readDemoPersona(): String? = null
    suspend fun saveDemoPersona(persona: String?) = Unit
    /** The last [VerifiedIdentity] as JSON (015 FR-030); [clear] removes it with the token. */
    suspend fun readVerifiedIdentity(): String? = null
    suspend fun saveVerifiedIdentity(json: String?) = Unit
    suspend fun clear()
}

private val Context.sessionDataStore by preferencesDataStore(name = "manbitna_session")

/**
 * Stores the opaque bearer token encrypted with an Android Keystore AES-256-GCM key inside
 * Jetpack DataStore, alongside the persisted active membership id.
 */
class AndroidSessionStore(private val context: Context) : SessionStore {
    private val keyAlias = "manbitna_session_token_key"
    private val tokenKey = stringPreferencesKey("token_gcm")
    private val membershipKey = stringPreferencesKey("active_membership_id")
    private val demoVisitKey = stringPreferencesKey("demo_visit_gcm")
    private val demoPersonaKey = stringPreferencesKey("demo_persona")
    private val verifiedIdentityKey = stringPreferencesKey("verified_identity")

    override val tokenFlow: Flow<String?> = context.sessionDataStore.data.map { prefs ->
        prefs[tokenKey]?.let(::decryptOrNull)
    }

    override val activeMembershipIdFlow: Flow<String?> = context.sessionDataStore.data.map { prefs ->
        prefs[membershipKey]
    }

    override suspend fun readToken(): String? = tokenFlow.first()

    override suspend fun saveToken(token: String) {
        val sealed = encrypt(token)
        context.sessionDataStore.edit { prefs ->
            prefs[tokenKey] = sealed
        }
    }

    override suspend fun readActiveMembershipId(): String? = activeMembershipIdFlow.first()

    override suspend fun saveActiveMembershipId(membershipId: String?) {
        context.sessionDataStore.edit { prefs ->
            if (membershipId == null) prefs.remove(membershipKey) else prefs[membershipKey] = membershipId
        }
    }

    override suspend fun readDemoVisitToken(): String? =
        context.sessionDataStore.data.map { prefs -> prefs[demoVisitKey]?.let(::decryptOrNull) }.first()

    override suspend fun saveDemoVisitToken(token: String?) {
        val sealed = token?.let(::encrypt)
        context.sessionDataStore.edit { prefs ->
            if (sealed == null) prefs.remove(demoVisitKey) else prefs[demoVisitKey] = sealed
        }
    }

    override suspend fun readDemoPersona(): String? =
        context.sessionDataStore.data.map { prefs -> prefs[demoPersonaKey] }.first()

    override suspend fun saveDemoPersona(persona: String?) {
        context.sessionDataStore.edit { prefs ->
            if (persona == null) prefs.remove(demoPersonaKey) else prefs[demoPersonaKey] = persona
        }
    }

    override suspend fun readVerifiedIdentity(): String? =
        context.sessionDataStore.data.map { prefs -> prefs[verifiedIdentityKey] }.first()

    override suspend fun saveVerifiedIdentity(json: String?) {
        context.sessionDataStore.edit { prefs ->
            if (json == null) prefs.remove(verifiedIdentityKey) else prefs[verifiedIdentityKey] = json
        }
    }

    override suspend fun clear() {
        context.sessionDataStore.edit { prefs ->
            prefs.remove(tokenKey)
            prefs.remove(membershipKey)
            prefs.remove(demoPersonaKey)
            prefs.remove(verifiedIdentityKey)
        }
    }

    private fun secretKey(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(keyAlias, null) as? SecretKey)?.let { return it }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(
            KeyGenParameterSpec.Builder(
                keyAlias,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return gen.generateKey()
    }

    private fun encrypt(plaintext: String): String {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, secretKey())
        val ct = cipher.doFinal(plaintext.toByteArray(Charsets.UTF_8))
        val ivB64 = Base64.encodeToString(cipher.iv, Base64.NO_WRAP)
        val ctB64 = Base64.encodeToString(ct, Base64.NO_WRAP)
        return "$ivB64:$ctB64"
    }

    private fun decryptOrNull(sealed: String): String? = runCatching {
        val parts = sealed.split(':', limit = 2)
        if (parts.size != 2) return null
        val iv = Base64.decode(parts[0], Base64.NO_WRAP)
        val ct = Base64.decode(parts[1], Base64.NO_WRAP)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, secretKey(), GCMParameterSpec(128, iv))
        String(cipher.doFinal(ct), Charsets.UTF_8)
    }.getOrNull()
}
