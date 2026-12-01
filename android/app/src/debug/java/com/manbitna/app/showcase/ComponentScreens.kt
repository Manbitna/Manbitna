package com.manbitna.app.showcase

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.account.AppearanceSetting
import com.manbitna.app.ui.components.MbAttendanceControl
import com.manbitna.app.ui.components.MbAttendanceMark
import com.manbitna.app.ui.components.MbAvatar
import com.manbitna.app.ui.components.MbBadge
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomBar
import com.manbitna.app.ui.components.MbBottomSheetSurface
import com.manbitna.app.ui.components.MbBrandingPicker
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbCodeInput
import com.manbitna.app.ui.components.MbComposer
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
import com.manbitna.app.ui.components.MbDialogContent
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbFilePicker
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbIconButtonVariant
import com.manbitna.app.ui.components.MbLink
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbMark
import com.manbitna.app.ui.components.MbMarkKind
import com.manbitna.app.ui.components.MbNavItem
import com.manbitna.app.ui.components.MbNavigationRail
import com.manbitna.app.ui.components.MbNotice
import com.manbitna.app.ui.components.MbNoticeData
import com.manbitna.app.ui.components.MbNoticeItem
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbPickedFile
import com.manbitna.app.ui.components.MbPrintDocumentButton
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSchoolHeader
import com.manbitna.app.ui.components.MbSchoolHeaderVariant
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbSortDirection
import com.manbitna.app.ui.components.MbSpinner
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbSwitch
import com.manbitna.app.ui.components.MbSyncIndicator
import com.manbitna.app.ui.components.MbSyncState
import com.manbitna.app.ui.components.MbTabItem
import com.manbitna.app.ui.components.MbTable
import com.manbitna.app.ui.components.MbTableColumn
import com.manbitna.app.ui.components.MbTabs
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbThread
import com.manbitna.app.ui.components.MbThreadMessage
import com.manbitna.app.ui.components.MbToastBar
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbPaletteId
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.LocalMbTypefaceId
import com.manbitna.app.ui.theme.MbAppearance
import java.time.LocalDate

/** US1 (T041): School look specimen — also renders the ink outside-a-school view when paletteId is null. */
@Composable
fun SchoolLookShowcase(
    schoolName: String = "مدرسة السدر",
    roleAndPerson: String = "وليّ الأمر · أحمد بن علي",
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var tab by remember { mutableStateOf("notices") }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg)
            .padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s4),
    ) {
        MbSchoolHeader(
            schoolName = schoolName,
            roleAndPerson = roleAndPerson,
            onSwitch = {},
        )
        MbTabs(
            tabs = listOf(
                MbTabItem("today", "اليوم"),
                MbTabItem("notices", "الإشعارات", badgeCount = 3),
                MbTabItem("receipts", "الوصولات"),
            ),
            selectedId = tab,
            onSelect = { tab = it },
        )
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            MbMark(kind = MbMarkKind.School, size = 40.dp, contentDescription = schoolName)
            MbBadge(count = null)
            MbBadge(count = 3)
            MbButton(text = "تأكيد الاطّلاع", onClick = {})
        }
        MbNoticeItem(
            notice = MbNoticeData(
                id = "n1",
                sender = "إدارة المدرسة",
                title = "تعديل موعد اجتماع أولياء الأمور",
                time = "قبل ساعة",
                unread = true,
                chips = listOf("الصف الأول أ"),
            ),
            onClick = {},
        )
    }
}

@Composable
fun BrandShowcase() {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg)
            .padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s4),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s4),
        ) {
            MbMark(kind = MbMarkKind.Manbitna, size = 40.dp, contentDescription = "منبتنا")
            MbMark(kind = MbMarkKind.School, size = 40.dp, contentDescription = "شعار المدرسة")
            MbMark(kind = MbMarkKind.School, size = 20.dp, contentDescription = "شعار مصغّر")
        }
        MbMark(kind = MbMarkKind.LockupAr, size = 32.dp, contentDescription = "مَنبِتنا")
        MbMark(kind = MbMarkKind.LockupLat, size = 32.dp, contentDescription = "Manbitna")
    }
}

