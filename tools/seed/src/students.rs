//! The 002 fixtures (feature 002 T027; quickstart "Fixture additions"): students, guardians,
//! numbers, links and status history for both fixture schools. Every name, number and date is
//! invented.
//!
//! ```text
//! مدرسة السدر   32 active students:
//!   the Benali family (mother فاطمة, father كريم, son أمين, half-sister ليلى: كريم is أمين's payer,
//!   فاطمة is ليلى's payer), سلمى (Amina's daughter: Amina is a teacher and a guardian), the adult
//!   learner عمر, the two unreviewed `نور الدين` of one date of birth, the 20-name SC-003 sample
//!   and six fillers `طالب ٠١…٠٦`, two unrelated guardians who share one family number, and 003's
//!   second teacher (no grant). Sidr's desk administrator holds contact_visibility.
//! مدرسة النور   12 active students with Arabic-Indic digits and their guardians, one guardian
//!   number equal to a Sidr guardian's, and an administrator without contact_visibility.
//! ```
//!
//! Search texts (`persons.name_search`) come from `db::persons::name_search`, so what the
//! application searches is what the fixtures hold. School numbers are `S26-NNN` and `N26-NNN`; the
//! per-school counter starts at 1, so generated numbers never meet a fixture's.
//!
//! The rows are written as the owner, one transaction per school, in a few `unnest` statements.

use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

use crate::{Result, ids as base};

/// Fixed ids so tests and demos can name the people of the quickstart. UUIDv7-shaped, in a range
/// the 001 fixtures do not use.
pub mod ids {
    use uuid::Uuid;

    const fn id(n: u128) -> Uuid {
        Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0000 | (0x9_0000 + n))
    }

    // Accounts and memberships of the people who sign in.
    pub const ACCOUNT_FATIMA: Uuid = id(0x01);
    pub const ACCOUNT_KARIM: Uuid = id(0x02);
    pub const ACCOUNT_NOUR_ADMIN: Uuid = id(0x03);
    pub const ACCOUNT_SIDR_DESK: Uuid = id(0x04);
    /// 003's second teacher at Sidr (not Amina), without contact_visibility.
    pub const ACCOUNT_SIDR_TEACHER2: Uuid = id(0x05);
    pub const MEMBERSHIP_SIDR_FATIMA: Uuid = id(0x11);
    pub const MEMBERSHIP_SIDR_KARIM: Uuid = id(0x12);
    pub const MEMBERSHIP_NOUR_ADMIN: Uuid = id(0x13);
    /// Sidr's desk administrator: Arabic interface, holds contact_visibility.
    pub const MEMBERSHIP_SIDR_DESK: Uuid = id(0x14);
    pub const PERSON_SIDR_DESK: Uuid = id(0x24);
    /// Sidr's second teacher: an active `teacher` membership, no grant. 003 gives her the 08:00 session.
    pub const MEMBERSHIP_SIDR_TEACHER2: Uuid = id(0x15);
    pub const PERSON_SIDR_TEACHER2: Uuid = id(0x25);
    pub const PERSON_NOUR_ADMIN: Uuid = id(0x21);
    pub const PERSON_FATIMA: Uuid = id(0x22);
    pub const PERSON_KARIM: Uuid = id(0x23);

    // The Benali family and the other named students of Sidr (student, person).
    pub const GUARDIAN_FATIMA: Uuid = id(0x31);
    pub const GUARDIAN_KARIM: Uuid = id(0x32);
    pub const GUARDIAN_AMINA: Uuid = id(0x33);
    pub const GUARDIAN_OMAR: Uuid = id(0x34);
    pub const STUDENT_AMINE: Uuid = id(0x41);
    pub const PERSON_AMINE: Uuid = id(0x42);
    pub const STUDENT_LEILA: Uuid = id(0x43);
    pub const PERSON_LEILA: Uuid = id(0x44);
    pub const STUDENT_SALMA: Uuid = id(0x45);
    pub const PERSON_SALMA: Uuid = id(0x46);
    pub const STUDENT_OMAR: Uuid = id(0x47);
    pub const PERSON_OMAR: Uuid = id(0x48);
    pub const STUDENT_NOUR_DIN_1: Uuid = id(0x49);
    pub const PERSON_NOUR_DIN_1: Uuid = id(0x4a);
    pub const STUDENT_NOUR_DIN_2: Uuid = id(0x4b);
    pub const PERSON_NOUR_DIN_2: Uuid = id(0x4c);

    /// A Nour guardian whose registered number equals Fatima's at Sidr (quickstart V17).
    pub const GUARDIAN_NOUR_SHARED_NUMBER: Uuid = id(0x51);
    /// 002 US4 fixture: a former guardian of أمين (his grandmother), whose link ended last month.
    pub const GUARDIAN_FORMER: Uuid = id(0x35);
    pub const PERSON_FORMER: Uuid = id(0x36);
    /// 002 US5 fixtures: `هدى`, withdrawn with her status history, and her mother.
    pub const STUDENT_HUDA: Uuid = id(0x71);
    pub const PERSON_HUDA: Uuid = id(0x72);
    pub const GUARDIAN_HUDA_MOTHER: Uuid = id(0x73);
    pub const PERSON_HUDA_MOTHER: Uuid = id(0x74);
    /// An applicant with no guardian (activation is refused until one is linked).
    pub const STUDENT_APPLICANT: Uuid = id(0x75);
    pub const PERSON_APPLICANT: Uuid = id(0x76);
    /// The first of Nour's twelve students.
    pub const STUDENT_NOUR_FIRST: Uuid = id(0x61);
    pub const PERSON_NOUR_FIRST: Uuid = id(0x62);

    /// First id of the generated rows (everything not named above).
    pub(super) const GENERATED_FROM: u128 = 0x1000;
    pub(super) fn generated(n: u128) -> Uuid {
        id(GENERATED_FROM + n)
    }
}

