package com.manbitna.app.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R

/** A record a form or list needs first (008 FR-012). */
enum class Needs(val text: Int, val add: Int) {
    Year(R.string.missing_year, R.string.missing_year_add),
    Programme(R.string.missing_programme, R.string.missing_programme_add),
    Group(R.string.missing_group, R.string.missing_group_add),
}

/** Shown in place of a form: which record is missing and, for whoever may create it, the way there. */
@Composable
fun MbMissing(needs: Needs, onAdd: (() -> Unit)?) =
    MbEmptyState(stringResource(needs.text), actionLabel = onAdd?.let { stringResource(needs.add) }, onAction = onAdd)