@Composable
fun ActionsShowcase() {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg)
            .padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
            MbButton(text = "حفظ", onClick = {}, variant = MbButtonVariant.Primary, icon = R.drawable.ic_check)
            MbButton(text = "إلغاء", onClick = {}, variant = MbButtonVariant.Secondary)
            MbButton(text = "عرض الكل", onClick = {}, variant = MbButtonVariant.Quiet)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
            MbButton(text = "إبطال", onClick = {}, variant = MbButtonVariant.Danger)
            MbButton(text = "معطّل", onClick = {}, enabled = false)
            MbButton(text = "إرسال", onClick = {}, loading = true)
        }
        MbButton(text = "تأكيد الاطّلاع", onClick = {}, size = MbButtonSize.Wide)
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            MbIconButton(icon = R.drawable.ic_arrow_left, contentDescription = "رجوع", onClick = {})
            MbIconButton(icon = R.drawable.ic_bell, contentDescription = "الإشعارات", badgeCount = 4, onClick = {})
            MbIconButton(icon = R.drawable.ic_mail, contentDescription = "الرسائل", showBadgeDot = true, onClick = {})
            Box(Modifier.background(colors.main)) {
                MbIconButton(
                    icon = R.drawable.ic_menu,
                    contentDescription = "القائمة",
                    variant = MbIconButtonVariant.OnMain,
                    onClick = {},
                )
            }
            MbLink(text = "عرض السجل الكامل", onClick = {})
        }
    }
}

@Composable
fun InputsShowcase() {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var name by remember { mutableStateOf("أمين بن علي") }
    var email by remember { mutableStateOf("ahmed.benali@example.com") }
    var amount by remember { mutableStateOf("4500") }
    var time by remember { mutableStateOf("08:30") }
    var reply by remember { mutableStateOf("بارك الله فيكم، سنكون في الموعد بإذن الله.".repeat(4)) }
    var code by remember { mutableStateOf("1234") }
    var query by remember { mutableStateOf("أمين") }
    var selectedGroup by remember { mutableStateOf<String?>("g1") }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg)
            .padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        MbTextField(value = name, onValueChange = { name = it }, label = "اسم الطالب", required = true)
        MbTextField(
            value = email,
            onValueChange = { email = it },
            label = "البريد الإلكتروني",
            kind = MbFieldKind.Ltr,
            help = "نرسل إليه رمز الدخول.",
        )
        MbTextField(
            value = "",
            onValueChange = {},
            label = "رقم الهاتف",
            kind = MbFieldKind.Ltr,
            error = "أدخل رقم هاتف صحيحًا، مثل +213 555 010 203",
        )
        MbTextField(
            value = amount,
            onValueChange = { amount = it },
            label = "المبلغ",
            kind = MbFieldKind.Amount,
            currencySuffix = "دج",
        )
        MbTextField(value = time, onValueChange = { time = it }, label = "بداية الحصة", kind = MbFieldKind.Time)
        MbTextArea(value = reply, onValueChange = { reply = it }, label = "ملاحظة", maxChars = 180)
        MbCodeInput(value = code, onValueChange = { code = it }, resendLabel = "إعادة إرسال الرمز", onResend = {})
        MbSearchField(query = query, onQueryChange = { query = it }, label = "بحث عن طالب")
        MbSelect(
            options = listOf(
                MbOption("g1", "الصف الأول أ"),
                MbOption("g2", "الصف الأول ب"),
                MbOption("g3", "الصف الثاني أ"),
            ),
            selectedId = selectedGroup,
            onSelect = { selectedGroup = it },
            label = "الفوج",
        )
        MbFilePicker(
            label = "ملف قائمة التلاميذ",
            onPick = {},
            pickedFile = MbPickedFile("students-2026.csv", "14 KB"),
            help = "ملف CSV، الحد الأقصى 2 MB.",
        )
    }
}

