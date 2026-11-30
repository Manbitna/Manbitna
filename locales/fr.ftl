# Manbitna · منبتنا — French catalog, feature 001. Translation of ar.ftl (the source of truth).
#
# TODO(T087): the Arabic catalog still needs review by an Arabic-speaking school user; this file
# follows it and must be re-checked when the Arabic wording changes. Same message ids as ar.ftl.
# French plural categories: one, many, other (the exporter keeps one and other for Android).

## Application shell

app-name = Manbitna
provider-endorsement = Propulsé par Manbitna
skip-to-content = Aller au contenu
header-school = École
header-role = Rôle
nav-home = Accueil
nav-account = Mon compte
nav-switch-context = Changer d'école ou de rôle
nav-administration = Administration de l'école
language-direction-note = La page s'affiche de droite à gauche

## Common actions

action-send = Envoyer
action-save = Enregistrer
action-cancel = Annuler
action-confirm = Confirmer
action-back = Retour
action-continue = Continuer
action-add = Ajouter
action-open = Ouvrir
action-close = Fermer
action-search = Rechercher
action-revoke = Révoquer
action-resend = Renvoyer
action-end = Terminer
action-grant = Accorder
action-upload = Téléverser
action-archive = Archiver
action-sign-out = Se déconnecter
action-sign-out-all = Se déconnecter de tous les appareils
action-return-home = Retour à l'accueil
contact-office-hint = Contactez le secrétariat de l'école.
loading = Chargement
saved-notice = Enregistré.

## Common fields and statuses

field-email = Adresse e-mail
field-name-ar = Nom en arabe
field-name-latin = Nom en lettres latines (facultatif)
field-role = Rôle
field-reason = Motif
field-reason-required = Motif (obligatoire)
field-date = Date
field-status = Statut
field-person = Personne
status-invited = Invité
status-active = Actif
status-ended = Terminé
status-none = Aucun

## Roles (FR-011)

role-director = Directeur de l'école
role-administrator = Responsable administratif
role-teacher = Enseignant
role-student = Élève
role-guardian = Responsable légal
role-finance-officer = Responsable financier
role-operator = Opérateur de la plateforme
role-teacher-gendered =
    { $gender ->
        [female] Enseignante
       *[male] Enseignant
    }
role-student-gendered =
    { $gender ->
        [female] Élève (fille)
       *[male] Élève (garçon)
    }

## Sensitive permissions (FR-017)

permission-manage-roles = Gérer les rôles et les permissions
permission-tuition = Gérer les frais de scolarité
permission-salary-visibility = Voir les salaires
permission-contact-visibility = Voir les numéros de téléphone
permission-cover-announcements = Publier les annonces de remplacement
permission-contact-visibility-hint = Numéros de téléphone des responsables légaux et du personnel.
permission-salary-visibility-hint = Jamais accordée automatiquement, même au directeur.

## Sign-in (FR-008, FR-009)

sign-in-title = Connexion
sign-in-intro = Saisissez votre adresse e-mail pour recevoir un code de connexion.
sign-in-email-label = Adresse e-mail
sign-in-submit = Envoyer le code
sign-in-code-title = Saisie du code
sign-in-code-intro =
    { $count ->
        [one] Si votre adresse est enregistrée, nous lui avons envoyé un code à six chiffres. Il est valable { $count } minute.
       *[other] Si votre adresse est enregistrée, nous lui avons envoyé un code à six chiffres. Il est valable { $count } minutes.
    }
sign-in-code-label = Code
sign-in-code-submit = Valider le code
sign-in-code-resend = Renvoyer le code
sign-in-code-resend-wait =
    { $count ->
        [one] Vous pourrez renvoyer le code dans { $count } seconde.
       *[other] Vous pourrez renvoyer le code dans { $count } secondes.
    }
sign-in-change-email = Changer d'adresse e-mail
sign-in-no-account-hint = Le compte est créé sur invitation du secrétariat de l'école.
sign-in-device-label = Nom de l'appareil

## Context switcher (FR-013, FR-014)

choose-title = Choix de l'école et du rôle
choose-intro = Choisissez le contexte dans lequel vous voulez travailler.
choose-empty = Vous n'avez aucun rôle actif pour le moment. Contactez le secrétariat de l'école.
context-current = Actuel
context-switch = Changer

## Role homes (FR-012): section titles and empty states

home-title = Accueil

section-todays-groups = Groupes du jour
empty-todays-groups = Aucun groupe aujourd'hui.
section-uncovered-sessions = Séances sans remplaçant
empty-uncovered-sessions = Aucune séance sans remplaçant.
section-missing-registers = Registres de présence manquants
empty-missing-registers = Aucun registre de présence manquant.
section-notices = Avis
empty-notices = Aucun avis.
section-authorised-balances = Soldes autorisés
empty-authorised-balances = Aucun solde à afficher.

