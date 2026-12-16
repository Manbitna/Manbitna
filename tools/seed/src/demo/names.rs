//! Fictional Algerian names, Arabic with a Latin spelling (feature 010 T003, research R7). Invented
//! combinations only: no real person is meant. The lists are plain data so the generator stays
//! deterministic.

/// (Arabic, Latin).
pub type Name = (&'static str, &'static str);

pub const MALE_GIVEN: [Name; 30] = [
    ("محمد", "Mohamed"),
    ("أحمد", "Ahmed"),
    ("يوسف", "Youssef"),
    ("إبراهيم", "Ibrahim"),
    ("عمر", "Omar"),
    ("علي", "Ali"),
    ("حمزة", "Hamza"),
    ("بلال", "Bilal"),
    ("زكرياء", "Zakaria"),
    ("إلياس", "Ilyes"),
    ("أنس", "Anes"),
    ("ياسين", "Yacine"),
    ("رياض", "Riad"),
    ("سفيان", "Sofiane"),
    ("عبد الرحمن", "Abderrahmane"),
    ("مصطفى", "Mustapha"),
    ("نبيل", "Nabil"),
    ("أيمن", "Aymen"),
    ("وليد", "Walid"),
    ("كريم", "Karim"),
    ("مراد", "Mourad"),
    ("هشام", "Hicham"),
    ("طارق", "Tarek"),
    ("أمين", "Amine"),
    ("إسحاق", "Ishak"),
    ("نوح", "Nouh"),
    ("آدم", "Adam"),
    ("سليم", "Salim"),
    ("فارس", "Fares"),
    ("عادل", "Adel"),
];

pub const FEMALE_GIVEN: [Name; 30] = [
    ("فاطمة", "Fatima"),
    ("عائشة", "Aicha"),
    ("مريم", "Meriem"),
    ("خديجة", "Khadidja"),
    ("آمنة", "Amina"),
    ("سارة", "Sara"),
    ("إيمان", "Imane"),
    ("هاجر", "Hadjer"),
    ("نور", "Nour"),
    ("ريم", "Rym"),
    ("سلمى", "Salma"),
    ("ليلى", "Leila"),
    ("أسماء", "Asma"),
    ("ملاك", "Malak"),
    ("إكرام", "Ikram"),
    ("سعاد", "Souad"),
    ("نادية", "Nadia"),
    ("وردة", "Warda"),
    ("حياة", "Hayat"),
    ("سمية", "Soumia"),
    ("لينا", "Lina"),
    ("رفيقة", "Rafika"),
    ("جميلة", "Djamila"),
    ("أميرة", "Amira"),
    ("شيماء", "Chaima"),
    ("دعاء", "Doaa"),
    ("بشرى", "Bouchra"),
    ("زينب", "Zineb"),
    ("هدى", "Houda"),
    ("رنا", "Rana"),
];

pub const FAMILY: [Name; 44] = [
    ("بن علي", "Benali"),
    ("بوزيد", "Bouzid"),
    ("حمدي", "Hamdi"),
    ("قادري", "Kadri"),
    ("مرابط", "Merabet"),
    ("عمراني", "Amrani"),
    ("سليماني", "Slimani"),
    ("زروقي", "Zerrouki"),
    ("مناصرية", "Menasria"),
    ("بن يحيى", "Benyahia"),
    ("شريف", "Cherif"),
    ("بوزيان", "Bouzian"),
    ("العربي", "Larbi"),
    ("بلقاسم", "Belkacem"),
    ("بوعلام", "Boualem"),
    ("بلعيد", "Belaid"),
    ("طاهري", "Tahri"),
    ("مرزوقي", "Merzouki"),
    ("بن سالم", "Bensalem"),
    ("حداد", "Haddad"),
    ("منصوري", "Mansouri"),
    ("تازي", "Tazi"),
    ("فاسي", "Fassi"),
    ("بنعمر", "Benomar"),
    ("علوي", "Alaoui"),
    ("رحماني", "Rahmani"),
    ("بن صالح", "Bensalah"),
    ("راشدي", "Rachidi"),
    ("سعدي", "Saadi"),
    ("بوشامة", "Bouchama"),
    ("خليفي", "Khelifi"),
    ("مزيان", "Meziane"),
    ("عباس", "Abbas"),
    ("لعمري", "Laamri"),
    ("بن عيسى", "Benaissa"),
    ("عثماني", "Othmani"),
    ("زيتوني", "Zitouni"),
    ("بلحاج", "Belhadj"),
    ("سعيداني", "Saidani"),
    ("حفصي", "Hafsi"),
    ("نايت", "Nait"),
    ("بوراس", "Bouras"),
    ("قدّور", "Guedour"),
    ("مداني", "Medani"),
];

/// "given family" in Arabic and in Latin.
pub fn full(given: Name, family: Name) -> (String, String) {
    (
        format!("{} {}", given.0, family.0),
        format!("{} {}", given.1, family.1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_have_no_repeats_and_every_name_has_both_spellings() {
        for list in [&MALE_GIVEN[..], &FEMALE_GIVEN[..], &FAMILY[..]] {
            let mut arabic: Vec<&str> = list.iter().map(|n| n.0).collect();
            arabic.sort();
            arabic.dedup();
            assert_eq!(arabic.len(), list.len());
            assert!(
                list.iter()
                    .all(|n| !n.0.is_empty() && n.1.chars().all(|c| c.is_ascii_alphabetic()))
            );
        }
    }
}