@Composable
fun ChoicesShowcase() {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var c1 by remember { mutableStateOf(true) }
    var c2 by remember { mutableStateOf(false) }
    var radio by remember { mutableStateOf("daily") }
    var sw by remember { mutableStateOf(true) }
    var seg by remember { mutableStateOf("day") }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg)
            .padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        MbCheckbox(checked = c1, onCheckedChange = { c1 = it }, label = "إشعارات الغياب")
        MbCheckbox(checked = false, onCheckedChange = {}, indeterminate = true, label = "تحديد جزئي")
        MbCheckbox(checked = c2, onCheckedChange = { c2 = it }, label = "موافقة وليّ الأمر", error = "يجب تأكيد الموافقة.")
        MbRadioGroup(
            options = listOf(
                MbOption("daily", "سجل يومي"),
                MbOption("session", "سجل لكل حصة"),
            ),
            selectedId = radio,
            onSelect = { radio = it },
            legend = "نظام الحضور",
        )
        MbSwitch(checked = sw, onCheckedChange = { sw = it }, label = "تنبيهات الإشعارات العاجلة")
        MbSegmented(
            options = listOf(MbOption("day", "اليوم"), MbOption("week", "الأسبوع")),
            selectedId = seg,
            onSelect = { seg = it },
        )
    }
}

@Composable
fun DateShowcase() {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val fixedToday = LocalDate.of(2026, 9, 14)
    var picked by remember { mutableStateOf<LocalDate?>(LocalDate.of(2026, 9, 16)) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg)
            .padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        MbDatePicker(
            label = "تاريخ الغياب",
            value = picked,
            onChange = { picked = it },
            today = fixedToday,
            expandedInitially = true,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun AttendanceShowcase() {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var m1 by remember { mutableStateOf<MbAttendanceMark?>(null) }
    var m2 by remember { mutableStateOf<MbAttendanceMark?>(MbAttendanceMark.Present) }
    var m3 by remember { mutableStateOf<MbAttendanceMark?>(MbAttendanceMark.Absent) }
    var m4 by remember { mutableStateOf<MbAttendanceMark?>(MbAttendanceMark.Late) }
    var m5 by remember { mutableStateOf<MbAttendanceMark?>(MbAttendanceMark.Excused) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        FlowRow(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = space.s4, vertical = space.s2),
            horizontalArrangement = Arrangement.spacedBy(space.s3),
            verticalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            MbSyncIndicator(state = MbSyncState.SavedLocal)
            MbButton(
                text = "الباقون حاضرون",
                onClick = { if (m1 == null) m1 = MbAttendanceMark.Present },
                variant = MbButtonVariant.Secondary,
            )
        }
        MbAttendanceControl(studentName = "أمين بن علي", mark = m1, onMark = { m1 = it })
        MbAttendanceControl(studentName = "سارة منصوري", mark = m2, onMark = { m2 = it })
        MbAttendanceControl(studentName = "يوسف قاسمي", mark = m3, onMark = { m3 = it })
        MbAttendanceControl(studentName = "مريم بلعيد", mark = m4, onMark = { m4 = it })
        MbAttendanceControl(studentName = "إدريس حداد", mark = m5, onMark = { m5 = it }, enabled = false)
    }
}

@Composable
fun BrandingShowcase() {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val currentPalette = LocalMbPaletteId.current ?: "sidr"
    val currentTypeface = LocalMbTypefaceId.current
    var palette by remember(currentPalette) { mutableStateOf(currentPalette) }
    var typeface by remember(currentTypeface) { mutableStateOf(currentTypeface) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg)
            .padding(space.s4),
    ) {
        MbBrandingPicker(
            selectedPaletteId = palette,
            selectedTypeface = typeface,
            onSelectPalette = { palette = it },
            onSelectTypeface = { typeface = it },
        )
    }
}

