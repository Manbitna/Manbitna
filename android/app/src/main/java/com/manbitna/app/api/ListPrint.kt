package com.manbitna.app.api

import com.manbitna.app.ui.components.MbDataViewState
import org.json.JSONArray
import org.json.JSONObject

/** openapi `ListPrint` (046 FR-023): the state of the list and the selection. */
fun MbDataViewState.printBody(): JSONObject {
    val body = JSONObject().put("all", all).put("ids", JSONArray(ids.toList())).put("filters", JSONObject(filters))
    view?.let { body.put("view", it) }
    sort?.let { body.put("sort", it) }
    if (q.isNotEmpty()) body.put("q", q)
    if (title.isNotEmpty()) body.put("title", title)
    if (columns.isNotEmpty()) body.put("columns", JSONArray(columns))
    return body
}
