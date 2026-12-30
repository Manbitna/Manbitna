package com.manbitna.app.inbox

import java.net.URI
import java.nio.ByteBuffer
import java.util.Base64
import java.util.UUID

private const val inboxPrefix = "/inbox/open/"
private const val apexHost = "manbitna.com"
private const val stagingHost = "staging.manbitna.com"
private val inboxLocator = Regex("[A-Za-z0-9_-]{43}")
private val dispatchUuid = Regex("[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}")
private val reservedSlugs = setOf("demo", "staging", "send", "rsend", "www")
private val schoolSlugPattern = Regex("[a-z0-9](?:[a-z0-9-]{1,38}[a-z0-9])")

/** School slug of `<slug>.manbitna.com`, matching `LinkRouter.swift` and `crates/app/src/school_host.rs`. */
internal fun schoolSlugForHost(host: String?): String? {
    val lower = host?.lowercase() ?: return null
    val suffix = ".$apexHost"
    if (!lower.endsWith(suffix)) return null
    val slug = lower.removeSuffix(suffix)
    if (slug.startsWith("xn--") || slug in reservedSlugs || !schoolSlugPattern.matches(slug)) return null
    return slug
}

internal fun isVerifiedSchoolHost(host: String?): Boolean {
    val lower = host?.lowercase() ?: return false
    return lower == apexHost || lower == stagingHost || schoolSlugForHost(lower) != null
}

internal fun inboxDispatchIdFromQuery(rawQuery: String?): String? =
    rawQuery?.takeIf { it.startsWith("d=") }?.removePrefix("d=")?.takeIf { dispatchUuid.matches(it) }

internal fun inboxDispatchIdFromUri(value: String?): String? {
    if (value == null) return null
    val incoming = runCatching { URI(value) }.getOrNull() ?: return null
    return inboxDispatchIdFromQuery(incoming.rawQuery)
}

internal fun inboxLocatorFromUri(value: String?, apiBase: String): String? {
    if (value == null) return null
    val incoming = runCatching { URI(value) }.getOrNull() ?: return null
    val api = URI(apiBase)
    val host = incoming.host ?: return null
    val isApiOrigin = incoming.scheme == api.scheme && host == api.host && incoming.port == api.port
    val isVerifiedOrigin = incoming.scheme == "https" && isVerifiedSchoolHost(host) && incoming.port in listOf(-1, 443)
    val allowedQuery = incoming.rawQuery == null || inboxDispatchIdFromQuery(incoming.rawQuery) != null
    if ((!isApiOrigin && !isVerifiedOrigin) || incoming.userInfo != null ||
        !allowedQuery || incoming.rawFragment != null) return null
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