@Composable
fun NavigationShowcase() {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var tab by remember { mutableStateOf("overview") }
    var nav by remember { mutableStateOf("messages") }

    val navItems = listOf(
        MbNavItem("home", "اليوم", R.drawable.ic_house),
        MbNavItem("attendance", "الحضور", R.drawable.ic_clipboard_check),
        MbNavItem("messages", "الرسائل", R.drawable.ic_inbox, badgeCount = 3),
        MbNavItem("settings", "الإعدادات", R.drawable.ic_settings),
    )

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg),
        verticalArrangement = Arrangement.spacedBy(space.s4),
    ) {
        MbSchoolHeader(
            schoolName = "مدرسة السدر للتربية والتعليم",
            roleAndPerson = "المعلّم · كريم بوعلام",
            onSwitch = {},
        )
        MbSchoolHeader(
            schoolName = "مدرسة السدر",
            roleAndPerson = "",
            variant = MbSchoolHeaderVariant.Compact,
            onSwitch = {},
        )
        MbTopBar(
            title = "الصف الثالث أ",
            subtitle = "الأحد · 08:30",
            onBack = {},
            scrolled = true,
            actions = {
                MbIconButton(icon = R.drawable.ic_search, contentDescription = "بحث", onClick = {})
            },
        )
        MbTabs(
            tabs = listOf(
                MbTabItem("overview", "نظرة عامة"),
                MbTabItem("students", "التلاميذ", badgeCount = 24),
                MbTabItem("schedule", "الجدول"),
            ),
            selectedId = tab,
            onSelect = { tab = it },
        )
        MbBottomBar(items = navItems, selectedId = nav, onSelect = { nav = it })
        Box(modifier = Modifier.height(420.dp)) {
            MbNavigationRail(
                schoolName = "مدرسة السدر",
                items = navItems,
                selectedId = nav,
                onSelect = { nav = it },
                onSwitchSchool = {},
                footerItems = listOf(MbNavItem("account", "حسابي", R.drawable.ic_user)),
            )
        }
    }
}

@Composable
fun ContentShowcase() {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        MbSectionHeader(text = "الأفواج اليوم", count = "12", actionLabel = "عرض الكل", onAction = {})
        MbListRow(
            primary = "أمين بن علي",
            secondary = "الصف الثالث أ · الفوج الصباحي",
            leading = { MbAvatar("أمين بن علي") },
            trailing = { MbStatusChip(MbStatusKind.Present, "حاضر") },
            onClick = {},
        )
        MbListRow(
            primary = "سارة منصوري",
            secondary = "الصف الثالث أ",
            leading = { MbAvatar("سارة منصوري") },
            trailing = { MbStatusChip(MbStatusKind.Unmarked, "لم يُسجَّل") },
            selected = true,
            onClick = {},
        )
        Row(
            modifier = Modifier.padding(horizontal = space.s4),
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            MbStatusChip(MbStatusKind.Present, "حاضر")
            MbStatusChip(MbStatusKind.Absent, "غائب")
            MbStatusChip(MbStatusKind.Late, "متأخر")
            MbStatusChip(MbStatusKind.Excused, "بعذر")
        }
        Row(
            modifier = Modifier.padding(horizontal = space.s4),
            horizontalArrangement = Arrangement.spacedBy(space.s2),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            MbStatusChip(MbStatusKind.Unmarked, "لم يُسجَّل")
            MbStatusChip(MbStatusKind.Neutral, "مسودة")
            MbBadge(count = 5)
            MbBadge(count = 120)
            MbBadge(count = null)
        }
        MbDetails(
            rows = listOf(
                MbDetailRow("وليّ الأمر", "أحمد بن علي"),
                MbDetailRow("البريد الإلكتروني", "ahmed.benali@example.com", ltrValue = true),
                MbDetailRow("رقم الوصل", "REC-2026-00412", ltrValue = true),
            ),
            modifier = Modifier.padding(horizontal = space.s4),
        )
        MbTable(
            columns = listOf(
                MbTableColumn("name", "الطالب", width = 140.dp, sortable = true),
                MbTableColumn("amount", "المبلغ", width = 100.dp, numeric = true, sortable = true),
            ),
            rows = listOf(
                listOf("أمين بن علي", "4,500 دج"),
                listOf("سارة منصوري", "4,500 دج"),
            ),
            sortColumn = "name",
            sortDirection = MbSortDirection.Ascending,
            modifier = Modifier.padding(horizontal = space.s4),
        )
    }
}

