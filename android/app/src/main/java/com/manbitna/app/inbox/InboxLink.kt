package com.manbitna.app.inbox

import java.net.URI
import java.nio.ByteBuffer
import java.util.Base64
import java.util.UUID

private const val inboxPrefix = "/inbox/open/"
private val inboxLocator = Regex("[A-Za-z0-9_-]{43}")
private val verifiedHosts = setOf("manbitna.com", "staging.manbitna.com")

internal fun inboxLocatorFromUri(value: String?, apiBase: String): String? {
    if (value == null) return null
    val incoming = runCatching { URI(value) }.getOrNull() ?: return null
    val api = URI(apiBase)
    val host = incoming.host ?: return null
    val isApiOrigin = incoming.scheme == api.scheme && host == api.host && incoming.port == api.port
    val isVerifiedOrigin = incoming.scheme == "https" && host in verifiedHosts && incoming.port in listOf(-1, 443)
    if ((!isApiOrigin && !isVerifiedOrigin) || incoming.userInfo != null ||
        incoming.rawQuery != null || incoming.rawFragment != null) return null
    return inboxLocatorFromPath(incoming.rawPath)
}

internal fun inboxLocatorFromPath(path: String?): String? =
    path?.takeIf { it.startsWith(inboxPrefix) }?.removePrefix(inboxPrefix)?.takeIf {
        inboxLocator.matches(it) && it.last() in "AEIMQUYcgkosw048"
    }

internal fun inboxLocatorMembership(locator: String): String {
    val bytes = ByteBuffer.wrap(Base64.getUrlDecoder().decode(locator))
    return UUID(bytes.long, bytes.long).toString()
}
