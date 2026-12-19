package com.manbitna.app.store

/**
 * 034 FR-014: the fictional school data shown in the store screenshots, per listing language.
 * Arabic matches the 012/028 reference screens; French and English use the same people and
 * school written in Latin script, as a French- or English-speaking school would enter them.
 */
data class StoreData(
    val lang: String,
    val school: String,
    val familySchool: String,
    val director: String,
    val guardian: String,
    val childA: String,
    val childB: String,
    val firstClass: String,
    val notice: String,
    val subjects: List<String>,
    val registerGroup: String,
    val registerRoom: String,
    val registerDate: String,
    val teacher: String,
    val pupils: List<String>,
    val marks: List<String>,
    val scanGroup: String,
    val scanRoom: String,
    val scanPupils: List<String>,
    val scanTeacher: String,
    val noticeSchool: String,
    val noticeGroup: String,
    val noticeText: String,
    val officeGroups: List<String>,
    val officeTeachers: List<String>,
    val room: String,
    val feeLabel: String,
) {
    companion object {
        val ar = StoreData(
            lang = "ar",
            school = "مدرسة المنار",
            familySchool = "مدرسة النور النموذجية",
            director = "خالد",
            guardian = "لينا عمراني",
            childA = "إلياس عمراني",
            childB = "سعاد عمراني",
            firstClass = "الأولى أ",
            notice = "ستبدأ حصص يوم الأربعاء بعد التجمع الصباحي في القاعات.",
            subjects = listOf("العربية", "الرياضيات", "القرآن الكريم"),
            registerGroup = "العربية للمبتدئين",
            registerRoom = "المكتبة",
            registerDate = "الخميس 3 ديسمبر",
            teacher = "أمينة بوزيد",
            pupils = listOf("ليلى بن سالم", "محمد بلعيد", "ياسين بوعلام", "نبيل العربي", "رنا بن يحيى", "أسماء بوزيد", "أميرة بن علي", "سلمى قادري", "عمر مرابط", "لينا حداد"),
            marks = listOf("حاضر", "غائب", "متأخر", "بعذر"),
            scanGroup = "الفجر",
            scanRoom = "قاعة 1",
            scanPupils = listOf("آدم منصور", "مريم أمين"),
            scanTeacher = "سلمى ناصر",
            noticeSchool = "مدرسة الأمل",
            noticeGroup = "تحفيظ القرآن للبنين",
            noticeText = "اجتماع أولياء الأمور يوم الخميس.",
            officeGroups = listOf("سنابل الخير", "أهل الذكر", "نور الهدى", "الرياحين", "الفجر", "الإتقان"),
            officeTeachers = listOf("أمينة شريف", "عمر سالم", "ليلى مراد", "منى عيسى", "خليل عادل", "سلمى ناصر"),
            room = "القاعة",
            feeLabel = "رسوم",
        )

        private val latinPeople = listOf("Leïla Bensalem", "Mohamed Belaïd", "Yacine Boualem", "Nabil Larbi", "Rana Benyahia", "Asma Bouzid", "Amira Benali", "Salma Kadri", "Omar Merabet", "Lina Haddad")
        private val latinGroups = listOf("Sanabil", "Ahl adh-Dhikr", "Nour al-Houda", "Er-Rayahine", "El-Fajr", "El-Itqane")
        private val latinTeachers = listOf("Amina Cherif", "Omar Salem", "Leïla Mourad", "Mona Aïssa", "Khalil Adel", "Salma Nasser")

        val fr = StoreData(
            lang = "fr",
            school = "École El-Manar",
            familySchool = "École En-Nour",
            director = "Khaled",
            guardian = "Lina Amrani",
            childA = "Ilyes Amrani",
            childB = "Souad Amrani",
            firstClass = "1re A",
            notice = "Mercredi, les cours commencent après le rassemblement du matin.",
            subjects = listOf("Arabe", "Mathématiques", "Coran"),
            registerGroup = "Arabe débutants",
            registerRoom = "Bibliothèque",
            registerDate = "Jeudi 3 décembre",
            teacher = "Amina Bouzid",
            pupils = latinPeople,
            marks = listOf("Présent", "Absent", "En retard", "Excusé"),
            scanGroup = "El-Fajr",
            scanRoom = "Salle 1",
            scanPupils = listOf("Adam Mansour", "Meriem Amine"),
            scanTeacher = "Salma Nasser",
            noticeSchool = "École El-Amal",
            noticeGroup = "Coran garçons",
            noticeText = "Réunion des parents jeudi.",
            officeGroups = latinGroups,
            officeTeachers = latinTeachers,
            room = "Salle",
            feeLabel = "Frais",
        )

        val en = fr.copy(
            lang = "en",
            school = "El-Manar School",
            familySchool = "En-Nour School",
            firstClass = "Year 1 A",
            notice = "On Wednesday, classes start after morning assembly.",
            subjects = listOf("Arabic", "Maths", "Quran"),
            registerGroup = "Arabic for beginners",
            registerRoom = "Library",
            registerDate = "Thursday 3 December",
            marks = listOf("Present", "Absent", "Late", "Excused"),
            scanRoom = "Room 1",
            noticeSchool = "El-Amal School",
            noticeGroup = "Quran, boys",
            noticeText = "Parents' meeting on Thursday.",
            room = "Room",
            feeLabel = "Fees",
        )

        fun of(lang: String) = when (lang) {
            "ar" -> ar
            "fr" -> fr
            "en" -> en
            else -> error("No store data for $lang")
        }
    }
}