@Composable
fun MessagesShowcase() {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var acked by remember { mutableStateOf(false) }
    var draft by remember { mutableStateOf("") }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        MbNoticeItem(
            notice = MbNoticeData(
                id = "n1",
                sender = "إدارة المدرسة",
                title = "تعديل موعد اجتماع أولياء الأمور",
                time = "قبل ساعة",
                unread = true,
                important = true,
                pinned = true,
                chips = listOf("الصف الأول أ"),
            ),
            onClick = {},
        )
        MbNotice(
            notice = MbNoticeData(
                id = "n2",
                sender = "إدارة المدرسة",
                title = "بداية الفصل الدراسي الأول",
                time = "اليوم 09:00",
                body = "تبدأ الدروس يوم الأحد على الساعة الثامنة والنصف صباحًا. يرجى الحضور قبل الموعد بعشر دقائق.",
                chips = listOf("جميع الأفواج"),
                correctionNote = "عُدّل في اليوم 09:15: أضيفت ساعة الدخول.",
                requiresAck = true,
                acknowledgedAt = if (acked) "اطّلعت في اليوم 09:20" else null,
            ),
            onAcknowledge = { acked = true },
            onPrivateReply = {},
        )
        MbThread(
            messages = listOf(
                MbThreadMessage("m1", "إدارة المدرسة", "الإدارة", "09:10", "السلام عليكم، هل يحضر أمين حصة الغد؟"),
                MbThreadMessage("m2", "أحمد بن علي", "وليّ الأمر", "09:14", "وعليكم السلام، نعم بإذن الله.", isMine = true),
                MbThreadMessage("m3", "أحمد بن علي", "وليّ الأمر", "09:15", "شكرًا لكم.", isMine = true, failedOffline = true),
            ),
            onRetry = {},
            modifier = Modifier.padding(horizontal = space.s4),
        )
        MbComposer(
            value = draft,
            onValueChange = { draft = it },
            onSend = { draft = "" },
            modifier = Modifier.padding(horizontal = space.s4),
        )
    }
}

@Composable
fun FeedbackShowcase() {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    var reason by remember { mutableStateOf("") }
    var appearance by remember { mutableStateOf(MbAppearance.System) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.bg)
            .padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        MbBanner(kind = MbBannerKind.Info, text = "نسخة تجريبية ببيانات افتراضية.")
        MbBanner(kind = MbBannerKind.Success, text = "حُفظت إعدادات المدرسة بنجاح.")
        MbBanner(kind = MbBannerKind.Warning, text = "لا يوجد اتصال، تُحفظ التغييرات على الهاتف.")
        MbBanner(kind = MbBannerKind.Error, text = "تعذّر إرسال الدعوة، حاول لاحقًا.", actionLabel = "إعادة", onAction = {})
        MbToastBar(message = "سُجّل الباقون حاضرين", actionLabel = "تراجع", onAction = {})
        MbDialogContent(
            title = "إبطال الدعوة",
            body = "لن يتمكن المدعو من استخدام الرابط بعد الإبطال.",
            confirmLabel = "إبطال",
            onConfirm = {},
            onDismiss = {},
            destructive = true,
            reasonRequired = true,
            reason = reason,
            onReasonChange = { reason = it },
        )
        MbBottomSheetSurface(title = "خيارات السجل") {
            BasicText(
                "محتوى اللوحة السفلية المسطّحة.",
                style = type.body.copy(color = colors.fg),
                modifier = Modifier.padding(space.s4),
            )
        }
        MbEmptyState(
            text = "لا حصص لك اليوم",
            detail = "يظهر جدول الغد مساء اليوم.",
            actionLabel = "عرض الأسبوع",
            onAction = {},
        )
        MbSkeleton(rows = 2)
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            MbSpinner()
            MbPrintDocumentButton(documentUrl = "https://manbitna.com/receipts/demo", jobName = "وصل تجريبي")
        }
        MbSyncIndicator(state = MbSyncState.SavedLocal)
        MbSyncIndicator(state = MbSyncState.Sending)
        MbSyncIndicator(state = MbSyncState.Sent, time = "08:42")
        MbSyncIndicator(state = MbSyncState.Failed, onRetry = {})
        AppearanceSetting(current = appearance, onSelect = { appearance = it })
    }
}
