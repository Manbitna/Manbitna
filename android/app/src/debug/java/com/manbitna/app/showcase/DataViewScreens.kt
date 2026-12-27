package com.manbitna.app.showcase

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataFilter
import com.manbitna.app.ui.components.MbDataPhase
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataView
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.components.mbLtr
import com.manbitna.app.ui.formatMoney
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors

/** Every state of the data view (046), with fictional pupils and classes. */
enum class DataViewDemo(val labelAr: String, val state: MbDataViewState = MbDataViewState()) {
    Directory("دليل"),
    Queue("طابور"),
    Days("أيام"),
    Filtered("تصفية", MbDataViewState(filters = mapOf("group" to "g1", "guardian" to "none"))),
    Selecting("تحديد", MbDataViewState(ids = setOf("s1", "s3"), selecting = true)),
    SelectedAll("تحديد الكل", MbDataViewState(all = true, selecting = true)),
    Empty("فارغة"),
    NoMatch("لا نتائج", MbDataViewState(q = "زياد")),
    Loading("تحميل"),
    Failed("خطأ"),
    Drafts("مسودات", MbDataViewState(ids = setOf("s1", "s3"), selecting = true)),
}

val demoViews = listOf(
    MbViewTab("enrolled", "المسجّلون", 96),
    MbViewTab("follow", "تحتاج متابعة", 7),
    MbViewTab("waiting", "ينتظرون التسجيل", 3),
    MbViewTab("archived", "المؤرشفون", 12),
)

val demoFilters = listOf(
    MbDataFilter("group", "المجموعة", listOf(MbOption("g1", "الأولى أ"), MbOption("g2", "الثانية ب"))),
    MbDataFilter("guardian", "وليّ الأمر", listOf(MbOption("none", "بلا وليّ"), MbOption("unverified", "غير موثّق"))),
)

val demoSorts = listOf(MbOption("name", "الاسم"), MbOption("-since", "الأحدث تسجيلًا"))

private fun menu() = listOf(
    MbDataAction("اتصال بوليّ الأمر", R.drawable.ic_phone) {},
    MbDataAction("مراسلة الأسرة", R.drawable.ic_message_circle) {},
    MbDataAction("تعديل البيانات", R.drawable.ic_pencil) {},
    MbDataAction("إنهاء التسجيل", R.drawable.ic_circle_minus, danger = true) {},
)

private fun dinars(minor: Long) = isolate(formatMoney(minor, "DZD", "د.ج", MbDigits()))

fun demoRows(demo: DataViewDemo): List<MbDataRow> = when (demo) {
    DataViewDemo.Queue -> listOf(
        MbDataRow("q1", "العربية المتقدمة", "17 ديسمبر ${mbLtr("14:45")} · نادية حمدي", button = MbDataAction("تذكير", R.drawable.ic_bell) {}, menu = menu()),
        MbDataRow("q2", "الأولى أ", "22 ديسمبر ${mbLtr("08:00")} · أمينة بوزيد", button = MbDataAction("أُرسل", R.drawable.ic_bell, done = true) {}, menu = menu()),
        MbDataRow("q3", "الثانية ب", "23 ديسمبر ${mbLtr("09:15")} · سمير قاسي", button = MbDataAction("تذكير", R.drawable.ic_bell) {}, menu = menu()),
    )
    DataViewDemo.Days -> listOf(
        MbDataRow("d1", "دفعة كانون الأول", "الأولى أ · يوسف بن علي", amount = dinars(450000), amountDanger = true, menu = menu(), day = "الأربعاء 23 ديسمبر"),
        MbDataRow("d2", "دفعة كانون الأول", "الثانية ب · سلمى قاسي", amount = dinars(450000), menu = menu(), day = "الأربعاء 23 ديسمبر"),
        MbDataRow("d3", "رسوم التسجيل", "الأولى أ · مريم حمدي", amount = dinars(200000), menu = menu(), day = "الثلاثاء 22 ديسمبر"),
    )
    DataViewDemo.Empty, DataViewDemo.NoMatch -> emptyList()
    else -> listOf(
        MbDataRow("s1", "أمين بن علي", "الأولى أ · ${mbLtr("0555 12 34 56")}", menu = menu()),
        MbDataRow("s2", "سارة منصوري", "الأولى أ · وليّ الأمر غير موثّق", chip = MbDataChip(MbStatusKind.Late, "متابعة"), menu = menu()),
        MbDataRow("s3", "عبد الرحمن بن عبد القادر المزغراني التلمساني", "الثانية ب · ${mbLtr("ELV-2026-00412")}", menu = menu()),
        MbDataRow("s4", "يوسف حمدي", "الثانية ب · منى حمدي", menu = menu()),
    )
}

@Composable
fun DataViewDemoScreen(demo: DataViewDemo, modifier: Modifier = Modifier) {
    var state by rememberSaveable(demo) { mutableStateOf(demo.state) }
    val rows = demoRows(demo)
    MbDataView(
        state = state,
        onStateChange = { state = it },
        rows = rows,
        total = if (demo == DataViewDemo.Queue || demo == DataViewDemo.Days) rows.size else if (rows.isEmpty()) 0 else 96,
        emptyText = "لا يوجد طلاب مسجّلون بعد.",
        printTitle = "الطلاب",
        onPrint = {},
        modifier = modifier.background(LocalMbColors.current.bg).padding(vertical = 8.dp),
        views = if (demo == DataViewDemo.Days) emptyList() else demoViews,
        searchLabel = "ابحث عن طالب",
        filters = demoFilters,
        sorts = demoSorts,
        phase = when (demo) {
            DataViewDemo.Loading -> MbDataPhase.Loading
            DataViewDemo.Failed -> MbDataPhase.Failed
            else -> MbDataPhase.Ready
        },
        onOpen = {},
        bulk = if (demo == DataViewDemo.Drafts) {
            listOf(MbDataAction("نشر", R.drawable.ic_send) {}, MbDataAction("حذف المسودات", R.drawable.ic_trash_2, danger = true) {})
        } else {
            listOf(MbDataAction("طباعة البطاقات", R.drawable.ic_id_card) {})
        },
    )
}

@Composable
fun DataViewShowcase() {
    var demo by rememberSaveable { mutableStateOf(DataViewDemo.Directory) }
    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.horizontalScroll(rememberScrollState()).padding(8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            DataViewDemo.entries.forEach {
                MbButton(it.labelAr, { demo = it }, variant = if (it == demo) MbButtonVariant.Tinted else MbButtonVariant.Secondary)
            }
        }
        DataViewDemoScreen(demo)
    }
}