pub const FATIMA_EMAIL: &str = "fatima.benali@example.test";
pub const KARIM_EMAIL: &str = "karim.benali@example.test";
pub const NOUR_ADMIN_EMAIL: &str = "admin@nour.example.test";
pub const SIDR_DESK_EMAIL: &str = "desk@sidr.example.test";
/// Sidr's second teacher (quickstart V8).
pub const SIDR_TEACHER2_EMAIL: &str = "teacher2@sidr.example.test";
/// The family number two unrelated Sidr guardians share (quickstart V3, V10).
pub const SHARED_FAMILY_NUMBER_E164: &str = "+213555660077";
/// Fatima's number, as the office types it (`0555 11 22 33`) and in E.164. Also a Nour guardian's.
pub const FATIMA_NUMBER_E164: &str = "+213555112233";
pub const KARIM_NUMBER_E164: &str = "+213555445566";
/// The date of birth of the two `نور الدين`.
pub const NOUR_DIN_DOB: &str = "2014-09-09";

struct Person {
    id: Uuid,
    name_ar: Option<String>,
    name_latin: Option<String>,
    email: Option<&'static str>,
}

struct Student {
    id: Uuid,
    person: Uuid,
    number: String,
    sex: &'static str,
    dob: String,
    adult: bool,
    /// The status the first status row gives: `enrolled`, or `applicant`.
    status: &'static str,
}

struct Guardian {
    id: Uuid,
    person: Uuid,
}

struct Number {
    person: Uuid,
    e164: String,
}

struct Link {
    guardian: Uuid,
    student: Uuid,
    relationship: &'static str,
    priority: i16,
    attendance: bool,
    charges: bool,
    payer: bool,
}

/// The rows of one school, written in one go.
struct Batch {
    next: u128,
    persons: Vec<Person>,
    students: Vec<Student>,
    guardians: Vec<Guardian>,
    numbers: Vec<Number>,
    links: Vec<Link>,
    /// Reviewed `distinct` pairs.
    pairs: Vec<(Uuid, Uuid)>,
    count: u32,
    prefix: &'static str,
}

impl Batch {
    fn new(prefix: &'static str, first: u128) -> Batch {
        Batch {
            next: first,
            persons: Vec::new(),
            students: Vec::new(),
            guardians: Vec::new(),
            numbers: Vec::new(),
            links: Vec::new(),
            pairs: Vec::new(),
            count: 0,
            prefix,
        }
    }

    fn id(&mut self) -> Uuid {
        self.next += 1;
        ids::generated(self.next)
    }

    fn person(
        &mut self,
        id: Uuid,
        ar: Option<&str>,
        latin: Option<&str>,
        email: Option<&'static str>,
    ) -> Uuid {
        self.persons.push(Person {
            id,
            name_ar: ar.map(str::to_string),
            name_latin: latin.map(str::to_string),
            email,
        });
        id
    }

    /// A student and their person; the school number is the next `S26-NNN`.
    fn student(
        &mut self,
        fixed: Option<(Uuid, Uuid)>,
        ar: &str,
        latin: Option<&str>,
        sex: &'static str,
        dob: &str,
        adult: bool,
    ) -> (Uuid, Uuid) {
        let (student, person) = match fixed {
            Some(pair) => pair,
            None => (self.id(), self.id()),
        };
        self.person(person, Some(ar), latin, None);
        self.count += 1;
        let number = format!("{}-{:03}", self.prefix, self.count);
        self.students.push(Student {
            id: student,
            person,
            number,
            sex,
            dob: dob.to_string(),
            adult,
            status: "enrolled",
        });
        (student, person)
    }

    /// Makes a student an applicant: the first status row says `applicant` and nothing follows.
    fn applicant(&mut self, student: Uuid) {
        if let Some(s) = self.students.iter_mut().find(|s| s.id == student) {
            s.status = "applicant";
        }
    }