section-enrolment-queue = Demandes d'inscription
empty-enrolment-queue = Aucune demande d'inscription.
section-timetable = Emploi du temps
empty-timetable = L'emploi du temps n'est pas encore établi.
section-cover-desk = Bureau des remplacements
empty-cover-desk = Aucune séance à remplacer.
section-office-inbox = Boîte du secrétariat
empty-office-inbox = La boîte du secrétariat est vide.

section-next-session = Prochaine séance
empty-next-session = Aucune séance à venir.
section-registers-due = Registres de présence à remplir
empty-registers-due = Aucun registre de présence à remplir.

section-todays-classes = Cours du jour
empty-todays-classes = Aucun cours aujourd'hui.
section-class-notices = Avis des classes
empty-class-notices = Aucun avis pour les classes.
section-my-attendance = Mes présences
empty-my-attendance = Aucune présence publiée pour le moment.

section-child-chooser = Choix de l'enfant
empty-child-chooser = Aucun enfant n'est rattaché à votre compte. Contactez le secrétariat de l'école.
section-child-attendance = Présences
empty-child-attendance = Aucune présence publiée pour le moment.
section-child-notices = Avis
empty-child-notices = Aucun avis.
section-child-statement = Relevé de compte
empty-child-statement = Aucun mouvement dans le relevé.

section-due-instalments = Échéances à payer
empty-due-instalments = Aucune échéance à payer.
section-receipts = Reçus
empty-receipts = Aucun reçu.
section-open-pay-records = Fiches de paie ouvertes
empty-open-pay-records = Aucune fiche de paie ouverte.

## Error pages

forbidden-title = Cette page n'est pas accessible
forbidden-body = Votre rôle actuel ne permet pas d'ouvrir cette page. Retournez à l'accueil ou changez de rôle.
not-found-title = Page introuvable
not-found-body = Vérifiez le lien ou retournez à l'accueil.
invitation-gone-title = Cette invitation n'est plus disponible
invitation-gone-body = L'invitation est expirée, déjà utilisée ou révoquée. Contactez le secrétariat de l'école pour recevoir une nouvelle invitation.
rate-limited-title = Trop de demandes
rate-limited-body = Patientez un instant, puis réessayez.
server-error-title = La demande n'a pas abouti
server-error-body = Réessayez dans un instant. Si le problème continue, contactez le secrétariat de l'école.

## Invitation landing (FR-006, FR-007)

invitation-title = Invitation
invitation-intro = { $school } vous invite à rejoindre l'école en tant que { $role }.
invitation-name = Nom : { $name }
invitation-accept = Accepter l'invitation
invitation-accept-note = Après l'acceptation, vous vous connectez avec un code envoyé à votre adresse e-mail.

## Account (FR-010)

account-title = Mon compte
account-email = Adresse e-mail
account-preferences-title = Préférences
account-language = Langue
language-default = Langue de l'école
language-ar = العربية
language-fr = Français
language-en = English
account-appearance = Apparence
appearance-system = Selon l'appareil
appearance-light = Clair
appearance-dark = Sombre
account-preferences-saved = Préférences enregistrées.
account-sessions-title = Sessions actives
account-sessions-count =
    { $count ->
        [one] { $count } session active
       *[other] { $count } sessions actives
    }
account-session-device = Appareil
account-session-last-seen = Dernière utilisation
account-session-current = Cet appareil
account-sign-out-all-confirm = Vous serez déconnecté de tous vos appareils, y compris celui-ci.
account-signed-out-all = Vous êtes déconnecté de tous les appareils.

## Administration: shared

admin-title = Administration de l'école
admin-nav-settings = Paramètres
admin-nav-campuses = Sites
admin-nav-people = Personnes
admin-nav-invitations = Invitations
admin-nav-grants = Permissions
admin-nav-audit = Journal d'audit
admin-nav-support = Accès du support

## Administration: people

people-title = Personnes
people-search-label = Recherche par nom
people-empty = Aucune personne ne correspond.
people-col-name = Nom
people-col-roles = Rôles
people-col-status = Statut
people-col-grants = Permissions
people-add = Ajouter une personne
person-form-title = Nouvelle personne
person-created = La personne a été ajoutée.
person-email-needed-hint = Ajoutez une adresse e-mail pour que la personne puisse créer un compte.

## Administration: invitations

