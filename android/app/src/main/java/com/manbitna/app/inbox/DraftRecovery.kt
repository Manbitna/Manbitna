package com.manbitna.app.inbox

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import com.manbitna.api.inbox.generated.models.DraftContent
import com.manbitna.api.inbox.generated.models.Preview
import com.manbitna.api.manbitnaJson
import java.security.MessageDigest
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

@Serializable
internal data class DraftEdit(
    val content: DraftContent,
    val id: String? = null,
    val revision: Int? = null,
    val dirty: Boolean = false,
    val pendingSave: PendingDraftSave? = null,
    val preview: Preview? = null,
    val publishKey: String? = null,
)

@Serializable
internal data class PendingDraftSave(val content: DraftContent, val command: String)

@Serializable
private data class RecoveryRecord(val expiresAt: Long, val edit: DraftEdit)

internal class DraftRecovery(
    context: Context,
    token: String,
    membership: String,
    keyProvider: (String) -> SecretKey = Companion::key,
    private val now: () -> Long = System::currentTimeMillis,
) {
    /** False under an operator's session: nothing is written to the phone (053 T029). */
    var keeps = true
    private val preferences = context.getSharedPreferences("inbox_drafts", Context.MODE_PRIVATE)
    private val json = Json(manbitnaJson) { explicitNulls = true }
    private val prefix = sessionPrefix(token) + encode(hash("manbitna/inbox/draft/index/$membership/$token"))
    private val key by lazy { keyProvider(prefix) }

    fun load(routeId: String?): DraftEdit? = runCatching {
        val slot = slot(routeId)
        val data = preferences.getString(slot, null)?.let { Base64.decode(it, Base64.NO_WRAP) } ?: return null
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, data.copyOfRange(0, 12)))
        cipher.updateAAD(slot.toByteArray())
        val record = json.decodeFromString<RecoveryRecord>(cipher.doFinal(data, 12, data.size - 12).decodeToString())
        if (record.expiresAt <= now()) {
            clear(routeId)
            null
        } else record.edit
    }.getOrNull()

    fun save(routeId: String?, value: DraftEdit) {
        if (!keeps) return
        val slot = slot(routeId)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key)
        cipher.updateAAD(slot.toByteArray())
        val record = RecoveryRecord(now() + recoveryLifetime, value)
        val bytes = cipher.iv + cipher.doFinal(json.encodeToString(record).encodeToByteArray())
        preferences.edit().putString(slot, encode(bytes)).apply()
    }

    fun clear(routeId: String?) {
        preferences.edit().remove(slot(routeId)).apply()
    }

    private fun slot(routeId: String?) = "$prefix/${routeId ?: "new"}"

    companion object {
        private const val recoveryLifetime = 24 * 60 * 60 * 1_000L

        fun clearSession(context: Context, token: String) {
            val preferences = context.getSharedPreferences("inbox_drafts", Context.MODE_PRIVATE)
            val prefix = sessionPrefix(token)
            val editor = preferences.edit()
            preferences.all.keys.filter { it.startsWith(prefix) }.forEach { editor.remove(it) }
            editor.apply()
            val store = keyStore()
            val aliases = store.aliases().toList().filter { it.startsWith(keyPrefix + prefix) }
            aliases.forEach { store.deleteEntry(it) }
        }

        @Synchronized
        private fun key(scope: String): SecretKey {
            val alias = keyPrefix + scope
            val store = keyStore()
            (store.getKey(alias, null) as? SecretKey)?.let { return it }
            return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, keyStoreProvider).run {
                init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256)
                    .build())
                generateKey()
            }
        }

        private const val keyPrefix = "manbitna_inbox_draft/"
        private const val keyStoreProvider = "AndroidKeyStore"
        private fun keyStore() = KeyStore.getInstance(keyStoreProvider).apply { load(null) }
        private fun sessionPrefix(token: String) = encode(hash("manbitna/inbox/draft/session/$token")) + "/"
        private fun hash(value: String) = MessageDigest.getInstance("SHA-256").digest(value.encodeToByteArray())
        private fun encode(bytes: ByteArray) = Base64.encodeToString(bytes, Base64.NO_WRAP)
    }
}