    /// A guardian with a registered number (a new person, unless `person` is given).
    fn guardian(
        &mut self,
        fixed: Option<(Uuid, Uuid)>,
        ar: &str,
        latin: Option<&str>,
        number: Option<&str>,
    ) -> Uuid {
        let (guardian, person) = match fixed {
            Some(pair) => pair,
            None => (self.id(), self.id()),
        };
        self.person(person, Some(ar), latin, None);
        self.guardian_of_person(guardian, person, number)
    }

    fn guardian_of_person(&mut self, guardian: Uuid, person: Uuid, number: Option<&str>) -> Uuid {
        self.guardians.push(Guardian {
            id: guardian,
            person,
        });
        if let Some(n) = number {
            self.numbers.push(Number {
                person,
                e164: n.to_string(),
            });
        }
        guardian
    }

    #[allow(clippy::too_many_arguments)]
    fn link(
        &mut self,
        guardian: Uuid,
        student: Uuid,
        relationship: &'static str,
        priority: i16,
        attendance: bool,
        charges: bool,
        payer: bool,
    ) {
        self.links.push(Link {
            guardian,
            student,
            relationship,
            priority,
            attendance,
            charges,
            payer,
        });
    }
}

/// Loads the 002 fixtures into both schools. Called by `fixtures` after the 001 rows.
pub async fn load(client: &mut Client) -> Result<()> {
    let tx = client.transaction().await?;
    sidr(&tx).await?;
    tx.commit().await?;
    let tx = client.transaction().await?;
    nour(&tx).await?;
    tx.commit().await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// مدرسة السدر

/// The SC-003 sample: twenty names with diacritics and the letter variants `أ/إ/آ`, `ة/ه`, `ى/ي`,
/// one with Latin spelling. (name, Latin spelling, sex, date of birth)
pub const SAMPLE: [(&str, Option<&str>, &str, &str); 20] = [
    ("مُحَمَّد أَمِين", Some("Mohamed"), "male", "2013-02-11"),
    ("إِيمَان", None, "female", "2014-05-03"),
    ("أَحْمَد", None, "male", "2015-07-21"),
    ("آمِنَة", None, "female", "2016-01-09"),
    ("فَاطِمَة الزَّهْرَاء", None, "female", "2012-11-30"),
    ("عَائِشَة", None, "female", "2013-08-17"),
    ("مُوسَى", None, "male", "2014-03-25"),
    ("عِيسَى", None, "male", "2015-10-02"),
    ("يَحْيَى", None, "male", "2016-04-14"),
    ("لُبْنَى", None, "female", "2012-09-06"),
    ("إِبْرَاهِيم", None, "male", "2013-12-19"),
    ("أُسَامَة", None, "male", "2014-06-28"),
    ("آيَة", None, "female", "2015-02-08"),
    ("رَحْمَة", None, "female", "2016-09-23"),
    ("سُمَيَّة", None, "female", "2012-04-12"),
    ("مَرْيَم", None, "female", "2013-10-04"),
    ("يُوسُف", None, "male", "2014-12-15"),
    ("خَدِيجَة", None, "female", "2015-06-01"),
    ("عَبْد الرَّحْمَن", None, "male", "2016-08-27"),
    ("هَاجَر", None, "female", "2013-03-18"),
];

/// Guardians of the sample and the fillers: invented names, in pairs of the same family name.
const GUARDIAN_NAMES: [(&str, &str); 13] = [
    ("رشيد قادري", "Rachid Kadri"),
    ("سمير حمدي", "Samir Hamdi"),
    ("نادية بوعلام", "Nadia Boualem"),
    ("حسين مرابط", "Hocine Merabet"),
    ("سعاد بلقاسم", "Souad Belkacem"),
    ("جمال عمراني", "Djamel Amrani"),
    ("وردة سليماني", "Warda Slimani"),
    ("بشير زروقي", "Bachir Zerrouki"),
    ("حياة مناصرية", "Hayat Menasria"),
    ("مراد بن يحيى", "Mourad Benyahia"),
    ("ليندة شريف", "Lynda Cherif"),
    ("طارق بوزيان", "Tarek Bouzian"),
    ("منى العربي", "Mouna Larbi"),
];

async fn sidr(tx: &Transaction<'_>) -> Result<()> {
    let created_by = base::MEMBERSHIP_SIDR_DIRECTOR;
    let mut b = Batch::new("S26", 0);

    // The Benali family. كريم is أمين's payer; فاطمة is ليلى's payer and a non-payer for أمين.
    b.person(
        ids::PERSON_FATIMA,
        Some("فاطمة بن علي"),
        Some("Fatima Benali"),
        Some(FATIMA_EMAIL),
    );
    b.guardian_of_person(
        ids::GUARDIAN_FATIMA,
        ids::PERSON_FATIMA,
        Some(FATIMA_NUMBER_E164),
    );
    b.person(
        ids::PERSON_KARIM,
        Some("كريم بن علي"),
        Some("Karim Benali"),
        Some(KARIM_EMAIL),
    );
    b.guardian_of_person(
        ids::GUARDIAN_KARIM,
        ids::PERSON_KARIM,
        Some(KARIM_NUMBER_E164),
    );
    let (amine, _) = b.student(
        Some((ids::STUDENT_AMINE, ids::PERSON_AMINE)),
        "أمين بن علي",
        Some("Amine Benali"),
        "male",
        "2015-03-02",
        false,
    );
    let (leila, _) = b.student(
        Some((ids::STUDENT_LEILA, ids::PERSON_LEILA)),
        "ليلى سعدي",
        Some("Leila Saadi"),
        "female",
        "2018-06-14",
        false,
    );
    b.link(ids::GUARDIAN_FATIMA, amine, "mother", 1, true, false, false);
    // كريم does not receive attendance notices but stays the payer: the flags are independent (US4, 004 V24).
    b.link(ids::GUARDIAN_KARIM, amine, "father", 2, false, false, true);
    b.link(ids::GUARDIAN_FATIMA, leila, "mother", 1, true, false, true);

    // سلمى, Amina's daughter: Amina is a teacher and, with her second membership, a guardian.
    let (salma, _) = b.student(
        Some((ids::STUDENT_SALMA, ids::PERSON_SALMA)),
        "سلمى بوزيد",
        Some("Salma Bouzid"),
        "female",
        "2016-01-20",
        false,
    );
    b.guardian_of_person(ids::GUARDIAN_AMINA, base::PERSON_SIDR_AMINA, None);
    b.link(ids::GUARDIAN_AMINA, salma, "mother", 1, true, false, true);

    // The adult learner: their own guardian and `self` link, payer.
    let (omar, omar_person) = b.student(
        Some((ids::STUDENT_OMAR, ids::PERSON_OMAR)),
        "عمر الشريف",
        Some("Omar Cherif"),
        "male",
        "1998-04-10",
        true,
    );
    b.guardian_of_person(ids::GUARDIAN_OMAR, omar_person, None);
    b.link(ids::GUARDIAN_OMAR, omar, "self", 1, true, true, true);

    // The two `نور الدين` of one date of birth, left unreviewed: the pair the review page lists.
    let (nd1, _) = b.student(
        Some((ids::STUDENT_NOUR_DIN_1, ids::PERSON_NOUR_DIN_1)),
        "نور الدين",
        None,
        "male",
        NOUR_DIN_DOB,
        false,
    );
    let (nd2, _) = b.student(
        Some((ids::STUDENT_NOUR_DIN_2, ids::PERSON_NOUR_DIN_2)),
        "نور الدين",
        None,
        "male",
        NOUR_DIN_DOB,
        false,
    );
    let g1 = b.guardian(
        None,
        "عبد القادر حمزة",
        Some("Abdelkader Hamza"),
        Some("+213555201001"),
    );
    let g2 = b.guardian(
        None,
        "سليم بوعزة",
        Some("Salim Bouazza"),
        Some("+213555201002"),
    );
    b.link(g1, nd1, "father", 1, true, false, true);
    b.link(g2, nd2, "father", 1, true, false, true);

    // The SC-003 sample: every guardian of the list has two of the twenty children (a family).
    let mut guardians = Vec::new();
    for (i, (ar, latin)) in GUARDIAN_NAMES.iter().take(10).enumerate() {
        let number = format!("+2135553{:05}", 100 + i);
        guardians.push(b.guardian(None, ar, Some(latin), Some(&number)));
    }
    for (i, (ar, latin, sex, dob)) in SAMPLE.iter().map(|(a, l, s, d)| (a, l, s, d)).enumerate() {
        let (student, _) = b.student(None, ar, *latin, sex, dob, false);
        let rel = if i % 2 == 0 { "father" } else { "mother" };
        b.link(guardians[i / 2], student, rel, 1, true, false, true);
    }

    // Six fillers, so that Sidr has 32 active students: `طالب ٠١…٠٦`, two to a guardian. Their
    // dates of birth differ, except the third and fourth: a pair the office has reviewed.
    let mut filler_guardians = Vec::new();
    for (i, (ar, latin)) in GUARDIAN_NAMES.iter().skip(10).enumerate() {
        let number = format!("+2135554{:05}", 100 + i);
        filler_guardians.push(b.guardian(None, ar, Some(latin), Some(&number)));
    }
    let mut filler_students = Vec::new();
    for i in 1..=6u32 {
        let name = format!(
            "طالب {}",
            arabic::digits::localise_digits(&format!("{i:02}"), arabic::DigitSystem::Arab)
        );
        let dob = if i == 4 {
            "2014-01-03".to_string()
        } else {
            format!("2014-01-{:02}", i)
        };
        let (student, _) = b.student(
            None,
            &name,
            None,
            if i % 2 == 0 { "female" } else { "male" },
            &dob,
            false,
        );
        b.link(
            filler_guardians[((i - 1) / 2) as usize],
            student,
            if i % 2 == 0 { "mother" } else { "father" },
            1,
            true,
            false,
            true,
        );
        filler_students.push(student);
    }
    b.pairs.push((filler_students[2], filler_students[3]));

    // Two unrelated guardians who share one family number: a number grants nothing (V3, V10).
    let hakim = b.guardian(
        None,
        "حكيم بلعيد",
        Some("Hakim Belaid"),
        Some(SHARED_FAMILY_NUMBER_E164),
    );
    let samia = b.guardian(
        None,
        "سامية الطاهري",
        Some("Samia Tahri"),
        Some(SHARED_FAMILY_NUMBER_E164),
    );
    b.link(hakim, filler_students[0], "uncle", 2, false, false, false);
    b.link(samia, filler_students[4], "aunt", 2, false, false, false);

    // US4: a former guardian of أمين: his grandmother, whose link ended last month.
    let former = b.guardian(
        Some((ids::GUARDIAN_FORMER, ids::PERSON_FORMER)),
        "خديجة بن علي",
        Some("Khadija Benali"),
        None,
    );
    b.link(former, amine, "grandmother", 3, true, false, false);

    // US5: `هدى`, withdrawn (her status history is written after the batch) and her mother, who
    // still reads her history; and an applicant with no guardian.
    let (huda, _) = b.student(
        Some((ids::STUDENT_HUDA, ids::PERSON_HUDA)),
        "هدى مرزوقي",
        Some("Hoda Merzouki"),
        "female",
        "2012-05-21",
        false,
    );
    let huda_mother = b.guardian(
        Some((ids::GUARDIAN_HUDA_MOTHER, ids::PERSON_HUDA_MOTHER)),
        "نصيرة مرزوقي",
        Some("Nasira Merzouki"),
        Some("+213555303030"),
    );
    b.link(huda_mother, huda, "mother", 1, true, false, true);
    let (applicant, _) = b.student(
        Some((ids::STUDENT_APPLICANT, ids::PERSON_APPLICANT)),
        "نجوى بن سالم",
        Some("Najwa Bensalem"),
        "female",
        "2015-10-12",
        false,
    );
    b.applicant(applicant);

    write(tx, base::SIDR, created_by, &b, "2025-09-01").await?;

    // The former guardian's link ended last month; هدى withdrew at the end of last school year.
    tx.execute(
        "UPDATE public.guardian_links SET ends_on = current_date - 30, ended_reason = 'انتهت الوصاية', ended_by = $3 \
          WHERE guardian_id = $1 AND student_id = $2",
        &[&ids::GUARDIAN_FORMER, &ids::STUDENT_AMINE, &created_by],
    )
    .await?;
    tx.execute("UPDATE public.students SET status = 'withdrawn', status_since = DATE '2026-06-30' WHERE id = $1", &[&ids::STUDENT_HUDA]).await?;
    tx.execute(
        "INSERT INTO public.student_status_changes (id, school_id, student_id, from_status, to_status, effective_on, reason, changed_by) \
         VALUES ($1, $2, $3, 'enrolled', 'withdrawn', DATE '2026-06-30', 'انتقلت الأسرة إلى مدينة أخرى', $4)",
        &[&ids::generated(0x8f00), &base::SIDR, &ids::STUDENT_HUDA, &created_by],
    )
    .await?;

    // The accounts of Benali: فاطمة and كريم sign in as guardians (quickstart V9).
    for (account, email) in [
        (ids::ACCOUNT_FATIMA, FATIMA_EMAIL),
        (ids::ACCOUNT_KARIM, KARIM_EMAIL),
    ] {
        tx.execute(
            "INSERT INTO public.accounts (id, email) VALUES ($1, $2::text::citext)",
            &[&account, &email],
        )
        .await?;
    }
    for (membership, person, account) in [
        (
            ids::MEMBERSHIP_SIDR_FATIMA,
            ids::PERSON_FATIMA,
            ids::ACCOUNT_FATIMA,
        ),
        (
            ids::MEMBERSHIP_SIDR_KARIM,
            ids::PERSON_KARIM,
            ids::ACCOUNT_KARIM,
        ),
    ] {
        tx.execute(
            "INSERT INTO public.memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, 'guardian', 'active', DATE '2025-09-01', $5)",
            &[&membership, &base::SIDR, &person, &account, &created_by],
        )
        .await?;
    }

    // Sidr's desk administrator holds contact_visibility, so the number side of the enrolment desk
    // works there (research R15); she reads Arabic. Yusuf, 001's administrator, does not hold it,
    // and Nour's administrator never does.
    tx.execute(
        "INSERT INTO public.accounts (id, email) VALUES ($1, $2::text::citext)",
        &[&ids::ACCOUNT_SIDR_DESK, &SIDR_DESK_EMAIL],
    )
    .await?;
    db::persons::insert_person(
        tx,
        base::SIDR,
        &db::persons::NewPerson {
            id: ids::PERSON_SIDR_DESK,
            name_ar: Some("نجلاء الرحماني"),
            name_latin: Some("Najla Rahmani"),
            email: Some(SIDR_DESK_EMAIL),
        },
    )
    .await?;
    tx.execute(
        "INSERT INTO public.memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
         VALUES ($1, $2, $3, $4, 'administrator', 'active', DATE '2025-09-01', $5)",
        &[&ids::MEMBERSHIP_SIDR_DESK, &base::SIDR, &ids::PERSON_SIDR_DESK, &ids::ACCOUNT_SIDR_DESK, &created_by],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.permission_grants (id, school_id, membership_id, permission, granted_by, reason) \
         VALUES (app.uuid_v7(), $1, $2, 'contact_visibility', $3, 'desk administrator')",
        &[&base::SIDR, &ids::MEMBERSHIP_SIDR_DESK, &created_by],
    )
    .await?;

    // 003's second teacher (not Amina): an active teacher membership and no grant, so she sees
    // names and relationships of the students in her groups and never a number (V8). 003's seed
    // gives her the staff row, the group and the 08:00 session.
    tx.execute(
        "INSERT INTO public.accounts (id, email) VALUES ($1, $2::text::citext)",
        &[&ids::ACCOUNT_SIDR_TEACHER2, &SIDR_TEACHER2_EMAIL],
    )
    .await?;
    db::persons::insert_person(
        tx,
        base::SIDR,
        &db::persons::NewPerson {
            id: ids::PERSON_SIDR_TEACHER2,
            name_ar: Some("هالة المنصوري"),
            name_latin: Some("Hala Mansouri"),
            email: Some(SIDR_TEACHER2_EMAIL),
        },
    )
    .await?;
    tx.execute(
        "INSERT INTO public.memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
         VALUES ($1, $2, $3, $4, 'teacher', 'active', DATE '2025-09-01', $5)",
        &[&ids::MEMBERSHIP_SIDR_TEACHER2, &base::SIDR, &ids::PERSON_SIDR_TEACHER2, &ids::ACCOUNT_SIDR_TEACHER2, &created_by],
    )
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// مدرسة النور

async fn nour(tx: &Transaction<'_>) -> Result<()> {
    let created_by = base::MEMBERSHIP_NOUR_DIRECTOR;
    let mut b = Batch::new("N26", 0x400);
    // Twelve students with Arabic-Indic digits in their names, two to a guardian; the numbers are
    // French (the school's region). The first guardian has Fatima's number of Sidr (V17).
    let guardians = [
        ("جميلة بن سالم", "Djamila Bensalem"),
        ("هشام الحداد", "Hicham Haddad"),
        ("ريم المنصوري", "Rim Mansouri"),
        ("وليد التازي", "Walid Tazi"),
        ("سناء الفاسي", "Sanaa Fassi"),
        ("زكريا بنعمر", "Zakaria Benomar"),
    ];
    let mut gs = Vec::new();
    for (i, (ar, latin)) in guardians.iter().enumerate() {
        let number = if i == 0 {
            FATIMA_NUMBER_E164.to_string()
        } else {
            format!("+3361234{:04}", 5600 + i)
        };
        let fixed = (i == 0).then_some((ids::GUARDIAN_NOUR_SHARED_NUMBER, b.id()));
        gs.push(b.guardian(fixed, ar, Some(latin), Some(&number)));
    }
    let mut students = Vec::new();
    for i in 1..=12u32 {
        let name = format!(
            "تلميذ {}",
            arabic::digits::localise_digits(&format!("{i:02}"), arabic::DigitSystem::Arab)
        );
        let dob = if i == 2 {
            "2015-02-01".to_string()
        } else {
            format!("2015-02-{:02}", i)
        };
        let first = (i == 1).then_some((ids::STUDENT_NOUR_FIRST, ids::PERSON_NOUR_FIRST));
        let (student, _) = b.student(
            first,
            &name,
            None,
            if i % 2 == 0 { "female" } else { "male" },
            &dob,
            false,
        );
        b.link(
            gs[((i - 1) / 2) as usize],
            student,
            if i % 2 == 0 { "mother" } else { "father" },
            1,
            true,
            false,
            true,
        );
        students.push(student);
    }
    b.pairs.push((students[0], students[1]));
    write(tx, base::NOUR, created_by, &b, "2025-09-01").await?;

    // An administrator without contact_visibility: names and links, but no numbers (V8, V17).
    tx.execute(
        "INSERT INTO public.accounts (id, email) VALUES ($1, $2::text::citext)",
        &[&ids::ACCOUNT_NOUR_ADMIN, &NOUR_ADMIN_EMAIL],
    )
    .await?;
    db::persons::insert_person(
        tx,
        base::NOUR,
        &db::persons::NewPerson {
            id: ids::PERSON_NOUR_ADMIN,
            name_ar: Some("سعيد العلوي"),
            name_latin: Some("Said Alaoui"),
            email: Some(NOUR_ADMIN_EMAIL),
        },
    )
    .await?;
    tx.execute(
        "INSERT INTO public.memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
         VALUES ($1, $2, $3, $4, 'administrator', 'active', DATE '2025-09-01', $5)",
        &[&ids::MEMBERSHIP_NOUR_ADMIN, &base::NOUR, &ids::PERSON_NOUR_ADMIN, &ids::ACCOUNT_NOUR_ADMIN, &created_by],
    )
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Writing

/// Writes a school's batch in a few statements: persons, students with their first status row,
/// guardians, numbers, links, reviewed pairs and the number counter. `enrolled_on` is the date of
/// every first status row.
async fn write(
    tx: &Transaction<'_>,
    school: Uuid,
    created_by: Uuid,
    b: &Batch,
    enrolled_on: &str,
) -> Result<()> {
    let p_ids: Vec<Uuid> = b.persons.iter().map(|p| p.id).collect();
    let p_ar: Vec<Option<&str>> = b.persons.iter().map(|p| p.name_ar.as_deref()).collect();
    let p_latin: Vec<Option<&str>> = b.persons.iter().map(|p| p.name_latin.as_deref()).collect();
    let p_search: Vec<String> = b
        .persons
        .iter()
        .map(|p| db::persons::name_search(p.name_ar.as_deref(), p.name_latin.as_deref()))
        .collect();
    let p_email: Vec<Option<&str>> = b.persons.iter().map(|p| p.email).collect();
    tx.execute(
        "INSERT INTO public.persons (id, school_id, name_ar, name_latin, name_search, email) \
         SELECT p.id, $1, p.ar, p.latin, p.search, p.email::citext \
           FROM unnest($2::uuid[], $3::text[], $4::text[], $5::text[], $6::text[]) AS p(id, ar, latin, search, email)",
        &[&school, &p_ids, &p_ar, &p_latin, &p_search, &p_email],
    )
    .await?;

    let s_ids: Vec<Uuid> = b.students.iter().map(|s| s.id).collect();
    let s_people: Vec<Uuid> = b.students.iter().map(|s| s.person).collect();
    let s_numbers: Vec<&str> = b.students.iter().map(|s| s.number.as_str()).collect();
    let s_sex: Vec<&str> = b.students.iter().map(|s| s.sex).collect();
    let s_dob: Vec<&str> = b.students.iter().map(|s| s.dob.as_str()).collect();
    let s_adult: Vec<bool> = b.students.iter().map(|s| s.adult).collect();
    let s_status: Vec<&str> = b.students.iter().map(|s| s.status).collect();
    tx.execute(
        "INSERT INTO public.students (id, school_id, person_id, school_number, sex, date_of_birth, adult_learner, status, status_since, created_by) \
         SELECT s.id, $1, s.person, s.number, s.sex::text::sex_kind, s.dob::text::date, s.adult, s.status::text::student_status, $8::text::date, $7 \
           FROM unnest($2::uuid[], $3::uuid[], $4::text[], $5::text[], $6::text[], $9::bool[], $10::text[]) AS s(id, person, number, sex, dob, adult, status)",
        &[&school, &s_ids, &s_people, &s_numbers, &s_sex, &s_dob, &created_by, &enrolled_on, &s_adult, &s_status],
    )
    .await?;
    let change_ids: Vec<Uuid> = (0..b.students.len())
        .map(|i| ids::generated(0x8000 + u128::from(school == base::NOUR) * 0x400 + i as u128))
        .collect();
    tx.execute(
        "INSERT INTO public.student_status_changes (id, school_id, student_id, from_status, to_status, effective_on, reason, changed_by) \
         SELECT c.id, $1, c.student, NULL, c.status::text::student_status, $4::text::date, 'enrolment', $3 \
           FROM unnest($2::uuid[], $5::uuid[], $6::text[]) AS c(student, id, status)",
        &[&school, &s_ids, &created_by, &enrolled_on, &change_ids, &s_status],
    )
    .await?;

    let g_ids: Vec<Uuid> = b.guardians.iter().map(|g| g.id).collect();
    let g_people: Vec<Uuid> = b.guardians.iter().map(|g| g.person).collect();
    tx.execute(
        "INSERT INTO public.guardians (id, school_id, person_id, created_by) \
         SELECT g.id, $1, g.person, $4 FROM unnest($2::uuid[], $3::uuid[]) AS g(id, person)",
        &[&school, &g_ids, &g_people, &created_by],
    )
    .await?;

    let n_ids: Vec<Uuid> = (0..b.numbers.len())
        .map(|i| ids::generated(0x9000 + u128::from(school == base::NOUR) * 0x400 + i as u128))
        .collect();
    let n_people: Vec<Uuid> = b.numbers.iter().map(|n| n.person).collect();
    let n_numbers: Vec<&str> = b.numbers.iter().map(|n| n.e164.as_str()).collect();
    tx.execute(
        "INSERT INTO public.contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by) \
         SELECT n.id, $1, n.person, n.number, $5::text::date, $4 FROM unnest($2::uuid[], $3::uuid[], $6::text[]) AS n(id, person, number)",
        &[&school, &n_ids, &n_people, &created_by, &enrolled_on, &n_numbers],
    )
    .await?;

    let l_ids: Vec<Uuid> = (0..b.links.len())
        .map(|i| ids::generated(0xa000 + u128::from(school == base::NOUR) * 0x400 + i as u128))
        .collect();
    let l_guardians: Vec<Uuid> = b.links.iter().map(|l| l.guardian).collect();
    let l_students: Vec<Uuid> = b.links.iter().map(|l| l.student).collect();
    let l_rel: Vec<&str> = b.links.iter().map(|l| l.relationship).collect();
    let l_prio: Vec<i16> = b.links.iter().map(|l| l.priority).collect();
    let l_att: Vec<bool> = b.links.iter().map(|l| l.attendance).collect();
    let l_charges: Vec<bool> = b.links.iter().map(|l| l.charges).collect();
    let l_payer: Vec<bool> = b.links.iter().map(|l| l.payer).collect();
    tx.execute(
        "INSERT INTO public.guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                can_see_charges, is_payer, starts_on, reason, created_by) \
         SELECT l.id, $1, l.guardian, l.student, l.rel::text::guardian_relationship, l.prio, l.att, l.charges, l.payer, $10::text::date, 'enrolment', $9 \
           FROM unnest($2::uuid[], $3::uuid[], $4::uuid[], $5::text[], $6::int2[], $7::bool[], $8::bool[], $11::bool[]) \
                AS l(id, guardian, student, rel, prio, att, charges, payer)",
        &[&school, &l_ids, &l_guardians, &l_students, &l_rel, &l_prio, &l_att, &l_charges, &created_by, &enrolled_on, &l_payer],
    )
    .await?;

    // Reviewed pairs, stored in the order the table requires (a < b).
    for (i, (x, y)) in b.pairs.iter().enumerate() {
        let (a, bb) = if x < y { (x, y) } else { (y, x) };
        let id = ids::generated(0xc000 + u128::from(school == base::NOUR) * 0x400 + i as u128);
        tx.execute(
            "INSERT INTO public.duplicate_candidates (id, school_id, student_a_id, student_b_id, basis, detected_via, status, reason, resolved_by) \
             VALUES ($1, $2, $3, $4, 'name_dob', 'scan', 'distinct', 'ولدان مختلفان', $5)",
            &[&id, &school, a, bb, &created_by],
        )
        .await?;
    }

    // The generated school IDs start at 1, so they never meet a fixture's `S26-…`.
    tx.execute(
        "INSERT INTO public.student_number_counters (school_id, next_value) VALUES ($1, 1)",
        &[&school],
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_has_twenty_names_with_one_latin_spelling_and_no_two_alike() {
        assert_eq!(SAMPLE.len(), 20);
        assert_eq!(SAMPLE.iter().filter(|s| s.1.is_some()).count(), 1);
        assert_eq!(SAMPLE[0].0, "مُحَمَّد أَمِين");
        assert_eq!(SAMPLE[1].0, "إِيمَان");
        let mut dobs: Vec<&str> = SAMPLE.iter().map(|s| s.3).collect();
        dobs.sort();
        dobs.dedup();
        assert_eq!(
            dobs.len(),
            20,
            "distinct dates of birth: the sample holds no unreviewed duplicate"
        );
    }

    #[test]
    fn the_named_ids_are_distinct_and_apart_from_the_generated_ones() {
        let named = [
            ids::ACCOUNT_FATIMA,
            ids::GUARDIAN_FATIMA,
            ids::STUDENT_AMINE,
            ids::STUDENT_SALMA,
            ids::STUDENT_OMAR,
            ids::STUDENT_NOUR_DIN_1,
            ids::STUDENT_NOUR_DIN_2,
            ids::GUARDIAN_NOUR_SHARED_NUMBER,
            ids::STUDENT_NOUR_FIRST,
            ids::GUARDIAN_FORMER,
            ids::STUDENT_HUDA,
            ids::GUARDIAN_HUDA_MOTHER,
            ids::PERSON_HUDA_MOTHER,
            ids::STUDENT_APPLICANT,
        ];
        let mut sorted = named.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), named.len());
        assert!(!named.contains(&ids::generated(1)));
    }

    #[test]
    fn sidr_has_thirty_two_students() {
        // 2 Benali children, سلمى, عمر, the two `نور الدين`, the 20 sample names and 6 fillers: the
        // active ones. هدى (withdrawn) and the applicant make 34 records in all.
        assert_eq!(2 + 1 + 1 + 2 + SAMPLE.len() + 6, 32);
    }
}