invitations-title = Invitations
invitations-empty = Aucune invitation.
invite-form-title = Inviter une personne
invite-submit = Envoyer l'invitation
invite-role-label = Rôle
invite-initial-grants-label = Permissions initiales
invite-sent = L'invitation a été envoyée.
invite-queued = L'invitation sera envoyée plus tard : la limite quotidienne d'e-mails est atteinte.
invite-no-email = Cette personne n'a pas d'adresse e-mail. Ajoutez-la, puis relancez l'invitation.
invite-expires-in =
    { $count ->
        [one] L'invitation expire dans { $count } jour
       *[other] L'invitation expire dans { $count } jours
    }
invite-revoke = Révoquer l'invitation
invite-revoked = L'invitation a été révoquée.
invite-resend = Envoyer une nouvelle invitation
invite-resent = Une nouvelle invitation a été envoyée. L'ancien lien ne fonctionne plus.
invite-status-pending = En attente
invite-status-accepted = Acceptée
invite-status-expired = Expirée
invite-status-revoked = Révoquée

## Administration: ending a role (FR-018, FR-019)

membership-end-title = Terminer le rôle
membership-end-warning = La personne perdra l'accès lié à ce rôle. Ses autres rôles restent inchangés.
membership-end-date-label = Date de fin
membership-end-reason-label = Motif (obligatoire)
membership-end-submit = Terminer le rôle
membership-ended = Le rôle est terminé.
end-sessions-action = Terminer les sessions de la personne
end-sessions-confirm = La personne sera déconnectée de tous ses appareils pour cette école.
end-sessions-done = Les sessions de la personne ont été terminées.

## Administration: grants (FR-017)

grants-title = Permissions sensibles
grants-empty = Aucune permission accordée.
grant-add = Accorder une permission
grant-holder-label = Bénéficiaire
grant-permission-label = Permission
grant-reason-label = Motif de l'octroi (obligatoire)
grant-ends-label = Date de fin (facultatif)
grant-submit = Accorder la permission
grant-created = La permission a été accordée.
grant-revoke = Révoquer la permission
grant-revoke-reason-label = Motif de la révocation (obligatoire)
grant-revoked = La permission a été révoquée.

## Administration: audit trail (FR-020)

audit-title = Journal d'audit
audit-empty = Aucun événement correspondant.
audit-filter-person = Personne
audit-filter-action = Action
audit-filter-from = Du
audit-filter-to = Au
audit-col-when = Date et heure
audit-col-who = Auteur
audit-col-action = Action
audit-col-reason = Motif
audit-col-details = Détails
audit-actor-operator = Opérateur de la plateforme
audit-actor-system = Système
audit-action-person-created = Ajout d'une personne
audit-action-invitation-sent = Envoi d'une invitation
audit-action-invitation-revoked = Révocation d'une invitation
audit-action-membership-ended = Fin d'un rôle
audit-action-sessions-ended = Fin de sessions
audit-action-grant-created = Octroi d'une permission
audit-action-grant-revoked = Révocation d'une permission
audit-action-settings-updated = Modification des paramètres
audit-action-support-grant-created = Octroi d'un accès au support
audit-action-support-grant-revoked = Révocation d'un accès au support
audit-action-support-access = Accès du support aux dossiers

## Administration: support grants (FR-022)

support-title = Accès du support
support-intro = Vous pouvez autoriser un opérateur de la plateforme à consulter les dossiers de l'école pendant une durée limitée. Chaque accès est enregistré et apparaît dans le journal d'audit.
support-purpose-label = Objet (obligatoire)
support-operator-label = Opérateur de la plateforme
support-starts-label = Début
support-ends-label = Fin
support-max-hint = Durée maximale : sept jours.
support-submit = Accorder l'accès
support-created = L'accès a été accordé.
support-revoke = Révoquer l'accès
support-revoked = L'accès a été révoqué.
support-empty = Aucun accès accordé.
support-status-active = En cours
support-status-expired = Terminé
support-status-revoked = Révoqué

## Administration: settings (FR-003 to FR-005)

