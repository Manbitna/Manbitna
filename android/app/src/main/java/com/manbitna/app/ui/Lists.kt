package com.manbitna.app.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R

/**
 * "A", "A and B", "A and B and C" in the app language, built from the catalog's `list-pair`
 * message so the conjunction is translated and no separator is hard-coded. Names are kept whole.
 */
@Composable
fun joinNamesWithAnd(names: List<String>): String {
    var joined = names.firstOrNull().orEmpty()
    names.drop(1).forEach { joined = stringResource(R.string.list_pair, joined, it) }
    return joined
}
