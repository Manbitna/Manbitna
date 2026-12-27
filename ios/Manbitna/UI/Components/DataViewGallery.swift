#if DEBUG
import SwiftUI

/// Every state of the data view (046), with fictional pupils and classes, as Android `DataViewDemo`.
enum DataViewDemo: String, CaseIterable {
    case directory, queue, days, filtered, selecting, selectedAll, empty, noMatch, loading, failed, drafts

    var state: MbDataViewState {
        switch self {
        case .filtered: MbDataViewState(filters: ["group": "g1", "guardian": "none"])
        case .selecting, .drafts: MbDataViewState(ids: ["s1", "s3"], selecting: true)
        case .selectedAll: MbDataViewState(all: true, selecting: true)
        case .noMatch: MbDataViewState(q: "زياد")
        default: MbDataViewState()
        }
    }

    static let views = [
        MbViewTab(key: "enrolled", label: "المسجّلون", count: 96),
        MbViewTab(key: "follow", label: "تحتاج متابعة", count: 7),
        MbViewTab(key: "waiting", label: "ينتظرون التسجيل", count: 3),
        MbViewTab(key: "archived", label: "المؤرشفون", count: 12),
    ]

    static let filters = [
        MbDataFilter(name: "group", label: "المجموعة", choices: [MbOption(id: "g1", label: "الأولى أ"), MbOption(id: "g2", label: "الثانية ب")]),
        MbDataFilter(name: "guardian", label: "وليّ الأمر", choices: [MbOption(id: "none", label: "بلا وليّ"), MbOption(id: "unverified", label: "غير موثّق")]),
    ]

    static let sorts = [MbOption(id: "name", label: "الاسم"), MbOption(id: "-since", label: "الأحدث تسجيلًا")]

    private var menu: [MbDataAction] {
        [
            MbDataAction(label: "اتصال بوليّ الأمر", icon: "phone"),
            MbDataAction(label: "مراسلة الأسرة", icon: "message-circle"),
            MbDataAction(label: "تعديل البيانات", icon: "pencil"),
            MbDataAction(label: "إنهاء التسجيل", icon: "circle-minus", danger: true),
        ]
    }

    var rows: [MbDataRow] {
        let remind = MbDataAction(label: "تذكير", icon: "bell")
        switch self {
        case .queue:
            return [
                MbDataRow(id: "q1", title: "العربية المتقدمة", second: "17 ديسمبر \(mbLtr("14:45")) · نادية حمدي", button: remind, menu: menu),
                MbDataRow(id: "q2", title: "الأولى أ", second: "22 ديسمبر \(mbLtr("08:00")) · أمينة بوزيد", button: MbDataAction(label: "أُرسل", icon: "bell", done: true), menu: menu),
                MbDataRow(id: "q3", title: "الثانية ب", second: "23 ديسمبر \(mbLtr("09:15")) · سمير قاسي", button: remind, menu: menu),
            ]
        case .days:
            let today = "الأربعاء 23 ديسمبر"
            return [
                MbDataRow(id: "d1", title: "دفعة كانون الأول", second: "الأولى أ · يوسف بن علي", amount: "\u{2068}4\u{202F}500.00 د.ج\u{2069}", amountDanger: true, menu: menu, day: today),
                MbDataRow(id: "d2", title: "دفعة كانون الأول", second: "الثانية ب · سلمى قاسي", amount: "\u{2068}4\u{202F}500.00 د.ج\u{2069}", menu: menu, day: today),
                MbDataRow(id: "d3", title: "رسوم التسجيل", second: "الأولى أ · مريم حمدي", amount: "\u{2068}2\u{202F}000.00 د.ج\u{2069}", menu: menu, day: "الثلاثاء 22 ديسمبر"),
            ]
        case .empty, .noMatch:
            return []
        default:
            return [
                MbDataRow(id: "s1", title: "أمين بن علي", second: "الأولى أ · \(mbLtr("0555 12 34 56"))", menu: menu),
                MbDataRow(id: "s2", title: "سارة منصوري", second: "الأولى أ · وليّ الأمر غير موثّق", chip: MbDataChip(kind: .late, label: "متابعة"), menu: menu),
                MbDataRow(id: "s3", title: "عبد الرحمن بن عبد القادر المزغراني التلمساني", second: "الثانية ب · \(mbLtr("ELV-2026-00412"))", menu: menu),
                MbDataRow(id: "s4", title: "يوسف حمدي", second: "الثانية ب · منى حمدي", menu: menu),
            ]
        }
    }
}

struct DataViewDemoScreen: View {
    let demo: DataViewDemo
    @State private var state: MbDataViewState
    @Environment(\.mbTheme) private var theme

    init(_ demo: DataViewDemo) {
        self.demo = demo
        _state = State(initialValue: demo.state)
    }

    var body: some View {
        let rows = demo.rows
        MbDataView(
            state: $state, rows: rows,
            total: demo == .queue || demo == .days ? rows.count : rows.isEmpty ? 0 : 96,
            emptyText: "لا يوجد طلاب مسجّلون بعد.",
            views: demo == .days ? [] : DataViewDemo.views,
            searchLabel: "ابحث عن طالب",
            filters: DataViewDemo.filters,
            sorts: DataViewDemo.sorts,
            phase: demo == .loading ? .loading : demo == .failed ? .failed : .ready,
            onOpen: { _ in },
            bulk: demo == .drafts
                ? [MbDataAction(label: "نشر", icon: "send"), MbDataAction(label: "حذف المسودات", icon: "trash-2", danger: true)]
                : [MbDataAction(label: "طباعة البطاقات", icon: "id-card")],
            printTitle: "الطلاب", onPrint: { _ in }
        )
        .padding(.vertical, Tokens.Space.s2)
        .background(theme.colors.bg)
    }
}

#Preview("Data view · RTL") {
    TabView {
        ForEach(DataViewDemo.allCases, id: \.self) { demo in
            DataViewDemoScreen(demo).tabItem { Text(verbatim: demo.rawValue) }
        }
    }
    .appLanguage(.ar)
}
#endif
