package com.manbitna.app.ui

/** Arabic search folding (constitution I): no diacritics, and the common letter variants read alike. */
fun foldArabic(text: String): String = buildString(text.length) {
    for (c in text.trim().lowercase()) when (c) {
        in 'ً'..'ٟ', 'ٰ', 'ـ' -> Unit
        'أ', 'إ', 'آ', 'ٱ' -> append('ا')
        'ة' -> append('ه')
        'ى' -> append('ي')
        else -> append(c)
    }
}

/** Whether [text] contains [query] once both are folded; a blank query matches everything. */
fun foldedContains(text: String, query: String): Boolean = foldArabic(query) in foldArabic(text)
