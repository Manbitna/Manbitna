/* 062 · Site Vitrine (manbitna.com) : Round 4 Controller
   Product screenshots from the supplied mockup,
   precision iPhone & Android hardware silhouettes, and plain humble copy in AR, FR, and EN. */

(function () {
  "use strict";

  const MARK_SVG = `<svg viewBox="7 13 50 45" aria-hidden="true" focusable="false">
    <path fill="currentColor" d="M7 13c9 0 17.2 4 23.5 10.1v5.1C25.1 31.7 21 36.3 21 42v8.1C16.9 47.4 12.2 46 7 46V13Zm50 0c-9 0-17.2 4-23.5 10.1v5.1C38.9 31.7 43 36.3 43 42v8.1C47.1 47.4 51.8 46 57 46V13Z"/>
    <path fill="currentColor" d="M7 50c5.2 0 9.9 1.5 14 4.4V58c-4.1-2.9-8.8-4.4-14-4.4V50Zm50 0c-5.2 0-9.9 1.5-14 4.4V58c4.1-2.9 8.8-4.4 14-4.4V50Z"/>
  </svg>`;

  const ICONS = {
    sun: `<svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" aria-hidden="true"><circle cx="10" cy="10" r="3.6"/><path d="M10 2.2v2M10 15.8v2M2.2 10h2M15.8 10h2M4.5 4.5l1.4 1.4M14.1 14.1l1.4 1.4M15.5 4.5l-1.4 1.4M5.9 14.1l-1.4 1.4"/></svg>`,
    moon: `<svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15.5 12.8A6.5 6.5 0 0 1 7.2 4.5a6.5 6.5 0 1 0 8.3 8.3Z"/></svg>`,
    iosStatus: `<svg viewBox="0 0 66 12" fill="currentColor" aria-hidden="true">
      <rect x="0" y="7" width="3" height="4" rx="0.8"/><rect x="4.5" y="5.2" width="3" height="5.8" rx="0.8"/>
      <rect x="9" y="3.2" width="3" height="7.8" rx="0.8"/><rect x="13.5" y="1" width="3" height="10" rx="0.8"/>
      <path d="M23 4.2a8.5 8.5 0 0 1 11 0l-1.2 1.3a6.7 6.7 0 0 0-8.6 0L23 4.2zm2.3 2.5a5 5 0 0 1 6.4 0l-1.2 1.3a3.2 3.2 0 0 0-4 0l-1.2-1.3zm2.3 2.5a1.6 1.6 0 0 1 1.8 0l-.9 1.1-.9-1.1z"/>
      <rect x="40" y="1.5" width="22" height="9" rx="2.6" fill="none" stroke="currentColor" stroke-width="1.2" opacity="0.55"/>
      <rect x="41.8" y="3.2" width="17" height="5.6" rx="1.3"/>
      <path d="M63.5 4.2v3.6a1.8 1.8 0 0 0 0-3.6z" opacity="0.55"/>
    </svg>`,
    androidStatus: `<svg viewBox="0 0 48 12" fill="currentColor" aria-hidden="true">
      <path d="M2 3.6a9.5 9.5 0 0 1 13 0L8.5 11 2 3.6z"/>
      <path d="M19 11L29 1.5V11H19z"/>
      <rect x="35" y="2" width="8" height="9" rx="1.4"/><rect x="37.5" y="0.6" width="3" height="1.6" rx="0.5"/>
    </svg>`
  };

  const PALETTES = [
    { id: "sidr", slug: "nour", main: "#0F5A50", second: "#C4913A", name: { ar: "السدر", fr: "Sidr", en: "Sidr" } },
    { id: "nour", slug: "manar", main: "#2F3E9E", second: "#E8765C", name: { ar: "النور", fr: "Nour", en: "Nour" } },
    { id: "zaytoun", slug: "zaytoun", main: "#4D5B23", second: "#E3A82B", name: { ar: "الزيتون", fr: "Zaytoun", en: "Zaytoun" } },
    { id: "rumman", slug: "rumman", main: "#8A1F3D", second: "#E7A977", name: { ar: "الرمّان", fr: "Rumman", en: "Rumman" } },
    { id: "bahr", slug: "bahr", main: "#0E6474", second: "#E6C27A", name: { ar: "البحر", fr: "Bahr", en: "Bahr" } },
    { id: "layl", slug: "layl", main: "#1E2A44", second: "#6BA6D9", name: { ar: "الليل", fr: "Layl", en: "Layl" } },
    { id: "teen", slug: "teen", main: "#8C3B23", second: "#A8C47A", name: { ar: "الطين", fr: "Teen", en: "Teen" } },
    { id: "khuzama", slug: "khuzama", main: "#4B2F7A", second: "#C9A0DC", name: { ar: "الخزامى", fr: "Khuzama", en: "Khuzama" } }
  ];

  const COPY = {
    ar: {
      dir: "rtl",
      brand: "مَنبِتنا",
      skip: "تجاوز إلى المحتوى الرئيسي",
      themeLabel: "تبديل المظهر النهاري والليلي",
      nav: {
        day: "يوم المدرسة",
        progress: "الحفظ والتقدّم",
        comms: "التواصل",
        mobile: "تطبيق الهاتف",
        identity: "ألوان المدرسة",
        faq: "الأسئلة"
      },
      ctaDemo: "جرّب المدرسة التجريبية",
      ctaContact: "اطلب فتح مدرسة مجاناً",
      heroH1: "برنامج مجاني لتسيير المدرسة الإسلامية بالعربية.",
      heroLead: "يجمع العمل اليومي للمدرسة في مكان واحد: تسجيل الحضور والاستخلاف، متابعة حفظ القرآن والمراجعة، الرسائل مع الأولياء، وحسابات الأقساط وأجور المعلمين. مشروع خيري مجاني بلا اشتراك.",
      heroNote: "لكل مدرسة عنوانها الخاص مثل <code><bdi>nour.manbitna.com</bdi></code> على الحاسوب وتطبيقي أندرويد وآيفون.",

      dayTabs: [
        { id: "home", label: "الرئيسية · المديرة", img: "desk-director-home", url: "https://nour.manbitna.com/director/", cap: "تفتح المديرة يومها على ما ينتظر قراراً: الغيابات، طلبات حضور الأولياء، والملاحظات." },
        { id: "today", label: "حصص اليوم والاستخلاف", img: "desk-director-today", url: "https://nour.manbitna.com/director/office/today", cap: "حصص اليوم، السجلات المتأخرة، التلاميذ الغائبون، والاستخلاف في صفحة واحدة." },
        { id: "register", label: "سجل الحضور في القسم", img: "desk-teacher-register", url: "https://nour.manbitna.com/teacher/sessions/register", cap: "تسجّل المعلّمة الحضور أو تمسح بطاقات التلاميذ أو تؤشّر «الباقون حاضرون» بنقرة." },
        { id: "finance", label: "متابعة الرسوم والأقساط", img: "desk-finance-tuition", url: "https://nour.manbitna.com/finance/tuition", cap: "متابعة الأقساط والمدفوعات والإيصالات في دفتر مستقل تماماً عن أجور المعلمين." }
      ],

      progress: {
        kicker: "1 · الحفظ والمراجعة",
        h2: "متابعة حفظ القرآن والمراجعة بين المعلّم والوليّ",
        lead: "يسجّل المعلّم التسميع والتكرار في القسم، فيطّلع الوليّ على تقدم ابنه وملاحظة المراجعة في البيت من حاسوبه أو هاتفه، من غير ترتيب بين التلاميذ.",
        tabs: [
          { id: "mem", label: "خريطة الحفظ (30 جزءاً)", img: "desk-guardian-mem-map", url: "https://nour.manbitna.com/guardian/progress/memorization", cap: "يرى الوليّ ما أتمّه ابنه وما هو قيد الحفظ أو المراجعة عبر الأجزاء الثلاثين." },
          { id: "sum", label: "حصيلة الشهر وملاحظة البيت", img: "desk-guardian-summary", url: "https://nour.manbitna.com/guardian/progress", cap: "تظهر علامة الحفظ والتكرار والغياب والأهداف ونشاط المراجعة المقترح في البيت." },
          { id: "rep", label: "خريطة التكرار", img: "desk-guardian-rep-map", url: "https://nour.manbitna.com/guardian/progress/repetition", cap: "خريطة مستقلة لمتابعة تثبيت المحفوظ وتكراره." },
          { id: "rec", label: "ورقة التسميع عند المعلّمة", img: "desk-teacher-recitation", url: "https://nour.manbitna.com/teacher/groups/recitation", cap: "تنتقل المعلّمة في تسميع الفوج من تلميذ إلى الذي يليه في شاشة واحدة." }
        ],
        phoneLabel: "على آيفون · خريطة الحفظ في يد وليّ الأمر"
      },

      comms: {
        kicker: "2 · الرسائل والأولياء",
        h2: "التواصل مع الأولياء وبين فريق المدرسة",
        lead: "تجتمع المحادثات الخاصة ومجموعات العمل والإعلانات وطلبات حضور الوليّ في مكان واحد، وتبقى أرقام هواتف الأسر عند الإدارة وحدها ولا تظهر للأولياء الآخرين.",
        tabs: [
          { id: "group", label: "المجموعات والتصويت", img: "desk-comms-group", url: "https://nour.manbitna.com/director/conversations", cap: "مجموعات الأقسام وفريق المدرسة مع إمكانية طرح تصويت وتنظيم الإشراف." },
          { id: "dm", label: "الرسائل الخاصة", img: "desk-comms-dm", url: "https://nour.manbitna.com/director/conversations/direct", cap: "مراسلة مباشرة بين الإدارة أو المعلّم ووليّ الأمر دون الحاجة لكشف رقم الهاتف." },
          { id: "disc", label: "النقاش حول إعلان رسمي", img: "desk-comms-disc", url: "https://nour.manbitna.com/director/conversations/discussion", cap: "الأسئلة العامة حول رحلة أو نشاط تُجاب مرة واحدة ليراها المعنيون، ويبقى الاستفسار الخاص خاصاً." },
          { id: "pres", label: "طلب حضور الوليّ للاستلام", img: "desk-comms-presence", url: "https://nour.manbitna.com/director/presence", cap: "عند إلغاء حصة أو طارئ، تتابع الإدارة ردود الأولياء ومن حضر لاستلام ابنه." }
        ]
      },

      mobile: {
        kicker: "3 · على الهاتف",
        h2: "تطبيق الهاتف لكل دور في المدرسة",
        lead: "يعمل التطبيق على آيفون وأندرويد للمديرة والإدارة والمعلّم ومسؤولة المالية ووليّ الأمر. اختر دوراً لترى شاشته الحقيقية على الهاتفين:",
        roles: [
          {
            id: "director", label: "مديرة المدرسة",
            iosImg: "mob-director-home", iosTone: "school", iosCap: "آيفون · رئيسية المديرة ومتابعة اليوم",
            andImg: "mob-director-search", andTone: "school", andCap: "أندرويد · بحث سريع وإجراء فوري من أسفل الشاشة"
          },
          {
            id: "guardian", label: "وليّ الأمر",
            iosImg: "mob-guardian-home", iosTone: "school", iosCap: "آيفون · التنقّل بين الأبناء وحضور الأسبوع وطلبات الاستلام",
            andImg: "mob-guardian-mem-map", andTone: "surface", andCap: "أندرويد · خريطة حفظ القرآن (30 جزءاً) للابن"
          },
          {
            id: "teacher", label: "المعلّمة",
            iosImg: "mob-teacher-register", iosTone: "school", iosCap: "آيفون · تسجيل الحضور بيد واحدة (يعمل حتى بلا إنترنت)",
            andImg: "mob-teacher-recitation", andTone: "sand", andCap: "أندرويد · تسميع الفوج وتسجيل العلامة والتكرار"
          },
          {
            id: "admin", label: "مسؤول الإدارة",
            iosImg: "mob-admin-scan", iosTone: "sand", iosCap: "آيفون · مسح بطاقات التلاميذ عند البوابة أو في القسم",
            andImg: "mob-admin-students", andTone: "sand", andCap: "أندرويد · ملفات الطلاب وأولياء الأمور والاتصال"
          },
          {
            id: "finance", label: "مسؤولة المالية",
            iosImg: "mob-finance-home", iosTone: "school", iosCap: "آيفون · ملخص التحصيل وآخر الدفعات المسجّلة",
            andImg: "mob-finance-tuition", andTone: "sand", andCap: "أندرويد · متابعة الأقساط وتسجيل دفعة جديدة"
          }
        ]
      },

      identity: {
        kicker: "4 · عنوان المدرسة وألوانها",
        h2: "اسم مدرستك وألوانها وتقويمها",
        lead: "تختار كل مدرسة لونها المعتمد وتقويمها وعملتها، وتعمل على عنوانها المستقل. انقر لتجربة الألوان الثمانية على شاشة المدرسة الحقيقية:"
      },

      principles: {
        kicker: "5 · قواعد العمل",
        h2: "أربعة أمور واضحة منذ البداية",
        lead: "مبادئ ثابتة في طريقة عمل منبتنا مع كل مدرسة.",
        items: [
          { num: "01", h3: "مجاني بالكامل", p: "مشروع خيري لا يطلب اشتراكاً شهرياً ولا رسوم انضمام، ولا توجد فيه مزايا مقفلة." },
          { num: "02", h3: "بيانات كل مدرسة منفصلة عن غيرها", p: "لا ترى أي مدرسة بيانات مدرسة أخرى. وإن احتاجت المدرسة إلى دعم تقني، يظهر إشعار لمديرها ويمكنه إنهاء الدخول متى شاء." },
          { num: "03", h3: "لا يُمسح السجلّ السابق", p: "كشوف الحضور المرسلة والإيصالات لا تُعدّل في مكانها؛ وعند الخطأ يُضاف تصحيح جديد يوضّح من عدّله ومتى ولماذا." },
          { num: "04", h3: "يعمل حتى مع ضعف الإنترنت", p: "يفتح بسرعة على الهواتف العادية، ويمكن للمعلّم تسجيل الحضور في القسم دون اتصال بالإنترنت ثم إرساله لاحقاً." }
        ]
      },

      faq: {
        h2: "أسئلة شائعة",
        lead: "إجابات مختصرة قبل تجربة البرنامج أو مراسلتنا.",
        items: [
          { q: "لماذا البرنامج مجاني؟ وهل سيصبح مدفوعاً لاحقاً؟", a: "منبتنا عمل خيري لخدمة المدارس الإسلامية المستقلة، وتكاليف تشغيله بسيطة يتكفّل بها القائمون على المشروع. لا يوجد اشتراك اليوم ولا لاحقاً." },
          { q: "هل تطبيق الهاتف للأولياء فقط أم للعاملين في المدرسة أيضاً؟", a: "التطبيق متاح على آيفون وأندرويد لجميع الأدوار: المدير، الإدارة، المعلّم، مسؤول المالية، وليّ الأمر، والطالب. كل شخص يرى فيه ما يخصّ عمله." },
          { q: "قوائم التلاميذ عندنا في ملف إكسل، ولدينا معلمون يفضّلون الورق. كيف نبدأ؟", a: "تستورد الإدارة قائمة التلاميذ والأولياء من ملف إكسل مع تنبيه الأسماء المكرّرة، وتطبع للمعلمين الذين لا يستعملون الهاتف أوراقاً أسبوعية تُقرأ بالكاميرا وتُسجّل بأسمائهم." },
          { q: "أين يسجّل المعلمون والأولياء دخولهم؟", a: "لا يوجد تسجيل دخول على الصفحة الرئيسية manbitna.com. تحصل كل مدرسة على عنوانها الخاص (مثل nour.manbitna.com) ويدخل أعضاؤها برمز يصل إلى البريد الإلكتروني، أو عبر تطبيق الهاتف." }
        ]
      },

      closing: {
        h2: "جرّب البرنامج بنفسك",
        sub: "تحتوي المدرسة التجريبية على هذه البيانات التخيلية نفسها، لتتصفّحها كمدير أو معلّم أو وليّ أمر دون إنشاء حساب."
      },
      footer: {
        memberNote: "لديك حساب في مدرسة تستعمل منبتنا؟ افتح رابط مدرستك مباشرة (مثل nour.manbitna.com) أو افتح التطبيق على هاتفك.",
        tagline: "مَنبِتنا · «وَأَنبَتَهَا نَبَاتًا حَسَنًا»",
        demoLink: "المدرسة التجريبية",
        privacyLink: "سياسة الخصوصية"
      }
    },

    fr: {
      dir: "ltr",
      brand: "Manbitna",
      skip: "Aller au contenu principal",
      themeLabel: "Changer le thème clair ou sombre",
      nav: {
        day: "Au quotidien",
        progress: "Suivi du Coran",
        comms: "Messages",
        mobile: "Sur téléphone",
        identity: "Votre école",
        faq: "Questions"
      },
      ctaDemo: "Essayer l’école démo",
      ctaContact: "Demander l’ouverture gratuite",
      heroH1: "Un logiciel gratuit pour gérer votre école islamique, en arabe.",
      heroLead: "Réunit le travail quotidien de l’école au même endroit : présences et remplacements, suivi du Coran et des révisions, échanges avec les parents, frais de scolarité et paie des enseignants. Projet caritatif gratuit, sans abonnement.",
      heroNote: "Chaque école a sa propre adresse comme <code><bdi>nour.manbitna.com</bdi></code> sur ordinateur, Android et iPhone.",

      dayTabs: [
        { id: "home", label: "Accueil · Direction", img: "desk-director-home", url: "https://nour.manbitna.com/director/", cap: "La directrice ouvre sa journée sur ce qui attend une action : absences, demandes de sortie et notes." },
        { id: "today", label: "Séances du jour", img: "desk-director-today", url: "https://nour.manbitna.com/director/office/today", cap: "Séances du jour, appels en retard, élèves absents et remplacements sur un seul écran." },
        { id: "register", label: "Appel en classe", img: "desk-teacher-register", url: "https://nour.manbitna.com/teacher/sessions/register", cap: "L’enseignante pointe les élèves, lit leurs cartes ou marque le reste présent en un clic." },
        { id: "finance", label: "Frais de scolarité", img: "desk-finance-tuition", url: "https://nour.manbitna.com/finance/tuition", cap: "Suivi des règlements et des reçus dans un livre séparé de la paie des enseignants." }
      ],

      progress: {
        kicker: "1 · Mémorisation et révision",
        h2: "Suivi du Coran entre l’enseignant et les parents",
        lead: "L’enseignant note la récitation et les répétitions en classe ; les parents consultent aussitôt l’avancement de leur enfant et le conseil de révision à la maison, sans classement entre élèves.",
        tabs: [
          { id: "mem", label: "Carte des 30 Juz", img: "desk-guardian-mem-map", url: "https://nour.manbitna.com/guardian/progress/memorization", cap: "Visualisation claire des pages acquises, en cours ou à réviser sur les trente Juz." },
          { id: "sum", label: "Bilan du mois", img: "desk-guardian-summary", url: "https://nour.manbitna.com/guardian/progress", cap: "Note de mémorisation, répétitions, absences, objectifs et activité proposée à la maison." },
          { id: "rep", label: "Carte des répétitions", img: "desk-guardian-rep-map", url: "https://nour.manbitna.com/guardian/progress/repetition", cap: "Carte dédiée au suivi de la consolidation et des répétitions." },
          { id: "rec", label: "Feuille de l’enseignante", img: "desk-teacher-recitation", url: "https://nour.manbitna.com/teacher/groups/recitation", cap: "Saisie fluide élève après élève pendant la séance de récitation." }
        ],
        phoneLabel: "Sur iPhone · La carte des 30 Juz côté parent"
      },

      comms: {
        kicker: "2 · Messages et parents",
        h2: "Messages avec les parents et au sein de l’école",
        lead: "Discussions de groupe, messages privés, annonces officielles et demandes de venue au portail sont réunis au même endroit, sans jamais exposer les numéros de téléphone des familles.",
        tabs: [
          { id: "group", label: "Groupes et sondages", img: "desk-comms-group", url: "https://nour.manbitna.com/director/conversations", cap: "Groupes de classe et d’équipe avec sondages simples et modération." },
          { id: "dm", label: "Messages privés", img: "desk-comms-dm", url: "https://nour.manbitna.com/director/conversations/direct", cap: "Échange direct entre un membre de l’école et un collègue ou un parent." },
          { id: "disc", label: "Questions sous une annonce", img: "desk-comms-disc", url: "https://nour.manbitna.com/director/conversations/discussion", cap: "Les questions pratiques sur une sortie reçoivent une réponse visible par tous les parents concernés." },
          { id: "pres", label: "Demande de venue au portail", img: "desk-comms-presence", url: "https://nour.manbitna.com/director/presence", cap: "Suivi en direct des réponses des parents lorsqu’un cours est annulé ou en cas d’urgence." }
        ]
      },

      mobile: {
        kicker: "3 · Sur téléphone",
        h2: "Une application mobile pour chaque rôle dans l’école",
        lead: "Disponible sur iPhone et Android pour la direction, le bureau, les enseignants, les finances et les parents. Choisissez un rôle pour voir ses vrais écrans :",
        roles: [
          {
            id: "director", label: "Directrice",
            iosImg: "mob-director-home", iosTone: "school", iosCap: "iPhone · Accueil direction et décisions du matin",
            andImg: "mob-director-search", andTone: "school", andCap: "Android · Recherche rapide et action immédiate à une main"
          },
          {
            id: "guardian", label: "Parent d’élève",
            iosImg: "mob-guardian-home", iosTone: "school", iosCap: "iPhone · Choix de l’enfant, présences de la semaine et alertes",
            andImg: "mob-guardian-mem-map", andTone: "surface", andCap: "Android · Carte de mémorisation des 30 Juz"
          },
          {
            id: "teacher", label: "Enseignante",
            iosImg: "mob-teacher-register", iosTone: "school", iosCap: "iPhone · Appel en classe à une main (même sans internet)",
            andImg: "mob-teacher-recitation", andTone: "sand", andCap: "Android · Feuille de récitation du groupe"
          },
          {
            id: "admin", label: "Administration",
            iosImg: "mob-admin-scan", iosTone: "sand", iosCap: "iPhone · Lecture des cartes d’élèves à l’entrée",
            andImg: "mob-admin-students", andTone: "sand", andCap: "Android · Annuaire des élèves et coordonnées parents"
          },
          {
            id: "finance", label: "Finances",
            iosImg: "mob-finance-home", iosTone: "school", iosCap: "iPhone · Résumé des encaissements récents",
            andImg: "mob-finance-tuition", andTone: "sand", andCap: "Android · Suivi des échéances et saisie d’un règlement"
          }
        ]
      },

      identity: {
        kicker: "4 · Votre école",
        h2: "Le nom, les couleurs et l’adresse de votre école",
        lead: "Chaque établissement choisit sa palette, son calendrier et sa devise sur sa propre adresse. Cliquez sur les huit palettes pour voir l’écran réel s’adapter :"
      },

      principles: {
        kicker: "5 · Règles de fonctionnement",
        h2: "Quatre engagements simples",
        lead: "Ce sur quoi repose Manbitna pour chaque école accueillie.",
        items: [
          { num: "01", h3: "Gratuit, sans formule payante", p: "C’est un projet caritatif : aucune école ne paie d’abonnement ni de frais d’inscription." },
          { num: "02", h3: "Les données de chaque école restent séparées", p: "Une école ne voit jamais les dossiers d’une autre. Si une aide technique est ouverte, le directeur en est informé et peut la fermer aussitôt." },
          { num: "03", h3: "Les écritures passées ne sont pas effacées", p: "Les appels envoyés et les reçus restent intacts. En cas d’erreur, une correction datée est ajoutée avec son motif." },
          { num: "04", h3: "Utilisable même avec une connexion faible", p: "Les pages sont légères sur les téléphones courants, et l’enseignant peut faire l’appel sans internet puis envoyer plus tard." }
        ]
      },

      faq: {
        h2: "Questions courantes",
        lead: "Quelques réponses simples avant d’essayer la démo ou de nous écrire.",
        items: [
          { q: "Pourquoi le logiciel est-il gratuit ? Deviendra-t-il payant ?", a: "Manbitna est un projet caritatif destiné aux écoles islamiques indépendantes, avec des coûts de fonctionnement légers pris en charge par le projet. Il n’y a pas d’abonnement, ni maintenant ni plus tard." },
          { q: "L’application téléphone est-elle seulement pour les parents ?", a: "Non, elle sert aussi au directeur, à l’administration, aux enseignants, au responsable financier et aux élèves, sur iPhone et Android." },
          { q: "Nos listes sont sur Excel et certains enseignants préfèrent le papier. Comment démarrer ?", a: "L’administration peut importer un fichier Excel d’élèves et de parents en vérifiant les doublons, et imprimer des feuilles hebdomadaires lues par appareil photo pour les enseignants qui travaillent sur papier." },
          { q: "Où les enseignants et les parents se connectent-ils ?", a: "Il n’y a pas de connexion sur manbitna.com. Chaque école reçoit sa propre adresse (comme nour.manbitna.com) et chacun entre avec un code reçu par e-mail, ou depuis l’application mobile." }
        ]
      },

      closing: {
        h2: "Essayer par vous-même",
        sub: "L’école de démonstration ouvre exactement ces écrans avec des données fictives, pour tester chaque rôle sans créer de compte."
      },
      footer: {
        memberNote: "Vous faites déjà partie d’une école qui utilise Manbitna ? Ouvrez directement le lien de votre école (par exemple nour.manbitna.com) ou l’application sur votre téléphone.",
        tagline: "Manbitna · منبتنا (« notre lieu pour grandir »)",
        demoLink: "École de démonstration",
        privacyLink: "Politique de confidentialité"
      }
    },

    en: {
      dir: "ltr",
      brand: "Manbitna",
      skip: "Skip to main content",
      themeLabel: "Switch light and dark theme",
      nav: {
        day: "School day",
        progress: "Qur'an progress",
        comms: "Messages",
        mobile: "Phone app",
        identity: "Your school",
        faq: "Questions"
      },
      ctaDemo: "Open the demo school",
      ctaContact: "Ask to open a school for free",
      heroH1: "Free software to run an Islamic school, in Arabic.",
      heroLead: "Brings everyday school work together in one place: attendance and cover, Qur'an memorisation and revision, parent messages, tuition receipts, and teacher pay. A free charity project with no subscription.",
      heroNote: "Each school gets its own web address such as <code><bdi>nour.manbitna.com</bdi></code> alongside the Android and iPhone apps.",

      dayTabs: [
        { id: "home", label: "Director Home", img: "desk-director-home", url: "https://nour.manbitna.com/director/", cap: "The director opens the day on what needs attention: absences, parent pickup replies, and behaviour notes." },
        { id: "today", label: "Today's lessons & cover", img: "desk-director-today", url: "https://nour.manbitna.com/director/office/today", cap: "Today's classes, late registers, absent pupils, cover, and paper sheets in one place." },
        { id: "register", label: "Classroom attendance", img: "desk-teacher-register", url: "https://nour.manbitna.com/teacher/sessions/register", cap: "Teachers mark pupils, scan student cards, or tap Mark remaining present in seconds." },
        { id: "finance", label: "Tuition & fees", img: "desk-finance-tuition", url: "https://nour.manbitna.com/finance/tuition", cap: "Track family charges, payments, and receipts in a book kept separate from teacher pay." }
      ],

      progress: {
        kicker: "1 · Memorisation and revision",
        h2: "Qur'an progress shared between teacher and parents",
        lead: "Teachers record recitation and repetitions in class; parents see their child's progress and what to practise at home on web or phone, without ranking pupils.",
        tabs: [
          { id: "mem", label: "30-Juz memorisation map", img: "desk-guardian-mem-map", url: "https://nour.manbitna.com/guardian/progress/memorization", cap: "Parents see mastered, active, and revision passages across all thirty Juz." },
          { id: "sum", label: "Monthly report & home note", img: "desk-guardian-summary", url: "https://nour.manbitna.com/guardian/progress", cap: "Shows memorisation mark, completed repetitions, absences, goals, and suggested home practice." },
          { id: "rep", label: "Repetition map", img: "desk-guardian-rep-map", url: "https://nour.manbitna.com/guardian/progress/repetition", cap: "A dedicated map tracking how well learnt passages are being consolidated." },
          { id: "rec", label: "Teacher's recitation sheet", img: "desk-teacher-recitation", url: "https://nour.manbitna.com/teacher/groups/recitation", cap: "Teachers record one pupil after another without leaving the group sheet." }
        ],
        phoneLabel: "On iPhone · The 30-Juz map in the parent's hand"
      },

      comms: {
        kicker: "2 · Messages and parents",
        h2: "Messages with parents and across the school",
        lead: "Group chats, private messages, official notices, and urgent pickup requests live in one place, while family phone numbers stay with the office and never show to other parents.",
        tabs: [
          { id: "group", label: "Groups & polls", img: "desk-comms-group", url: "https://nour.manbitna.com/director/conversations", cap: "Class and staff groups with simple polls and school supervision." },
          { id: "dm", label: "Private messages", img: "desk-comms-dm", url: "https://nour.manbitna.com/director/conversations/direct", cap: "One-to-one messages with colleagues or parents without exposing phone numbers." },
          { id: "disc", label: "Questions on a notice", img: "desk-comms-disc", url: "https://nour.manbitna.com/director/conversations/discussion", cap: "Practical questions on a trip notice are answered once for everyone, while personal replies stay private." },
          { id: "pres", label: "Parent pickup requests", img: "desk-comms-presence", url: "https://nour.manbitna.com/director/presence", cap: "When a lesson is cancelled or an emergency arises, staff track parent replies until gate handover." }
        ]
      },

      mobile: {
        kicker: "3 · On your phone",
        h2: "One mobile app for every role in the school",
        lead: "Available on iPhone and Android for the director, office staff, teachers, finance officer, and parents. Pick a role to see its real phone screens:",
        roles: [
          {
            id: "director", label: "Director",
            iosImg: "mob-director-home", iosTone: "school", iosCap: "iPhone · Director Home and items needing attention",
            andImg: "mob-director-search", andTone: "school", andCap: "Android · Quick search and instant actions from the bottom bar"
          },
          {
            id: "guardian", label: "Parent",
            iosImg: "mob-guardian-home", iosTone: "school", iosCap: "iPhone · Child switcher, weekly attendance, and urgent requests",
            andImg: "mob-guardian-mem-map", andTone: "surface", andCap: "Android · Child's 30-Juz Qur'an memorisation map"
          },
          {
            id: "teacher", label: "Teacher",
            iosImg: "mob-teacher-register", iosTone: "school", iosCap: "iPhone · One-handed attendance register (works offline)",
            andImg: "mob-teacher-recitation", andTone: "sand", andCap: "Android · Group recitation sheet in class"
          },
          {
            id: "admin", label: "Office staff",
            iosImg: "mob-admin-scan", iosTone: "sand", iosCap: "iPhone · Scan student cards at the door or in class",
            andImg: "mob-admin-students", andTone: "sand", andCap: "Android · Student directory and guardian contacts"
          },
          {
            id: "finance", label: "Finance",
            iosImg: "mob-finance-home", iosTone: "school", iosCap: "iPhone · Collection summary and recent payments",
            andImg: "mob-finance-tuition", andTone: "sand", andCap: "Android · Tuition follow-up and payment entry"
          }
        ]
      },

      identity: {
        kicker: "4 · Your school's identity",
        h2: "Your school's name, colours, and address",
        lead: "Each school picks its own colour palette, calendar, and currency at its own web address. Click any of the eight palettes to see the real school screen change:"
      },

      principles: {
        kicker: "5 · How we work",
        h2: "Four clear commitments",
        lead: "Simple rules Manbitna follows for every school.",
        items: [
          { num: "01", h3: "Completely free", p: "A charity project with no monthly subscription, no setup fee, and no paid tiers." },
          { num: "02", h3: "Each school's records stay separate", p: "One school never sees another school's data. If technical support is ever opened, the director is notified at once and can close it anytime." },
          { num: "03", h3: "Past records are never erased", p: "Submitted registers and issued receipts stay intact. When a mistake happens, a dated correction is added with the reason." },
          { num: "04", h3: "Works on weak connections", p: "Pages open quickly on ordinary phones, and teachers can mark attendance without internet and send it once connected." }
        ]
      },

      faq: {
        h2: "Common questions",
        lead: "Plain answers before you look around the demo school or write to us.",
        items: [
          { q: "Why is it free, and will you charge later?", a: "Manbitna is a charity project built to serve independent Islamic schools, with low running costs covered by the project. There is no subscription now or later." },
          { q: "Is the phone app only for parents, or for school staff too?", a: "It is for everyone in the school on both iPhone and Android: director, office staff, teachers, finance officer, parents, and students. Each person sees the screens for their own work." },
          { q: "Our student list is in Excel and some teachers prefer paper. Can we still use it?", a: "Yes. The office can import students and parents from an Excel file while checking for duplicates, and print weekly sheets that the phone camera reads for teachers who prefer paper." },
          { q: "Where do teachers and parents sign in?", a: "There is no login box on manbitna.com. Each school gets its own web address (such as nour.manbitna.com) and members sign in with a one-time code sent by email, or through the phone app." }
        ]
      },

      closing: {
        h2: "Try it yourself",
        sub: "The demo school opens these exact screens pre-filled with fictional records so you can explore as a director, teacher, or parent without creating an account."
      },
      footer: {
        memberNote: "Already belong to a school using Manbitna? Open your school's own link directly (for example nour.manbitna.com) or open the app on your phone.",
        tagline: "Manbitna · منبتنا (\"our place to grow\")",
        demoLink: "Demo school",
        privacyLink: "Privacy policy"
      }
    }
  };

  const state = {
    lang: "ar",
    theme: "light",

    dayTabIdx: 0,
    progTabIdx: 0,
    commsTabIdx: 0,
    mobileRoleIdx: 0,
    paletteId: "sidr"
  };

  function screenSrc(base) {
    return `screens/${base}-${state.theme}.webp`;
  }

  function renderBrowserFrame(imgBase, urlText, altText) {
    return `
      <div class="device-browser">
        <div class="device-browser-top">
          <span class="device-browser-dots" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="device-browser-url">${urlText}</span>
          <span style="inline-size:36px;"></span>
        </div>
        <img class="device-browser-screen" src="${screenSrc(imgBase)}" alt="${altText}" loading="lazy" width="1280" height="820">
      </div>
    `;
  }

  function renderIPhoneSilhouette(imgBase, tone, altText, caption) {
    return `
      <div class="device-phone-wrap">
        <div class="hw-phone hw-phone--iphone">
          <span class="hw-btn hw-btn--action" aria-hidden="true"></span>
          <span class="hw-btn hw-btn--vol-up" aria-hidden="true"></span>
          <span class="hw-btn hw-btn--vol-dn" aria-hidden="true"></span>
          <span class="hw-btn hw-btn--power" aria-hidden="true"></span>
          <div class="hw-bezel">
            <div class="hw-oled">
              <div class="hw-statusbar" data-tone="${tone}" aria-hidden="true">
                <span class="hw-time">9:41</span>
                <span class="hw-island"><span class="hw-lens"></span></span>
                <span class="hw-status-icons">${ICONS.iosStatus}</span>
              </div>
              <img class="hw-screen-img" src="${screenSrc(imgBase)}" alt="${altText}" loading="lazy" width="390" height="812">
              <div class="hw-homebar" aria-hidden="true"><i></i></div>
            </div>
          </div>
        </div>
        <span class="device-phone-label">${caption}</span>
      </div>
    `;
  }

  function renderAndroidSilhouette(imgBase, tone, altText, caption) {
    return `
      <div class="device-phone-wrap">
        <div class="hw-phone hw-phone--android">
          <span class="hw-btn hw-btn--power" aria-hidden="true"></span>
          <span class="hw-btn hw-btn--vol-rocker" aria-hidden="true"></span>
          <div class="hw-bezel">
            <div class="hw-oled">
              <div class="hw-statusbar" data-tone="${tone}" aria-hidden="true">
                <span class="hw-time">09:41</span>
                <span class="hw-punch"></span>
                <span class="hw-status-icons">${ICONS.androidStatus}</span>
              </div>
              <img class="hw-screen-img" src="${screenSrc(imgBase)}" alt="${altText}" loading="lazy" width="390" height="812">
              <div class="hw-homebar" aria-hidden="true"><i></i></div>
            </div>
          </div>
        </div>
        <span class="device-phone-label">${caption}</span>
      </div>
    `;
  }

  function renderVitrineHTML(direction, slotId) {
    const c = COPY[state.lang];
    const idPrefix = `${direction}-${slotId}`;
    const curDay = c.dayTabs[state.dayTabIdx] || c.dayTabs[0];
    const curProg = c.progress.tabs[state.progTabIdx] || c.progress.tabs[0];
    const curComms = c.comms.tabs[state.commsTabIdx] || c.comms.tabs[0];
    const curRole = c.mobile.roles[state.mobileRoleIdx] || c.mobile.roles[0];
    const pal = PALETTES.find((p) => p.id === state.paletteId) || PALETTES[0];

    const dayTabBtns = c.dayTabs.map((t, i) => `
      <button type="button" class="v-seg-tab" role="tab"
        aria-selected="${state.dayTabIdx === i ? "true" : "false"}"
        data-action="set-day-tab" data-idx="${i}">${t.label}</button>
    `).join("");

    const progTabBtns = c.progress.tabs.map((t, i) => `
      <button type="button" class="v-seg-tab" role="tab"
        aria-selected="${state.progTabIdx === i ? "true" : "false"}"
        data-action="set-prog-tab" data-idx="${i}">${t.label}</button>
    `).join("");

    const commsTabBtns = c.comms.tabs.map((t, i) => `
      <button type="button" class="v-seg-tab" role="tab"
        aria-selected="${state.commsTabIdx === i ? "true" : "false"}"
        data-action="set-comms-tab" data-idx="${i}">${t.label}</button>
    `).join("");

    const roleTabBtns = c.mobile.roles.map((r, i) => `
      <button type="button" class="v-seg-tab" role="tab"
        aria-selected="${state.mobileRoleIdx === i ? "true" : "false"}"
        data-action="set-mobile-role" data-idx="${i}">${r.label}</button>
    `).join("");

    const paletteBtns = PALETTES.map((p) => `
      <button type="button" class="v-pal-btn" data-action="set-palette" data-palette-id="${p.id}"
        aria-pressed="${p.id === pal.id ? "true" : "false"}">
        <span class="v-pal-swatch" style="background:${p.main}; --sw-second:${p.second};" aria-hidden="true"></span>
        <span>${p.name[state.lang]}</span>
      </button>
    `).join("");

    const principleItems = c.principles.items.map((it) => `
      <div class="v-ledger-item">
        <span class="v-ledger-num"><bdi>${it.num}</bdi></span>
        <h3 class="v-ledger-h3">${it.h3}</h3>
        <p class="v-ledger-p">${it.p}</p>
      </div>
    `).join("");

    const faqItems = c.faq.items.map((it, i) => `
      <details class="v-faq-item"${i === 0 ? " open" : ""}>
        <summary>
          <span>${it.q}</span>
          <span class="v-faq-sign" aria-hidden="true"></span>
        </summary>
        <div class="v-faq-ans"><p>${it.a}</p></div>
      </details>
    `).join("");

    return `
      <div class="vitrine-canvas" data-direction="${direction}" data-theme="${state.theme}" lang="${state.lang}" dir="${c.dir}">
        <a class="v-skip" href="#${idPrefix}-main">${c.skip}</a>

        <header class="v-header">
          <div class="v-wrap v-header-inner">
            <a class="v-brand" href="#${idPrefix}-top">
              ${MARK_SVG}
              <span class="v-brand-word">${c.brand}</span>
            </a>

            <nav class="v-nav" aria-label="Primary">
              <a href="#${idPrefix}-day">${c.nav.day}</a>
              <a href="#${idPrefix}-progress">${c.nav.progress}</a>
              <a href="#${idPrefix}-comms">${c.nav.comms}</a>
              <a href="#${idPrefix}-mobile">${c.nav.mobile}</a>
              <a href="#${idPrefix}-identity">${c.nav.identity}</a>
              <a href="#${idPrefix}-faq">${c.nav.faq}</a>
            </nav>

            <div class="v-header-end">
              <div class="v-langs" role="group" aria-label="Language">
                <button type="button" class="v-lang-btn" data-action="set-lang" data-lang="ar" aria-current="${state.lang === "ar" ? "true" : "false"}">ع</button>
                <button type="button" class="v-lang-btn" data-action="set-lang" data-lang="fr" aria-current="${state.lang === "fr" ? "true" : "false"}">FR</button>
                <button type="button" class="v-lang-btn" data-action="set-lang" data-lang="en" aria-current="${state.lang === "en" ? "true" : "false"}">EN</button>
              </div>
              <button type="button" class="v-icon-btn" data-action="toggle-theme" aria-label="${c.themeLabel}">
                ${state.theme === "dark" ? ICONS.sun : ICONS.moon}
              </button>
              <a class="v-btn v-btn--primary v-header-cta" href="https://demo.manbitna.com" data-action="open-demo-modal">${c.ctaDemo}</a>
            </div>
          </div>
        </header>

        <main id="${idPrefix}-main" tabindex="-1">
          <!-- Hero -->
          <section class="v-hero" id="${idPrefix}-top">
            <div class="v-wrap">
              <div class="v-hero-copy">
                <h1 class="v-h1">${c.heroH1}</h1>
                <p class="v-lead">${c.heroLead}</p>
                <div class="v-hero-actions">
                  <a class="v-btn v-btn--primary v-btn--lg" href="https://demo.manbitna.com" data-action="open-demo-modal">${c.ctaDemo}</a>
                  <a class="v-btn v-btn--secondary v-btn--lg" href="mailto:contact@manbitna.com?subject=Manbitna%20School%20Onboarding">${c.ctaContact}</a>
                </div>
                <p class="v-hero-note">${c.heroNote}</p>
              </div>
            </div>
          </section>

          <!-- Act 1: Real Daily School Work Screens -->
          <section class="v-stage-section" id="${idPrefix}-day">
            <div class="v-wrap" aria-live="polite">
              <div class="v-switcher-bar">
                <div class="v-seg-tabs" role="tablist">${dayTabBtns}</div>
              </div>
              ${renderBrowserFrame(curDay.img, curDay.url, curDay.label)}
              <p class="v-caption-line">${curDay.cap}</p>
            </div>
          </section>

          <!-- Act 2: Real Student Progress & 30-Juz Qur'an Map (Desktop + Parent iPhone Silhouette) -->
          <section class="v-section" id="${idPrefix}-progress">
            <div class="v-wrap">
              <div class="v-sec-intro">
                <span class="v-sec-kicker">${c.progress.kicker}</span>
                <h2 class="v-sec-h2">${c.progress.h2}</h2>
                <p class="v-sec-lead">${c.progress.lead}</p>
              </div>

              <div class="v-switcher-bar">
                <div class="v-seg-tabs" role="tablist">${progTabBtns}</div>
              </div>

              <div class="v-progress-stage" aria-live="polite">
                <div>
                  ${renderBrowserFrame(curProg.img, curProg.url, curProg.label)}
                  <p class="v-caption-line">${curProg.cap}</p>
                </div>
                <div>
                  ${renderIPhoneSilhouette("mob-guardian-mem-map", "surface", c.progress.phoneLabel, c.progress.phoneLabel)}
                </div>
              </div>
            </div>
          </section>

          <!-- Act 3: Real School Communication Screens -->
          <section class="v-section" id="${idPrefix}-comms">
            <div class="v-wrap">
              <div class="v-sec-intro">
                <span class="v-sec-kicker">${c.comms.kicker}</span>
                <h2 class="v-sec-h2">${c.comms.h2}</h2>
                <p class="v-sec-lead">${c.comms.lead}</p>
              </div>

              <div class="v-switcher-bar">
                <div class="v-seg-tabs" role="tablist">${commsTabBtns}</div>
              </div>

              <div aria-live="polite">
                ${renderBrowserFrame(curComms.img, curComms.url, curComms.label)}
                <p class="v-caption-line">${curComms.cap}</p>
              </div>
            </div>
          </section>

          <!-- Act 4: Real Mobile App Screens Inside iPhone & Android Hardware Silhouettes -->
          <section class="v-section" id="${idPrefix}-mobile">
            <div class="v-wrap">
              <div class="v-sec-intro">
                <span class="v-sec-kicker">${c.mobile.kicker}</span>
                <h2 class="v-sec-h2">${c.mobile.h2}</h2>
                <p class="v-sec-lead">${c.mobile.lead}</p>
              </div>

              <div class="v-switcher-bar">
                <div class="v-seg-tabs" role="tablist">${roleTabBtns}</div>
              </div>

              <div class="v-phones-pair" aria-live="polite">
                ${renderIPhoneSilhouette(curRole.iosImg, curRole.iosTone, curRole.iosCap, curRole.iosCap)}
                ${renderAndroidSilhouette(curRole.andImg, curRole.andTone, curRole.andCap, curRole.andCap)}
              </div>
            </div>
          </section>

          <!-- Act 5: Real 8-Palette School Identity Studio -->
          <section class="v-section" id="${idPrefix}-identity">
            <div class="v-wrap v-identity-layout">
              <div>
                <span class="v-sec-kicker">${c.identity.kicker}</span>
                <h2 class="v-sec-h2">${c.identity.h2}</h2>
                <p class="v-sec-lead">${c.identity.lead}</p>
                <div class="v-palettes" role="group" aria-label="School colour palettes">
                  ${paletteBtns}
                </div>
              </div>
              <div aria-live="polite">
                ${renderBrowserFrame(`pal-${pal.id}`, `https://${pal.slug}.manbitna.com`, pal.name[state.lang])}
              </div>
            </div>
          </section>

          <!-- Act 6: Four Clear Commitments -->
          <section class="v-section" id="${idPrefix}-principles">
            <div class="v-wrap">
              <div class="v-sec-intro">
                <span class="v-sec-kicker">${c.principles.kicker}</span>
                <h2 class="v-sec-h2">${c.principles.h2}</h2>
                <p class="v-sec-lead">${c.principles.lead}</p>
              </div>
              <div class="v-ledger">
                ${principleItems}
              </div>
            </div>
          </section>

          <!-- Act 7: Common Questions -->
          <section class="v-section" id="${idPrefix}-faq">
            <div class="v-wrap v-faq-layout">
              <div>
                <h2 class="v-sec-h2">${c.faq.h2}</h2>
                <p class="v-sec-lead">${c.faq.lead}</p>
              </div>
              <div class="v-faq-list">
                ${faqItems}
              </div>
            </div>
          </section>

          <!-- Closing -->
          <section class="v-closing">
            <div class="v-wrap">
              <div class="v-closing-box">
                <div class="v-closing-copy">
                  <h2 class="v-closing-h2">${c.closing.h2}</h2>
                  <p class="v-closing-sub">${c.closing.sub}</p>
                </div>
                <div class="v-closing-actions">
                  <a class="v-btn v-btn--primary v-btn--lg v-closing-primary" href="https://demo.manbitna.com" data-action="open-demo-modal">${c.ctaDemo}</a>
                  <a class="v-btn v-btn--secondary v-btn--lg v-closing-secondary" href="mailto:contact@manbitna.com?subject=Manbitna%20School%20Onboarding">${c.ctaContact}</a>
                </div>
              </div>
            </div>
          </section>
        </main>

        <footer class="v-footer">
          <div class="v-wrap">
            <div class="v-footer-member-note">${c.footer.memberNote}</div>
            <div class="v-footer-row">
              <div class="v-footer-brand">
                <span style="inline-size:22px; block-size:20px; display:inline-flex;">${MARK_SVG}</span>
                <span>${c.footer.tagline}</span>
              </div>
              <ul class="v-footer-links">
                <li><a href="https://demo.manbitna.com" data-action="open-demo-modal">${c.footer.demoLink} (<bdi>demo.manbitna.com</bdi>)</a></li>
                <li><a href="https://manbitna.com/privacy">${c.footer.privacyLink} (<bdi>/privacy</bdi>)</a></li>
                <li><a href="mailto:contact@manbitna.com"><bdi>contact@manbitna.com</bdi></a></li>
                <li><a href="mailto:privacy@manbitna.com"><bdi>privacy@manbitna.com</bdi></a></li>
              </ul>
            </div>
          </div>
        </footer>
      </div>
    `;
  }

  const words = {
    ar: {
      title: 'مدرستك الإسلامية،<br>من الحضور إلى<br><em>حفظ القرآن.</em>',
      lead: 'منبتنا برنامج مجاني يجمع الإدارة والمعلّمين والأولياء في مكان واحد لمتابعة يوم المدرسة وتقدّم كلّ تلميذ.',
      demo: 'جرّب منبتنا', contact: 'راسلنا لفتح مدرسة', note: 'استكشف مدرسة ببيانات خيالية، دون إنشاء حساب.',
      morning: 'تبدأ المديرة يومها بمعرفة من غاب، وأيّ حصّة تحتاج إلى معلّم بديل.', day: 'يوم في منبتنا', start: 'كيف نبدأ؟', mobile: 'منبتنا على هاتفك',
      roles: 'اختر دورك ثم اختر آيفون أو أندرويد لتطّلع على ما تراه في التطبيق.',
      school: 'منبتنا باسم مدرستك وهويّتها', paper: 'ابدأ بما تستعمله مدرستك اليوم',
      steps: ['استورد قوائم التلاميذ والأولياء من إكسل وراجع الأسماء المكرّرة.', 'اطبع ورقة الحضور الأسبوعية للمعلّم الذي يفضّل العمل على الورق.', 'صوّر الورقة بعد أن يملأها المعلّم. راجع ما قرأه التطبيق قبل تأكيد الحضور.'],
      sheet: 'ورقة الحضور الأسبوعية', scan: 'قراءة ورقة الحضور بكاميرا الهاتف',
      about: 'لماذا منبتنا؟', story: 'منبتنا مشروع خيري لخدمة المدارس الإسلامية المستقلة. يتكفّل القائمون عليه بتكاليف التشغيل. إذا أردت معرفة كيف تبدأ مدرستك، راسلنا على',
      close: 'استكشف المدرسة التجريبية', menu: 'القائمة', enlarge: 'تكبير الصورة', dismiss: 'إغلاق',
    },
    en: {
      title: 'Your Islamic school,<br>from attendance to<br><em>Qur’an memorisation.</em>',
      lead: 'Manbitna is free school software. Staff, teachers and families can follow the school day and see how each pupil is doing.',
      demo: 'Try Manbitna', contact: 'Email us to get started', note: 'Explore a school with fictional records. No account needed.',
      morning: 'The director starts the day by checking who’s absent and which classes need cover.', day: 'A day in Manbitna', start: 'Getting started', mobile: 'Manbitna on your phone',
      roles: 'Pick a role and switch between iPhone and Android to see what the app looks like.',
      school: 'Your school’s name and colours', paper: 'Start with what your school uses today',
      steps: ['Import pupil and family lists from Excel and check for duplicate names.', 'Print weekly attendance sheets for teachers who prefer paper.', 'Photograph the completed sheet. Check the entries before confirming attendance.'],
      sheet: 'Weekly attendance sheet', scan: 'Reading attendance with a phone camera',
      about: 'Why Manbitna?', story: 'Manbitna is a charitable project for independent Islamic schools. The people who run it cover the costs. To ask how your school can get started, email',
      close: 'Explore the demo school', menu: 'Menu', enlarge: 'Enlarge image', dismiss: 'Close',
    },
    fr: {
      title: 'Votre école musulmane,<br>de l’appel à la<br><em>mémorisation du Coran.</em>',
      lead: 'Avec Manbitna, la direction, les enseignants et les familles suivent gratuitement la journée de classe et les progrès de chaque élève.',
      demo: 'Essayer Manbitna', contact: 'Nous écrire pour démarrer', note: 'Explorez une école fictive sans créer de compte.',
      morning: 'Le matin, la direction vérifie les absences et les cours qui nécessitent un remplacement.', day: 'Une journée avec Manbitna', start: 'Premiers pas', mobile: 'Manbitna sur votre téléphone',
      roles: 'Choisissez un rôle et passez de l’iPhone à Android pour découvrir les écrans.',
      school: 'Le nom et les couleurs de votre école', paper: 'Gardez vos habitudes de travail',
      steps: ['Importez les listes des élèves et des parents depuis Excel et vérifiez les doublons.', 'Imprimez la feuille d’appel hebdomadaire pour les enseignants qui préfèrent le papier.', 'Photographiez la feuille remplie. Vérifiez les données lues avant de confirmer l’appel.'],
      sheet: 'Feuille d’appel hebdomadaire', scan: 'Lecture de la feuille avec le téléphone',
      about: 'Pourquoi Manbitna ?', story: 'Manbitna est un projet caritatif au service des écoles musulmanes indépendantes. Les responsables du projet en couvrent les frais. Pour inscrire votre école, écrivez à',
      close: 'Explorer l’école de démonstration', menu: 'Menu', enlarge: 'Agrandir', dismiss: 'Fermer',
    }
  };

  function previewLayout(img) {
    const name = img.getAttribute('src').split('/').pop().replace(/-(light|dark)\.webp$/, '');
    const fees = name === 'desk-finance-tuition';
    const today = name === 'desk-director-today';
    const conversations = ['desk-comms-group', 'desk-comms-dm', 'desk-comms-disc'].includes(name);
    if (!fees && !today && !conversations) return img;

    const frame = document.createElement('span');
    frame.className = 'preview-layout';
    frame.dataset.theme = state.theme;
    frame.append(img);
    const bar = document.createElement('span');
    bar.setAttribute('aria-hidden', 'true');
    frame.append(bar);
    if (conversations) {
      bar.className = 'conversation-filters';
      bar.dir = 'rtl';
      bar.lang = 'ar';
      bar.innerHTML = '<span>الكل</span><span>الخاصة</span><span>المجموعات</span><span>النقاشات</span>';
      return frame;
    }

    frame.classList.add(fees ? 'fees' : 'today');
    frame.style.setProperty('--capture', `url("${img.getAttribute('src')}")`);
    bar.className = 'table-filters';
    bar.dir = 'rtl';
    bar.lang = 'ar';
    const filters = fees ? ['الشهر', 'المجموعة', 'العرض'] : ['المجموعة', 'المعلّم', 'القاعة', 'الحالة'];
    bar.innerHTML = `
      <span class="query"><svg viewBox="0 0 24 24"><circle cx="10" cy="10" r="7.5"/><path d="m16 16 6 6"/></svg>
        ${fees ? 'بحث بالاسم' : 'المجموعة أو المعلّم'}</span>
      ${fees ? '' : ['من','إلى'].map(label => `<span>${label}<svg viewBox="0 0 24 24"><path d="M3 5h18v16H3zM7 2v6m10-6v6M3 10h18"/></svg></span>`).join('')}
      ${filters.map(label => `<span class="choice">${label} <b>الكل</b><svg viewBox="0 0 24 24"><path d="m5 9 7 7 7-7"/></svg></span>`).join('')}
      <span class="print"><svg viewBox="0 0 24 24"><path d="M6 9V3h12v6M6 18H2V9h20v9h-4M6 14h12v8H6zM17 11.5h2"/></svg></span>`;
    return frame;
  }

  function revise(root) {
    const t = words[state.lang];
    const find = selector => root.querySelector(selector);
    const section = name => find('#waha-new-' + name);
    root.classList.add('new');
    const nav = find('.v-nav');
    nav.id = 'links';
    nav.setAttribute('aria-label', t.menu);
    const start = nav.querySelector('[href$="-identity"]');
    start.href = '#waha-new-start';
    start.textContent = t.start;
    nav.before(Object.assign(document.createElement('button'), {className:'menu', textContent:'☰'}));
    const menu = find('.menu');
    menu.setAttribute('aria-label', t.menu);
    menu.setAttribute('aria-controls', nav.id);
    menu.setAttribute('aria-expanded', 'false');
    menu.onclick = () => menu.setAttribute('aria-expanded', String(nav.classList.toggle('open')));
    nav.onclick = () => { if (nav.classList.contains('open')) menu.click(); };

    find('.v-h1').innerHTML = t.title;
    find('.v-lead').textContent = t.lead;
    find('.v-hero-note').textContent = t.note;
    root.querySelectorAll('[data-action="open-demo-modal"]:not(footer a)').forEach(a => a.textContent = t.demo);
    root.querySelectorAll('main [href^="mailto"]').forEach(a => a.textContent = t.contact);
    find('.v-closing-h2').textContent = t.close;
    const map = COPY[state.lang].progress.phoneLabel;
    find('.v-hero-copy').insertAdjacentHTML('afterend', `<div class="showcase">
      ${renderBrowserFrame('desk-director-home','nour.manbitna.com',COPY[state.lang].dayTabs[0].label)}
      ${renderIPhoneSilhouette('mob-guardian-mem-map','surface',map,map)}
    </div>`);
    root.querySelectorAll('.showcase img').forEach(img => img.loading = 'eager');
    section('day').querySelector('.v-wrap').insertAdjacentHTML('afterbegin', `<h2 class="v-sec-h2">${t.day}</h2><p class="v-sec-lead">${t.morning}</p>`);
    section('faq').querySelectorAll('details')[2].remove();
    section('faq').querySelector('details').open = false;
    section('mobile').querySelector('h2').textContent = t.mobile;
    section('mobile').querySelector('p').textContent = t.roles;
    section('identity').querySelector('h2').textContent = t.school;
    root.querySelectorAll('.v-sec-kicker').forEach(k => k.remove());
    const pair = find('.v-phones-pair');
    pair.insertAdjacentHTML('beforebegin', `<div class="v-seg-tabs platform">${['iPhone','Android'].map((name,i) =>
      `<button class="v-seg-tab" data-action="platform" data-idx="${i}" aria-pressed="${state.platform === i}">${name}</button>`).join('')}</div>`);
    pair.children[1-state.platform].hidden = true;
    section('identity').insertAdjacentHTML('beforebegin', `<section class="v-section" id="waha-new-start">
      <div class="v-wrap paper"><div><h2 class="v-sec-h2">${t.paper}</h2><ol>${t.steps.map(s => `<li>${s}</li>`).join('')}</ol></div>
      <div class="papers"><img src="sheet.png" alt="${t.sheet}" loading="lazy"><img src="scan.png" alt="${t.scan}" loading="lazy"></div></div></section>`);
    const about = section('principles');
    about.querySelector('h2').textContent = t.about;
    about.querySelector('p').innerHTML = `${t.story} <a dir="ltr" href="mailto:contact@manbitna.com">contact@manbitna.com</a>.`;
    root.querySelectorAll('.device-browser-screen,.papers img').forEach(img => {
      const button = document.createElement('button');
      button.className = 'enlarge';
      button.setAttribute('aria-label', t.enlarge + ' · ' + img.alt);
      img.replaceWith(button);
      const preview = previewLayout(img);
      button.append(preview);
      button.onclick = () => {
        zoom.querySelector('div').replaceChildren(preview.cloneNode(true));
        zoom.querySelector('img').loading = 'eager';
        zoom.querySelector('button').setAttribute('aria-label', t.dismiss);
        zoom.showModal();
        zoom.querySelector('div').scrollTo(0,0);
      };
    });
  }
  const params = new URLSearchParams(location.search);
  const view = ['original','compare'].includes(params.get('view')) ? params.get('view') : 'new';
  state.platform = 0;
  if (['ar','fr','en'].includes(params.get('lang'))) state.lang = params.get('lang');
  if (params.get('theme') === 'dark') state.theme = 'dark';
  const panes = document.querySelector('#panes');
  const zoom = document.querySelector('#zoom');
  zoom.onclick = e => { if (e.target === zoom || e.target.closest('button')) zoom.close(); };
  const phone = document.querySelector('#phone');
  panes.classList.toggle('phone', params.get('phone') === '1');
  phone.onclick = () => { panes.classList.toggle('phone'); layout(); };
  function layout() {
    const small = panes.classList.contains('phone');
    phone.setAttribute('aria-pressed',small);
    for (const link of document.querySelectorAll('.review a[href^="?"]')) {
      const mode = new URL(link.href).searchParams.get('view');
      link.setAttribute('aria-current',mode === view);
      link.href = '?' + new URLSearchParams({view:mode,lang:state.lang,theme:state.theme,phone:Number(small)});
    }
    for (const pane of panes.children) {
      const page = pane.lastElementChild;
      const width = small ? 390 : view === 'compare' ? 1280 : pane.clientWidth;
      page.style.width = width + 'px';
      page.style.zoom = Math.min(1,pane.clientWidth / width);
    }
  }
  function render() {
    document.documentElement.dir = COPY[state.lang].dir;
    document.body.dataset.reviewTheme = state.theme;
    document.documentElement.lang = state.lang;
    const versions = view === 'compare' ? ['original','new'] : [view];
    panes.classList.toggle('compare', versions.length === 2);
    for (const version of versions) {
      let pane = document.getElementById(version);
      if (!pane) {
        pane = document.createElement('div');
        pane.id = version;
        pane.innerHTML = `<div class="label">${version === 'new' ? 'Waha 2' : 'Original'}</div>`;
        panes.append(pane);
      }
      const open = Array.from(pane.querySelectorAll('details'), d => d.open);
      pane.querySelector('.vitrine-canvas')?.remove();
      pane.insertAdjacentHTML('beforeend', renderVitrineHTML('waha',version));
      if (version === 'new') revise(pane.lastElementChild);
      pane.querySelectorAll('[role=tab]').forEach(tab => tab.tabIndex = tab.getAttribute('aria-selected') === 'true' ? 0 : -1);
      pane.querySelectorAll('details').forEach((d,i) => { if (i in open) d.open = open[i]; });
    }
    layout();
  }
  const actions = {'set-day-tab':'dayTabIdx','set-prog-tab':'progTabIdx','set-comms-tab':'commsTabIdx','set-mobile-role':'mobileRoleIdx',platform:'platform'};
  panes.onclick = e => {
    const btn = e.target.closest('[data-action]');
    if (!btn) return;
    const {action,idx,lang,paletteId} = btn.dataset;
    if (action === 'open-demo-modal') return;
    const pane = btn.closest('#original,#new');
    const selector = '[data-action="'+ action +'"]';
    const index = Array.from(pane.querySelectorAll(selector)).indexOf(btn);
    const y = btn.getBoundingClientRect().top;
    if (action in actions) state[actions[action]] = Number(idx);
    if (action === 'set-lang') state.lang = lang;
    if (action === 'toggle-theme') state.theme = state.theme === 'dark' ? 'light' : 'dark';
    if (action === 'set-palette') state.paletteId = paletteId;
    render();
    const next = pane.querySelectorAll(selector)[index];
    next.focus({preventScroll:true});
    pane.scrollTop += next.getBoundingClientRect().top - y;
  };
  panes.onkeydown = e => {
    const tab = e.target.closest('[role=tab]');
    if (!tab || !['ArrowLeft','ArrowRight','Home','End'].includes(e.key)) return;
    e.preventDefault();
    const tabs = Array.from(tab.parentElement.children);
    const delta = (e.key === 'ArrowRight') === (state.lang !== 'ar') ? 1 : -1;
    const i = e.key === 'Home' ? 0 : e.key === 'End' ? tabs.length-1 : (tabs.indexOf(tab)+delta+tabs.length)%tabs.length;
    tabs[i].click();
  };
  window.addEventListener('resize',layout);
  render();
})();
