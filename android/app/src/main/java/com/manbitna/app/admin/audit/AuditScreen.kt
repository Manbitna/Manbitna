package com.manbitna.app.admin.audit

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.followup.RowsScreen

/** The audit log (001 T074; FR-020, FR-025) as the one data view (046). */
@Composable
internal fun AuditTrailScreen(source: QueueSource, modifier: Modifier = Modifier) = RowsScreen(
    source, "audit", "/admin/audit/print", stringResource(R.string.audit_title), stringResource(R.string.audit_empty), modifier,
)