settings-title = Paramètres de l'école
settings-section-identity = Identité de l'école
settings-section-calendar = Calendrier et chiffres
settings-section-languages = Langues
settings-section-attendance = Présences
setting-name-ar = Nom de l'école en arabe
setting-name-latin = Nom de l'école en lettres latines
setting-logo = Logo
setting-logo-hint = PNG, SVG ou WebP, 512 Ko au maximum.
setting-palette = Palette de couleurs
setting-palette-hint = Choisissez uniquement parmi les palettes proposées.
setting-typeface = Police
typeface-readex-pro = Readex Pro
typeface-rubik = Rubik
setting-contact-phone = Téléphone de l'école
setting-contact-email = E-mail de l'école
setting-contact-address = Adresse de l'école
setting-timezone = Fuseau horaire
setting-currency = Devise
setting-weekend-days = Jours de week-end
setting-digit-system = Style des chiffres
digit-arab = Chiffres arabes orientaux (٠١٢٣)
digit-latn = Chiffres occidentaux (0123)
setting-month-names = Noms des mois
month-names-maghreb = جانفي، فيفري، مارس (Maghreb)
month-names-mashreq = كانون الثاني، شباط، آذار (Machrek)
month-names-egyptian = يناير، فبراير، مارس (Égypte et Golfe)
setting-calendar-display = Affichage des dates
calendar-gregorian = Grégorien
calendar-hijri = Hégirien
calendar-both = Grégorien et hégirien
hijri-era-suffix = H
setting-default-language = Langue de l'école
setting-enabled-languages = Langues disponibles
setting-attendance-mode = Mode de présence
attendance-daily = Un registre par jour
attendance-per-session = Un registre par séance
settings-saved = Paramètres enregistrés.
weekday-1 = Lundi
weekday-2 = Mardi
weekday-3 = Mercredi
weekday-4 = Jeudi
weekday-5 = Vendredi
weekday-6 = Samedi
weekday-7 = Dimanche

## Administration: campuses (FR-002)

campuses-title = Sites
campuses-empty = Aucun site ajouté.
campus-add = Ajouter un site
campus-name-label = Nom du site
campus-added = Le site a été ajouté.
campus-archived = Le site a été archivé.

## Validation messages

validation-required = Ce champ est obligatoire.
validation-email-invalid = Saisissez une adresse e-mail valide.
validation-name-required = Saisissez le nom en arabe ou en lettres latines.
validation-reason-required = Indiquez le motif.
validation-code-format = Saisissez le code à six chiffres.
validation-palette-not-offered = Cette palette n'est pas disponible. Choisissez une palette de la liste.
validation-typeface-not-offered = Cette police n'est pas disponible. Choisissez Readex Pro ou Rubik.
validation-language-not-enabled = La langue par défaut doit faire partie des langues disponibles.
validation-date-invalid = Saisissez une date valide.
validation-support-max-days = La durée de l'accès ne peut pas dépasser sept jours.

## Problem titles (one per `code` in contracts/openapi.yaml)

problem-code-invalid = Code incorrect. Saisissez-le à nouveau.
problem-code-attempts-left =
    { $count ->
        [one] Il reste { $count } tentative.
       *[other] Il reste { $count } tentatives.
    }
problem-code-expired = Le code a expiré. Demandez un nouveau code.
problem-code-locked = Trop de tentatives avec ce code. Demandez un nouveau code.
problem-rate-limited = Trop de demandes. Patientez un instant, puis réessayez.
problem-invitation-unavailable = Cette invitation n'est plus disponible. Contactez le secrétariat de l'école.
problem-unauthenticated = Connectez-vous pour continuer.
problem-forbidden = Vous n'avez pas l'autorisation d'ouvrir cette page.
problem-membership-ended = Votre rôle dans cette école est terminé. Choisissez un autre rôle ou déconnectez-vous.
problem-school-suspended = L'école est suspendue temporairement. Contactez le secrétariat de l'école.
problem-validation-failed = Vérifiez les champs signalés, puis réessayez.
problem-last-manager = Ce rôle ne peut pas être terminé : l'école doit toujours avoir quelqu'un qui gère les rôles. Accordez d'abord cette permission à une autre personne.
problem-file-too-large = Le fichier dépasse { $size }. Choisissez un fichier plus léger.

## Email: invitation

email-invitation-subject = Invitation à rejoindre { $school }
email-invitation-greeting = Bonjour { $name },
email-invitation-body = { $school } vous invite à rejoindre Manbitna en tant que { $role }. Ouvrez le lien suivant pour accepter l'invitation.
email-invitation-link = { $link }
email-invitation-expiry =
    { $count ->
        [one] L'invitation expire dans { $count } jour.
       *[other] L'invitation expire dans { $count } jours.
    }
email-invitation-ignore = Si vous n'attendiez pas cette invitation, ignorez ce message.

## Email: sign-in code

email-code-subject = Votre code de connexion Manbitna
email-code-greeting = Bonjour,
email-code-body = Votre code de connexion est { $code }
email-code-expiry =
    { $count ->
        [one] Le code est valable { $count } minute.
       *[other] Le code est valable { $count } minutes.
    }
email-code-ignore = Si vous n'avez pas demandé ce code, ignorez ce message et ne le partagez avec personne.
