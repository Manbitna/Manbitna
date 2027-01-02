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
nav-label = Navigation principale
nav-more = Plus
nav-more-title = Autres pages
nav-inbox-short = Messages
nav-timetable-short = Horaires
nav-calendar-short = Calendrier
nav-section-today = Aujourd'hui et planning
nav-section-community = Communauté scolaire
nav-section-admin = Administration
search-label = Chercher un élève, une famille ou un employé
search-title = Recherche
search-hint = Tapez au moins deux caractères d'un nom ou d'un numéro.
search-none = Aucun résultat pour cette recherche.
search-none-kind = Personne.
search-guardians = Responsables légaux
search-all = Tout voir
language-direction-note = La page s'affiche de droite à gauche
form-failed-rejected = Non enregistré. La modification n’a pas été acceptée. Vérifiez les champs, puis enregistrez de nouveau.
form-failed-unconfirmed = Impossible de confirmer l’enregistrement. Votre saisie est toujours là. Vérifiez d’abord, pour ne rien faire en double.
form-failed-check = Vérifier ce qui a été enregistré
form-failed-retry = Renvoyer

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
field-form-of-address = Forme d'adresse
form-of-address-f = Au féminin (directrice, enseignante)
form-of-address-m = Au masculin (directeur, enseignant)
role-director-gendered =
    { $gender ->
        [female] Directrice
       *[male] Directeur
    }
role-administrator-gendered =
    { $gender ->
        [female] Responsable administrative
       *[male] Responsable administratif
    }
role-guardian-gendered =
    { $gender ->
        [female] Responsable légale
       *[male] Responsable légal
    }
role-finance-officer-gendered =
    { $gender ->
        [female] Responsable financière
       *[male] Responsable financier
    }

## Sensitive permissions (FR-017)

permission-manage-roles = Gérer les rôles et les permissions
permission-tuition = Gérer les frais de scolarité
permission-salary-visibility = Voir les salaires
permission-contact-visibility = Voir les numéros de téléphone
permission-cover-announcements = Publier les annonces de remplacement
permission-card-scanning = Scanner les cartes des élèves à l’entrée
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
sign-in-code-requested = Si cette adresse est enregistrée, consultez votre boîte de réception et utilisez le dernier code reçu.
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
empty-authorised-balances = Les soldes ne sont pas disponibles dans cette version.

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
family-profile-title = Informations
student-record-title = Mon dossier

section-due-instalments = Échéances à payer
empty-due-instalments = Le suivi des échéances n’est pas disponible dans cette version.
section-receipts = Reçus
empty-receipts = Les reçus ne sont pas disponibles dans cette version.
section-open-pay-records = Fiches de paie ouvertes
empty-open-pay-records = Les fiches de paie ne sont pas disponibles dans cette version.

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
request-timeout-title = La demande a pris trop de temps
request-timeout-read = Réessayez dans un instant.
request-timeout-write = Le résultat n’a pas pu être confirmé. Vérifiez que la modification a été enregistrée avant de soumettre à nouveau la demande.
database-unavailable-title = La base de données est temporairement indisponible
request-reference = Référence de la demande
staff-save-unconfirmed = Nous n’avons pas pu confirmer l’enregistrement. Vérifiez l’annuaire du personnel avant de réessayer.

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
account-details = Mes informations
account-details-schools = Dans vos écoles
account-details-note = Le secrétariat de l’école corrige le nom et le rôle.
account-devices = Appareils connectés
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
people-list-label = Liste des personnes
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
person-option-no-email = sans adresse e-mail
person-pick-search-label = Rechercher la personne à inviter
person-pick-more = D'autres personnes correspondent. Précisez la recherche.
people-filter-label = Afficher
people-filter-staff = Personnel
people-filter-guardians = Responsables
people-filter-students = Élèves
people-filter-all = Tout le monde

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
audit-actor-operator = Support Manbitna
audit-actor-operator-as = Support Manbitna en tant que { $name }
audit-action-support-opened = Accès opérateur ouvert
audit-action-support-ended = Accès opérateur terminé
audit-action-support-request = Page ouverte ou action de l’opérateur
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
support-intro = Les opérateurs de Manbitna ouvrent votre école pour résoudre des problèmes. Vous êtes prévenu à chaque fois, chaque accès figure ici et vous pouvez y mettre fin aussitôt.
support-purpose-label = Objet (obligatoire)
support-operator-label = Opérateur de la plateforme
support-empty = Personne chez Manbitna n’a ouvert votre école.
support-status-active = En cours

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
settings-save = Enregistrer les paramètres de l’école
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

## 013 add actions and people
erg-invite-action = Inviter une personne
erg-group-add-help = L’inscription commence à la date choisie. Les listes précédentes restent inchangées.
erg-directory-subtitle = Annuaire des personnes, de leurs coordonnées et de leur accès à l’école
erg-person-relation = Relation avec l’école
erg-person-access = Accès
erg-account-linked = Compte lié
erg-account-invited = En attente d’acceptation
erg-account-none = Sans compte
erg-account-needs-email = Une adresse est nécessaire pour inviter
erg-account-not-invited = Aucune invitation envoyée
erg-person-added = Personne ajoutée
erg-email-hidden = Adresse non accessible
erg-email-unset = Aucune adresse ajoutée
erg-address-unset = Non précisée
erg-facets-label = Filtrer l’annuaire
erg-filter-all = Tous ({ $count })
erg-filter-without-email = Sans adresse e-mail ({ $count })
erg-filter-address-unset = Forme d’adresse non précisée ({ $count })
erg-filter-invited = Invités ({ $count })
erg-person-edit = Modifier les coordonnées
erg-contact-email-help = Adresse de contact auprès de cette école, facultative.
erg-address-help = Pour la formulation uniquement. Sans choix, la forme masculine est utilisée.
erg-contact-save-help = Enregistrer ne crée aucun compte, n’envoie aucune invitation et ne donne aucun droit. Envoyez une invitation séparée pour autoriser l’accès.
erg-sign-in-unchanged = Seule l’adresse de contact de l’école change. La connexion utilise toujours l’adresse du compte.
erg-memberships-title = Rôles et invitations
erg-save-contact = Enregistrer les modifications
erg-contact-saved = Coordonnées enregistrées.
erg-contact-saved-person = Coordonnées de { $name } enregistrées.
erg-view-saved-person = Voir la personne enregistrée
erg-directory-help = La forme d’adresse est facultative et ne concerne que la formulation. Ajouter une adresse ne crée aucun compte et n’envoie aucune invitation.
erg-stat-linked = Avec un compte lié

## Administration: school settings, logo and campuses (feature 001 US2)

settings-section-contacts = Coordonnées
settings-section-branding = Apparence
setting-phone-region = Pays des numéros de téléphone
setting-phone-region-hint = Code pays de deux lettres majuscules, par exemple DZ ou FR.
setting-currency-hint = Code de la devise en trois lettres majuscules, par exemple DZD.
setting-weekend-days-hint = Choisissez trois jours au plus.
settings-weekend-none = Aucun
settings-preview-title = Aperçu des dates et des heures
settings-preview-date = Date du jour
settings-preview-time = Heure actuelle dans le fuseau de l'école
settings-preview-offset = Décalage avec UTC
settings-preview-weekend = Week-end
logo-choose = Choisir une image
logo-empty = Aucune image choisie
logo-current = Logo actuel
logo-none = Aucun logo. L'icône Manbitna s'affiche aux couleurs de l'école.
logo-alt = Logo de { $school }
logo-saved = Logo enregistré.
logo-removed = Logo supprimé.
logo-remove = Supprimer le logo
logo-type-error = Ce fichier n'est pas une image PNG, SVG ou WebP.
logo-size-error = Le fichier dépasse 512 Ko. Choisissez une image plus légère.
logo-unsafe-svg = Ce SVG contient des éléments non autorisés (scripts, styles, liens). Exportez un SVG simple ou utilisez un PNG.
logo-size-label = 512 Ko
logo-required = Choisissez d'abord une image.
branding-preview-label = Aperçu
branding-preview-button = Confirmer la lecture
branding-preview-notice = Nouvelle annonce de la direction
campus-archived-badge = Archivé
campus-name-taken = Un site actif porte déjà ce nom.
audit-action-campus-created = Ajout d'un site
audit-action-campus-archived = Archivage d'un site
validation-too-long = Le texte est trop long.
validation-timezone-unsupported = Ce fuseau horaire n'est pas disponible. Choisissez dans la liste.
validation-currency-invalid = Saisissez le code de la devise en trois lettres majuscules, par exemple DZD.
validation-weekend-days = Choisissez trois jours au plus, sans doublon.
validation-choice-invalid = Ce choix n'est pas disponible. Choisissez dans la liste.
validation-phone-region-invalid = Saisissez le code pays de deux lettres majuscules, par exemple DZ.
validation-contact-phone-invalid = Saisissez un numéro de téléphone valide.
month-1 = janvier
month-2 = février
month-3 = mars
month-4 = avril
month-5 = mai
month-6 = juin
month-7 = juillet
month-8 = août
month-9 = septembre
month-10 = octobre
month-11 = novembre
month-12 = décembre

## Validation messages

validation-required = Ce champ est obligatoire.
validation-email-invalid = Saisissez une adresse e-mail valide.
validation-name-required = Saisissez le nom en arabe ou en lettres latines.
validation-reason-required = Indiquez le motif.
validation-code-format = Saisissez le code à six chiffres.
validation-palette-not-offered = Cette palette n'est pas disponible. Choisissez une palette de la liste.
validation-language-not-enabled = La langue par défaut doit faire partie des langues disponibles.
validation-date-invalid = Saisissez une date valide.
validation-format-invalid = Le format n’est pas correct. Vérifiez la valeur.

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
problem-guardian-required = L'élève doit avoir au moins un responsable avant d'être inscrit.
problem-possible-duplicate = Un élève identique existe déjà dans l'école. Vérifiez les correspondances, puis confirmez qu'il s'agit de deux personnes différentes.
problem-phone-in-use = Ce numéro est déjà enregistré pour un autre responsable. Confirmez son utilisation pour l'enregistrer.
problem-phone-invalid = Le numéro de téléphone n'est pas valide. Saisissez-le au format national ou international.
problem-school-number-taken = Ce numéro scolaire est déjà utilisé par un autre élève. Choisissez-en un autre.
problem-invalid-status-transition = Ce changement de statut n'est pas possible depuis le statut actuel.
problem-status-date-invalid = La date du changement de statut ne peut ni être dans le futur ni précéder le changement précédent.
problem-effective-date-in-past = La date d'effet doit être aujourd'hui ou plus tard.
problem-link-overlap = Une autre période de ce lien chevauche les dates saisies.
problem-last-guardian = C'est le dernier responsable actuel de l'élève. Confirmez pour mettre fin au lien.
problem-self-link-invalid = Le lien « l'élève lui-même » ne concerne que l'élève adulte.
problem-import-open-exists = Un import est déjà ouvert. Terminez-le ou annulez-le avant d'en commencer un autre.
problem-import-too-large = Le fichier dépasse le nombre maximal de lignes d'un import.
problem-import-unresolved = Des lignes attendent une décision avant l'application.
problem-import-invalid-state = Cette action n'est pas possible à ce stade de l'import.

## Students and families (feature 002): shared vocabulary

student-status-applicant = Inscription en cours
student-status-enrolled =
    { $gender ->
        [female] Inscrite
       *[male] Inscrit
    }
student-status-withdrawn =
    { $gender ->
        [female] Retirée
       *[male] Retiré
    }
student-status-graduated =
    { $gender ->
        [female] Diplômée
       *[male] Diplômé
    }
sex-male = Garçon
sex-female = Fille
contact-language-ar = Arabe
contact-language-fr = Français
contact-language-en = Anglais
relationship-mother = Mère
relationship-father = Père
relationship-grandmother = Grand-mère
relationship-grandfather = Grand-père
relationship-aunt = Tante
relationship-uncle = Oncle
relationship-sibling = Frère ou sœur
relationship-legal-guardian = Tuteur légal
relationship-other = Autre lien
relationship-self =
    { $gender ->
        [female] L'élève elle-même
       *[male] L'élève lui-même
    }
guardian-of-student =
    { $gender ->
        [female] Responsable de l'élève { $name }
       *[male] Responsable de l'élève { $name }
    }
verification-document-id-card = Carte d'identité
verification-document-family-booklet = Livret de famille
verified-chip-verified = Vérifié
verified-chip-unverified = Non vérifié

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

## Sign-in, people and invitations: additions of user story 1

action-choose = Choisir
home-no-access = Aucun droit ne vous a encore été accordé pour afficher des données ici. Contactez le bureau de l'école.
date-open = Ouvrir le calendrier
date-prev-month = Mois précédent
date-next-month = Mois suivant
date-to = Date de fin
date-choose = Choisir la date
date-choose-month = Choisir le mois et l’année
date-year = Année
date-month = Mois
date-clear = Effacer la date
time-choose = Choisir l’heure
time-hour = Heure
time-minute = Minute
membership-window = Du { $from } au { $to }
invite-status-queued = Reportée à demain
invite-revoke-body = Le lien de cette invitation cessera de fonctionner.
invite-starts-on = Début du rôle (facultatif)
invite-ends-on = Fin du rôle (facultatif)
invite-ends-help = Le premier jour où la personne n'a plus ce rôle.
invite-action = Inviter
invite-record-action = Inviter à se connecter
invite-account-column = Compte
invite-state-none = Sans compte
invite-state-no-email = Sans e-mail
invite-state-sent = Invitation envoyée
invite-state-account = A un compte
invite-sent-to = Invitation envoyée à { $name }.
invite-queued-to = L’invitation à { $name } sera envoyée plus tard.
invite-undo = Annuler
invite-title = Inviter
invite-who = Personne
invite-who-placeholder = Saisissez un nom
invite-change-person = Changer de personne
invite-no-match = Aucune personne de ce nom.
invite-email-guardian = L’adresse est ajoutée par une personne autorisée à voir les numéros.
invite-more = Autres autorisations et options
invite-more-note = Exceptionnel : la plupart des invitations n’en ont pas besoin.
validation-email-taken = Cette adresse est déjà celle d'une autre personne de l'école.
validation-role-exists = Cette personne a déjà ce rôle ou une invitation pour celui-ci.
validation-window-invalid = La date de fin doit être postérieure à la date de début.

## Élèves et familles (fonctionnalité 002, récit 1) : inscription, fiche et responsables

students-new-title = Inscrire un élève
students-edit-title = Modifier les informations de l'élève
students-tabs-label = Sections de la fiche de l'élève
students-tab-overview = Vue d'ensemble
students-follow-up = Suivi
students-record-data = Informations
students-tile-attendance = Présence
students-tile-timetable = Horaire
students-tile-progress = Hifz
students-tile-presence = Convoquer
students-tab-guardians = Responsables
students-search-before-add = Chercher avant d'ajouter
students-search-label = Chercher par nom ou numéro scolaire
students-search-none = Aucun résultat. Poursuivez avec l'inscription du nouvel élève.
students-search-students = Élèves inscrits
students-search-people = Responsables et personnes de l'école
students-section-student = Informations de l'élève
students-section-guardians = Responsables
students-field-sex = Sexe
students-field-dob = Date de naissance
students-field-school-number = Numéro scolaire
students-school-number-help = Laissez vide pour en générer un automatiquement.
students-field-adult = Élève adulte
students-adult-help = L'élève adulte est son propre contact et son propre payeur ; il n'a pas besoin de responsable.
students-field-status = Statut d'inscription
students-submit-enrol = Inscrire l'élève
students-submit-save = Enregistrer les modifications
students-created = L'élève est inscrit.
students-detail-school-number = Numéro scolaire
students-detail-name = Nom
students-detail-latin = Nom en lettres latines
students-detail-sex = Sexe
students-detail-dob = Date de naissance
students-detail-age = Âge
students-detail-age-years =
    { $count ->
        [one] { $years } an
       *[other] { $years } ans
    }
students-detail-since = { $status } depuis le
guardians-first = Premier responsable
students-detail-status = Statut
students-detail-account = Compte de connexion
students-account-none = Aucun compte
students-status-since = Depuis le { $date }
students-edit-action = Modifier les informations
students-reason-help = Indiquez le motif. Il est obligatoire si vous changez autre chose que le nom.
students-conflict-duplicate = Un élève porte le même nom ou un nom très proche, avec la même date de naissance :
students-conflict-phone = Ce numéro est déjà enregistré pour un autre responsable :
students-conflict-hint = Rien n'est encore enregistré. Confirmez puis renvoyez.
students-confirm-distinct = Ce ne sont pas la même personne
students-confirm-phone = Je confirme que ce numéro est partagé par plusieurs responsables
students-warning-dob = L'âge de l'élève est inhabituel. Vérifiez la date de naissance.
students-warning-email = L'adresse du responsable appartient à une autre personne de l'école ; elle n'a pas été enregistrée.
students-warning-phone = Le responsable a déjà un numéro enregistré ; il n'a pas été modifié.
students-validation-dob = La date de naissance doit se situer entre 1930 et aujourd'hui.
students-validation-number = Le numéro scolaire compte de 1 à 20 caractères : chiffres, lettres latines, point, tiret, barre oblique ou tiret bas.
guardians-section-n = Responsable { $number }
guardians-section-hint = Laissez vides les sections dont vous n'avez pas besoin.
guardians-add-title = Ajouter un responsable
guardians-add-action = Ajouter un responsable
guardians-add-submit = Ajouter
guardians-added = Le responsable est ajouté.
guardians-empty = Aucun responsable n'est lié à cet élève.
guardians-field-relationship = Lien de parenté
guardians-field-phone = Numéro de téléphone
guardians-phone-help = Au format local ou international.
guardians-field-language = Langue des messages
guardians-flags-label = Options du lien
guardians-flag-attendance = Reçoit les avis de présence
guardians-flag-charges = Voit les frais
guardians-flag-payer = Payeur
guardians-flag-yes = Oui
guardians-flag-no = Non
guardians-verify = J'ai vérifié l'identité au bureau
guardians-verify-document = Document consulté
guardians-verified-by = { $document }, par { $name }
guardians-existing-note = Responsable déjà enregistré : { $name }
guardians-person-note = Personne déjà enregistrée dans l'école : { $name }
guardians-register-child = Inscrire un élève pour ce responsable
guardians-use-for-student = L'ajouter à cet élève
guardians-same-person = Est-ce la même personne ?
guardians-search-label = Chercher un responsable ou une personne de l'école
guardians-search-none = Personne sous ce nom. Saisissez le responsable comme une nouvelle personne.
guardians-priority-label = Priorité d'appel { $number }
guardians-children-count =
    { $count ->
        [one] { $count } élève
       *[other] { $count } élèves
    }
## Students and families (feature 002): the directory, the call sheet and the family views (user story 2)

students-directory-title = Élèves
students-directory-search-label = Rechercher par nom de l'élève ou du responsable, ou par numéro d'élève
students-directory-search-label-contact = Rechercher par nom de l'élève ou du responsable, son téléphone ou le numéro d'élève
students-filter-status-label = Statut de l'élève
students-filter-current = En cours
students-filter-archived = Archivés
students-filter-all = Tous
students-filter-attention-label = À suivre
students-filter-attention-any = Tous les élèves
students-filter-apply = Appliquer
students-list-label = Liste des élèves
students-row-guardian = { $relationship } : { $name }
students-via-name = Via : { $relationship } { $name }
students-via-phone = Via le numéro de : { $relationship } { $name }
students-empty-office = Aucun élève pour l'instant. Commencez par inscrire le premier.
students-empty-teacher = Aucun élève dans vos groupes pour l'instant.
students-empty-query = Aucun résultat pour « { $q } ».
students-empty-hint = Essayez une partie du nom sans voyelles brèves, ou les derniers chiffres du téléphone du responsable.
students-empty-filter = Aucun élève avec ce statut.
students-more = Afficher la suite
attention-no-guardian = Sans responsable
attention-no-phone = Sans numéro
attention-unverified-phone = Numéro non vérifié
attention-unverified-link = Lien non vérifié
attention-no-payer = Sans payeur
call-action = Appeler
call-action-aria = Appeler { $name }
call-sheet-title = Appeler le responsable
call-sheet-who = { $relationship } — { $name }
call-sheet-close = Fermer
call-no-number = Aucun numéro enregistré
guardians-directory-title = Responsables
guardians-directory-search-label = Rechercher par nom de responsable
guardians-directory-search-label-contact = Rechercher par nom de responsable ou par téléphone
guardians-directory-empty = Aucun responsable correspondant.
guardians-directory-list-label = Liste des responsables
guardians-identity-verified = Identité vérifiée
guardians-identity-unverified = Identité non vérifiée
family-not-enrolled = Non inscrit
family-child-history-only = Cet élève n'est plus inscrit : seul son historique est affiché.

## Students and families (feature 002, user story 3): importing a roster from a spreadsheet

import-action = Importer
import-title = Importer une liste d'élèves
import-intro = Choisissez un fichier CSV ou XLSX contenant vos élèves. Le fichier est lu sur votre appareil et rien n'est créé avant votre confirmation.
import-open-banner = Un import est ouvert : { $file }
import-open-resume = L'ouvrir
import-file-label = Fichier
import-file-choose = Choisir un fichier
import-file-empty = Aucun fichier choisi
import-file-help = Choisissez un fichier Excel (XLSX) ou CSV. Seule la première feuille est lue, dans la limite de { $max } lignes.
import-file-type-error = Choisissez un fichier CSV ou XLSX.
import-file-size-error = Le fichier dépasse 5 Mo. Supprimez les lignes et colonnes vides, ou découpez-le.
import-mapping-title = Associer les colonnes
import-mapping-hint = Les colonnes ont été associées d'après leurs titres. Vérifiez chacune avant de continuer.
import-mapping-read = Lignes lues : { $n }
import-mapping-none = Absent du fichier
import-field-student-name-ar = Nom de l'élève (en arabe)
import-field-student-name-latin = Nom de l'élève (en lettres latines)
import-field-student-date-of-birth = Date de naissance
import-field-student-sex = Sexe
import-field-student-school-number = Matricule
import-field-student-enrolled-on = Date d'inscription
import-field-student-adult-learner = Apprenant adulte
import-guardian-section = Responsable { $slot }
import-field-guardian-name-ar = Nom (en arabe)
import-field-guardian-name-latin = Nom (en lettres latines)
import-field-guardian-relationship = Lien de parenté
import-field-guardian-phone = Numéro de téléphone
import-field-guardian-email = E-mail
import-field-guardian-is-payer = Paie les frais
import-phone-ignored = La colonne du téléphone est ignorée et rien n'en est enregistré, car vous n'avez pas l'autorisation de voir les coordonnées.
import-date-format-label = Écriture des dates
import-date-format-auto = Détecter (les dates ambiguës sont signalées)
import-date-format-dmy = Jour / mois / année
import-date-format-mdy = Mois / jour / année
import-date-format-ymd = Année / mois / jour
import-start = Téléverser et analyser
import-progress-upload = Lignes envoyées : { $done } sur { $total }
import-progress-analyse = Analyse des lignes…
import-progress-apply = Lignes traitées : { $done } sur { $total }
import-error-open = Un import est déjà ouvert. Terminez-le ou annulez-le d'abord.
import-error-large = Le fichier a plus de lignes qu'un import ne peut en accepter.
import-error-unreadable = Impossible de lire le fichier. Essayez un fichier Excel (XLSX) ou un CSV encodé en UTF-8 ou Windows-1256.
import-error-failed = L'opération n'a pas pu aboutir. Réessayez.
import-history-title = Imports précédents
import-history-empty = Aucun import pour le moment.
import-history-by = { $name } · { $date }
import-history-counts = Élèves créés : { $students } · Responsables : { $guardians }
import-status-uploading = Téléversement
import-status-analysed = À vérifier
import-status-applying = En cours d'application
import-status-completed = Terminé
import-status-cancelled = Annulé
import-batch-title = Import : { $file }
import-uploading-note = Le téléversement n'est pas terminé. Annulez cet import et choisissez de nouveau le fichier.
import-summary = { $ready } prêtes · { $review } à vérifier · { $error } en erreur
import-preview-title = Aperçu
import-preview-hint = Rien n'a encore été créé. Décidez des lignes signalées, puis confirmez.
import-filter-label = Afficher les lignes
import-filter-all = Toutes
import-filter-review = À vérifier
import-filter-error = Erreurs
import-col-file = Fichier
import-col-row = Ligne
import-col-student = Élève
import-col-status = Statut
import-col-issues = Remarques
import-col-decision = Décision
import-decision-none = Choisir
import-decision-default = Créer
import-decision-create = Créer quand même
import-decision-skip = Ignorer
import-decision-label = Décision pour la ligne { $row }
import-rows-more = Afficher plus de lignes
import-rows-empty = Aucune ligne à afficher.
import-rows-label = Lignes du fichier
import-undecided =
    { $count ->
        [one] { $count } ligne attend encore une décision.
       *[other] { $count } lignes attendent encore une décision.
    }
import-confirm-open = Confirmer l'import
import-confirm-title = Confirmer l'import
import-confirm-body = Élèves à créer : { $create }. Lignes ignorées : { $skip }. Les lignes en erreur sont ignorées. Ensuite, chaque fiche se corrige depuis sa page.
import-confirm-yes = Créer les fiches
import-cancel-open = Annuler l'import
import-cancel-title = Annuler l'import
import-cancel-body = Rien n'a été créé. Les données téléversées sont effacées.
import-cancel-yes = Annuler l'import
import-resume = Continuer
import-applying-note = L'import est en cours d'application. Vous pouvez partir et continuer plus tard, depuis n'importe quelle session.
import-done-title = L'import est terminé
import-cancelled-note = L'import a été annulé. Rien n'a été créé et les données téléversées ont été effacées.
import-purged-note = Les données téléversées ont été effacées à la fin de l'import ; seuls les résultats sont conservés.
import-outcome-pending = En attente
import-outcome-created = Créé
import-outcome-skipped = Ignoré
import-outcome-failed = Échec
import-row-status-pending = Non analysée
import-row-status-ready = Prête
import-row-status-needs-review = À vérifier
import-row-status-error = Erreur
import-count-students = Élèves créés
import-count-guardians = Responsables créés
import-count-linked = Responsables rattachés
import-count-links = Liens créés
import-count-skipped = Lignes ignorées
import-count-failed = Lignes en échec
import-issue-name-missing = Le nom est manquant.
import-issue-dob-invalid = La date de naissance n'est pas une date valide.
import-issue-dob-ambiguous = La date de naissance peut désigner deux dates. Choisissez l'écriture des dates et téléversez de nouveau, ou ignorez cette ligne.
import-issue-dob-serial = La date de naissance est un simple nombre, pas une date. Mettez la colonne au format date dans le tableur.
import-issue-sex-invalid = Le sexe est manquant ou n'est pas reconnu.
import-issue-phone-invalid = Un numéro de téléphone n'est pas valide.
import-issue-relationship-invalid = Un lien de parenté n'est pas reconnu.
import-issue-enrolled-on-invalid = La date d'inscription n'est pas valide ou est dans le futur.
import-issue-school-number-invalid = Le matricule contient des caractères non autorisés.
import-issue-school-number-taken = Ce matricule est déjà utilisé par un autre élève.
import-issue-school-number-in-file = Le même matricule figure à la ligne { $row }.
import-issue-no-guardian = L'élève n'a pas de responsable. Un mineur en a besoin d'un.
import-issue-dob-implausible = L'âge est inhabituel pour un élève.
import-issue-possible-duplicate = Peut-être le même élève que { $name }.
import-issue-duplicate-in-file = Le même élève figure à la ligne { $row }.
import-issue-phone-shared = Le numéro d'un responsable est aussi utilisé par un autre responsable. Décidez s'il s'agit de personnes différentes.
import-issue-phone-name-mismatch = Le numéro appartient au responsable { $name }, mais le nom est différent.
import-issue-email-in-use = Un e-mail est déjà utilisé par une autre personne : le responsable est donc créé sans lui.
import-proposal-student-existing = Ressemble à l'élève existant { $name }.
import-proposal-guardian-create = Responsable { $slot } : un nouveau responsable est créé.
import-proposal-guardian-link-existing = Responsable { $slot } : rattaché au responsable existant { $name }.
import-proposal-guardian-link-in-file = Responsable { $slot } : le même responsable qu'à la ligne { $row }.
import-proposal-guardian-create-shared = Responsable { $slot } : un nouveau responsable est créé (le numéro est partagé).
audit-action-import-started = Import commencé
audit-action-import-confirmed = Import confirmé
audit-action-import-completed = Import terminé
audit-action-import-cancelled = Import annulé

## Context switching, ending roles, account and audit: additions of user stories 4 and 5

account-session-client-web = Navigateur web
account-session-client-android = Application Android
account-session-client-ios = Application iPhone
account-session-client-mcp = Assistant IA (MCP)
account-mcp-title = Jetons d'accès assistant IA (MCP)
account-mcp-help = Créez un jeton d'accès lié à votre rôle de directeur pour connecter votre assistant IA à une seule école. Le jeton n'est affiché qu'une seule fois et peut être révoqué à tout moment.
account-mcp-school = École
account-mcp-label = Nom du jeton
account-mcp-label-placeholder = Ex. : Claude Desktop
account-mcp-expiry = Validité (en jours)
account-mcp-create = Créer un jeton d'accès
account-mcp-revoke = Révoquer le jeton
account-mcp-created-notice = Jeton créé. Copiez-le maintenant, il ne sera plus affiché :
account-mcp-revoked-notice = Jeton d'accès révoqué.
account-mcp-expires = Expire le
account-mcp-empty = Aucun jeton d'accès actif.
validation-mcp-token-label = Saisissez un nom de jeton (80 caractères maximum).
validation-mcp-token-expiry = Choisissez une validité entre 1 et 365 jours.
validation-language-unavailable = Cette langue n'est pas disponible dans vos écoles. Choisissez une langue de la liste.
validation-appearance-invalid = Choisissez une apparence de la liste : selon l'appareil, claire ou sombre.
validation-end-date-invalid = La date de fin ne peut pas être dans le futur ni précéder le début du rôle.
membership-end-not-active = Ce rôle ne peut pas être terminé car il n'est pas actif.
audit-filter-submit = Filtrer
audit-filter-clear = Effacer le filtre
audit-person-any = Toutes les personnes
audit-action-any = Toutes les actions
audit-actor-unknown = Inconnu
audit-action-invitation-created = Création d'une invitation
audit-action-invitation-resent = Nouvel envoi d'une invitation
audit-action-invitation-accepted = Invitation acceptée
audit-action-sessions-revoked = Fin de sessions
audit-action-person-updated = Modification d'une personne
audit-field-status = État
audit-field-ends-on = Date de fin
audit-field-role = Rôle
audit-field-revoked-sessions = Sessions terminées
audit-change-set = { $name } : { $to }
audit-change-from-to = { $name } : de { $from } à { $to }

## User stories 6 and 7: sensitive permissions, support grants and the operator console

admin-nav-label = Sections d'administration
grants-intro = Les permissions sensibles sont séparées, et personne n'en détient aucune automatiquement, sauf ce que l'école accorde. Une permission s'applique à la prochaine requête de la personne.
grant-ends-help = Le premier jour où la permission ne s'applique plus. Laissez vide si elle n'a pas de fin.
grant-revoke-body = La permission est retirée à son titulaire dès sa prochaine requête, et le motif est inscrit dans le journal d'audit.
grant-state-active = En vigueur
grant-state-expired = Expirée
grant-state-revoked = Révoquée
grant-scoped = Limitée à un groupe
grant-detail-reason = Motif : { $reason }
grant-detail-by = Accordée par { $name } le { $date }
grant-detail-by-default = Accordée avec le rôle le { $date }
grant-detail-ends = Se termine le { $date }
grant-detail-revoked = Révoquée le { $date } : { $reason }
grant-error-membership-ended = Le rôle de cette personne est terminé : on ne peut pas lui accorder de permission.
grant-error-not-applicable = Cette permission ne s'applique pas au rôle de cette personne.
grant-error-ends-past = La date de fin doit être dans le futur.
grant-error-already-granted = Cette personne a déjà cette permission.
grant-error-not-active = Cette permission est déjà expirée ou révoquée.
audit-field-permission = Permission
audit-field-route = Autorité
audit-field-ends-at = Date de fin
audit-field-operator = Opérateur de la plateforme
audit-field-starts-at = Début
audit-route-manage-roles = Gestion des rôles
audit-route-cover-desk = Bureau des remplacements
support-audit-link = Voir le journal des accès du support
ops-title = Console de la plateforme
ops-brand = Manbitna
ops-person = Opérateur
ops-account = Compte
ops-school-about = L'école
ops-health-title = État de l'école (30 derniers jours)
ops-health-email-sent = E-mails envoyés
ops-health-email-failed = E-mails en échec
ops-health-push-sent = Notifications envoyées
ops-health-push-failed = Notifications en échec
ops-health-queued = Tâches en attente
ops-health-stuck = Tâches bloquées
ops-nav-label = Sections de la console
ops-nav-schools = Écoles
ops-nav-usage = Consommation
ops-nav-push = Notifications push
ops-push-title = Suivi des notifications push
ops-push-intro = Compteurs uniquement : état d'envoi, appareils joignables et taux de clic. Aucun nom, contact ni contenu de message.
ops-push-period = Période
ops-push-days-1 = Dernières 24 heures
ops-push-days-7 = 7 derniers jours
ops-push-days-30 = 30 derniers jours
ops-push-school = École
ops-push-all-schools = Toutes les écoles
ops-push-apply = Appliquer
ops-push-kpis-title = Résumé
ops-push-kpi-sent = Envoyées
ops-push-kpi-opened = Ouvertes (taux de clic)
ops-push-kpi-failed = En échec
ops-push-kpi-expired = Jetons expirés
ops-push-kpi-skipped = Ignorées
ops-push-kpi-stuck = Bloquées en file
ops-push-reach-title = Joignabilité par rôle
ops-push-funnel-title = Entonnoir par événement et canal
ops-push-col-role = Rôle
ops-push-col-members = Membres actifs
ops-push-col-reachable = Avec appareil actif
ops-push-col-fcm = Android
ops-push-col-apns = iPhone
ops-push-col-web = Web Push
ops-push-col-event = Événement
ops-push-col-category = Catégorie
ops-push-col-channel = Canal
ops-push-col-sent = Envoyées
ops-push-col-opened = Ouvertes (taux de clic)
ops-push-col-failed = En échec
ops-push-col-expired = Expirées
ops-push-col-skipped = Ignorées
ops-push-empty = Aucune donnée push pour cette sélection.
ops-schools-title = Écoles
ops-schools-intro = Métadonnées des écoles seulement. Pour voir les dossiers d’une école, ouvrez un accès depuis sa page ; l’école en est informée.
ops-schools-empty = Aucune école.
ops-schools-search = Rechercher une école
ops-status-provisioning = En préparation
ops-status-active = Active
ops-status-suspended = Suspendue
ops-status-closed = Fermée
ops-support-none = Aucun accès de support
ops-school-detail-slug = Identifiant
ops-school-detail-status = Statut
ops-school-detail-created = Date de création
ops-school-no-grant = Vous ne pouvez pas consulter les dossiers de cette école. L'école doit vous accorder un accès de support limité dans le temps, pour un motif indiqué.
ops-back = Retour aux écoles
ops-usage-title = Consommation du service
ops-usage-intro = Limites gratuites quotidiennes. Une alerte apparaît à 70 pour cent ou plus d'une limite : c'est le signal de la décision de passer à l'offre supérieure.
ops-usage-col-metric = Mesure
ops-usage-col-day = Jour
ops-usage-col-value = Valeur
ops-usage-col-limit = Limite gratuite
ops-usage-col-percent = Part
ops-usage-col-status = État
ops-usage-alert = Alerte
ops-usage-ok = Dans la limite
ops-usage-none = Aucune valeur pour l'instant
ops-usage-alert-banner = La consommation « { $metric } » atteint { $percent } pour cent de la limite gratuite.
ops-usage-percent = { $percent } pour cent
ops-metric-worker-requests = Requêtes du Worker
ops-metric-hyperdrive-queries = Requêtes à la base de données
ops-metric-emails-sent = Courriels envoyés
ops-metric-queue-ops = Opérations de file
area-tuition-title = Frais de scolarité
area-tuition-empty = Le suivi des frais de scolarité n’est pas disponible dans cette version.
area-pay-title = Paie des enseignants
area-pay-empty = Le suivi de la rémunération des enseignants n’est pas disponible dans cette version.
area-back = Retour à l'accueil

## Staff, groups and timetable: foundation and calendar (feature 003)
action-edit = Modifier
problem-slot-clash = Ce créneau chevauche une réservation existante du groupe, de la salle ou de l'enseignant.
problem-teacher-not-assigned = Cet enseignant n'est pas affecté à ce groupe. Affectez-le d'abord.
problem-outside-teaching-days = Ce jour n'est pas un jour d'enseignement du programme du groupe.
problem-stale-revision = Quelqu'un d'autre a modifié ce créneau depuis votre lecture. Rechargez la page puis réessayez.
problem-timetable-stale = L'emploi du temps a changé depuis l'aperçu. Relisez l'aperçu avant de publier.
problem-capacity-exceeded = Le groupe dépasserait sa capacité. Indiquez un motif pour continuer.
problem-group-in-use = Ce groupe ne peut pas être archivé : il a des séances à partir d'aujourd'hui.
problem-session-not-editable = Cette séance ne peut plus être modifiée : elle a commencé, a eu lieu ou est verrouillée.
problem-session-has-marks = Cette séance ne peut pas être annulée : elle a des marques dans le registre.
problem-term-has-taught-sessions = Ce trimestre ne peut pas être raccourci : des séances déjà données seraient hors des nouvelles dates.
problem-teacher-inactive = Cet enseignant n'est pas en poste à cette date.
problem-draft-exists = Un brouillon d'emploi du temps est déjà ouvert. Publiez-le ou supprimez-le avant d'en créer un autre.
problem-not-a-draft = Cet élément n'est plus un brouillon et ne peut plus être modifié.
problem-timetable-started = Cet emploi du temps est déjà entré en vigueur et ne peut pas être retiré.
problem-timetable-overlap = La période de cet emploi du temps chevauche un autre emploi du temps publié du même type.
problem-enrolment-overlap = L'élève a déjà une inscription dans ce groupe qui chevauche ces dates.
problem-publication-blocked = La publication est bloquée tant que les points bloquants affichés ne sont pas réglés.
problem-page-body = Revenez à la page précédente, vérifiez les informations, puis réessayez.
session-status-scheduled = Planifiée
session-status-changed = Modifiée
session-status-cancelled = Annulée
session-status-taught = Donnée
sched-empty-years = Aucune année scolaire n'a encore été ajoutée.
sched-empty-terms = Aucun trimestre dans cette année pour l'instant.
sched-empty-exceptions = Aucun congé ni fermeture.
sched-empty-programmes = Aucun programme n'a encore été ajouté.
sched-empty-rooms = Aucune salle n'a encore été ajoutée.
sched-empty-staff = Aucun membre du personnel correspondant.
sched-empty-assignments = Aucun enseignant n'est affecté à ce groupe.
sched-empty-groups = Aucun groupe trouvé.
sched-empty-roster = Aucun élève dans ce groupe à cette date.
sched-empty-history = Aucun historique pour l'instant.
sched-empty-timetables = Aucun emploi du temps n'a encore été créé.
sched-empty-slots = Aucun créneau ce jour-là.
sched-empty-sessions = Aucune séance sur cette période.
sched-empty-changes = Aucune modification en attente de publication.
sched-reason-hint = Écrivez un motif d'au moins trois caractères. Il est conservé dans le journal d'audit.
calendar-title = Calendrier et structure
calendar-tabs-label = Sections du calendrier
calendar-tab-years = Années et trimestres
calendar-tab-exceptions = Congés et fermetures
calendar-tab-programmes = Programmes
calendar-tab-rooms = Salles
calendar-range = Du { $from } au { $to }
calendar-label = Libellé
calendar-first-day = Premier jour
calendar-last-day = Jusqu'au (dernier jour)
calendar-year-add = Ajouter une année scolaire
calendar-terms = Trimestres
calendar-term-add = Ajouter un trimestre
calendar-exceptions-help = Un congé ou une fermeture reste un brouillon jusqu'à sa publication depuis la page des brouillons.
calendar-exception-add = Ajouter un congé ou une fermeture
calendar-exception-draft = Enregistrer en brouillon
calendar-exception-kind = Type
calendar-exception-programme = Programme
calendar-all-programmes = Tous les programmes
calendar-kind-holiday = Congé
calendar-kind-closure = Fermeture
calendar-status-draft = Brouillon
calendar-status-published = Publié
calendar-status-withdrawn = Retiré
calendar-exception-discard = Supprimer le brouillon
calendar-exception-discard-title = Supprimer ce brouillon ?
calendar-exception-discard-body = Aucune séance n'est touchée. Le motif reste dans le journal d'audit.
calendar-programme-add = Ajouter un programme
calendar-programme-name = Nom du programme
calendar-programme-days = Jours d'enseignement
calendar-programme-days-help = Ne cochez rien pour les jours habituels de l'école : tous les jours sauf le week-end.
calendar-programme-default = jours habituels de l'école
calendar-programme-enabled = Programme activé
calendar-programme-enabled-help = Un programme désactivé n'accepte plus de nouveaux groupes ; les groupes existants continuent.
calendar-programme-disabled = Désactivé
calendar-room-add = Ajouter une salle
calendar-room-name = Nom de la salle
calendar-room-campus = Site
calendar-room-no-campus = Aucun site
calendar-room-archived = Archivée
calendar-notice-year-added = L'année scolaire a été ajoutée.
calendar-notice-year-saved = L'année scolaire a été enregistrée.
calendar-notice-term-added = Le trimestre a été ajouté.
calendar-notice-term-saved = Le trimestre a été enregistré.
calendar-notice-exception-drafted = Le brouillon a été enregistré.
calendar-notice-exception-saved = Le brouillon a été mis à jour.
calendar-notice-exception-discarded = Le brouillon a été supprimé.
calendar-notice-programme-added = Le programme a été ajouté.
calendar-notice-programme-saved = Le programme a été enregistré.
calendar-notice-room-added = La salle a été ajoutée.
calendar-notice-room-saved = La salle a été enregistrée.
calendar-notice-room-archived = La salle a été archivée.
calendar-error-date-invalid = Saisissez une date valide.
calendar-error-range-order = Le dernier jour ne peut pas précéder le premier jour.
calendar-error-term-overlap = Ce trimestre chevauche un autre trimestre de l'école.
calendar-error-term-outside-year = Le trimestre doit être compris dans les dates de l'année scolaire.
calendar-error-year-excludes-terms = Certains trimestres de l'année seraient hors des nouvelles dates.
calendar-error-label-taken = Un élément porte déjà ce libellé.
calendar-error-name-taken = Un élément actif porte déjà ce nom.
calendar-error-kind-invalid = Choisissez congé ou fermeture.
calendar-error-days-invalid = Choisissez des jours valides de la semaine.

staff-title = Personnel
staff-list-label = Liste du personnel
staff-add = Ajouter un membre du personnel
staff-add-title = Ajouter un membre du personnel
staff-search-label = Rechercher par nom
staff-filter-kind = Type
staff-filter-all-kinds = Tous les types
staff-filter-on = Actif le
staff-kind-regular = Permanent
staff-kind-occasional = Occasionnel
staff-kind-external = Externe
staff-kind-label = Type de contrat
staff-title-label = Intitulé du poste
staff-starts-label = Date de début
staff-ends-label = Jusqu'au (dernier jour)
staff-ends-help = Obligatoire pour le personnel occasionnel et externe.
staff-person-section = Personne
staff-person-search-label = Chercher une personne de l'école
staff-person-existing = Personne déjà enregistrée
staff-person-new = Nouvelle personne
staff-person-new-help = Choisissez une personne enregistrée, ou laissez le choix vide et saisissez une nouvelle personne.
staff-dates-open = Depuis le { $from }
staff-dates-range = Du { $from } au { $to }
staff-ended-chip = Terminé
staff-leaving-chip = Part bientôt
staff-no-account = Sans compte
staff-roles-label = Rôles dans le système
staff-groups-label = Groupes actuels
staff-no-groups = Aucun groupe
staff-other-employees = Autres employés
staff-detail-kind = Type
staff-detail-title = Intitulé
staff-detail-dates = Période de travail
staff-detail-roles = Rôles
staff-detail-ended-reason = Motif de fin
staff-detail-none = –
staff-tab-overview = Aperçu
staff-tab-groups = Groupes
staff-tab-availability = Disponibilités
staff-group-current = En cours
staff-group-ended = Terminé
staff-group-since = Depuis le { $from }
staff-group-range = Du { $from } au { $to }
staff-group-pupils =
    { $count ->
        [one] { $count } élève
       *[other] { $count } élèves
    }
staff-assignments = Affectations aux groupes
staff-change = Modifier
staff-end = Mettre fin au travail
staff-end-title = Mettre fin au travail de ce membre du personnel ?
staff-end-body = Ses affectations aux groupes se terminent le lendemain du dernier jour. Les séances suivantes gardent son nom et apparaissent dans la liste des séances sans enseignant.
staff-end-date = Dernier jour de travail
staff-availability = Disponibilités hebdomadaires
staff-availability-help = Laissez le tableau vide si les disponibilités ne sont pas déclarées : aucun avertissement ne sera alors affiché.
staff-availability-day = Jour
staff-availability-from = De
staff-availability-to = À
staff-availability-none = Disponibilités non déclarées.
staff-availability-save = Enregistrer les disponibilités
staff-availability-drag = Glissez sur des heures libres pour ajouter un créneau. Sélectionnez un créneau pour le modifier.
staff-availability-times = Horaires en chiffres
staff-availability-copy = Copier vers d’autres jours
staff-availability-delete = Supprimer
staff-availability-unsaved = Modifications non enregistrées
staff-availability-discard = Annuler
staff-availability-hold = Appuyez longuement puis glissez pour ajouter un créneau. Touchez un créneau pour le modifier.
staff-availability-add = Ajouter un créneau
staff-availability-edit = Modifier le créneau
staff-contact = Numéro de téléphone
staff-contact-none = Aucun numéro enregistré.
staff-contact-verified = Vérifié
staff-contact-unverified = Non vérifié
staff-contact-field = Numéro de téléphone
staff-contact-help = Au format local ou international. L'ancien numéro reste dans l'historique.
staff-contact-reason = Motif du changement de numéro
staff-contact-save = Enregistrer le numéro
staff-planned-end-reason = Durée limitée fixée à l'ajout
staff-notice-added = Le membre du personnel a été ajouté.
staff-add-without-login = Ajouter sans accès à l’application
staff-access-role = Rôle dans l’application
staff-access-help = Choisissez un rôle pour inviter cette personne à son adresse e-mail.
staff-invite-submitted = Employé ajouté et invitation envoyée.
staff-invite-held = Membre du personnel ajouté. L’invitation sera envoyée plus tard : la limite quotidienne d’e-mails est atteinte.
staff-invite-unconfirmed = Membre du personnel ajouté, mais l’envoi de l’invitation n’a pas pu être confirmé. Vérifiez l’invitation existante et renvoyez-la si nécessaire.
staff-invite-replayed = Le membre du personnel a déjà été ajouté. Vérifiez l’invitation existante avant de la renvoyer.
staff-invite-review = Vérifier l’invitation
staff-notice-saved = Les informations ont été enregistrées.
staff-notice-ended = Le travail a pris fin. Séances suivantes sans enseignant : { $count }.
staff-left-sessions = { $count } séances à venir portent encore le nom de cet enseignant et ont besoin d'un enseignant. La liste montre du { $from } au { $to }.
staff-left-sessions-show = Voir les séances
staff-no-assignments = Aucun groupe attribué pour l'instant.
staff-assign-group = Attribuer un groupe
staff-notice-availability = Les disponibilités ont été enregistrées.
staff-notice-contact = Le numéro de téléphone a été enregistré.
staff-error-end-required = La date de fin est obligatoire pour le personnel occasionnel et externe.
staff-error-end-order = Le dernier jour doit être après la date de début.
staff-error-end-later = La fin ne peut pas être repoussée au-delà de la date déjà fixée.
staff-error-end-before-start = La fin ne peut pas précéder le début.
staff-error-start-locked = La date de début d'un travail déjà commencé ne change pas.
staff-error-overlap = Cette personne a déjà une autre période de travail qui chevauche ces dates.
staff-error-window-day = Choisissez un jour valide de la semaine.
staff-error-window-order = L'heure de début doit précéder l'heure de fin.
staff-error-window-overlap = Deux plages se chevauchent le même jour.
staff-error-time-invalid = Saisissez une heure valide au format 08:30.
staff-me-title = Mes informations
staff-me-help = Ce sont vos informations uniquement : vous ne voyez pas celles de vos collègues.

groups-title = Groupes
groups-list-label = Liste des groupes
groups-add = Ajouter un groupe
groups-search-label = Rechercher par nom de groupe
groups-filter-term = Trimestre
groups-filter-programme = Programme
groups-filter-all-terms = Tous les trimestres
groups-filter-all-programmes = Tous les programmes
groups-filter-archived = Afficher les groupes archivés
groups-field-programme = Programme
groups-field-term = Trimestre
groups-field-label = Nom du groupe
groups-field-capacity = Capacité
groups-capacity-help = Facultatif. Ce n'est qu'un avertissement : on peut la dépasser avec un motif écrit.
groups-choose = Choisir…
groups-teachers-label = Enseignants
groups-count-plain = { $count } élèves
groups-col-students = Élèves
groups-count-of = { $count } sur { $capacity }
groups-full-chip = Complet
groups-archived-chip = Archivé
groups-fact-programme = Programme
groups-fact-term = Trimestre
groups-fact-capacity = Capacité
groups-fact-today = Élèves aujourd'hui
groups-capacity-none = Sans limite
groups-notice-created = Le groupe a été ajouté.
groups-notice-saved = Les informations du groupe ont été enregistrées.
groups-notice-archived = Le groupe a été archivé.
groups-notice-assigned = L'enseignant a été affecté au groupe.
groups-notice-assignment-ended = L'affectation de l'enseignant est terminée.
groups-notice-added = L'élève a été ajouté au groupe.
groups-notice-enrolment-ended = L'appartenance de l'élève au groupe est terminée.
groups-notice-transferred = L'élève a été transféré dans le nouveau groupe.
groups-change = Modifier le groupe
groups-archive = Archiver le groupe
groups-archive-title = Archiver ce groupe ?
groups-archive-body = Un groupe qui a des séances à partir d'aujourd'hui ne peut pas être archivé. Les listes et les registres passés restent inchangés.
groups-teachers-section = Enseignants
groups-assignment-open = { $name } : depuis le { $from }
groups-assignment-range = { $name } : du { $from } au { $to }
groups-assignment-end = Terminer l'affectation
groups-end-from = Premier jour non couvert
groups-end-from-help = Aujourd'hui ou plus tard. Les listes avant cette date ne changent pas.
groups-assign-title = Affecter un enseignant
groups-assign-staff = Enseignant
groups-assign-from = Commence le
groups-assign-button = Affecter l'enseignant
groups-roster-title = Liste des élèves
groups-roster-on = Liste à la date du
groups-roster-show = Afficher la liste
groups-roster-count = { $count } élèves le { $date }
groups-add-student-title = Ajouter un élève
groups-student-search = Rechercher un élève
groups-student-field = Élève
groups-add-from = Rejoint le groupe le
groups-capacity-warning = Le groupe est complet : { $count } sur { $capacity } à cette date. Écrivez un motif si vous voulez continuer.
groups-override-reason = Motif du dépassement de capacité
groups-add-button = Ajouter l'élève
groups-history-title = Historique des appartenances
groups-membership-open = { $name } : depuis le { $from }
groups-membership-range = { $name } : du { $from } au { $to }
groups-membership-transferred = Venu d'un autre groupe
groups-membership-reason = Motif
groups-membership-override = Motif du dépassement de capacité
groups-membership-end = Terminer l'appartenance
groups-transfer = Transférer
groups-transfer-title = Transférer un élève dans un autre groupe
groups-transfer-from = Groupe actuel
groups-transfer-to = Nouveau groupe
groups-transfer-date = Premier jour dans le nouveau groupe
groups-transfer-date-help = Aujourd'hui ou plus tard.
groups-transfer-stays = Dans { $group }, toutes les listes, séances et registres avant cette date restent inchangés. L'élève n'apparaît dans le nouveau groupe qu'à partir de cette date. Ses autres groupes ne changent pas.
groups-transfer-button = Transférer l'élève
groups-student-title = Groupes de { $name }
groups-student-empty = Cet élève n'a encore été ajouté à aucun groupe.
groups-teacher-title = Mes groupes
groups-teacher-empty = Aucun groupe ne vous est affecté aujourd'hui.
groups-teacher-roster-help = Noms des élèves uniquement.
groups-error-capacity = Saisissez un nombre entier positif ou laissez le champ vide.
groups-error-label-taken = Un groupe porte déjà ce nom pour ce programme et cette période.
groups-error-programme-disabled = Ce programme est désactivé : on n'y ajoute plus de groupes.
groups-error-assignment-overlap = Cet enseignant est déjà affecté au groupe sur une période qui chevauche ces dates.
groups-error-archived = Le groupe est archivé et n'accepte plus de changement.
groups-error-student-inactive = Un élève retiré ou diplômé ne peut pas être ajouté à un groupe.
groups-error-same-group = Choisissez un autre groupe que le groupe actuel.
groups-error-not-in-group = L'élève n'est pas dans ce groupe à cette date.
groups-error-end-before-start = La fin ne peut pas précéder le début.
groups-error-end-later = La fin ne peut pas être repoussée au-delà de la date déjà fixée.
students-tab-groups = Groupes

## The weekly timetable (feature 003, user story 4): versions, the editor, the preview and the publication
timetable-title = Emplois du temps hebdomadaires
timetable-section-current = Emploi du temps actuel
timetable-section-drafts = Brouillon
timetable-section-special = Emplois du temps de périodes spéciales
timetable-section-history = Historique
timetable-no-draft = Aucun brouillon ouvert.
timetable-no-special = Aucun emploi du temps de période spéciale.
timetable-new = Nouvel emploi du temps
timetable-create = Créer le brouillon
timetable-kind-regular = Ordinaire
timetable-kind-special = Période spéciale
timetable-status-draft = Brouillon
timetable-status-published = Publié
timetable-status-superseded = Remplacé par un plus récent
timetable-status-discarded = Supprimé
timetable-status-withdrawn = Retiré
timetable-field-kind = Type
timetable-field-label = Nom
timetable-field-from = Premier jour
timetable-field-from-help = Aujourd'hui ou plus tard.
timetable-field-to = Dernier jour
timetable-field-to-help = Obligatoire pour une période spéciale. Laissez vide pour un emploi du temps ordinaire.
timetable-field-source = Partir de
timetable-source-blank = Emploi du temps vide
timetable-dates-open = depuis le { $from }
timetable-dates-range = du { $from } au { $to }
timetable-slot-count = Créneaux : { $count }
timetable-notice-created = Le brouillon a été créé.
timetable-notice-saved = La modification a été enregistrée.
timetable-notice-discarded = Le brouillon a été supprimé.
timetable-notice-slot-added = Le créneau a été ajouté.
timetable-notice-slot-saved = Le créneau a été enregistré.
timetable-notice-slot-removed = Le créneau a été retiré du brouillon.
timetable-notice-published = L'emploi du temps a été publié.
timetable-notice-withdrawn = L'emploi du temps a été retiré.
timetable-change = Changer le nom ou les dates
timetable-discard = Supprimer le brouillon
timetable-discard-title = Supprimer le brouillon ?
timetable-discard-body = Le brouillon et ses créneaux sont supprimés. L'emploi du temps publié n'est pas touché.
timetable-withdraw = Retirer l'emploi du temps
timetable-withdraw-title = Retirer cet emploi du temps ?
timetable-withdraw-body = Il n'est pas encore entré en vigueur. Le précédent redevient en vigueur tel qu'il était, et les séances que celui-ci a créées sont retirées. Indiquez le motif.
timetable-fact-kind = Type
timetable-fact-dates = Période
timetable-fact-slots = Nombre de créneaux
timetable-days-title = Jours de la semaine
timetable-grid-label = Grille de la semaine
timetable-slot-add = Ajouter un créneau
timetable-slot-change = Modifier le créneau
timetable-slot-remove = Retirer
timetable-choose = Choisir…
timetable-none = Aucun
timetable-field-group = Groupe
timetable-field-day = Jour
timetable-field-start = De
timetable-field-end = À
timetable-field-teacher = Enseignant
timetable-field-room = Salle
timetable-assign-continue = Affecter cet enseignant et continuer
timetable-blocking-title = Points bloquants
timetable-blocking-help = Réglez ces points avant de publier l'emploi du temps.
timetable-warnings-title = Avertissements
timetable-warnings-help = Ces avertissements n'empêchent ni l'enregistrement ni la publication. Relisez-les avant de publier.
timetable-warning-teacher_outside_availability = Créneaux hors des disponibilités de l'enseignant : { $count }
timetable-warning-student_overlap = Élèves dans deux groupes qui ont cours en même temps : { $count }
timetable-warning-no_teacher = Créneaux sans enseignant : { $count }
timetable-warning-no_room = Créneaux sans salle : { $count }
timetable-warning-teacher_ends_during = Créneaux d'un enseignant dont le poste se termine pendant la période : { $count }
timetable-warning-group_term_ends = Créneaux d’un groupe dont la période d’activité se termine pendant cette période : { $count }
timetable-warning-outside_teaching_days = Créneaux un jour qui n'est plus un jour d'enseignement : { $count }
timetable-mark-teacher_outside_availability = Hors disponibilité
timetable-mark-student_overlap = Élèves en commun
timetable-mark-no_teacher = Sans enseignant
timetable-mark-no_room = Sans salle
timetable-mark-teacher_ends_during = Fin de poste
timetable-mark-group_term_ends = Fin du groupe
timetable-mark-outside_teaching_days = Jour non enseigné
timetable-clash-group = Le groupe { $name } a déjà cours { $day } { $time }.
timetable-clash-room = La salle { $name } est déjà prise { $day } { $time } par le groupe { $group }.
timetable-clash-teacher = L'enseignant { $name } est déjà affecté { $day } { $time } au groupe { $group }.
timetable-blocking-teacher_not_assigned = { $teacher } n'est pas affecté au groupe { $group } ({ $day } { $time }).
timetable-blocking-teacher_inactive = { $teacher } n'est pas en poste le premier jour de l'emploi du temps ({ $group }, { $day } { $time }).
timetable-blocking-slot_clash = Double réservation du groupe { $group } ({ $day } { $time }).
timetable-error-time-invalid = Écrivez l'heure sous la forme heures:minutes, par exemple 08:30.
timetable-error-time-order = L'heure de fin doit être après l'heure de début.
timetable-error-time-step = Choisissez une heure par pas de cinq minutes.
timetable-error-regular-open = Un emploi du temps ordinaire n'a pas de date de fin : la publication d'un plus récent y met fin.
timetable-error-group-term = La période d’activité du groupe ne recoupe pas celle de l’emploi du temps.
timetable-error-not-published = Seul un emploi du temps publié peut être retiré.
timetable-error-confirm-one-offs = Cette publication fera tomber { $count } changement(s) ponctuel(s) de séance. Confirmez pour continuer.
timetable-preview-title = Aperçu de la publication
timetable-preview-publish = Aperçu et publication
timetable-publish = Publier l'emploi du temps
timetable-preview-affected = Qui est concerné
timetable-preview-replaces = Remplace
timetable-preview-replaces-none = Rien : un nouvel emploi du temps commence
timetable-preview-students = Élèves
timetable-preview-guardians = Responsables
timetable-preview-teachers = Enseignants
timetable-preview-groups = Groupes
timetable-preview-changes = Changements de créneaux
timetable-preview-no-changes = Aucune différence de créneaux avec l'emploi du temps actuel.
timetable-preview-before = Avant
timetable-preview-after = Après
timetable-change-added = Ajouté
timetable-change-removed = Retiré
timetable-change-changed = Modifié
timetable-preview-people = Enseignants et groupes
timetable-preview-sessions = Séances
timetable-preview-create = Séances créées
timetable-preview-update = Séances modifiées
timetable-preview-withdraw = Séances retirées
timetable-preview-cancel = Séances annulées pour congé
timetable-preview-one-offs = Changements ponctuels conservés : { $kept }. Changements qui tombent parce que leur créneau n'existe plus : { $orphaned }.
timetable-preview-confirm-one-offs = Je confirme que les changements ponctuels dont le créneau n'existe plus sont abandonnés
publication-title = Historique des publications
publication-empty = Aucun emploi du temps n'a encore été publié.
publication-changes = Changements de séances
publication-by = Publié par { $name } le { $when }
publication-progress-pending = Génération des séances en cours…
publication-progress-until = Génération des séances en cours… faite jusqu'au { $date }
publication-progress-done = La génération des séances est terminée.
## 002 US4 et US5 : liens dans le temps, fiche du responsable, statut, historique, doublons

links-change-action = Modifier
links-end-action = Terminer
links-change-title = Modifier le lien de { $name }
links-end-title = Terminer le lien de { $name }
links-change-page-title = Modifier le lien d’un responsable avec l’élève { $name }
links-end-page-title = Terminer le lien d’un responsable avec l’élève { $name }
links-change-confirm = Enregistrer la modification
links-end-confirm = Terminer le lien
links-field-relationship = Lien de parenté
links-field-effective-on = Prend effet le
links-effective-help = Aujourd’hui ou plus tard. Le passé ne change pas.
links-field-ends-on = Premier jour où le lien ne s’applique plus
links-ends-help = Aujourd’hui ou plus tard. Le responsable perd l’accès à l’élève dès ce jour.
links-last-guardian-warning = C’est le dernier responsable actuel d’un élève inscrit. Après la fin du lien, l’élève apparaît dans la liste « Sans responsable ».
links-last-guardian-confirm = Je confirme : le lien se termine et l’élève reste sans responsable
links-last-guardian-banner = C’est le dernier responsable actuel de l’élève. Confirmez pour terminer le lien.
links-order-mismatch = Indiquez chaque responsable actuel une seule fois.
links-priority-today = Un changement d’ordre d’appel ne prend effet qu’à partir d’aujourd’hui.
links-order-stale = L’ordre des contacts a changé. Revenez à la liste actuelle et vérifiez-le avant d’enregistrer.
links-order-edit = Modifier l’ordre des contacts
links-move-up = Monter dans l’ordre d’appel
links-move-down = Descendre dans l’ordre d’appel
links-changed = Le lien a été modifié.
links-changed-scheduled = La modification est programmée. Sa date d’effet apparaît sous le responsable.
links-ended = Le lien est terminé.
links-reordered = L’ordre d’appel est enregistré.
links-effect-from = À partir du { $date } : { $effect }
links-effect-ends = Le lien se termine le { $date }
links-effect-relationship = Lien : { $who }
links-effect-payer-on =
    { $gender ->
        [female] { $who } : payeuse
       *[male] { $who } : payeur
    }
links-effect-payer-off =
    { $gender ->
        [female] { $who } : non payeuse
       *[male] { $who } : non payeur
    }
links-effect-attendance-on =
    { $gender ->
        [female] { $who } : reçoit les avis de présence
       *[male] { $who } : reçoit les avis de présence
    }
links-effect-attendance-off =
    { $gender ->
        [female] { $who } : ne reçoit plus les avis de présence
       *[male] { $who } : ne reçoit plus les avis de présence
    }
links-effect-charges-on =
    { $gender ->
        [female] { $who } : voit les frais
       *[male] { $who } : voit les frais
    }
links-effect-charges-off =
    { $gender ->
        [female] { $who } : ne voit pas les frais
       *[male] { $who } : ne voit pas les frais
    }
links-effect-priority =
    { $gender ->
        [female] Ordre d’appel de { $who } : { $priority }
       *[male] Ordre d’appel de { $who } : { $priority }
    }

problem-link-ended = Ce lien est terminé ou n’a plus de période ouverte.
problem-nothing-to-change = Rien ne change : les valeurs envoyées sont déjà celles en vigueur.
problem-email-in-use = Cette adresse e-mail est déjà celle d’une autre personne de l’école.
problem-duplicate-reviewed = Cette paire d’élèves a déjà été examinée.

guardians-section-details = Informations
guardians-section-children = Enfants
guardians-section-number = Numéro de téléphone
guardians-section-comms = Communication
guardians-section-verify = Vérification au bureau
guardians-section-correct = Corriger les informations
guardians-detail-language = Langue de contact
guardians-detail-email = E-mail
guardians-detail-none = Non renseigné
guardians-field-email = E-mail
guardians-invitation-link = Invitation et compte
guardians-no-children = Aucun enfant lié
guardians-saved = Les informations sont enregistrées.
guardians-number-change = Changer le numéro
guardians-number-change-confirm = Enregistrer le nouveau numéro
guardians-number-changed = Le numéro est changé. Le nouveau numéro n’est pas vérifié tant que le bureau ne l’a pas contrôlé.
guardians-number-unchanged = C’est déjà le numéro enregistré : rien n’a été écrit.
guardians-number-unverified-help = L’ancien numéro reste dans l’historique ; le nouveau n’est pas vérifié.
guardians-number-history = Numéros passés et actuel
guardians-number-open = { $number } depuis le { $from }
guardians-number-range = { $number } du { $from } au { $to }
guardians-number-empty = { $number } : corrigé le jour même ({ $from })
guardians-number-conflict = Ce numéro est déjà celui d’un autre responsable. Chacun garde ses liens et ses accès.
guardians-number-confirm-shared = Je confirme que ce numéro est partagé entre deux familles
guardians-shared-notice = Un autre responsable partage ce numéro :
guardians-verify-open = Enregistrer une vérification au bureau
guardians-verify-covers = Cette vérification couvre :
guardians-verify-identity = L’identité du responsable
guardians-verify-link = Le lien et le rôle de payeur
guardians-verify-number = Le numéro de téléphone actuel
guardians-verify-confirm = Enregistrer la vérification
guardians-verified = Vérification enregistrée : qui, quand et quel type de document. Le numéro du document n’est jamais enregistré.
guardians-correct-open = Modifier le nom, la langue et l’e-mail

status-activate = Activer l’inscription
status-decline = Refuser la demande
status-withdraw = Enregistrer le départ
status-graduate = Enregistrer la fin d’études
status-reenrol = Réinscrire
status-activate-title =
    { $gender ->
        [female] Activer l’inscription de l’élève { $name }
       *[male] Activer l’inscription de l’élève { $name }
    }
status-decline-title =
    { $gender ->
        [female] Refuser la demande de l’élève { $name }
       *[male] Refuser la demande de l’élève { $name }
    }
status-withdraw-title =
    { $gender ->
        [female] Départ de l’élève { $name }
       *[male] Départ de l’élève { $name }
    }
status-graduate-title =
    { $gender ->
        [female] Fin d’études de l’élève { $name }
       *[male] Fin d’études de l’élève { $name }
    }
status-reenrol-title =
    { $gender ->
        [female] Réinscrire l’élève { $name }
       *[male] Réinscrire l’élève { $name }
    }
status-activate-body =
    { $gender ->
        [female] Un responsable actuel est nécessaire, sauf si l’élève est adulte.
       *[male] Un responsable actuel est nécessaire, sauf si l’élève est adulte.
    }
status-decline-body =
    { $gender ->
        [female] L’élève est archivée et son dossier est conservé.
       *[male] L’élève est archivé et son dossier est conservé.
    }
status-withdraw-body =
    { $gender ->
        [female] Les appartenances ouvertes aux groupes se terminent et l’élève quitte les listes actuelles. Les registres, avis et reçus passés restent tels quels.
       *[male] Les appartenances ouvertes aux groupes se terminent et l’élève quitte les listes actuelles. Les registres, avis et reçus passés restent tels quels.
    }
status-graduate-body =
    { $gender ->
        [female] Les appartenances ouvertes aux groupes se terminent ; l’élève est archivée et son dossier reste.
       *[male] Les appartenances ouvertes aux groupes se terminent ; l’élève est archivé et son dossier reste.
    }
status-reenrol-body =
    { $gender ->
        [female] Le même dossier, le même numéro d’élève et les mêmes responsables sont utilisés. Un responsable actuel est nécessaire, sauf si l’élève est adulte.
       *[male] Le même dossier, le même numéro d’élève et les mêmes responsables sont utilisés. Un responsable actuel est nécessaire, sauf si l’élève est adulte.
    }
status-activate-confirm = Activer l’inscription
status-decline-confirm = Refuser la demande
status-withdraw-confirm = Confirmer le départ
status-graduate-confirm = Confirmer la fin d’études
status-reenrol-confirm = Confirmer la réinscription
status-field-effective-on = Date d’effet
status-effective-help = Aujourd’hui ou plus tôt, et pas avant le dernier changement de statut.
status-changed = Le statut est changé.
students-reenrol-action =
    { $gender ->
        [female] Réinscrire l’élève
       *[male] Réinscrire l’élève
    }
students-tab-history = Historique
students-adult-chip = Apprenant adulte

history-empty = Aucun événement pour l’instant.
history-more = Plus
history-reason = Motif
history-periods-title = Périodes d’inscription
history-period-open = Inscrit depuis le { $from }
history-period-ended = Période d’inscription du { $from } au { $to } ({ $status })
history-student-created =
    { $gender ->
        [female] Élève enregistrée avec le statut { $status }
       *[male] Élève enregistré avec le statut { $status }
    }
history-status-changed =
    { $gender ->
        [female] Statut de l’élève changé de { $from } à { $to }
       *[male] Statut de l’élève changé de { $from } à { $to }
    }
history-link-created = { $name } ajouté comme responsable ({ $relationship })
history-link-changed = Nouvelle période du lien de { $name } ({ $relationship }) { $flags }
history-link-reordered = Ordre d’appel de { $name } : { $priority }
history-link-ended = Lien de { $name } terminé ({ $relationship })
history-number-added = Numéro ajouté pour { $name }, se terminant par { $number }
history-number-changed = Numéro de { $name } changé pour un numéro se terminant par { $number }
history-verified = Le bureau a vérifié { $covers } de { $name } sur document : { $document }
history-covers-identity = l’identité
history-covers-relationship = le lien et le rôle de payeur
history-covers-number = le numéro
history-group-joined =
    { $gender ->
        [female] Entrée dans le groupe { $group }
       *[male] Entré dans le groupe { $group }
    }
history-group-left =
    { $gender ->
        [female] Sortie du groupe { $group }
       *[male] Sorti du groupe { $group }
    }
reason-enrolment = Inscription
reason-import = Import
reason-added = Ajout d’un responsable
reason-reorder = Changement de l’ordre d’appel
reason-duplicate = Doublon
reason-adult-learner = Apprenant adulte
reason-confirmed-distinct-at-enrolment = Confirmé à l’inscription : deux personnes différentes

duplicates-title = Doublons possibles
duplicates-intro = Paires d’élèves de même date de naissance et de noms identiques ou proches, que personne n’a examinées. L’examen est consultatif : il n’y a pas de fusion et aucun ancien dossier n’est modifié.
duplicates-empty = Aucune paire en attente d’examen.
duplicates-basis-same = Même nom et même date de naissance
duplicates-basis-similar = Noms proches et même date de naissance
duplicates-distinct = Ce ne sont pas la même personne
duplicates-archive-first = Le premier dossier est un doublon
duplicates-archive-second = Le second dossier est un doublon
duplicates-resolved = L’examen est enregistré.

students-groups-full = Historique complet des groupes

## Modifications ponctuelles, congés et emplois du temps personnels (feature 003, US5 et US6)
changes-title = Brouillons à publier
changes-drafts-link = Brouillons à publier
changes-drafts-count-label = brouillons en attente
changes-drafts-waiting = { $count } brouillons attendent d'être publiés.
changes-new-session = Ajouter une séance supplémentaire
changes-new-title = Ajouter une séance supplémentaire
changes-change-session = Modifier
changes-change-title = Modifier une séance
changes-form-title = Qu'est-ce qui change ?
changes-choose-group = Choisir un groupe
changes-no-teacher = Aucun enseignant
changes-no-room = Aucune salle
changes-discard = Abandonner
changes-draft-action = Enregistrer le brouillon
changes-error-empty = Choisissez au moins un brouillon à publier.
changes-error-nothing = Rien n'a changé dans cette séance.
changes-help-fields = Changez la salle, l'heure ou l'enseignant. Tout ce que vous changez s'applique ensemble.
changes-notify-families = Prévenir les parents
changes-notify-help = Les enseignants concernés sont toujours prévenus. L'avis indique le groupe, le jour, l'heure et la salle, sans le motif.
change-notice-holiday-title = Congé : { $label }
change-notice-holiday-day = Pas de cours le { $from } : « { $label } ».
change-notice-holiday-days = Pas de cours du { $from } au { $to } : « { $label } ».
choice-room-archived = { $name } (archivée)
choice-teacher-left = { $name } (parti)
changes-error-outside-term = La date est en dehors de la période d’activité du groupe.
changes-exception-withdraw = Retirer
changes-exception-withdraw-title = Retirer ce congé ou cette fermeture ?
changes-exception-withdraw-body = Les séances qu'il a annulées reviennent, sauf si elles ont déjà commencé. Le motif est conservé dans le journal d'audit.
changes-exceptions-edit = Modifier les brouillons dans le calendrier
changes-field-kind = Que voulez-vous faire ?
changes-field-room = Salle
changes-field-teacher = Enseignant
changes-field-group = Groupe
changes-field-date = Date
changes-field-start = Heure de début
changes-field-end = Heure de fin
changes-help-room = Utilisée pour un changement de salle. Choisissez « Aucune salle » pour l'enlever.
changes-help-teacher = Utilisé pour un changement d'enseignant. Choisissez « Aucun enseignant » pour laisser la séance sans enseignant.
changes-help-time = Utilisée pour un changement d'horaire, par pas de 5 minutes.
changes-kind-room = Changer la salle
changes-kind-time = Changer l'horaire
changes-kind-teacher = Changer l'enseignant
changes-kind-cancel = Annuler la séance
changes-kind-restore = Rétablir la séance
changes-kind-add = Séance supplémentaire
changes-notice-drafted = La modification est enregistrée en brouillon. Rien n'est publié tant que vous ne la publiez pas.
changes-notice-discarded = Le brouillon est abandonné.
changes-notice-published = Les modifications sont publiées.
changes-preview-action = Aperçu et publication
changes-preview-title = Aperçu de la publication
changes-preview-items = Ce qui sera publié
changes-preview-period = Période
changes-preview-updated = Séances modifiées ou rétablies
changes-preview-cancelled = Séances annulées
changes-preview-created = Séances ajoutées
changes-publish-action = Publier maintenant
changes-reason-line = Motif : { $reason }
changes-section-sessions = Modifications de séances
changes-section-exceptions = Congés et fermetures
changes-summary-room = Salle : { $room }
changes-summary-room-none = Aucune salle
changes-summary-time = Nouvel horaire : { $time }
changes-summary-teacher = Enseignant : { $name }
changes-summary-teacher-none = Aucun enseignant
changes-summary-cancel = Annuler la séance
changes-summary-restore = Rétablir la séance
changes-summary-add = Séance supplémentaire à { $time }, salle : { $room }, enseignant : { $name }
sessions-title = Séances
sessions-week-view = Calendrier hebdomadaire des séances
sessions-list-view = Liste des séances
sessions-filter = Filtres
sessions-filter-apply = Afficher les séances
sessions-field-from = Du
sessions-field-to-help = Dernier jour affiché, 31 jours au plus.
sessions-field-group = Groupe
sessions-field-teacher = Enseignant
sessions-field-room = Salle
sessions-field-status = Statut
sessions-all-groups = Tous les groupes
sessions-all-teachers = Tous les enseignants
sessions-all-rooms = Toutes les salles
sessions-all-statuses = Tous les statuts
today-title = Séances du jour
today-groups = Groupes qui se réunissent aujourd'hui
today-groups-count = { $count } groupes se réunissent aujourd'hui.
today-needs-teacher = Besoin d'un enseignant
today-needs-count = { $count } séances ont besoin d'un enseignant.
today-needs-none = Chaque séance d'aujourd'hui a un enseignant.
today-counts = { $scheduled } prévues, { $changed } modifiées, { $cancelled } annulées
today-empty = Aucun groupe ne se réunit aujourd'hui.
today-all-sessions = Toutes les séances du jour
schedule-chip-changed = Modifiée
schedule-chip-cancelled = Annulée
schedule-chip-extra = Supplémentaire
schedule-mark-room = { $room } au lieu de { $usual }
schedule-mark-room-new = { $room } (pas de salle habituelle)
schedule-mark-room-removed = Aucune salle au lieu de { $usual }
schedule-mark-moved = Déplacée du { $date }
schedule-mark-time = { $time } au lieu de { $usual }
schedule-mark-teacher = Enseignant { $name } au lieu de { $usual }
schedule-mark-teacher-new = Enseignant { $name }
schedule-mark-teacher-removed = Aucun enseignant au lieu de { $usual }
schedule-cancel-note = Motif : { $note }
schedule-cancel-absence = L'enseignant est absent
schedule-banner-holiday = Congé : { $label }
schedule-banner-closure = Fermeture : { $label }
schedule-needs-unassigned = Aucun enseignant
schedule-needs-teacher-ended = L'enseignant est parti
schedule-no-room = Aucune salle
schedule-no-teacher = Aucun enseignant
schedule-next-on = Prochaine séance : { $date }
schedule-week-link = Emploi du temps de la semaine
schedule-week-nav = Semaines
schedule-week-prev = Semaine précédente
schedule-week-next = Semaine suivante
schedule-week-label = Semaine du { $from } au { $to }
schedule-week-back = Revenir à cette semaine
schedule-teacher-title = Mon emploi du temps
schedule-teacher-empty = Vous n'avez aucune séance cette semaine.
schedule-family-title = Emploi du temps des cours
schedule-family-empty = Aucune séance cette semaine.
schedule-family-no-child = Aucun enfant n’est lié à votre compte aujourd’hui.
schedule-error-window = La période doit durer de un à 31 jours.
## 019 timetables where you look for them
subject-timetable-action = Emploi du temps
nav-children-timetable = Emplois du temps des enfants
subject-week-title-group = Emploi du temps de { $name }
subject-week-title-teacher = Emploi du temps de l'enseignant { $name }
subject-week-title-student = Emploi du temps de { $name }
subject-week-title-room = Emploi du temps de { $name }
subject-week-inactive = Ceci n'est plus actif. L'emploi du temps s'affiche pour les semaines où il l'était.
subject-week-empty = Aucune séance cette semaine.
subject-week-add-help = La séance s'ajoute au brouillon de l'emploi du temps et n'apparaît ici qu'une fois publiée.
subject-week-versions = Version de l’emploi du temps
subject-week-in-force = Emploi du temps en vigueur
subject-week-draft = Brouillon
subject-week-draft-label = { $name } (début le { $start })
subject-week-overlap = Chevauchement
subject-week-other = Autres emplois du temps
subject-week-in-force-now = En vigueur
subject-week-draft-starts = Brouillon · commence le { $start }
subject-week-draft-warning = Brouillon non publié · à partir du { $start }
subject-week-child = Enfant
## 013 week tables and timetables page

wg-current-week = Semaine actuelle
wg-choose-day = Choisir un jour
wg-time-axis = Heure
wg-today = Aujourd’hui
wg-rest-day = Repos hebdomadaire
wg-day-empty = Aucun cours
wg-partial-closure = { $name } (programme { $programme })
wg-cancelled = Annulé
wg-room-changed = Salle modifiée
wg-time-changed = Horaire modifié
wg-cover = Remplacement
wg-substitute = Enseignant modifié
wg-session-details = Détails du cours
wg-overflow =
    { $count ->
        [one] Un cours, voir les détails
       *[other] { $count } cours, voir les détails
    }
tt-in-force = Emploi du temps en vigueur
tt-no-current = Aucun emploi du temps en vigueur.
tt-preparing = En préparation
tt-no-draft = Aucun brouillon en préparation.
tt-periods = Périodes spéciales et dates à venir
tt-no-periods = Aucune période spéciale ni emploi du temps à venir.
tt-past = Emplois du temps précédents
tt-history-log = Historique des publications
tt-prepare = Préparer un emploi du temps
tt-changed-none = Rien n’est encore modifié
tt-changed = Modifications : { $count }
tt-hours = Heures de cours
tt-hours-help = Changez les heures ici : tous les cours suivent, chaque jour.
tt-taken-by = L’heure est prise : { $who }
tt-hours-overlap = Ces deux heures se chevauchent : { $first } et { $second }.
tt-full = Voir l’emploi du temps complet
tt-preview = Aperçu avant publication
tt-source-current = Copie de l’emploi du temps en vigueur : { $name }
tt-source-copy = Copie de : { $name }
tt-source-unknown = Copie d’un emploi du temps précédent
tt-source-blank = Emploi du temps vide
tt-no-source = Aucun emploi du temps en vigueur, commencez avec un brouillon vide.
tt-regular-draft = Un brouillon régulier existe. Continuez-le ou préparez une période spéciale.
tt-continue-draft = Continuer le brouillon
tt-scheduled = Planifié
tt-stats = { $sessions } · { $groups }
tt-weekly-count =
    { $count ->
        [one] { $count } cours hebdomadaire
       *[other] { $count } cours hebdomadaires
    }
tt-group-count =
    { $count ->
        [one] { $count } groupe
       *[other] { $count } groupes
    }
tt-since = En vigueur depuis le { $date }
tt-reference-week = Aperçu des jours de cette semaine, pas de séances datées.

## Demo school (feature 010): the entrance, the demo bar and the demo's refusals

demo-title = École de démonstration
demo-entrance-title = Essayez l'école Manbitna
demo-entrance-intro = Voici une école de démonstration entièrement fictive. Choisissez un rôle pour y travailler comme si vous en faisiez partie : chaque visiteur a sa propre copie, que personne d'autre ne voit.
demo-entrance-warning = Ne saisissez aucune donnée personnelle réelle. Tout ici est fictif, et votre copie est effacée après 7 jours sans utilisation.
demo-entrance-pick = Choisissez un rôle
demo-entrance-continue = Vous avez une copie de l'école. Choisissez un rôle pour reprendre là où vous vous étiez arrêté.
demo-entrance-ended = Votre copie de l'école de démonstration a pris fin. Choisissez un rôle pour en commencer une nouvelle.
demo-entrance-busy = L'école de démonstration est très sollicitée en ce moment. Réessayez dans quelques instants.
demo-entrance-limited = Vous avez créé beaucoup de copies en une heure. Réessayez dans quelques instants.
demo-entrance-unknown = Ce rôle n'est pas disponible. Choisissez un rôle dans la liste.
demo-entrance-language = Langue
demo-entrance-roles = Rôles
demo-persona-director = La directrice
demo-persona-administrator = L'administrateur
demo-persona-finance_officer = La responsable financière
demo-persona-teacher = L'enseignante
demo-persona-guardian = La responsable légale
demo-persona-student = L'élève
demo-persona-adult_learner = L'apprenant adulte
demo-persona-director-line = Elle dirige l'école : calendrier, personnel, groupes, emploi du temps et droits de chacun.
demo-persona-administrator-line = Il inscrit les élèves, importe les listes, organise les groupes et suit les familles.
demo-persona-finance_officer-line = Elle peut consulter l’annuaire des élèves dans les limites de son rôle financier.
demo-persona-teacher-line = Elle ne voit que ses trois groupes, son emploi du temps et ses élèves.
demo-persona-guardian-line = Elle voit ses deux enfants : leur emploi du temps et leurs dossiers, et personne d'autre.
demo-persona-student-line = Il ne voit que son emploi du temps, ses groupes et son propre dossier.
demo-persona-adult_learner-line = Apprenant adulte, responsable de lui-même : il voit son emploi du temps et son dossier.
demo-bar-label = École de démonstration
demo-bar-warning = Ne saisissez aucune donnée réelle
demo-bar-role = Changer de rôle
demo-bar-role-go = Aller
demo-bar-menu = Menu de l'école de démonstration
demo-bar-start-over = Recommencer
demo-start-over-title = Recommencer ?
demo-start-over-body = Votre copie actuelle est effacée avec tous ses changements, et une nouvelle copie de l'école est créée avec le même rôle.
demo-start-over-confirm = Recommencer
demo-invitation-notice = L'acceptation des invitations n'est pas disponible dans l'école de démonstration. Choisissez un rôle depuis la page d'accueil pour l'essayer.
demo-invitation-home = Retour à l'école de démonstration

## École de démonstration : la boîte de démonstration, les choses à essayer et les imports d'exemple (fonctionnalité 010, US4 à US6)
demo-bar-mailbox = Boîte de démonstration
demo-mailbox-title = Boîte de démonstration
demo-mailbox-intro = Les messages que l'école aurait envoyés apparaissent ici, du plus récent au plus ancien. Rien n'est jamais envoyé depuis l'école de démonstration.
demo-mailbox-empty = Aucun message pour le moment.
demo-mailbox-empty-detail = Invitez une personne à un rôle, et son invitation apparaîtra ici.
demo-mailbox-message = Message
demo-mailbox-to = À
demo-mailbox-kind = Type
demo-mailbox-time = Heure
demo-mailbox-time-unavailable = Heure indisponible
demo-mailbox-kind-invitation = Invitation
demo-mailbox-kind-sign-in-code = Code de connexion
demo-try-title = À essayer
demo-try-intro = Choisissez un rôle ci-dessus, puis ouvrez « À essayer » dans la barre de démonstration pour aller directement à ces pages.
demo-try-bar = À essayer
demo-try-today = Voir les séances du jour et ce qui demande de l'attention
demo-try-enrol = Inscrire un élève avec deux responsables
demo-try-import = Importer une liste depuis un fichier d'exemple
demo-try-duplicates = Examiner les élèves en double possibles
demo-try-groups = Ouvrir un groupe et déplacer un élève dans un autre groupe
demo-try-timetable = Ouvrir l'emploi du temps de la semaine
demo-try-invite = Inviter un enseignant, puis lire l'invitation dans la boîte de démonstration
demo-try-audit = Lire le journal de ce qui a été fait
demo-try-tuition = Ouvrir l'espace des frais de scolarité
demo-try-students = Parcourir l'annuaire des élèves
demo-try-my-week = Voir ma semaine
demo-try-my-groups = Ouvrir mes groupes
demo-try-my-record = Ouvrir ma fiche de personnel
demo-try-home-children = Voir mes enfants
demo-try-profile = Ouvrir mon profil
demo-import-title = Listes d'exemple
demo-import-intro = L'école de démonstration n'importe que ses listes d'exemple : choisissez-en une pour l'importer dans votre copie. Vos propres fichiers sont refusés, aucune donnée réelle n'entre.
demo-import-sample-csv = Importer la liste d'exemple (CSV)
demo-import-sample-xlsx = Importer la liste d'exemple (tableur)
demo-import-sample-semicolon = La liste d'exemple (CSV à points-virgules)
demo-import-sample-windows = La liste d'exemple (CSV en Windows-1256)
demo-import-only-samples = L'école de démonstration n'importe que ses listes d'exemple. Choisissez l'un des fichiers d'exemple.
ops-demo-title = L'école de démonstration
ops-demo-live = Copies actives : { $count }
ops-demo-col-created = Copies créées
ops-demo-col-erased = Copies effacées
ops-demo-col-busy = Refusées : démo pleine
ops-demo-col-limited = Refusées : limite par adresse
ops-demo-none = Aucune copie n'a encore été faite.
## Absence des enseignants, remplacement et présence des élèves : textes communs (fonctionnalité 004)
problem-scan-id-reused = Ce scan a déjà été envoyé avec un contenu différent.
problem-batch-id-reused = Ce lot a déjà été envoyé avec un contenu différent. Réessayez avec un nouveau lot.
problem-session-cancelled = Cette séance est annulée : aucune présence n'y est saisie.
problem-session-in-future = Cette séance n'a pas encore commencé : sa présence ne peut pas être saisie.
problem-no-register-for-session = Il n'y a pas de registre pour cette séance. Le registre quotidien est rattaché à la première séance du groupe dans la journée.
problem-register-submitted = Ce registre a déjà été envoyé et ne peut plus être modifié. Enregistrez une correction en indiquant le motif.
problem-register-not-submitted = Le registre n'est pas encore envoyé : on ne corrige qu'un registre envoyé.
problem-roster-incomplete = Des élèves de la liste n'ont pas de marque. Complétez les marques puis envoyez le registre.
problem-correction-window-closed = Le délai de correction de ce registre est écoulé. Demandez à l'administration de le corriger.
problem-cover-access-ended = Votre remplacement de cette séance est terminé : vous ne pouvez plus ouvrir sa liste d'élèves.
problem-mark-changed = La marque de cet élève a changé depuis que vous l'avez vue. Consultez la marque actuelle puis réessayez.
register-excuse-refused = Vous ne pouvez pas changer « { $absent } » en « { $excused } ». Demandez-le à l'administration.
problem-absence-overlaps = Une autre absence de cet enseignant chevauche la période saisie.
problem-absence-status-invalid = L'état actuel de l'absence ne permet pas cette action.
problem-late-reason-required = L'absence est saisie après son début. Indiquez pourquoi elle est saisie en retard.
problem-reason-required = Indiquez un motif pour continuer.
problem-cover-conflict = Quelqu'un d'autre a pris une décision pour cette séance avant vous. Consultez la décision actuelle puis réessayez.
problem-substitute-unavailable = Cet enseignant ne peut pas être affecté à la séance : il est absent, inactif à cette date ou c'est l'enseignant absent lui-même.
problem-override-reason-required = Cet enseignant est occupé ou hors de ses disponibilités déclarées. Indiquez un motif pour l'affecter.
problem-guardian-link-ended = Ce responsable n'a plus de lien en cours avec l'élève : il ne peut pas être appelé.
problem-outcome-already-recorded = Le résultat de cet appel est déjà enregistré. Enregistrez un nouvel appel si l'enregistrement est erroné.
mark-present = Présent
mark-absent = Absent
mark-late = En retard
mark-excused = Absent excusé
mark-excused-short = Excusé
mark-unmarked = Non marqué
register-status-untouched = Pas commencé
register-not-started = Appel pas encore commencé
register-status-in-progress = En cours
register-status-submitted = Envoyé
sync-saved-local = Enregistré sur ce téléphone, pas encore reçu par l'école
sync-sending = Envoi en cours…
sync-sent = Reçu par l'école à { $time }
sync-failed = L'envoi a échoué. Les marques restent enregistrées sur ce téléphone.
sync-submitted-local = Registre envoyé depuis ce téléphone, pas encore reçu par l'école
sync-retry = Réessayer
offline-issue-title = Impossible de joindre l'école
offline-issue-offline = Ce téléphone n'est pas connecté à Internet. Vérifiez la connexion, puis réessayez.
offline-issue-timeout = L'école n'a pas répondu à temps. Réessayez dans un instant.
offline-issue-server = Le service de l'école n'est pas disponible pour le moment. Réessayez dans un instant.
offline-issue-unrecognized = Une réponse inattendue est arrivée. Si le Wi-Fi demande de se connecter, ouvrez-le d'abord, puis réessayez.
offline-banner = Pas de connexion à l'école : l'écran montre ce qui est enregistré sur ce téléphone, et les nouvelles marques y restent jusqu'à leur arrivée.
offline-signout-title = Des marques ne sont pas arrivées à l'école
offline-signout-all-unconfirmed = L’école n’a pas confirmé la déconnexion de tous les appareils. Réessayez une fois en ligne ou déconnectez uniquement ce téléphone.
offline-signout-unknown = Ce téléphone ne peut pas vérifier que l’école a reçu toutes les présences. La déconnexion effacera celles qui ne sont enregistrées qu’ici. Annulez pour les garder et vérifier d’abord le registre.
offline-signout-body =
    { $count ->
        [one] Une marque est enregistrée uniquement sur ce téléphone et n'est pas arrivée à l'école. La déconnexion la supprime du téléphone.
       *[other] { $n } marques sont enregistrées uniquement sur ce téléphone et ne sont pas arrivées à l'école. La déconnexion les supprime du téléphone.
    }
offline-signout-confirm = Les supprimer et se déconnecter
offline-ended-role-body = Les marques de { $group } du { $date } ne sont pas arrivées à l'école avant la fin de ce rôle. Transmettez-les au secrétariat de l'école, puis supprimez-les de ce téléphone.
offline-ended-role-discard = Les supprimer de ce téléphone
attendance-labels-error-key = Seul le libellé des quatre marques peut être changé : présent, absent, en retard et absent excusé.
attendance-labels-error-length = Le libellé dépasse la longueur permise (24 caractères).
attendance-settings-error-window = Le délai de correction va de { $min } à { $max } jours d'enseignement.
attendance-settings-error-grace = Le délai de saisie après la fin de la séance va de { $min } à { $max } minutes.
attendance-settings-error-cutoff = Saisissez une heure, par exemple 10:00.
attendance-settings-check-in-title = Présence par carte élève
attendance-settings-self-check-in = Les enseignants et le secrétariat scannent les cartes des élèves
attendance-settings-arrival-notifications = Prévenir les responsables à l’arrivée
attendance-settings-check-in-lead = Minutes avant le début où le scan est accepté
attendance-settings-error-check-in-lead = Le délai va de { $min } à { $max } minutes.
attendance-settings-error-excuse-roles = Seuls l'administrateur et l'enseignant peuvent être autorisés à convertir une absence en absence excusée.

## Feature 004 US1: absences and attendance settings
absence-view-upcoming = À venir
register-view-todo = À faire
register-view-sent = Envoyés
register-view-upcoming = À venir
register-view-closed = Clôturés
register-closed-note = Le délai pour remplir ce registre est passé. L'administration s'en charge.
register-closed-short = délai passé, l'administration s'en charge
absence-my-title = Mes absences
absence-office-title = Absences des enseignants
absence-new-title = Signaler une absence
absence-on-behalf-title = Saisir une absence pour un enseignant
absence-detail-title = Détail de l'absence
absence-status-reported = Signalée
absence-status-confirmed = Confirmée
absence-status-withdrawn = Retirée
absence-field-teacher = Enseignant
absence-field-starts = Début de l'absence
absence-field-ends = Fin de l'absence
absence-field-reason = Motif (facultatif)
absence-reason-hint = N'indiquez aucun détail médical ou de santé.
absence-field-late-reason = Motif de la saisie tardive
absence-field-change-reason = Motif de la modification
absence-field-withdraw-reason = Motif du retrait
absence-action-report = Envoyer le signalement
absence-action-save = Enregistrer
absence-action-confirm = Confirmer l'absence
absence-action-withdraw = Retirer l'absence
absence-action-amend = Modifier l'absence confirmée
absence-action-decide = Décider
absence-on-behalf-note = Saisie par { $by }
absence-entered-late-note = Saisie après le début
absence-reported-by = Signalée par { $by }
absence-whole-day = { $day } · toute la journée
absence-range = du { $from } au { $to }
absence-field-period = Période d'absence
absence-record = Enregistrer une absence
absence-day-all = Toute la journée
absence-day-tomorrow = Demain
absence-teacher-required = Choisissez l'enseignant.
absence-late-reason-hint = Obligatoire si une séance concernée a déjà commencé.
absence-confirmed-by = Confirmée par { $by }
absence-affected-title = Séances concernées
absence-affected-empty = Aucune séance concernée sur cette période.
absence-affected-none-open = Toutes les séances concernées ont une décision.
absence-affected-none-decided = Aucune séance concernée n’a encore de décision.
absence-empty = Aucune absence enregistrée.
absence-saved-toast = Absence enregistrée.
absence-confirmed-toast = Absence confirmée.
absence-withdrawn-toast = Absence retirée.
absence-amended-toast = Absence confirmée modifiée.
desk-state-pending_confirmation = En attente de confirmation
desk-state-pending = Sans décision
desk-state-assigned = Remplacée
desk-state-cancelled = Annulée
desk-state-uncovered = Non couverte · décidé
home-uncovered-count = Séances sans décision : { $count }
home-pending-confirmation-count = Absences à confirmer : { $count }
home-open-cover-desk = Ouvrir le bureau de remplacement
home-open-inbox = Ouvrir la boîte de réception
home-open-outstanding = Ouvrir les registres manquants
home-marks-details = Détails de la présence
attendance-settings-title = Paramètres de présence et remplacement
attendance-settings-saved = Paramètres enregistrés.
attendance-settings-mode-label = Mode de registre
attendance-settings-mode-daily = Un registre quotidien par groupe
attendance-settings-mode-per-session = Un registre par séance
attendance-settings-mode-note = Le mode se modifie dans les paramètres de l'école et prend effet le jour scolaire suivant.
attendance-settings-mode-link = Paramètres de l'école
attendance-settings-release-label = Publication aux familles
attendance-settings-release-on-submission = Dès l'envoi du registre
attendance-settings-release-office-review = Après validation du bureau
attendance-settings-window-label = Délai de correction enseignant (jours d'enseignement)
attendance-settings-cutoff-label = Heure limite du registre quotidien
attendance-settings-grace-label = Délai après la séance (minutes)
attendance-settings-excuse-label = Rôles autorisés à excuser une absence (le directeur toujours autorisé)
attendance-settings-labels-title = Libellés personnalisés des marques (facultatif)
attendance-settings-coordinator-title = Coordinateur de remplacement
attendance-settings-coordinator-current = Coordinateur actuel : { $name }
attendance-settings-coordinator-none = Aucun coordinateur désigné (les signalements vont aux administrateurs et au directeur)
attendance-settings-coordinator-select = Choisir le coordinateur
attendance-settings-coordinator-reason = Motif du changement ou de la fin
attendance-settings-save = Enregistrer les paramètres
## Feature 004 US2: cover desk, options, decisions and history
cover-desk-title = Bureau de remplacement
cover-desk-empty = Aucune séance ne nécessite de décision à cette date.
cover-options-title = Options de remplacement
cover-options-free = Enseignants disponibles
cover-options-override = Autres (motif requis)
cover-options-blocked = Indisponibles
cover-options-no-account = Sans compte
cover-options-invite-email = E-mail pour inviter le remplaçant sur la période
cover-options-allow-announcements = Autoriser les annonces pour ce groupe
cover-options-override-reason = Motif de dérogation
cover-options-change-reason = Motif du changement
cover-options-late-reason = Motif de la décision tardive
cover-options-unconfirmed = Cette absence n'est pas encore confirmée.
cover-options-uncovered-note = Note pour laisser sans remplacement
cover-action-assign = Affecter un remplaçant
cover-action-cancel = Annuler la séance (absence)
cover-action-uncovered = Laisser non couverte · décidé
cover-action-history = Historique des décisions
cover-notify-families = Prévenir les parents du groupe
cover-history-title = Historique des remplacements
cover-history-empty = Aucune décision prise pour cette séance.
cover-badge = Remplacement
cover-needs-absent-uncovered = Enseignant absent sans remplaçant
cover-decided-toast = Décision enregistrée.
cover-flag-busy = Séance simultanée
cover-flag-outside_availability = Hors disponibilités
cover-blocked-absent_themselves = Enseignant absent
cover-blocked-confirmed_absence = Absence confirmée
cover-blocked-not_active = Inactif à cette date
## Feature 004 US3–US7: registers, outstanding, release, family, contact & modes
register-my-title = Mes registres
register-empty = Aucun registre prévu sur cette période.
android-register-date-unavailable = Date du registre indisponible
register-scope-day = Registre du jour
register-scope-session = Registre de séance
register-mark-remaining = Marquer les autres présents
register-over = Appel · { $date }
register-pupils = Élèves : { $count }
register-progress-of = sur { $total } notés
register-progress-rest = Reste { $count }
register-progress-done = Tout le monde est noté
register-progress-marked = { $marked } sur { $total } notés
register-unmarked-title = Pas encore notés
register-marked-title = Déjà notés
register-marked-hint = Absences et retards d'abord
register-empty-roster = Aucun élève n'est encore inscrit dans ce groupe, il n'y a donc rien à noter. Ajoutez d'abord des élèves au groupe.
register-undo = Annuler
register-submit = Envoyer le registre
register-submitted-toast = Registre envoyé.
register-conflict-banner = Certaines marques ont changé sur le serveur. Vérifiez ou corrigez avec un motif.
register-conflict-names = L'école a gardé une autre marque pour : { $names }. Vérifiez, puis renvoyez le registre.
register-already-matching = Le registre a déjà été envoyé et vos marques sont identiques.
register-differs = { $name } : « { $school } » dans le registre de l'école, « { $phone } » sur ce téléphone.
offline-signout-differ = Le registre a déjà été envoyé, et ce téléphone garde des marques différentes de celles de l'école. La déconnexion les supprimera.
register-submitted-elsewhere-banner = Ce registre a déjà été envoyé ailleurs. Vous pouvez proposer des corrections avec motif.
register-correct-action = Corriger
register-correct-reason = Motif de la correction
register-correct-save = Enregistrer la correction
register-draft-received = L’école a reçu les marques. Le registre reste ouvert.
register-draft-received-at = L’école a reçu les marques à { $time }. Le registre reste ouvert.
register-final-received-at = L’école a reçu le registre définitif à { $time }.
register-sync-auth = Votre session a expiré. Reconnectez-vous avec le même compte, puis réessayez. Les marques restent sur ce téléphone.
register-sync-unconfirmed = La réception des marques par l’école n’est pas confirmée. Réessayez quand la connexion revient.
register-sync-storage = Impossible d’enregistrer sur ce téléphone. Gardez cette page ouverte et réessayez.
register-legacy-help = Ce navigateur conserve des données de l’ancienne version. Nous n’avons pas pu vérifier le compte qui les a enregistrées, donc elles ne sont ni affichées ni envoyées. Si vous attendiez des marques, vérifiez le registre de l’école et contactez le secrétariat avant d’effacer les données du navigateur.
android-register-legacy-help = Ce téléphone conserve des données de registre de l’ancienne version de l’application. Nous n’avons pas pu vérifier le compte qui les a enregistrées, donc elles ne sont ni affichées ni envoyées. Si vous attendiez des marques, vérifiez le registre de l’école et contactez le secrétariat avant d’effacer les données de l’application ou de la désinstaller.
register-sync-not-on-roster = Les marques des élèves qui ne figurent plus sur la liste restent sur ce téléphone.
register-sync-review-roster = Actualiser la liste des élèves
register-discard-pending = Supprimer les marques non envoyées
register-discard-confirm = Supprimer de ce téléphone les marques non envoyées pour ce registre ?
register-proposed-mark = Marque non envoyée :
register-proposed-ask-office = Le registre a déjà été envoyé. Des marques restent sur ce téléphone. Demandez au secrétariat de les corriger.
register-correct-current = Marque actuelle
register-correct-replacement = Nouvelle marque
register-correct-choose = Choisissez la nouvelle marque
register-correct-unchanged = Choisissez une marque différente de la marque actuelle.
register-correct-success = Correction enregistrée.
register-corrected-flag = Corrigé
register-history-title = Historique des corrections
register-history-empty = Aucune correction sur ce registre.
register-stale-unsent = Des marques non envoyées datent de plus de 72 h. Envoyez-les ou supprimez-les.
outstanding-title = Registres de présence en retard
outstanding-empty = Tous les registres attendus ont été envoyés.
outstanding-overdue = En retard
outstanding-remind = Rappeler
outstanding-reminded-toast = Rappel envoyé à l'enseignant.
outstanding-totals = Envoyés à temps : { $on_time } sur { $expected }
release-queue-title = Registres en attente de publication
release-queue-empty = Aucun registre en attente de publication.
release-action = Publier aux familles
release-done-toast = Registre publié aux familles.
family-attendance-title = Présences
family-attendance-empty = Aucune présence publiée pour le moment.
contact-absent-title = Élèves absents aujourd'hui
contact-absent-empty = Aucun élève absent ou en retard aujourd'hui.
contact-not-called = Pas encore appelé
contact-called = Appelé
contact-call-sheet-title = Appeler un responsable
contact-call-action = Appeler
contact-log-action = Enregistrer un appel
contact-unverified = Numéro non vérifié
contact-outcome-reached = Joint
contact-outcome-no_answer = Pas de réponse
contact-outcome-wrong_number = Mauvais numéro
contact-outcome-left_message = Message laissé
contact-outcome-save = Enregistrer le résultat
contact-attempts-title = Appels précédents
contact-attempts-empty = Aucun appel enregistré.
pupil-attendance-title = Présences de l'élève

## 013 readable records
records-not-started = Appel non commencé
records-in-progress = Appel en cours
records-sent = Appel envoyé
records-sent-by = Envoyé par
records-submitter-unknown = Nom de l’expéditeur indisponible
records-not-sent-note = L’appel n’a pas encore été envoyé.
records-teacher = Enseignant responsable
records-room = Salle
records-pupil = Élève
records-pupils = Nombre d’élèves
records-counts = Effectifs par état
records-counts-provisional = Effectifs provisoires, appel non envoyé
records-recorded-at = Heure de saisie
records-time-unrecorded = Non renseignée
records-late-duration-unrecorded = Durée du retard non renseignée
records-correction-note = Note de correction
records-no-note = Aucune note
records-no-pupils = Aucun élève pour cette séance.
records-before-after = Avant puis après correction
records-corrected-by = Corrigé par
records-corrected-at = Date de correction
records-changed-to = Devient
records-correction-preserves-history = La correction crée une nouvelle entrée qui conserve la marque originale, son auteur, la date et le motif.
records-session = Séance
records-decision = Décision
records-substitute = Remplaçant
records-person = Personne
records-relationship = Relation
records-when = Date et heure
records-reason = Motif
records-original-mark = Marque originale
records-notice = Message
records-roster-title = Élèves du registre
records-recorded-not-arrival = Heure de saisie, pas heure d’arrivée
records-cover-end-replaced = Remplacée par une nouvelle décision
records-cover-end-absence_withdrawn = Terminée après retrait de l’absence
records-cover-end-absence_amended = Terminée après modification de l’absence

# Feature 005
inbox-title = Messages de l’école
inbox-office = Administration de l’école
inbox-received = Reçus
inbox-sent = Envoyés
inbox-drafts = Brouillons
inbox-view-unread = Non lus
inbox-thread-open = Ouverte
inbox-archive = Archives
inbox-unread = Non lus : { $count }
inbox-no-notices = Aucune annonce ici
inbox-no-drafts = Aucun brouillon
inbox-empty-draft = Brouillon vide
inbox-more = Afficher plus
inbox-new-draft = Nouveau brouillon
inbox-compose = Rédiger une annonce
inbox-body = Texte de l’annonce
inbox-audience = Destinataires
inbox-staff-scope = Quels membres du personnel ?
inbox-search-groups = Rechercher un groupe à ajouter
inbox-search-staff = Rechercher un membre du personnel à ajouter
inbox-search-empty = Aucun résultat correspondant
inbox-groups = Groupes
inbox-group-recipients = Destinataires dans les groupes
inbox-guardians = Responsables légaux
inbox-students = Élèves
inbox-both = Responsables et élèves
inbox-all-staff = Tout le personnel
inbox-teachers-only = Enseignants uniquement
inbox-selected-staff = Personnel sélectionné
inbox-all-guardians = Tous les responsables autorisés
inbox-display-options = Options de l’annonce
inbox-important = Important
inbox-pinned = Épinglé
inbox-request-ack = Demander une confirmation de lecture
inbox-pin-until = Épingler jusqu’au
inbox-preview = Vérifier avant l’envoi
inbox-preview-count = Nombre de destinataires : { $count }
inbox-preview-unavailable = Complétez le texte et choisissez des destinataires autorisés.
inbox-publish = Confirmer l’envoi
inbox-save = Enregistrer comme brouillon
inbox-saved = Brouillon enregistré
inbox-pending = Enregistrement en attente
inbox-notice = Annonce de l’école
problem-inbox-revision = Le brouillon a changé. Vérifiez-le avant de l’enregistrer ou de le publier.
problem-inbox-audience = Les destinataires ont changé. Ouvrez un nouvel aperçu.
problem-inbox-key-reused = Cette demande a déjà été utilisée avec des données différentes.
demo-mailbox-kind-inbox-push = Notification push
demo-mailbox-kind-inbox-email = E-mail de la boîte de réception
inbox-filter-child = Filtrer par enfant
inbox-all-children = Tous les enfants
inbox-filter = Filtrer
inbox-mark-opened = Marquer comme ouvert
inbox-acknowledge = Confirmer la lecture
inbox-acknowledged = Lecture confirmée
problem-inbox-acknowledgement-unavailable = Cet avis ne peut pas être confirmé pour le moment.
inbox-threads = Conversations privées
inbox-thread = Conversation privée
inbox-no-threads = Aucune conversation privée
inbox-office-enquiry = Question privée à l’administration
inbox-post = Message
inbox-send = Envoyer
inbox-private-reply = Réponse privée
inbox-thread-reviewed = Consultation administrative
inbox-thread-resolved = Résolue
inbox-thread-assigned = Conversation attribuée
inbox-thread-opened = Conversation ouverte
inbox-review-reason = Motif de la consultation
inbox-review = Consigner le motif et ouvrir la conversation
inbox-assignee = Personne chargée du suivi
inbox-assign = Attribuer
inbox-resolve = Marquer résolue
inbox-recipient-status = Suivi des destinataires
inbox-not-opened = Non ouvert
inbox-opened = Ouvert
inbox-no-recipients = Aucun destinataire accessible
inbox-history = Historique de l’annonce
inbox-minor-correction = Correction mineure
inbox-significant-correction = Correction importante
inbox-archived = Annonce archivée
inbox-published = Annonce publiée
inbox-correct = Corriger l’annonce
inbox-change-reason = Motif
inbox-fresh-ack = Demander une nouvelle confirmation pour la correction importante
inbox-archive-notice = Archiver l’annonce
inbox-settings = Paramètres de la boîte de réception
inbox-office-primary = Responsable des questions à l’administration
inbox-office-backup = Suppléant pour les questions
inbox-urgent-primary = Responsable des relances urgentes
inbox-urgent-backup = Suppléant pour les relances urgentes
inbox-default-assignment = Attribution par défaut
inbox-student-ages = Tranches d’âge autorisées à poser des questions
inbox-student-ages-hint = Saisissez les bornes avec un tiret et séparez les tranches par des virgules. Laissez vide pour désactiver les questions.
inbox-author-corrections = Autoriser la correction des annonces par leur auteur

inbox-alert-prompt = Vous avez une nouvelle alerte dans votre messagerie scolaire.
notification-school-alert = Vous avez une nouvelle alerte de l’école.
inbox-att-absence-reported = Une absence d’enseignant a été signalée pour le { $date }. Ouvrez le bureau des remplacements pour la traiter.
inbox-att-absence-confirmed = L’administration a confirmé votre absence du { $date }.
inbox-att-absence-withdrawn = L’absence enregistrée pour le { $date } a été retirée. Vérifiez votre emploi du temps.
inbox-att-cover-decided = Le remplacement de la séance de { $group } du { $date } à { $time } a changé. Vérifiez votre emploi du temps.
inbox-att-register-reminder = La feuille d’appel de { $group } du { $date } n’a pas encore été envoyée.
inbox-att-visible = Présence de { $child } : { $mark }, { $group }, le { $date }.
inbox-att-arrived = Présence signalée pour { $child } : { $group }, le { $date } à { $time }.
inbox-alert-open = Ouvrir la messagerie scolaire
inbox-remind = Relancer les destinataires en attente de confirmation
inbox-reminded = Rappel envoyé

inbox-alert-preferences = Préférences d’alerte
inbox-email-enable = Activer le courriel de secours
inbox-email-disable = Désactiver le courriel de secours
inbox-push-enable = Activer les notifications push
inbox-first-login-explanation = Recevez des alertes sur les informations importantes de l’école. Vous pourrez modifier les alertes facultatives dans les préférences de votre compte.
inbox-push-disable = Désactiver les notifications push
inbox-push-unavailable = Les notifications push sont indisponibles sur cet appareil.
inbox-push-still-in-inbox = Vous ne recevrez pas de notifications push, mais les annonces de l’école restent disponibles dans la boîte de réception de l’école.
inbox-no-longer-available = Cette annonce n’est plus disponible pour vous.

inbox-office-queue = File du secrétariat
inbox-handover = Relais
inbox-claim-thread = Prendre cette demande
inbox-link-account = Ouvrez cette alerte avec le compte et le rôle scolaire qui l’ont reçue.
inbox-install = Installer l’application de l’école
inbox-install-browser = Dans le menu du navigateur, choisissez Installer l’application ou Ajouter à l’écran d’accueil. Acceptez l’invitation ici pour ouvrir votre école.
inbox-contact-guardian = Écrire en privé à un responsable
inbox-family = Enfant et responsable

inbox-request-failed = La demande dans la messagerie scolaire a échoué.
inbox-corrected = Avis corrigé
inbox-reload-draft = Charger la dernière version et conserver mes modifications
inbox-settings-enquiries = Demandes des familles
inbox-settings-enquiries-help = Qui lit les demandes privées adressées au secrétariat et y répond.
inbox-settings-urgent = Annonces urgentes
inbox-settings-urgent-help = Qui appelle les familles qui n’ont pas encore lu une annonce urgente.
inbox-settings-in-charge = Responsable
inbox-settings-backup = Remplaçant
inbox-settings-default-admin = Par défaut : l’administrateur
inbox-settings-default-director = Par défaut : le directeur
inbox-settings-questions = Questions des élèves
inbox-settings-questions-help = Les élèves de ces âges peuvent poser une question privée à l’équipe.
inbox-settings-questions-off = Aucun élève ne peut poser de question.
inbox-settings-age-band = De { $from } à { $to } ans
inbox-settings-add-ages = Ajouter une tranche d’âge
inbox-settings-age-from = À partir de
inbox-settings-age-to = Jusqu’à
inbox-settings-remove-ages = Retirer la tranche d’âge
inbox-settings-corrections = Correction des annonces
inbox-settings-corrections-help = L’auteur d’une annonce peut la corriger après l’envoi, et les destinataires voient qu’elle a été corrigée.
inbox-settings-saved = Paramètres de la messagerie enregistrés
inbox-thread-active = Conversation ouverte
inbox-thread-unassigned = Non attribuée
inbox-log-call = Consigner la tentative de contact et ouvrir le téléphone
inbox-dialer-unavailable = Le clavier téléphonique est indisponible sur cet appareil.
inbox-review-reference = Examiner une conversation privée par référence
inbox-thread-reference = Référence de la conversation

# 011 — UI/UX cohesion, tabular workspaces and localized audit actions
ui-empty-cell = –
ui-col-name = Nom
ui-col-id = Identifiant
ui-col-details = Détails
ui-col-status = Statut
ui-col-session = Séances
ui-col-actions = Actions
ui-col-date = Date
ui-col-time = Horaire
ui-col-group = Groupe
ui-col-programme = Programme
ui-col-term = Trimestre
ui-col-room = Salle
ui-col-teacher = Enseignant
ui-col-capacity = Inscrits / Capacité
ui-col-role = Poste et contrat
ui-col-roles = Rôles système
ui-col-email = Adresse e-mail
ui-col-phone = Vérification
ui-col-children = Enfants rattachés
ui-col-since = Depuis
ui-col-period = Période

daily-ops-nav-label = Opérations du jour
ops-tab-today = Aujourd’hui
ops-tab-sessions = Séances
ops-tab-cover = Remplacements
ops-tab-outstanding = Registres en retard
ops-tab-absent = Élèves absents
ops-tab-absences = Absences du personnel
ops-tab-release = Publication des présences
ops-tab-settings = Paramètres de présence

inbox-new-notice = Écrire une annonce
enrol-guardian-2-toggle = Ajouter un deuxième responsable (facultatif)
enrol-guardian-3-toggle = Ajouter un troisième responsable (facultatif)
roster-ended-toggle = Inscriptions précédentes terminées

audit-action-student-created = Inscription d’un élève
audit-action-student-updated = Modification d’un élève
audit-action-student-status-changed = Changement de statut d’un élève
audit-action-guardian-created = Ajout d’un responsable
audit-action-guardian-updated = Modification d’un responsable
audit-action-guardian-verified = Vérification d’identité d’un responsable
audit-action-guardian-link-created = Rattachement d’un responsable
audit-action-guardian-link-changed = Modification du lien responsable
audit-action-guardian-link-ended = Fin du lien responsable
audit-action-guardian-link-reordered = Réorganisation de l’ordre d’appel
audit-action-contact-number-added = Ajout d’un numéro de téléphone
audit-action-contact-number-changed = Modification d’un numéro de téléphone
audit-action-duplicate-resolved = Résolution d’un doublon potentiel
audit-action-group-created = Création d’un groupe
audit-action-group-updated = Modification d’un groupe
audit-action-group-archived = Archivage d’un groupe
audit-action-teaching-assignment-created = Affectation d’enseignement
audit-action-teaching-assignment-ended = Fin d’affectation d’enseignement
audit-action-group-enrolment-created = Inscription dans un groupe
audit-action-group-enrolment-ended = Fin d’inscription dans un groupe
audit-action-group-enrolment-transferred = Transfert entre groupes
audit-action-group-enrolment-capacity-overridden = Dépassement motivé de capacité
audit-action-staff-created = Ajout d’un membre du personnel
audit-action-staff-updated = Modification d’un membre du personnel
audit-action-staff-ended = Fin de période d’emploi
audit-action-staff-availability-replaced = Mise à jour des disponibilités
audit-action-academic-year-created = Création d’une année scolaire
audit-action-academic-year-updated = Modification d’une année scolaire
audit-action-term-created = Création d’un trimestre
audit-action-term-updated = Modification d’un trimestre
audit-action-programme-created = Création d’un programme
audit-action-programme-updated = Modification d’un programme
audit-action-room-created = Ajout d’une salle
audit-action-room-updated = Modification d’une salle
audit-action-room-archived = Archivage d’une salle
audit-action-calendar-exception-drafted = Brouillon d’exception au calendrier
audit-action-calendar-exception-updated = Modification d’exception au calendrier
audit-action-calendar-exception-discarded = Abandon d’exception au calendrier
audit-action-calendar-exception-published = Publication d’exception au calendrier
audit-action-calendar-exception-withdrawn = Retrait d’exception au calendrier
audit-action-timetable-cloned = Copie d’emploi du temps
audit-action-timetable-discarded = Suppression de brouillon d’emploi du temps
audit-action-timetable-published = Publication d’emploi du temps
audit-action-timetable-withdrawn = Retrait d’emploi du temps
audit-action-timetable-materialised = Génération des séances
audit-action-session-change-published = Modification d’une séance
audit-action-session-cancelled = Annulation d’une séance
audit-action-session-reinstated = Rétablissement d’une séance
audit-action-timetable-change-applied = Changement d’emploi du temps appliqué
audit-action-timetable-change-undone = Changement d’emploi du temps annulé
audit-field-timetable-change = Changement
audit-field-timetable-scope = Portée
audit-timetable-change-move = Déplacement
audit-timetable-change-teacher = Enseignant
audit-timetable-change-room = Salle
audit-timetable-change-swap = Échange
audit-timetable-change-cancel = Annulation
audit-timetable-change-add = Ajout
audit-timetable-change-undo = Retour en arrière
audit-timetable-scope-once = Cette fois seulement
audit-timetable-scope-weekly = Chaque semaine
audit-action-absence-reported = Signalement d’absence
audit-action-absence-updated = Mise à jour d’absence
audit-action-absence-confirmed = Confirmation d’absence
audit-action-absence-withdrawn = Retrait d’absence
audit-action-absence-amended = Rectification d’absence confirmée
audit-action-register-submitted = Envoi du registre de présence
audit-action-register-submitted-late = Envoi tardif du registre
audit-action-register-released = Publication des présences aux familles
audit-action-register-reminded = Rappel de registre en attente
audit-action-attendance-corrected = Correction d’une présence
audit-action-cover-decided = Décision de remplacement
audit-action-cover-changed = Modification de remplacement
audit-action-attendance-settings-updated = Mise à jour des paramètres de présence
audit-action-cover-coordinator-designated = Désignation du coordinateur de remplacement
audit-action-cover-coordinator-ended = Fin du mandat de coordinateur
audit-action-contact-attempted = Tentative d’appel à la famille
audit-action-notice-published = Publication d’un avis scolaire
audit-action-notice-corrected = Correction d’un avis scolaire
audit-action-notice-archived = Archivage d’un avis scolaire
audit-action-notice-reminded = Relance de confirmation de lecture
audit-action-thread-opened = Ouverture d’une conversation privée
audit-action-thread-reviewed = Examen d’une conversation privée
audit-action-inbox-settings-updated = Modification des paramètres de messagerie
audit-action-student-enrolled = Inscription active d’un élève
audit-action-student-withdrawn = Retrait d’un élève
audit-action-school-provisioned = Initialisation de l’école

## Homes in the Waha layout (012 FR-021 to FR-027)

home-greeting-morning = Bonjour, { $name }
home-greeting-evening = Bonsoir, { $name }
home-now = Maintenant { $time }
home-action-enrol = Inscrire un élève
home-action-new-notice = Écrire une annonce
home-decisions-title = Ce qui attend votre action
home-decisions-calm = Rien ne vous attend pour l'instant, tout va bien.
home-decision-registers = Registres d'appel non envoyés cette semaine
home-decision-registers-oldest = Le plus ancien : { $group } · { $date } · { $time }
home-decision-registers-action = Revoir les registres
home-remind = Relancer l'enseignant
home-remind-submitted = Ce registre vient d'être envoyé.
home-decision-absent = Élèves absents dont la famille n’a pas été contactée
home-decision-absent-action = Voir
home-decision-enrolment = Demandes d'inscription en attente de votre accord
home-decision-enrolment-unverified = Demandes dont le numéro ou le lien du responsable n'est pas confirmé : { $count }
home-decision-enrolment-action = Revoir les demandes
home-decision-uncovered = Séances sans enseignant
home-decision-uncovered-none = Chaque séance du jour a un enseignant, rien à remplacer.
home-decision-uncovered-some = Des séances du jour attendent un remplaçant.
home-decision-uncovered-action = Bureau des remplacements
home-decision-notice = Familles qui n'ont pas lu la dernière annonce
home-decision-notice-action = Suivre la lecture
home-decision-contracts = Contrats qui se terminent sous 120 jours
home-decision-contracts-action = Personnel
home-marks-title = Présences du jour
home-marks-of = présents sur { $expected } attendus
home-marks-unexcused = Absences non justifiées : { $count }
home-marks-absent-list = Liste des absents
home-marks-empty = Aucun registre envoyé aujourd'hui pour l'instant.
home-marks-expected = attendus aujourd'hui
home-and-more-people = et { $count } de plus
home-and-more-groups = et { $count } de plus
home-info-contract = { $name }, se termine le { $date }
home-open-groups = Tous les groupes
home-timeline-title = Séances du jour
home-timeline-done = Séances terminées aujourd'hui : { $count }
home-timeline-empty = Plus aucune séance aujourd'hui.
home-groups-count = Groupes : { $count }
home-groups-full = Complet
home-groups-seats = Places occupées { $seats } · groupes complets : { $full }
home-notice-title = Dernière annonce
home-notice-read = Lue par { $opened } familles sur { $families }
home-finance-empty = Le suivi des frais et des rémunérations n’est pas disponible dans cette version.
home-details = Détails
home-decision-uncovered-first = La première : { $group } · { $time }
home-marks-hint = Attendus : les élèves des séances d'aujourd'hui déjà commencées.
home-open-today = Toutes les séances du jour
home-open-notice = Ouvrir l'annonce

## Family homes (012 FR-023, FR-024)

family-today-title = Aujourd'hui, { $date }
family-today-word = Aujourd'hui
family-today-present =
    { $gender ->
        [female] Arrivée à l'heure en { $group }.
       *[male] Arrivé à l'heure en { $group }.
    }
family-today-late =
    { $gender ->
        [female] Arrivée en retard en { $group }.
       *[male] Arrivé en retard en { $group }.
    }
family-today-absent =
    { $gender ->
        [female] Absente en { $group }.
       *[male] Absent en { $group }.
    }
family-today-excused =
    { $gender ->
        [female] Absence justifiée en { $group }.
       *[male] Absence justifiée en { $group }.
    }
family-today-none = Pas encore de présence notée aujourd'hui.
family-week-title = Cette semaine
family-next-title = Prochain jour d'école
family-next-none = Aucune séance prévue dans les prochains jours.
family-call = Appeler l'école
family-message = Écrire à l'école

## List summaries (012 FR-031)

students-stat-enrolled = Inscrits
students-stat-applicants = En attente d'inscription
students-stat-attention = À suivre
staff-stat-active = Personnel actuel
staff-stat-limited = Occasionnels et externes
staff-stat-ending = Contrats finissant sous 120 jours
staff-stat-starting = Arrivent bientôt
groups-stat-open = Groupes ouverts
groups-stat-seats = Places occupées
groups-stat-full = Groupes complets
people-stat-persons = Personnes enregistrées
people-stat-active = Avec un rôle actif
people-stat-invited = Invitations en attente

# 012 android: register, family and teacher homes, bottom bar (feature 012 US2, US3, US6)
register-overline = Registre · { $date }
register-marked-of-total = { $done } sur { $total } marqués
register-remaining = Restants : { $n }
register-all-marked = Tous sont marqués
register-section-unmarked = Pas encore marqués
register-section-marked = Marqués
register-section-marked-hint = Absences et retards d’abord
nav-registers = Registres
nav-week = Semaine
nav-attendance = Présence
nav-messages = Messages
greeting-morning = Bonjour { $name }
greeting-evening = Bonsoir { $name }
list-pair = { $who } et { $name }
family-today-overline = Aujourd’hui, { $date }
family-today-detail = Séance { $group } · { $time }
family-today-not-published = La présence du jour n’est pas encore publiée
family-today-no-class = Aucun cours aujourd’hui.
campus-archive-confirm = Archiver le site « { $name } » ?
campus-archive-effect = Ce site ne sera plus proposé dans les choix actifs. Son historique sera conservé.
android-report-my-absence = Signaler mon absence
android-family-records = Dossiers de mes enfants
android-my-school-record = Mon dossier scolaire
android-own-staff-record = Mon dossier professionnel
android-school-work-unavailable = Impossible de charger cette page.
family-not-published-short = Non publié
family-this-week = Cette semaine
family-today-short = Aujourd’hui
family-action-call = Appeler l’école
family-action-message = Écrire à l’école

## 015 Android: dates, failures, family, absences and timetables (native presentation)
android-selected = Sélectionné
android-unread-count = { $count } non lus
android-failure-session = Votre session est terminée. Connectez-vous de nouveau.
android-failure-denied = Votre rôle actuel ne permet pas d’ouvrir cette page.
android-home-unreadable = Certains éléments ne peuvent pas être affichés dans cette version.
android-family-unavailable = Impossible de charger les données du jour. Réessayez.
android-family-no-class-short = Pas de cours
android-absence-span-label = Durée
android-absence-all-day = Journée entière
android-absence-hours = Heures précises
android-absence-start-date = Date de début
android-absence-end-date = Date de fin
android-absence-start-time = Heure de début
android-absence-end-time = Heure de fin
android-absence-zone-note = Heure de l’école : { $zone }
android-absence-error-order = La fin doit être après le début.
android-absence-error-late-reason = Indiquez pourquoi l’absence est saisie après son début.
## end 015 Android native presentation, part 1

## 015 Android: inbox, enquiry, register and account (native presentation)
android-enquiry-unavailable = Vous ne pouvez pas écrire à l’école depuis ce compte. Appelez l’école.
android-enquiry-about = À propos de quel enfant ?
android-enquiry-about-one = À propos de : { $name }
android-notification-settings = Ouvrir les réglages de notification
android-register-missing = Reste à marquer : { $names }
android-register-needs-mark = À marquer
android-register-role-ended = Vous ne pouvez plus envoyer ce registre. Remettez les marques au secrétariat de l’école, puis supprimez-les de ce téléphone.
android-correction-reason-required = Écrivez un motif d’au moins trois caractères.
## end 015 Android native presentation, part 2

## 015 Android: unavailable data and failures (native presentation)
android-schedule-unavailable = Impossible de charger l'emploi du temps.
android-failure-other = Un problème est survenu. Réessayez dans un instant.
android-invite-start-date = Date de début
## end 015 Android native presentation, part 3
family-notice-title = Annonce de l’école
family-notice-new = Nouvelle annonce de l’école
family-notice-open = Lire
family-next-sessions-title = Prochaines séances · { $date }
family-no-next-sessions = Aucune séance dans les prochains jours
family-all-attendance = Toute la présence
family-guardian-of =
    { $gender ->
        [female] Responsable légale de { $who }
       *[male] Responsable légal de { $who }
    }
register-pupil-count =
    { $count ->
        [one] { $n } élève
       *[other] { $n } élèves
    }

# 015 T006: office daily work, cover choices, calls and notices (FR-013, FR-026 to FR-029)
home-action-report-absence = Signaler mon absence
cover-action-decide = Décider du remplacement
cover-options-intro = Choisissez ce qu'il advient de cette séance pendant l'absence de son enseignant : affecter un remplaçant, la laisser sans remplacement avec une note, ou l'annuler.
cover-options-current = Décision actuelle : { $status }
cover-options-none-free = Aucun enseignant n'est disponible sans dérogation.
cover-section-assign = Affecter un remplaçant
cover-section-uncovered = La laisser sans remplacement
cover-section-uncovered-hint = La séance reste sur le bureau comme ayant encore besoin d'un remplacement. Une note est requise.
cover-section-cancel = Annuler la séance
cover-section-cancel-hint = À utiliser si la séance n'aura pas lieu. Une confirmation vous est demandée à l'étape suivante.
cover-cancel-confirm-title = Confirmer l'annulation
cover-cancel-confirm-what = Annuler la séance { $group } le { $date } ({ $time }) ?
cover-cancel-confirm-note = L'annulation est enregistrée à votre nom, avec l'heure, et reste dans l'historique des décisions. Rien ne change avant votre confirmation.
cover-cancel-confirm-action = Annuler la séance
cover-cancel-keep = Garder la séance
problem-absence-confirm-refused = Cette absence ne peut plus être confirmée. Son état actuel est affiché sur cette page.
attendance-settings-mode-ask = Demandez à la direction de le modifier.
guardians-invitation-ask = La direction peut inviter cette personne et gérer son compte.
contact-outcome-label = Résultat de l'appel
contact-outcome-choose = Choisir le résultat
contact-record-outcome = Enregistrer le résultat
contact-pending-outcome = Appel à { $time } · résultat non enregistré
contact-col-guardian = Responsable
contact-saved-toast = Appel enregistré.

ops-setup-title = Créer une école
ops-setup-intro = Créez l’école et invitez son premier directeur. L’école devient active lorsque le directeur accepte l’invitation.
ops-setup-name-ar = Nom de l’école en arabe
ops-setup-name-latin = Nom de l’école en caractères latins (facultatif)
ops-setup-slug = Adresse de l’école
ops-setup-slug-help = Cet identifiant devient l’adresse de l’école sur manbitna.com.
ops-setup-slug-invalid = Utilisez de 3 à 40 lettres latines minuscules, chiffres ou tirets. Commencez et terminez par une lettre ou un chiffre ; les adresses réservées et les préfixes xn-- sont interdits.
ops-setup-slug-taken = Cette adresse d’école est déjà utilisée. Choisissez une autre adresse.
ops-setup-timezone = Fuseau horaire
ops-setup-currency = Devise
ops-setup-currency-help = Saisissez un code de devise de trois lettres majuscules. Le nombre de décimales est défini automatiquement.
ops-setup-director = Premier directeur
ops-setup-director-name-ar = Nom du directeur en arabe
ops-setup-director-name-latin = Nom du directeur en caractères latins (facultatif)
ops-setup-director-email = Adresse e-mail du directeur
ops-setup-submit = Créer l’école et envoyer l’invitation
ops-setup-working = Création de l’école et mise en file de l’invitation…
ops-first-title = Invitation du premier directeur
ops-first-email = Adresse e-mail de l’invitation
ops-first-state = État de l’invitation
ops-first-queued = En file d’envoi
ops-first-sent = Envoyée
ops-first-none = Cette école n’a pas d’invitation de premier directeur.
ops-first-resend = Envoyer un nouveau lien
ops-first-resend-help = Le nouveau lien remplace le précédent. Laissez le champ e-mail vide pour conserver l’adresse actuelle.
ops-first-corrected-email = Adresse e-mail corrigée (facultatif)
ops-first-working = Mise en file de la nouvelle invitation…
ops-first-send-failed = L’invitation n’a pas pu être mise en file. L’école est enregistrée ; envoyez un nouveau lien ci-dessous.

# 018 — School directories
teachers-directory-title = Enseignants
employees-directory-title = Employés
teachers-directory-add = Ajouter un enseignant
directory-print-action = Imprimer la liste
directory-print-empty = Aucun résultat à imprimer
directory-print-next = Lot suivant à imprimer
audit-action-directory-printed = Préparation d’une liste pour impression
directory-more = Voir la suite

## 046 phone data view (DataView.kt, DataView.swift)
mobile-data-view-select = Sélectionner
mobile-data-view-selected = Sélection : { $n }
mobile-data-view-select-all = Tout sélectionner ({ $n })
mobile-data-view-unselect = Annuler la sélection
mobile-data-view-print-selected = Imprimer la sélection
mobile-data-view-sheet = Filtrer et trier
mobile-data-view-results = Voir les résultats ({ $n })
mobile-data-view-results-plain = Voir les résultats
mobile-data-view-clear = Effacer
mobile-data-view-sort = Tri
mobile-data-view-sort-default = Ordre habituel
mobile-data-view-none = Aucun résultat avec ce filtre
mobile-data-view-none-hint = Essayez un autre mot ou effacez le filtre.
mobile-data-view-failed = La liste n’a pas pu être chargée.
mobile-data-view-more = Autres actions · { $name }
mobile-data-view-count = { $shown } sur { $total }
mobile-data-view-remove = Retirer { $name }
mobile-data-view-views = Affichage

# 006 family tuition
finance-nav-label = Rubriques des finances
tuition-followup-title = Suivi des frais de scolarité
tuition-payer-title = Compte du payeur
tuition-charge-title = Échéance
tuition-new-charge-title = Nouvelle échéance
tuition-schedules-title = Grilles de frais
tuition-generate-title = Générer les frais du mois
tuition-reconciliation-title = Rapprochement
tuition-statement-title = Relevé de compte
tuition-settings-title = Paramètres des frais
tuition-status-due = À payer
tuition-status-overdue = En retard
tuition-status-paid = Payé
tuition-status-waived = Exonéré
tuition-status-partly-paid = Payé en partie
tuition-kind-tuition = Frais de scolarité
tuition-kind-opening-balance = Solde d'ouverture
tuition-kind-other = Autres frais
tuition-adjustment-discount = Remise
tuition-adjustment-waiver = Exonération
tuition-adjustment-cancellation = Annulation
tuition-adjustment-correction = Correction
tuition-payment-kind-payment = Paiement
tuition-payment-kind-reversal = Annulation de paiement
tuition-payment-kind-refund = Remboursement
tuition-method-cash = Espèces
tuition-method-transfer = Virement
tuition-filter-status = Statut
tuition-filter-group = Groupe
tuition-filter-month = Mois
tuition-months = Mois
tuition-filter-search = Rechercher un nom
tuition-filter-apply = Appliquer
tuition-summary-charged = Facturé
tuition-summary-collected = Encaissé
tuition-summary-overdue = En retard
tuition-preview-new = Nouveau
tuition-preview-already-charged = Déjà facturé
tuition-preview-no-payer = Sans payeur
problem-amount-invalid = Saisissez un montant valide, supérieur à zéro.
problem-allocation-exceeds-payment = La répartition dépasse le montant du paiement.
problem-allocation-exceeds-outstanding = La répartition dépasse le reste dû.
problem-allocation-wrong-payer = Cette échéance est due par un autre payeur.
problem-refund-exceeds-credit = Le remboursement dépasse le crédit du payeur.
problem-already-reversed = Cette opération est déjà annulée.
problem-above-approval-limit = Montant au-dessus du seuil : la décision revient au directeur.
problem-adjustment-below-paid = L'échéance ne peut pas descendre sous ce qui a été payé.
problem-instalments-mismatch = La somme des versements ne correspond pas au montant.
problem-preview-changed = La liste a changé depuis l'aperçu. Vérifiez-la puis confirmez à nouveau.
problem-no-payer = Aucun payeur pour cet élève.
nav-tuition = Frais de scolarité
section-recent-payments = Derniers paiements
empty-recent-payments = Aucun paiement enregistré.
currency-DZD = DA
audit-action-tuition-charges-posted = Génération des frais du mois
audit-action-tuition-charge-added = Ajout d'une échéance
audit-action-tuition-charge-adjusted = Ajustement d'une échéance
audit-action-tuition-payment-recorded = Paiement enregistré
audit-action-tuition-payment-allocated = Paiement réparti
audit-action-tuition-payment-reversed = Paiement annulé
audit-action-tuition-refund-recorded = Remboursement enregistré
audit-action-tuition-schedule-created = Grille de frais créée
audit-action-tuition-schedule-archived = Grille de frais archivée
audit-action-tuition-settings-updated = Paramètres des frais modifiés
tuition-adjust = Ajuster l'échéance
tuition-adjust-amount-help = Montant de la réduction. Pour une correction, saisissez l'écart, précédé de - pour baisser.
tuition-adjusted-amount = Montant après ajustement
tuition-adjustment = Type d'ajustement
tuition-adjustments = Ajustements
tuition-adjustments-empty = Aucun ajustement.
tuition-allocations = Paiements imputés
tuition-allocations-empty = Rien n'a encore été payé sur cette échéance.
tuition-amount = Montant
tuition-approval-limit = Seuil d'approbation
tuition-approval-limit-help = Au-delà de ce montant, seul le directeur enregistre un ajustement. Zéro : tout ajustement revient au directeur.
tuition-approval-limit-note = Seuil d'approbation : { $limit }. Au-delà, seul le directeur l'enregistre.
tuition-approved-by = Approuvé par
tuition-date = Date
tuition-description = Libellé
tuition-due-day = Le { $day } du mois
tuition-due-day-help = De 1 à 28.
tuition-due-day-label = Jour d'échéance
tuition-due-on = Date d'échéance
tuition-due-on-help = Exemple : 2026-10-05. Laissez vide si vous répartissez en versements.
tuition-error-description = Saisissez un libellé de 120 caractères au plus.
tuition-error-due-day = Choisissez un jour de 1 à 28.
tuition-error-due-on = Saisissez la date d'échéance ou les versements.
tuition-error-instalment-line = Complétez chaque versement avec un montant et une date.
tuition-error-month = Choisissez le mois.
tuition-error-name = Saisissez un nom de 80 caractères au plus.
tuition-error-payer = Choisissez le payeur.
tuition-error-source = Un solde d'ouverture demande sa référence dans les anciens registres.
tuition-error-target = Choisissez un programme ou un groupe.
tuition-instalment = Versement
tuition-instalments = Versements
tuition-instalments-help = Facultatif. La somme des versements doit égaler le montant.
tuition-kind = Type
tuition-month-help = Exemple : 2026-10.
tuition-notice-adjusted = Ajustement enregistré.
tuition-notice-charge-added = Échéance ajoutée.
tuition-notice-posted = Frais du mois ajoutés : { $count }, total { $amount }.
tuition-notice-schedule-archived = Grille archivée.
tuition-notice-schedule-saved = Grille ajoutée.
tuition-outstanding = Reste dû
tuition-paid-amount = Payé
tuition-payer = Payeur
tuition-preview = Aperçu
tuition-preview-empty = Aucun élève inscrit au premier jour de ce mois.
tuition-reason = Motif
tuition-schedule-add = Ajouter une grille
tuition-schedule-archive = Archiver
tuition-schedule-archive-effect = Elle ne servira plus à générer des frais. Les échéances passées restent.
tuition-schedule-name = Grille de frais
tuition-schedule-pick = Choisissez une grille
tuition-schedule-target = Programme ou groupe
tuition-schedule-target-group = Groupe
tuition-schedule-target-pick = Choisir
tuition-schedule-target-programme = Programme
tuition-schedules-empty = Aucune grille de frais.
tuition-source-reference = Référence dans les anciens registres
tuition-source-reference-help = Pour un solde d'ouverture seulement.
tuition-student = Élève
tuition-student-none = Aucun élève trouvé.
tuition-student-search-help = Saisissez le nom ou le numéro de l'élève.
tuition-generate-confirm =
    { $count ->
        [one] Ajouter { $count } échéance
       *[other] Ajouter { $count } échéances
    }
tuition-children = Enfants
tuition-credit = Avoir
tuition-allocated = Affecté
tuition-method = Mode de paiement
tuition-reference = Référence
tuition-received-on = Reçu le
tuition-date-help = Exemple : 2026-10-05
tuition-record-payment = Enregistrer un paiement
tuition-record-and-receipt = Enregistrer et voir le reçu
tuition-pay-action = Payer
tuition-refund = Rembourser
tuition-refund-title = Remboursement sur l'avoir
tuition-allocate-credit = Affecter l'avoir
tuition-charges = Échéances
tuition-charges-empty = Aucune échéance pour ce payeur.
tuition-payments = Paiements
tuition-payments-empty = Aucun paiement.
tuition-open-charges-empty = Aucune échéance ouverte : tout le montant reste en avoir.
tuition-fill = Répartir le montant
tuition-remainder-credit = Reste en avoir
tuition-billed-to-other = facturé à un autre payeur
tuition-reverse = Annuler (contre-passation)
tuition-reverse-title = Annuler un paiement
tuition-reverse-and-replace = Annuler et saisir le bon paiement
tuition-reversed = Annulé
tuition-replaced-by = Remplacé par
tuition-open-account = Compte du payeur
tuition-notice-payment = Paiement enregistré.
tuition-notice-allocated = Avoir affecté.
tuition-notice-reversed = Paiement annulé ; il reste visible.
tuition-notice-refund = Remboursement enregistré.
tuition-unallocated-confirm = Une partie du montant n'est pas affectée alors que des échéances restent dues. Vérifiez la répartition, puis enregistrez à nouveau.
tuition-keep-credit = Garder le reste en avoir
tuition-payment-repeated = Ce paiement est déjà enregistré. Aucun nouveau paiement n’a été créé.
tuition-open-total = Total restant dû
tuition-pay-all = Tout régler
tuition-record-only = Enregistrer sans afficher le reçu
tuition-received-net = Encaissé
tuition-refunded-total = Remboursé
tuition-reversed-total = Annulé
tuition-net-total = Net
tuition-range-today = Aujourd'hui
tuition-range-month = Ce mois
tuition-view-family = Par famille
tuition-write-payer = Écrire au parent
tuition-reminder-draft = Nous vous rappelons le montant de { $amount } en retard pour { $months }.
tuition-nothing-due = Rien n'est dû pour cet élève.
tuition-generate-sum = { $count } à ajouter, total { $amount }
tuition-generate-skipped = { $count } sans parent payeur
tuition-above-limit = Montant au-dessus du seuil ({ $limit }) : la décision revient au directeur.
tuition-write-director = Écrire au directeur
tuition-limit-draft = Je vous demande une décision : { $kind } de { $amount } sur « { $charge } » pour { $student }. Motif : { $reason }
tuition-charge-add = Ajouter l'échéance
tuition-payer-search = Nom du payeur ou de l'élève, ou matricule
tuition-payer-search-contact = Nom du payeur ou de l'élève, matricule ou téléphone
receipt-two-copies = Deux exemplaires sont imprimés : parent et école
tuition-error-allocation-empty = Saisissez un montant pour au moins une échéance.
tuition-error-date = Saisissez une date comme 2026-10-05.
tuition-error-reference = Référence trop longue (80 caractères au plus).
tuition-filter-any = Tous
tuition-filter-programme = Programme
tuition-view = Affichage
tuition-view-charge = Par échéance
tuition-view-student = Par élève
tuition-found = Résultats
tuition-followup-empty = Aucune échéance ne correspond.
tuition-next-page = Page suivante
tuition-pick-payer = Choisir le payeur
tuition-payers-empty = Aucun payeur à ce nom.
tuition-from = Du
tuition-to = Au
tuition-home-title = Scolarité
tuition-home-overdue = Impayés en retard
tuition-home-recent = Derniers paiements
tuition-home-open = Ouvrir le suivi

# 020: the teacher's check-in code

# 020: the student's scan
check-in-scan = Scanner une carte élève
check-in-again = Scanner la carte suivante
check-in-sending = Enregistrement de la présence…
check-in-unavailable = Caméra indisponible. Vous pouvez saisir la présence manuellement.
check-in-outcome-accepted = Présence enregistrée.
check-in-outcome-already-recorded = Carte déjà scannée.
check-in-outcome-already-taken = Présence déjà saisie.
check-in-outcome-not-on-roster = Cet élève ne figure pas sur ce registre.
check-in-outcome-invalid = Ce code ne correspond pas à une carte élève de votre école.
check-in-outcome-closed = Le scan est fermé pour ce registre.
check-in-outcome-disabled = L’école a désactivé le scan des cartes.

## 021: school inventory
inventory-title = Inventaire
inventory-add = Ajouter des articles
inventory-number = Numéro
inventory-number-help = Laisser vide pour le numéro suivant : { $next }
inventory-quantity = Quantité
inventory-quantity-help = Pour des articles identiques, de { $min } à { $max }, numérotés à la suite
inventory-type = Type
inventory-room = Salle
inventory-no-room = Sans salle
inventory-condition = État
inventory-condition-good = Bon
inventory-condition-repair = À réparer
inventory-note = Remarque
inventory-count = Articles : { $count }
inventory-empty = Aucun article
inventory-filter-all-rooms = Toutes les salles
inventory-filter-all-types = Tous les types
inventory-state-service = Tout ce qui est en service
inventory-state-retired = Retirés
inventory-notice-added = Ajouté
inventory-notice-saved = Enregistré
inventory-notice-retired = Article retiré
inventory-notice-restored = Article remis en service
inventory-bulk-move = Déplacer vers une salle
inventory-bulk-condition = Changer l’état
inventory-bulk-retire = Retirer du service
inventory-notice-changed = Éléments modifiés : { $count }
inventory-save = Enregistrer
inventory-retire = Retirer du service
inventory-retire-effect = Pour un article cassé, perdu ou donné. Son numéro et son historique restent.
inventory-restore = Remettre en service
inventory-reason = Motif
inventory-retired-note = Cet article est retiré du service
inventory-history = Historique
inventory-error-number = Saisissez un nombre entier de { $min } à { $max }
inventory-error-taken = Ce numéro est déjà pris
inventory-error-quantity = Saisissez une quantité de { $min } à { $max }
inventory-error-type = Saisissez le type, { $max } caractères au plus
inventory-error-note = La remarque fait { $max } caractères au plus
inventory-error-contact = N’indiquez pas d’adresse e-mail ni de numéro de téléphone ici
inventory-error-room = Choisissez une salle dans la liste
inventory-error-condition = Choisissez bon état ou à réparer
inventory-error-reason = Indiquez un motif de 3 à 200 caractères
audit-action-inventory-item-created = Article ajouté à l’inventaire
audit-action-inventory-item-updated = Article modifié
audit-action-inventory-item-retired = Article retiré du service
audit-action-inventory-item-restored = Article remis en service
audit-field-item-number = Numéro
audit-field-type = Type
audit-field-room = Salle
audit-field-needs-repair = À réparer
audit-field-note = Remarque
audit-value-yes = Oui
audit-value-no = Non


# 022 FR-014: the empty right pane of a list and detail layout on a tablet.
master-detail-choose = Choisissez un élément de la liste pour voir ses détails.
# 017 iPhone: UX audit of 2026-12-12
tuition-payment-uncertain = Nous ne sommes pas certains que le paiement ait été enregistré. Vérifiez le compte avant de réessayer.
tuition-payment-check = Vérifier le compte
tuition-statement-empty = Pas de relevé : aucun frais ni paiement à votre nom.
register-scope-daily = Registre journalier
check-in-explain = Pointez la caméra vers le code de la carte élève.
check-in-when = Le scan nécessite une connexion. La saisie manuelle reste disponible.
family-today-group = Séance { $group }

## 023 — Desktop installation
email-invitation-google-play = Manbitna pour Android est disponible sur Google Play.
email-invitation-app-store = Manbitna pour iPhone est disponible sur l’App Store.
email-invitation-both-stores = Manbitna pour mobile est disponible sur Google Play et l’App Store.
school-native-title = Manbitna sur votre téléphone
school-native-preview = L’application sera bientôt disponible. Vous pouvez continuer dans votre navigateur.
school-native-android-soon = Bientôt sur Google Play
school-native-iphone-soon = Bientôt sur l’App Store
school-native-intro = Après l’installation, connectez-vous avec la même adresse e-mail pour retrouver votre école.
school-native-android = Télécharger sur Google Play
school-native-iphone = Télécharger sur l’App Store

email-invitation-install = Après avoir activé votre compte, vous pouvez installer l’application de l’école sur votre ordinateur pour y accéder depuis son icône sans mémoriser l’adresse du site.
school-install-title = Ouvrez votre école en un clic
school-install-intro = Installez votre école sur cet ordinateur et ouvrez-la en un clic.
school-install-safari-hint = Dans Safari, choisissez Fichier, puis Ajouter au Dock.
school-install-action = Installer l’application
school-install-later = Plus tard
attendance-cards-print = Imprimer les cartes élèves
attendance-card-qr = Code QR de la carte élève
attendance-cards-unavailable = L’impression des cartes de présence est actuellement indisponible.
register-scanned-flag = Carte scannée

attendance-card-my = Ma carte de présence
attendance-card-show-hint = Montre ce code QR à ton enseignant ou au secrétariat.
attendance-card-not-available = Ta carte de présence est indisponible pour le moment.

groups-field-year = Année scolaire
groups-filter-all-years = Toutes les années scolaires
groups-field-active-from = Premier jour d’activité (facultatif)
groups-field-active-until = Premier jour hors activité (facultatif)
groups-error-activity-period = Choisissez une période dans l’année scolaire dont le début précède la fin.
calendar-error-year-excludes-groups = Certains groupes seraient en dehors des nouvelles dates de l’année scolaire.
profile-photo-optional = Photo de profil (facultative)
profile-photo-change = Changer la photo
profile-photo-save = Enregistrer la photo
profile-photo-remove = Retirer la photo
profile-photo-invalid = Impossible d’utiliser cette image. Choisissez une autre photo fixe.
profile-photo-unavailable = Impossible d’enregistrer ou d’afficher la photo pour le moment. Réessayez.

attendance-card-label = Carte élève
attendance-card-provider = Manbitna

# Office rail and return destinations (feature 027)
nav-section-office = Bureau
nav-section-daily = Suivi quotidien
nav-section-planning = Planification
# 033: the School tab, its sections and its favourites row.
nav-school = École
nav-section-attendance = Présence
nav-section-finance = Finances
school-search-services = Rechercher un service
school-search-people = Rechercher une personne
school-search-people-detail = Élèves, familles et personnel
school-search-none = Aucun résultat
school-favourites = Favoris
nav-section-comms = Communication et administration
nav-sessions-search = Recherche de séances
nav-sessions-short = Séances
nav-late-short = En retard
nav-group-week = Semaine d’un groupe
nav-group-week-short = Semaine groupe
return-home = Retour à l’accueil
return-late-registers = Retour aux registres en retard
return-today = Retour aux séances du jour
return-sessions = Retour à aujourd’hui
return-timetables = Retour à l’emploi du temps
return-group-week = Retour à la semaine du groupe

# Group week picker (feature 027)
groups-pick-week = Choisissez un groupe pour voir sa semaine.

# Office home (feature 027)
home-quick-title = Tâches rapides
home-quick-group = Ouvrir un groupe
home-quick-week = Emploi du temps de la semaine

# Office session rows (feature 027)
office-register-upcoming = Pas encore commencée
office-open-session = Ouvrir la séance
office-col-register = Registre

# Office today (feature 027)
today-overdue = { $count } registres de présence en retard à vérifier.
today-overdue-none = Aucun registre en retard. Tous les registres dus sont envoyés.
today-search-other-day = Chercher un autre jour
today-summary = Résumé du jour
today-recent-entrances = Dernières entrées
today-recent-entrances-empty = Aucune entrée enregistrée pour le moment.

# Late registers (feature 027)
outstanding-range-label = Période
outstanding-range-today = Aujourd’hui
outstanding-range-week = { $days } derniers jours
outstanding-range-custom = Choisir une période
outstanding-range-day = Période : { $date }
outstanding-range = Période : du { $from } au { $to }
outstanding-range-invalid = Période invalide : choisissez un début avant la fin, sur { $max } jours au plus. Les { $days } derniers jours sont affichés.
outstanding-total = Registres en retard : { $count }
outstanding-reminded-total = Enseignants relancés : { $count }
outstanding-reminded = Rappel envoyé
outstanding-reminded-at = { $when }
outstanding-empty-period = Aucun registre en retard sur cette période. Tous les registres dus sont envoyés.
outstanding-col-progress = Avancement
outstanding-review-title = Vérifier le rappel
outstanding-review-to = Enseignant destinataire
outstanding-review-message = Texte du message
outstanding-review-note = Le rappel ne marque ni n’envoie le registre.
outstanding-review-send = Envoyer le rappel

# Session search (feature 027)
sessions-search-label = Groupe ou enseignant
sessions-search-more = Chercher par salle ou statut
sessions-reset = Réinitialiser la recherche
sessions-result-count = Séances : { $count }
sessions-no-results = Aucune séance ne correspond à cette recherche.
sessions-no-results-detail = Changez la date ou le mot, ou réinitialisez pour revoir aujourd’hui.

# office home as in the mockup (feature 027)
home-quick-enrol-hint = Ouvrir un nouveau dossier
home-quick-group-hint = Liste et emploi du temps
home-quick-week-hint = Les horaires de tous les groupes
home-open-details = Voir le détail
home-day-hint = Choisissez un groupe pour ouvrir la séance et son registre.
home-fees-clear = Aucun frais en retard.

# office pages as in the mockup (feature 027)
outstanding-sub = Les séances terminées dont l'enseignant n'a pas envoyé le registre apparaissent ici.
outstanding-col-reminder = Rappel
outstanding-foot = Le rappel n'est envoyé qu'à l'enseignant. Le registre reste ici jusqu'à son envoi.
today-hint = Choisissez « Ouvrir la séance » pour voir la liste des élèves et enregistrer la présence.
sessions-sub = Choisissez la période ou saisissez le nom d'un groupe ou d'un enseignant.

# today panel title (feature 027)
today-panel-title = Séances du jour ({ $count })

# Office home fees panel (feature 027) (feature 027)
home-fees-title = Frais de scolarité
home-fees-collected-month = Encaissé ce mois-ci
home-receipts-today = Encaissements du jour
home-receipts-none = Aucun encaissement aujourd’hui.

# 027: card scanners (entrance and class)
scan-entrance-title = Scan des cartes à l’entrée
scan-entrance-auto = Séance choisie automatiquement
scan-class-title = Scan des cartes du groupe
scan-open-action = Scanner les cartes des élèves
scan-start = Démarrer le scan
scan-stop = Arrêter le scan
scan-frame-hint = Placez la carte dans le cadre
scan-camera-label = Caméra
scan-sound = Son
scan-online = En ligne
scan-offline = Pas de connexion. Aucun scan ne sera enregistré tant qu’elle n’est pas rétablie.
scan-pending = Enregistrement pas encore confirmé. Vérification en cours, sans doublon.
scan-denied = La caméra est bloquée. Autorisez-la dans les réglages du navigateur puis appuyez sur Démarrer.
scan-unsupported = Cet appareil ne permet pas le scan par caméra. Utilisez un autre appareil ou complétez le registre à la main si vous y êtes autorisé.
scan-busy = La caméra est utilisée par une autre application ou indisponible.
scan-ready = Caméra prête
scan-stopped = Scan arrêté
scan-retry = Réessayer
scan-result-accepted = Présence enregistrée
scan-result-invalid = Carte inconnue
scan-result-not-on-roster = Carte hors de la liste de la séance
scan-result-no-session = Aucune séance disponible pour cette carte
scan-result-closed = Séance annulée ou registre déjà envoyé
scan-result-recorded = Carte ou statut déjà enregistré
scan-result-choose = Quelle séance l’élève suit-il ?
scan-result-stale = Les séances disponibles ont changé. Choisissez à nouveau.
scan-result-disabled = Le scan des cartes est désactivé dans cette école
scan-result-not-authorised = Vous n’êtes plus autorisé à scanner les cartes
scan-choice-dismiss = Annuler sans enregistrer
scan-class-closed = Le scan a pris fin à { $time }. Vous pouvez compléter le registre à la main.
scan-class-not-open = Le scan commence à { $time }.
scan-class-cancelled = La séance est annulée. Le scan est impossible.
scan-class-submitted = Le registre a déjà été envoyé. Le scan est impossible.
scan-manual-fallback = Compléter le registre à la main
scan-recent-title = Derniers passages
scan-recent-count = Cartes : { $count }
scan-recent-empty = Aucun scan pour le moment
scan-recent-open = Ouvrir la séance

# Office session page and register (feature 027 view 10) (feature 027)
session-title = Séance { $group }
session-manage = Gérer la séance
session-roster-title = Liste des élèves
session-upcoming-note = La séance n'a pas commencé. La liste est en lecture seule jusqu'à l'heure de la séance.
session-cancelled-title = Séance annulée
session-cancelled-text = Aucune présence n'est saisie et aucune absence n'est comptée.
session-cancel-reason-office = Annulée par le bureau.
session-cancel-reason-teacher_absence = Annulée pour absence de l'enseignant.
session-scan-opens = Le scan s'ouvre à { $time }.
session-scan-closed = Le scan s'est terminé à { $time }. Vous pouvez compléter le registre à la main.
register-review-open = Vérifier et envoyer
register-review-title = Vérifier le registre avant l'envoi
register-review-exceptions = Exceptions
register-review-none = Aucune exception : tout le monde est présent.
register-review-unmarked = Pas encore saisis : { $count }. Saisissez-les avant l'envoi.
register-review-confirm = Confirmer l'envoi
register-review-back = Revenir à la saisie
register-origin-entrance = Carte à l'entrée
register-origin-session = Carte en séance
register-origin-manual = Manuel
register-origin-title = Saisie

# Office register facts (feature 027) (feature 027)
records-scope = Type de registre

# weekly overview (feature 027)
tt-overview-count =
    { $count ->
       *[other] { $count } cours
    }
tt-overview-details = Voir le détail
tt-overview-hint = Choisissez un créneau pour voir les cours simultanés.
tt-overview-hint-open = Choisissez une séance pour l'ouvrir.
tt-overview-hint-empty = Aucune séance cette semaine.
tt-overview-pick-title = Séances du { $day }
tt-overview-cancelled = Annulée
tt-overview-group-week = Planning du groupe
tt-overview-groups = Voir le planning d'un groupe
tt-overview-today = Aujourd'hui
tt-overview-title = { $count } pour { $groups }
tt-overview-more = Brouillons et plannings à venir
tt-overview-past = Anciens plannings et journal de publication
scan-offline-state = Hors ligne
scan-sound-on = Son activé
scan-sound-off = Son coupé
scan-recent-title-class = Derniers scans
scan-class-progress = Présence enregistrée pour { $marked } sur { $total }
scan-next-ready = Prêt pour la carte suivante
scan-choose-body = Rien n’est encore enregistré. Choisissez une séance.

# session dialog (feature 027)
session-stale = La séance a changé depuis l'ouverture de cette page. Vérifiez son état actuel puis réessayez.
session-apply-note = Le changement s'applique à cette séance seule, pas à l'emploi du temps, et reste consigné avec son motif.
session-apply-confirm = Confirmer le changement
session-changed-notice = Le changement a été appliqué à la séance.

# group week (feature 027)
subject-week-no-class-today = Pas de séance aujourd'hui pour ce groupe. Choisissez une séance de la semaine pour ouvrir son détail et son registre.

# session state (feature 027)
session-upcoming-title = La séance n'a pas commencé
session-no-teacher = Sans enseignant
session-no-room = Sans salle

# school messages (US4) (feature 027)
inbox-empty-received = Aucun message reçu
inbox-empty-received-hint = Les annonces qui vous sont adressées apparaissent ici. Pour voir ce que vous avez envoyé aux familles, ouvrez les envois.
inbox-empty-sent = Aucune annonce envoyée
inbox-empty-sent-hint = Les annonces envoyées apparaissent ici avec leur état de lecture. Commencez par un brouillon.
inbox-empty-archived = Archives vides
inbox-empty-archived-hint = Les annonces archivées sont rangées ici et restent consultables.
inbox-empty-drafts-hint = Les annonces non envoyées sont gardées ici pour les reprendre.
inbox-open-sent = Ouvrir les envois
inbox-open-received = Ouvrir la réception
inbox-open-drafts = Ouvrir les brouillons
inbox-settings-below = Réglages des messages et alertes
inbox-review-title = Vérification avant l’envoi
inbox-school = École
inbox-edit-notice = Modifier l’annonce

# group page (US4) (feature 027)
groups-info-title = Informations du groupe
groups-current-teacher = Enseignant responsable
groups-no-teacher = Aucun enseignant affecté pour le moment.
groups-manage = Gérer le groupe
groups-manage-hint = Nom, capacité, affectation et archivage. Le travail courant sur la liste reste plus haut.
groups-choose-other = Choisir un autre groupe
groups-days-none = Aucune séance prévue prochainement
groups-roster-search = Rechercher un élève par nom

# calendar (US4) (feature 027)
calendar-year-edit = Modifier l’année
calendar-state-current = En cours
calendar-state-upcoming = À venir
calendar-state-past = Terminé

# group week (US4) (feature 027)
groups-back-to-group = Retour au groupe

# threads empty (US4) (feature 027)
inbox-empty-threads-hint = Les conversations privées avec les familles et l’équipe apparaissent ici. On en ouvre une depuis la fiche d’un élève ou en réponse à une annonce.

# group week view 7 (feature 027)
schedule-week-prev-label = Semaine précédente
schedule-week-this-label = Cette semaine
schedule-week-next-label = Semaine suivante

# membership review (US4) (feature 027)
groups-review-title = Vérification avant confirmation
groups-review-pupil = Élève
groups-review-group = Groupe
groups-review-back = Retour
groups-review-confirm-transfer = Confirmer le transfert
groups-review-confirm-end = Confirmer la fin de l’adhésion
groups-review-transfer-effect = Son adhésion à { $from } prend fin et celle de { $to } commence le { $date }. Ses autres groupes ne changent pas et l’historique est conservé.
groups-review-end-effect = L’adhésion à { $group } prend fin le { $date }. L’historique reste conservé.

# compose title (US4) (feature 027)
item-title-label = Titre (facultatif)
item-title-hint = Le titre s’affiche sur l’écran verrouillé et dans l’e-mail. N’y mettez rien de privé.
inbox-title-hint = La première ligne du texte sert de titre à la vérification.

# Receipts (006, receipts milestone). The layout is the one approved on 2026-12-15.
receipt-number = N° du reçu
receipt-pupil = Nom et prénom de l’élève
receipt-group = Groupe
receipt-received-from = Reçu de
receipt-tuition-month = Frais de scolarité du mois de { $month } { $year }
receipt-tuition-month-label = Frais de scolarité pour
receipt-charge-label = Objet
receipt-amount-paid = Montant payé
receipt-amount-words = Montant en lettres
receipt-words-phrase = { $words }
receipt-payment-date = Date du paiement
receipt-payment-method = Mode de paiement
receipt-reference = Référence
receipt-signature = Signature et cachet
receipt-copy-mark = COPIE
receipt-reversed-mark = ANNULÉ
receipt-reversed-on = Annulé le { $date }
receipt-replaced-by = Remplacé par le reçu n° { $number }
receipt-credit = Crédit non affecté
receipt-total-received = Montant reçu
receipt-col-pupil = Élève
receipt-col-charge = Objet
receipt-col-amount = Montant
receipt-caption = Lignes du reçu
receipt-phone = Téléphone
receipt-email = E-mail
receipt-title = Reçu n° { $number }
receipt-print = Imprimer le reçu
receipt-view = Voir le reçu
receipt-endorsement = Émis par Manbitna
receipt-continued = Suite
receipt-print-original-hint = La première impression au bureau est l’original, les suivantes sont des copies.
tuition-receipt-number = N° du reçu
tuition-receipt-none = Sans reçu
tuition-legal-identifiers = Mentions du reçu
tuition-legal-label = Intitulé
tuition-legal-value = Valeur
tuition-legal-hint = Par exemple le numéro fiscal ou le registre de commerce. Cinq lignes au plus, reprises telles quelles sur chaque nouveau reçu.
tuition-legal-saved = Les mentions du reçu sont enregistrées.
tuition-legal-error = Renseignez l’intitulé et la valeur ensemble, cinq lignes au plus.

# Feature 029: student progress.
progress-open = Suivi de la mémorisation
progress-month = { $month } { $year }
progress-absence = Absences
progress-open-report = Ouvrir le bilan
progress-deducted = Points retirés
progress-deducted-help = Seules les absences non justifiées retirent des points. La mémorisation et la répétition ne changent pas.
progress-absent-days = Jours d’absence
progress-absence-value = { $unexcused } non justifiées · { $excused } justifiées
progress-memorization = Mémorisation
progress-mark-value = { $mark } sur { $max }
progress-no-mark = Non évalué
progress-repetition = Répétition
progress-repeat-value = { $done } sur { $target }
progress-unassigned = Non demandée
progress-lessons = Récitations
progress-empty = Aucune récitation pour l’instant.
progress-add = Noter une récitation
progress-save = Enregistrer
progress-date = Date
progress-kind = Type
progress-kind-new = Nouvelle mémorisation
progress-kind-recent = Révision récente
progress-kind-distant = Révision ancienne
progress-passage = Passage
progress-page = Page
progress-page-help = Une page du mushaf Warsh, ou choisissez la sourate et les versets ci-dessous.
progress-surah = Sourate
progress-surah-none = Aucune
progress-from = Du verset
progress-to = Au verset
progress-verse-one = { $surah } { $from }
progress-verse-range = { $surah } { $from } – { $to }
progress-verse-across = { $surah } { $from } – { $other } { $to }
progress-passage-page = Page { $page } · { $range }
progress-mark = Note de mémorisation sur { $max }
progress-mark-short = Note
progress-mark-help = Laissez vide si le passage n’est pas évalué.
progress-slips = Erreurs et soufflages
progress-slips-value = { $errors } erreurs · { $prompts } soufflages
progress-errors = Erreurs
progress-prompts = Soufflages
progress-target = Répétitions demandées
progress-target-help = Mettez zéro si aucune répétition n’est demandée.
progress-count = Nombre de répétitions
progress-count-help = Pour en retirer, saisissez un nombre négatif et un motif.
progress-add-practice = Ajouter des répétitions
progress-corrected = Corrigé
progress-correct = Corriger cette récitation
progress-reason = Motif
progress-void = Annuler cette récitation
progress-void-effect = Elle ne compte plus dans aucun résultat et reste dans l’historique.
progress-notice-recorded = Récitation enregistrée.
progress-term-of-year = { $label } · { $year }
progress-period-label = Période
progress-period-month = Mois
progress-period-term = Trimestre
progress-period-year = Année
progress-period-earlier = Période précédente
progress-period-later = Période suivante
progress-period-before = Précédent : { $period }
progress-no-period = L’école n’a ni trimestre ni année à cette date.
progress-absence-deducted = { $days } · points retirés : { $shown }
progress-note = Mot de l’enseignant
progress-feedback = Appréciation
progress-home-activity = À pratiquer à la maison
progress-note-empty = Aucun mot pour cette période.
progress-note-write = Rédiger le mot du trimestre
progress-notice-noted = Le mot a été enregistré.
progress-error-note-long = { $max } caractères au maximum.
progress-error-note-empty = Écrivez une appréciation ou une activité.
progress-print-action = Imprimer
progress-print = Bulletin à imprimer
progress-print-more = Et { $shown } de plus.
progress-result = Résultat
progress-this-period = Cette période
progress-pupil = Élève
progress-roster = Suivi du groupe
progress-roster-empty = Aucun élève ne correspond.
progress-filter-label = Afficher
progress-filter-all = Tous les élèves
progress-filter-incomplete = Répétitions incomplètes
progress-filter-absent = Absent deux fois ou plus
progress-goals = Objectifs
progress-goals-empty = Aucun objectif pour ce type de période.
progress-goals-set = Fixer les objectifs
progress-goal-new = Nouveaux passages
progress-goal-revision = Passages à réviser
progress-goal-line = {$label} : {$done} sur {$target}
progress-awards = Distinctions
progress-awards-empty = Aucune distinction sur cette période pour le moment.
progress-award-attendance = Étoile d’assiduité
progress-award-juz = Gardien d’un juz
progress-award-revision = Champion de la révision
progress-award-flawless = Récitation sans faute
progress-award-progress = Progrès remarquable
progress-certificate = Certificat de reconnaissance
progress-certificate-to = Décerné à
progress-notice-goals = Objectifs enregistrés.
progress-filter-homework = Devoirs manquants
progress-view-attention = À suivre
progress-view-repetition = Répétition incomplète
progress-homework = Devoirs
progress-homework-empty = Aucun devoir sur cette période.
progress-outstanding = À rendre
progress-subject-count = {$subject} : {$done} sur {$all} remis
progress-exercises = Exercices
progress-exercises-empty = Aucun exercice pour le moment.
progress-exercise = Exercice
progress-exercise-add = Nouvel exercice
progress-subject = Matière
progress-due = À rendre le
progress-handed-in = Remis
progress-not-handed-in = Non remis
progress-all-handed-in = Tout le monde l’a remis.
progress-none-handed-in = Personne pour le moment.
progress-record-handins = Noter comme remis
progress-undo-handin = Annuler la remise
progress-withdraw = Retirer l’exercice
progress-withdraw-effect = Il disparaît de tous les bilans. La trace est conservée.
progress-notice-homework = Enregistré.
recitation-title = Récitation du groupe
recitation-save = Enregistrer et passer au suivant
recitation-recorded = Enregistré
recitation-errors = Erreurs
recitation-prompts = Soufflages
recitation-previous = Passage précédent
recitation-next = Passage suivant
recitation-no-passage = Aucun passage choisi
recitation-again = Noter un autre passage
recitation-show-date = Afficher la date
recitation-reused = Cette récitation a déjà été enregistrée avec d’autres valeurs. Vérifiez-la, puis corrigez-la depuis la page de l’élève.
# The apps, when a write did not reach the school (FR-036).
recitation-not-saved = Non enregistré. Vérifiez la connexion, puis renvoyez.
recitation-resend = Renvoyer
progress-absence-days = { $count ->
    [one] { $shown } jour
   *[other] { $shown } jours
}
progress-absence-detail = Points retirés : { $shown }
progress-goal-reached = { $label } · objectif atteint
progress-error-exercise-title = Saisissez un titre de 120 caractères au plus.
progress-error-subject = Saisissez une matière de 60 caractères au plus.
progress-error-due = Choisissez une date de remise.
progress-settings = Déduction d’absence
progress-deduction = Points par jour non excusé
progress-deduction-help = De 0 à { $max }. Les jours excusés ne coûtent rien.
progress-error-deduction = Saisissez un nombre entier de 0 à { $max }.
progress-notice-settings = La déduction a été enregistrée.
progress-notice-corrected = Correction enregistrée.
progress-notice-voided = Récitation annulée.
progress-notice-practised = Répétitions enregistrées.
progress-error-passage = Indiquez une page valide, ou une sourate et des versets valides, pas les deux.
progress-error-date = Date invalide ou dans le futur.
progress-error-absent = L’élève est noté absent ce jour-là.
progress-error-kind = Choisissez un type.
progress-error-mark = Une note de { $min } à { $max }.
progress-error-slips = Un nombre de { $min } à { $max }.
progress-error-target = Un nombre de { $min } à { $max }.
progress-error-count = Le total ne peut dépasser les répétitions demandées ni passer sous zéro.
progress-error-reason = Indiquez un motif de { $min } à { $max } caractères.
progress-destinations = Suivi
progress-report = Bilan
progress-map-memorization = Mémorisation
progress-map-repetition = Répétition
progress-unit = Unité d’apprentissage
progress-units-small = Sourates, versets et pages
progress-unit-scope = Le choix vaut pour la mémorisation et la répétition de cet élève. Les devoirs déjà donnés gardent leurs limites.
progress-unit-view-only = Ce changement ne concerne que l’affichage. L’unité d’apprentissage est fixée par l’enseignant ou la direction.
progress-unit-example = Exemple sur la carte
progress-unit-jump = Commencer par les sourates courtes · hizb 60
progress-unit-current = Unité d’apprentissage : { $unit }
progress-unit-change = Changer d’unité
progress-unit-size = Versets par groupe
progress-unit-size-help = Pour les groupes de versets. Le dernier groupe s’arrête à la fin de la sourate.
progress-unit-preview = Voir un exemple
progress-unit-apply = Appliquer à cet élève
progress-unit-missing = Unité d’apprentissage non définie
progress-unit-missing-map = Unité non définie · carte par pages
progress-start = Sourate de départ
progress-start-verse = Verset de départ
progress-group-missing = Élèves sans unité d’apprentissage : { $shown }
progress-group-apply = Appliquer à ceux qui n’en ont pas
progress-notice-group-unit = L’unité a été appliquée aux élèves qui n’en avaient pas.
progress-unit-surah = Sourate entière
progress-unit-verses = Passages de { $shown } versets
progress-unit-page = Page
progress-unit-eighth = Huitième de hizb
progress-unit-quarter = Quart de hizb
progress-unit-half = Moitié de hizb
progress-unit-hizb = Hizb entier
progress-unit-choice-surah = Sourate entière
progress-unit-choice-verses = Passage d’une sourate
progress-unit-choice-page = Page
progress-unit-choice-eighth = Huitième de hizb
progress-unit-choice-quarter = Quart de hizb
progress-unit-choice-half = Moitié de hizb
progress-unit-choice-hizb = Hizb entier
progress-short-surahs = Sourates courtes du hizb { $hizb }
progress-view-change = Changer l’affichage
progress-preview = Aperçu
progress-example = Exemple
progress-preview-only = Cet aperçu ne change rien pour les autres.
progress-preview-back = Revenir au réglage de l’enseignant
progress-juz-label = Les 30 juz
progress-division = Division du hizb
progress-division-help = Chaque case vaut un huitième. Choisissez un groupe pour voir ses limites.
progress-log-mark = Mémorisation { $mark } sur { $max }
progress-log-repeat = Répétition { $done } sur { $target }
progress-log = Journal des récitations
progress-log-all = Tous les passages ({ $count })
progress-done-actual = Répétitions faites
progress-done-counted = Répétitions comptées
progress-counting-rule = Les répétitions comptent jusqu’à l’objectif de chaque passage. Un passage n’en compense pas un autre.
progress-map-help = Choisissez un juz pour voir ses passages · riwaya Warsh
progress-juz-previous = Juz précédent
progress-juz-next = Juz suivant
progress-juz-choose = Choisir le juz
progress-title-juz = Juz { $number }
progress-juz-name = Juz { $number } : { $state }
progress-hizb-label = Les deux hizb du juz
progress-title-surah = Sourate { $surah }
progress-title-page = Page { $page }
progress-title-eighth = Huitième { $number } · hizb { $hizb }
progress-title-quarter = Quart { $number } · hizb { $hizb }
progress-title-half = Moitié { $number } · hizb { $hizb }
progress-title-hizb = Hizb { $hizb }
progress-state-untouched = Pas commencé
progress-state-learning = En cours
progress-state-revision = À réviser
progress-state-memorized = Mémorisé
progress-state-mastered = Maîtrisé
progress-repeats-unassigned = Non demandé
progress-repeats-pending = À faire
progress-repeats-partial = En partie
progress-repeats-complete = Terminé
progress-memorized-total = Mémorisé
progress-period-total = Total de la période
progress-total-line = Total de la période : { $value }
progress-hizb-memorized = Ce hizb : { $done } sur { $total } mémorisés
progress-hizb-repeated = Ce hizb : { $value }
progress-next = Prochain passage à finir
progress-plan = Programme de récitation
progress-revise = Révision conseillée
progress-days-since = { $count ->
    [one] Un jour depuis la dernière récitation
   *[other] { $shown } jours depuis la dernière récitation
}
progress-verse-rest = { $verse } (suite)
progress-verse-start = { $verse } (début)
progress-passage-other = Choisir un autre passage
progress-notice-unit = L’unité d’apprentissage a été changée.
progress-no-absence = Aucune absence ce mois-ci.
progress-excused = Absence justifiée
progress-unexcused = Absence non justifiée
progress-sources = Découpage et licences
progress-scheme = Huitièmes qui commencent dans un verset
progress-scheme-help = La lecture est celle de Warsh. Ces huitièmes partagent un verset avec le précédent et en montrent la suite.
progress-starts-inside = { $surah }, dans le verset { $verse }
progress-licences = Licences
progress-credit-eighths = Limites des huitièmes : Noureddine El-Ahmadi, ma-mushaf-muhammadi-data v1.0.0 (2026), sous licence CC BY 4.0, converties ici en numéros de versets et positions.
progress-credit-pages = Pages, hizb et sourates : quran-meta 7.1.0 de Quran-Center, licence MIT.
audit-action-progress-lesson-corrected = Récitation corrigée
audit-action-progress-lesson-voided = Récitation annulée
audit-action-progress-practice-reversed = Répétitions retirées
audit-action-progress-unit-changed = Unité d’apprentissage modifiée
audit-action-progress-settings-changed = Déduction d’absence modifiée
audit-action-progress-exercise-withdrawn = Exercice retiré
audit-action-progress-handin-reversed = Remise annulée
audit-action-progress-goals-changed = Objectifs modifiés
audit-field-learning-unit = Unité d’apprentissage
audit-field-verse-group-size = Versets par groupe
audit-field-absence-deduction = Points par jour non excusé
audit-field-lesson-passage = Passage
audit-field-lesson-date = Date
audit-field-lesson-kind = Type
audit-field-memorization-mark = Note
audit-field-lesson-errors = Erreurs
audit-field-lesson-prompts = Soufflages
audit-field-repetitions = Répétitions

# Suggestion box (030).
suggestions-title = Boîte à idées
suggestions-col-sender = Expéditeur
suggestions-one = Suggestion
suggestions-prompt = { $gender ->
    [female] Que proposez-vous d’améliorer ?
   *[male] Que proposez-vous d’améliorer ?
}
suggestions-field = Votre suggestion
suggestions-privacy = Les directeurs de l’école voient votre nom et votre suggestion. L’assistance Manbitna le peut aussi lorsqu’elle aide l’école.
suggestions-warning = Ne citez pas d’élèves ni d’informations personnelles. Pour une urgence, contactez directement l’école.
suggestions-send = Envoyer la suggestion
suggestions-sent = Votre suggestion est arrivée à la direction
suggestions-mine = Mes suggestions
suggestions-empty = Aucune suggestion ici
suggestions-more = Voir plus
suggestions-unseen = Nouvelle réponse
suggestions-state-received = Reçue
suggestions-state-review = À l’étude
suggestions-state-adopted = Adoptée
suggestions-state-deferred = Reportée
suggestions-open = En attente de décision
suggestions-answered = Répondues
suggestions-reply = Réponse de la direction
suggestions-start-review = Commencer l’étude
suggestions-decide = Décision
suggestions-correct = Corriger la décision
suggestions-decision = Décision
suggestions-explanation = Qu’est-ce qui va changer ? Ou pourquoi reporter ?
suggestions-correction-reason = Raison de la correction
suggestions-save = Envoyer la décision
suggestions-decision-saved = La décision a été envoyée à l’auteur
suggestions-stale = Cette suggestion a changé depuis son ouverture. Vérifiez son état puis réessayez.
suggestions-who = Qui peut envoyer une suggestion
suggestions-who-teachers = Les enseignants affectés à un cours ou à un remplacement le peuvent toujours.
suggestions-who-staff = Personnel administratif
suggestions-who-guardians = Responsables légaux
suggestions-who-save = Enregistrer
suggestions-who-saved = Choix enregistré
suggestions-reason = Raison du changement
suggestions-error-text = Écrivez de 1 à 1000 caractères.
suggestions-error-explanation = Écrivez une explication de 1 à 1000 caractères.
suggestions-error-reason = Indiquez la raison.
audit-action-suggestion-participation-changed = Changement des auteurs de suggestions

## 028 mobile redesign
nav-timetable = Emploi du temps
more-search-hint = Rechercher un service
more-no-results = Aucun résultat
more-clear-search = Effacer la recherche
today-sessions-title = Séances du jour
fees-follow-up-title = Suivi des frais
week-schedule-title = Emploi du temps hebdomadaire
school-messages-title = Messages de l'école
absent-today-title = Absents aujourd'hui
home-running-title = En cours
home-running-tag = En cours
home-running-until = Jusqu'à { $time }
home-registers-done = Registres complétés
home-registers-done-count = { $done } sur { $expected }
home-running-count =
    { $count ->
        [one] { $count } séance en cours
       *[other] { $count } séances en cours
    }

# 028: office attendance screens on the phones.
home-overdue-ended = Les cours se sont terminés à { $time }
home-review = Voir
today-all-covered = Chaque séance a un enseignant
today-earlier = Séances précédentes
session-upcoming = À venir
outstanding-open = Ouvrir la feuille
outstanding-late-count = En retard : { $number }
outstanding-remind-send = Envoyer le rappel
week-today = Aujourd’hui
week-published = Publié
week-no-sessions = Aucune séance ce jour
week-back-to-today = Revenir à aujourd’hui
week-warnings = Alertes de planification
week-warnings-count = Alertes : { $number }
week-warnings-note = L’emploi du temps peut être enregistré et publié avec ces alertes.
week-year-published = Année scolaire { $year } · publié le { $date }
more-people-search = Rechercher une personne
more-people-search-detail = Élèves, familles et personnel
register-not-open-yet = L’appel n’est pas encore ouvert.
register-roster-title = Liste des élèves
home-overdue-count =
    { $count ->
        [one] { $count } feuille d’appel à compléter
        *[other] { $count } feuilles d’appel à compléter
    }
sessions-count =
    { $count ->
        [one] { $count } séance
        *[other] { $count } séances
    }
register-pupils-count =
    { $count ->
        [one] { $count } élève
        *[other] { $count } élèves
    }
register-title = Appel

# 028: messages, composer and recipient picker.
inbox-options = Options
inbox-announcements = Annonces
inbox-choose-recipients = Choisir les destinataires
inbox-change-recipients = Changer les destinataires
inbox-confirm-selection = Confirmer le choix
inbox-search-recipients = Rechercher par nom
inbox-back-to-received = Revenir à la boîte de réception

# 028: messages review action.
inbox-review-action = Relire

# 028 (iPhone): composer review, fee statement and groups.
inbox-review-notice-title = Relire l'annonce

# 028: fee follow-up.
tuition-no-match = Aucun frais ne correspond à cette recherche

# 028: late scan context (FR-027).
scan-late = La séance s'est terminée à { $time }. Un scan enregistre encore la présence dans ce registre.
scan-late-no-alert = La séance s'est terminée à { $time }. Un scan enregistre encore la présence, mais aucune alerte d'arrivée ne sera envoyée.

# 028: groups list.
groups-totals = { $groups } groupes · { $seats } places occupées
groups-search-or-teacher = Rechercher un groupe ou un enseignant
suggestions-board-title = Suggestions de l'école
suggestions-directors-only = Direction uniquement
suggestions-oldest-first = Les plus anciennes d'abord
suggestions-newest-first = Dernière décision d'abord
suggestions-follow-up = Suivi de la suggestion
suggestions-private-reply = La réponse va à l’auteur et à la direction. L’assistance Manbitna peut aussi la lire lorsqu’elle aide l’école.
suggestions-action-adopt = Adopter la suggestion
suggestions-action-defer = Reporter
suggestions-adopt-note = Adopter engage à mettre l'idée en œuvre. Précisez la prochaine étape.
suggestions-defer-note = Expliquez à l'auteur pourquoi la suggestion est reportée.

# 028: pupil profile.
students-tab-manage = Gestion
group-next-lessons = Prochains cours
students-photo-action = Changer la photo
students-attendance-register = Registre de présence
subject-timetable-action-pupil = Emploi du temps de l'élève
students-tab-brief = Résumé
students-tab-family = Famille
calendar-programmes-title = Programmes d'études
calendar-programme-different-days = Choisir d'autres jours
calendar-programme-days-required = Choisissez au moins un jour.
calendar-programme-save = Enregistrer le programme
tuition-school-total = Total restant pour l'école
tuition-summary-overdue-part = dont en retard
tuition-student-file = Dossier de l'élève
groups-no-match = Aucun groupe ne correspond à cette recherche
inbox-new-announcement = Nouvelle annonce

# 028: scanner on the phone.
nav-scan = Scanner
scan-camera-denied = La caméra est refusée. Autorisez-la dans les réglages du téléphone, ou complétez le registre à la main.
scan-camera-denied-entrance = La caméra est refusée. Autorisez-la dans les réglages du téléphone.
scan-open-settings = Ouvrir les réglages
scan-open-registers = Ouvrir les registres du jour
scan-camera-missing = Ce téléphone n’a pas de caméra. Complétez le registre à la main.
scan-camera-failed = La caméra n’a pas démarré.
scan-camera-switch = Changer de caméra
scan-reconcile = Vérifier le résultat

## 028 iPhone scanner (wave B)
scan-attendance = Scanner la présence
scan-this-class = Scanner les cartes de ce cours
home-start-attendance = Démarrer l’appel
register-remaining-of = Reste { $remaining } sur { $total }

## 028 iPhone wave C
register-mark-rest = Marquer les autres présents
scan-late-no-alert-manual = Le cours est terminé. Vous pouvez scanner sans envoi d’alerte d’arrivée, ou compléter le registre à la main.

# 028: group page.
groups-lessons-title = Prochaines séances
groups-lessons-empty = Aucune séance dans les deux prochaines semaines
# Feature 031: school conversations
conversations-title = Discussions
conversations-nav = Discussions
conversations-create = Créer
conversations-new-group = Nouveau groupe
conversations-new-notice = Nouvelle annonce
conversations-filter-private = Privées
conversations-filter-button = Filtrer
conversations-filter-unread-only = Non lues
conversations-filter-enquiries = Demandes au secrétariat
conversations-filter-handover = À reprendre
conversations-search-conversations = Conversations
conversations-search-people = Personnes à qui écrire
conversations-search-messages = Messages
conversations-older = Voir les plus anciens
conversations-kind-room = Groupe
conversations-kind-discussion = Discussion officielle
conversations-kind-thread = Ancien fil
conversations-search-placeholder = Rechercher dans les conversations
conversations-search-empty = Aucun résultat
conversations-filter-all = Tout
conversations-filter-notices = Discussions officielles
messages-announcements = Annonces
conversations-filter-groups = Groupes
conversations-empty = Aucune conversation pour le moment
conversations-empty-chat = Démarrer la conversation
conversations-empty-discussion = Soyez le premier à poser une question
conversations-tab-discussion = Discussion
conversations-tab-private = Réponse privée
conversations-private-only = Cette annonce autorise uniquement les réponses privées.
conversations-private-to = Conversation privée avec
conversations-private-warning = Les autres destinataires ne voient pas votre réponse. La direction peut consulter l’échange pour un motif enregistré visible.
conversations-public-warning = Tous les destinataires autorisés voient cette réponse. Évitez les informations personnelles.
conversations-guardian-warning = Utilisez les réponses publiques uniquement pour les informations partagées.
conversations-guardian-label = Responsable légal
conversations-direct-new = Nouveau message
conversations-direct-private = Une conversation privée entre vous deux. L’administration ne l’ouvre qu’avec un motif enregistré, visible par vous deux.
conversations-direct-readonly = Il n’est plus possible d’envoyer de messages ici. Les messages précédents restent visibles.
conversations-direct-not-joined = Pas encore inscrit
conversations-direct-call = Appeler
conversations-write = Écrire
conversations-write-guardian = Écrire au tuteur
conversations-profile = Fiche
conversations-direct-search = Rechercher par nom
conversations-direct-staff = Personnel de l’école
conversations-direct-guardians = Parents et tuteurs
conversations-direct-none = Aucune personne à qui vous pouvez écrire ne porte ce nom
conversations-direct-more = La liste est plus longue. Saisissez un nom.
conversations-direct-not-joined-error = Cette personne n’est pas encore inscrite : vous ne pouvez pas lui écrire.
conversations-review-notice = L’administration a lu cette conversation : { $actor } · { $when } · Motif : { $reason }
conversations-direct-reports = Signalements sur les conversations privées
conversations-direct-review = Lire la conversation
conversations-direct-review-reason = Motif de la lecture
conversations-direct-review-warning = Votre motif est enregistré et visible par les deux personnes.
conversations-direct-report-reviewed = Traité
conversations-direct-report-dismissed = Rejeter le signalement
conversations-direct-reports-empty = Aucun signalement ouvert
conversations-direct-report-closed = Signalement clos
conversations-direct-review-upto = Messages jusqu’au moment de la lecture
conversations-official-answer = Réponse officielle
conversations-useful = Utile
conversations-like = J’aime
conversations-reply = Répondre
conversations-quote = Citer
conversations-replying-to = En réponse à
conversations-cancel = Annuler
conversations-send-chat = Envoyer
conversations-send-public = Publier dans la discussion
conversations-send-private = Envoyer en privé
conversations-placeholder-chat = Écrire un message au groupe…
conversations-placeholder-question = Poser une question ou participer…
conversations-placeholder-answer = Écrire votre réponse…
conversations-placeholder-private = Écrire un message privé…
conversations-mute = Couper les alertes
conversations-unmute = Réactiver les alertes
conversations-muted = Silencieuse
conversations-pinned = Épinglé
conversations-pin = Épingler
conversations-unpin = Désépingler
conversations-close = Fermer la discussion
conversations-reopen = Rouvrir la discussion
conversations-archive = Archiver
conversations-closed-banner = La discussion est fermée. La réponse privée reste disponible.
conversations-paused-banner = Les publications sont en pause jusqu’à la désignation d’un modérateur actif.
conversations-archived-banner = Cette conversation est archivée en lecture seule.
conversations-disabled-banner = L’école a désactivé les nouvelles publications ici ; l’historique autorisé reste lisible.
conversations-report = Signaler
conversations-report-reason = Motif du signalement
conversations-report-sent = Signalement envoyé aux modérateurs
conversations-reports-title = Signalements ouverts
conversations-hide = Masquer la publication
conversations-hide-reason = Motif du masquage
conversations-hidden-placeholder = Cette publication a été masquée par un modérateur.
conversations-correct = Corriger
conversations-correction-label = Correction d’une publication précédente
conversations-correction-reason = Motif de la correction
conversations-moderator = Modérateur
conversations-assign-moderator = Changer de modérateur
conversations-members-count = participants
conversations-unread = Non lu
conversations-poll-create = Créer un sondage
conversations-poll-question = Question du sondage
conversations-poll-option = Option
conversations-poll-votes = Votes
conversations-poll-vote-hint = Choisissez une option (modifiable tant que la discussion est ouverte)
conversations-room-name = Nom du groupe
conversations-room-purpose = Objet du groupe
conversations-room-segments = Choisissez un ou plusieurs groupes
conversations-seg-all-staff = Tout le personnel
conversations-seg-teachers-only = Enseignants
conversations-seg-group-teachers = Enseignants du groupe
conversations-seg-group-guardians = Responsables du groupe
conversations-seg-committee = Membres nommés du comité
conversations-preview-reach = Destinataires uniques
conversations-preview-btn = Aperçu des destinataires
conversations-create-btn = Créer le groupe
conversations-new-title = Nouveau message
conversations-new-notice-hint = Un message officiel de l’école aux personnes choisies ; les réponses restent privées
conversations-new-discussion-hint = Une annonce que les destinataires peuvent discuter
conversations-new-discussion-off = Les discussions sont désactivées pour l’école.
conversations-new-group-hint = Une discussion de groupe pour se coordonner
conversations-audience-search = Rechercher une classe ou un membre du personnel
conversations-audience-school = Toute l’école
conversations-audience-guardians = Parents des classes
conversations-audience-teachers = Enseignants des classes
conversations-audience-chosen = Sélection : { $n }
conversations-audience-of = { $done } sur { $total }
conversations-audience-select-all = Tout sélectionner
conversations-audience-clear-all = Tout effacer
conversations-audience-all-classes = Toutes les classes
conversations-audience-remove = Retirer { $label }
conversations-audience-none = Aucun public choisi pour l’instant
conversations-policy-label = Politique de réponse
conversations-policy-private-only = Réponses privées uniquement (par défaut)
conversations-policy-discussion = Discussion des destinataires avec réponse privée
conversations-settings-title = Paramètres des conversations
conversations-settings-group-chat = Activer les groupes de discussion
conversations-settings-discussions = Activer les discussions sous les annonces
conversations-settings-reason = Motif du changement
conversations-settings-saved = Paramètres enregistrés
conversations-pending = Envoi…
conversations-failed = Échec de l’envoi
conversations-retry = Réessayer
conversations-refresh = Actualiser
conversations-live-connected = Mises à jour en direct
conversations-live-offline = Actualisation manuelle
conversations-error-invalid = Vérifiez les champs requis puis réessayez.
conversations-error-closed = Cette conversation est fermée ou en pause.
conversations-error-conflict = L’aperçu a changé ou une action est en conflit. Réessayez.
conversations-error-denied = Vous n’avez plus accès à cette conversation.
conversations-alert-title = Nouvelle activité
conversations-alert-body = Une nouvelle publication est disponible dans une conversation autorisée.
conversations-time-now = À l’instant
conversations-time-secs = il y a { $n } s
conversations-time-mins = il y a { $n } min
conversations-time-hours = il y a { $n } h
conversations-time-days = il y a { $n } j
audit-action-conversation-settings-updated = Mise à jour des paramètres des conversations
audit-action-conversation-room-created = Création d’un groupe de conversation
audit-action-conversation-moderated = Modération d’une conversation
audit-action-conversation-corrected = Correction d’une publication


## 034 Google Play store screenshots (captions above each screen)

store-shot-guardian-home = Suivez la présence de vos enfants au quotidien
store-shot-register = Faites l’appel en un geste par élève
store-shot-scan = Scannez la carte de l’élève, sa présence est enregistrée
store-shot-school = Toute l’école dans votre poche
store-shot-office-home = Tout ce qui vous attend aujourd’hui, sur une page
store-shot-tuition = Les frais de chaque famille, clairs et à jour

## 035 Privacy policy page (/privacy)

privacy-title = Politique de confidentialité
privacy-version = Version 1, en vigueur depuis le 19 décembre 2026
privacy-intro = Cette politique explique ce que Manbitna collecte quand une école l’utilise, pourquoi, et qui peut le voir. Manbitna est exploité par son fondateur. Pour toute question, écrivez à privacy@manbitna.com.
privacy-language = Langue
privacy-s1-title = Qui est responsable
privacy-s1-p1 = Manbitna fournit un service de gestion scolaire aux écoles. Chaque école est responsable des données de ses élèves, de ses familles et de son personnel, et décide de ce qui est saisi. Manbitna traite ces données pour le compte de l’école et à aucune autre fin.
privacy-s2-title = Ce que nous collectons
privacy-s2-p1 = Selon votre rôle dans l’école, Manbitna conserve :
privacy-s2-li1 = Identité et coordonnées : noms, adresses e-mail, numéros de téléphone et votre rôle dans l’école.
privacy-s2-li2 = Dossiers des élèves : inscription, groupes, responsables et leur lien avec l’élève, et une photo de profil si l’école en ajoute une.
privacy-s2-li3 = Vie scolaire : emplois du temps, présences et leurs corrections, passages de cartes d’élève, absences et remplacements, et suivi des apprentissages.
privacy-s2-li4 = Communication : annonces et accusés de lecture, conversations et suggestions.
privacy-s2-li5 = Argent : frais de scolarité, paiements et leurs annulations, et rémunération des enseignants.
privacy-s2-li6 = Inventaire du matériel de l’école.
privacy-s2-li7 = Données de connexion et d’appareil : codes de connexion à usage unique envoyés par e-mail, un cookie qui vous garde connecté, le nom de l’appareil utilisé pour vous connecter, et un jeton pour vous envoyer des notifications.
privacy-s2-li8 = Rapports de plantage et d’erreur des applications. Ils ne contiennent aucune donnée personnelle.
privacy-s2-li9 = Les e-mails que nous vous envoyons : codes de connexion, invitations et, si vous le choisissez, annonces.
privacy-s3-title = Pourquoi nous les utilisons
privacy-s3-p1 = Uniquement pour faire fonctionner le service de l’école (appels, annonces, frais et emplois du temps), vous connecter en sécurité, envoyer les messages que vous ou votre école demandez, et assurer le bon fonctionnement du service et corriger les pannes.
privacy-s4-title = Qui peut les voir
privacy-s4-p1 = Ce que chacun voit dépend de son rôle et de ses droits dans son école. Une école ne voit jamais les données d’une autre école. Les familles ne voient jamais les coordonnées des autres familles. L’équipe de Manbitna n’accède aux données d’une école que pour l’assistance demandée par l’école, et cet accès est enregistré.
privacy-s5-title = Ce que nous ne faisons jamais
privacy-s5-p1 = Nous ne vendons pas de données, n’affichons pas de publicité, n’utilisons aucun traceur publicitaire ou de mesure d’audience, et ne profilons personne.
privacy-s6-title = Prestataires
privacy-s6-p1 = Pour faire fonctionner le service, nous faisons appel à des prestataires d’hébergement et de base de données, d’envoi d’e-mails, de notifications et de rapports de plantage. Ils agissent uniquement pour fournir le service. Certains d’entre eux opèrent hors de votre pays.
privacy-s7-title = Durée de conservation
privacy-s7-p1 = Les données sont conservées tant que l’école utilise Manbitna et selon ce qui est convenu avec elle. Les corrections n’effacent jamais l’historique : elles s’ajoutent comme de nouveaux enregistrements. Quand une école part, elle dispose de 90 jours pour exporter ses données, qui sont ensuite supprimées.
privacy-s8-title = Vos droits
privacy-s8-p1 = Vous pouvez demander à consulter, corriger ou supprimer les données vous concernant ou concernant votre enfant. Adressez-vous d’abord à votre école, ou écrivez à privacy@manbitna.com : nous répondons ou transmettons votre demande à l’école. Pour faire supprimer votre compte, écrivez à la même adresse.
privacy-s9-title = Enfants
privacy-s9-p1 = Les données des élèves, souvent des enfants, sont saisies par leur école. Les enfants ne créent pas de compte eux-mêmes. Les responsables ne voient que leurs propres enfants.
privacy-s10-title = Sécurité
privacy-s10-p1 = Les données sont chiffrées pendant leur transmission. La connexion se fait par des codes à usage unique envoyés par e-mail, sans mot de passe. Les données de chaque école sont séparées et l’accès est vérifié à chaque demande. Les actions sensibles sont enregistrées.
privacy-s11-title = Cookies
privacy-s11-p1 = Nous utilisons un seul cookie, pour vous garder connecté. Nous n’utilisons aucun autre cookie.
privacy-s12-title = Modifications
privacy-s12-p1 = Quand cette politique change, la nouvelle version est publiée ici avec sa date. Les écoles sont prévenues des changements importants avant leur entrée en vigueur.
privacy-s13-title = Contact
privacy-s13-p1 = Pour toute question sur vos données, écrivez à privacy@manbitna.com.
privacy-link = Politique de confidentialité
privacy-v2-version = Version 2, en vigueur depuis le 24 décembre 2026
privacy-v2-changes = Ce qui change dans cette version : elle décrit les journaux techniques du service, ce qu’ils conservent quand une demande est refusée, qui les consulte, et le recours à un prestataire de surveillance des journaux.
privacy-v2-s2-li10 = Journaux techniques des requêtes adressées au service, avec l’adresse demandée, l’adresse IP et le navigateur ou l’application utilisés. Quand le service refuse un formulaire ou une requête comme non valide, le journal conserve aussi ce qui a été envoyé, y compris des informations sur les élèves et leurs responsables, et le message affiché en réponse. Les codes de connexion et les cookies de session ne sont jamais conservés.
privacy-v2-s4-p1 = Ce que chacun voit dépend de son rôle et de ses droits dans son école. Une école ne voit jamais les données d’une autre école. Les familles ne voient jamais les coordonnées des autres familles. L’équipe de Manbitna n’accède aux dossiers d’une école que pour l’assistance demandée par l’école, et cet accès est enregistré. Le fondateur de Manbitna consulte aussi les journaux techniques décrits ci-dessus pour repérer et corriger les pannes, sans demande de l’école.
privacy-v2-s6-p1 = Pour faire fonctionner le service, nous faisons appel à des prestataires d’hébergement et de base de données, d’envoi d’e-mails, de notifications, de rapports de plantage et de surveillance des journaux. Ils agissent uniquement pour fournir le service. Certains d’entre eux opèrent hors de votre pays.
privacy-v2-s7-p1 = Les données sont conservées tant que l’école utilise Manbitna et selon ce qui est convenu avec elle. Les corrections n’effacent jamais l’historique : elles s’ajoutent comme de nouveaux enregistrements. Quand une école part, elle dispose de 90 jours pour exporter ses données, qui sont ensuite supprimées. Les journaux techniques sont conservés peu de temps, puis supprimés automatiquement.
privacy-v1-link = Version précédente : version 1
privacy-v1-ended = Cette version n’est plus en vigueur.
privacy-current-link = Lire la politique actuelle
privacy-v3-version = Version 3, en vigueur à partir du 25 décembre 2026
privacy-v3-changes = Ce qui change dans cette version : les rapports de panne et d’erreur indiquent désormais qui a été touché.
privacy-v3-s2-li8 = Les rapports de panne et d’erreur des applications et du site. Quand vous êtes connecté, ils portent votre adresse e-mail, les numéros de votre compte et de votre adhésion, votre école et votre rôle, pour savoir qui a été touché. Ils indiquent aussi les derniers écrans et actions, et l’appareil ou le navigateur. Ils ne contiennent jamais ce que vous avez saisi, ni noms, ni numéros de téléphone.
privacy-v4-version = Version 4, en vigueur à partir du 26 décembre 2026
privacy-v4-changes = Ce qui change dans cette version : une erreur sur le site peut désormais envoyer un enregistrement masqué de la page.
privacy-v4-s2-li8 = Les rapports de panne et d’erreur des applications et du site. Quand vous êtes connecté, ils portent votre adresse e-mail, les numéros de votre compte et de votre adhésion, votre école et votre rôle, pour savoir qui a été touché. Ils indiquent aussi les derniers écrans et actions, et l’appareil ou le navigateur. Ils ne contiennent jamais ce que vous avez saisi, ni noms, ni numéros de téléphone. Sur le site, quand vous êtes connecté et qu’une page échoue, un enregistrement d’environ la dernière minute de cette page est aussi envoyé. Les textes, les saisies et les images sont masqués sur votre appareil avant l’envoi.
privacy-v5-version = Version 5, en vigueur à partir du 27 décembre 2026
privacy-v5-changes = Ce qui change dans cette version : l’assistance Manbitna peut désormais ouvrir une école sans que celle-ci le demande.
privacy-v5-s4-p1 = Ce que chacun voit dépend de son rôle et de ses droits dans son école. Une école ne voit jamais les données d’une autre école. Les familles ne voient jamais les coordonnées des autres familles. L’équipe de Manbitna peut ouvrir une école pour l’assister et corriger les pannes, sans que l’école le demande. Elle peut alors voir et faire tout ce que peut un membre de l’école, y compris lire les messages privés, les frais, les salaires et les numéros de téléphone. La direction et les personnes qui gèrent l’école sont prévenues à chaque fois, voient chaque accès et peuvent y mettre fin aussitôt, et chaque page ouverte et chaque action est enregistrée. Le fondateur de Manbitna consulte aussi les journaux techniques décrits ci-dessus pour repérer et corriger les pannes, sans demande de l’école.
privacy-v6-version = Version 6, en vigueur à partir du 29 décembre 2026
privacy-v6-changes = Ce qui change dans cette version : elle mentionne les cookies qui gardent vos choix d’affichage sur votre appareil, et le motif qu’une famille choisit quand elle signale une absence.
privacy-v6-s2-li3 = Vie scolaire : emplois du temps, présences et leurs corrections, passages de cartes d’élève, absences et remplacements, et suivi des apprentissages. Quand une famille signale une absence, nous gardons les jours et un seul motif choisi dans une courte liste, qui peut être la maladie, sans aucun détail. Seuls l’administration de l’école et les responsables vérifiés de l’élève voient ce motif ; il est effacé 90 jours après le dernier jour d’absence.
privacy-v6-s11-p1 = Nous utilisons un cookie pour vous garder connecté, et d’autres qui gardent seulement des choix d’affichage sur votre appareil, comme les colonnes d’une liste ou le dernier enfant consulté. Aucun cookie ne sert au suivi ou à la publicité.
privacy-v5-link = Version antérieure : version 5
privacy-v5-ended = Cette version n’est plus en vigueur.
privacy-v4-link = Version précédente : version 4
privacy-v4-ended = Cette version n’est plus en vigueur.
privacy-v3-link = Version antérieure : version 3
privacy-v3-ended = Cette version n’est plus en vigueur.
privacy-v2-link = Version précédente : version 2
privacy-v2-ended = Cette version n’est plus en vigueur.
privacy-unknown = Cette version de la politique n’existe pas.

# 037: mobile notification categories
notification-category-essential-notices = Annonces essentielles
notification-category-cover-action = Absences et remplacements
notification-category-school-notices = Annonces de l’école
notification-category-private-messages = Messages privés
notification-category-register-reminders = Rappels du registre de présence
notification-category-attendance = Présence
notification-category-conversations = Conversations
notification-category-suggestions = Suggestions
notification-category-student-progress = Progression de l’élève
notification-category-required = Obligatoire

## Foundation 038–040 (2026-12-20)
## 037 FR-015 to FR-022: categories and push wording
notification-category-urgent-presence-requests = Demandes de présence urgentes
notification-category-teacher-notes = Notes des enseignants
notification-category-extra-sessions = Séances supplémentaires
push-urgent-request = { $school } : demande urgente, merci de venir à l’école
push-urgent-cancelled = La demande urgente est annulée, inutile de venir.
push-urgent-escalation = Une demande de présence urgente attend votre suivi.
push-neutral = { $school } : vous avez une nouvelle alerte.
## 037 T051: optional alerts switch
inbox-push-optional-off = Couper les alertes facultatives
inbox-push-optional-off-hint = Les alertes obligatoires restent actives, dont les demandes de présence urgentes.
inbox-push-optional-on = Réactiver les alertes facultatives
## 005 FR-033: child-specific items on Home and the child's page
child-items-title = De l’école
child-items-open = Ouvrir
child-items-current = En cours
child-items-past = Précédentes
child-items-urgent = Urgent
## 005 FR-029 and FR-030: per-pupil audience in the web composer
inbox-pupils = Responsables d’élèves choisis
inbox-search-pupils = Rechercher un élève à ajouter
inbox-pupil-no-recipient = Aucun destinataire pour cet élève.
inbox-guardian-excluded = Exclu
inbox-guardian-exclude = Exclure
inbox-guardian-include = Inclure
inbox-confirm-no-recipient = Je confirme la publication même si un élève n’a aucun destinataire
## 005 T075
inbox-audience-pupils-readonly = Élèves choisis ({ $count })
inbox-audience-pupils-web-hint = Ces destinataires se modifient sur le site de l’école.
inbox-publish-pupils-no-recipient = Impossible de publier cette annonce depuis le téléphone : au moins un élève n’atteint aucun responsable. Terminez sur le site de l’école.
## 027 FR-028 to FR-033: the office home's needs-attention list
attention-title = À traiter
attention-show-all = Tout afficher ({ $count })
attention-kind-generic = Alerte
## 039 exceptional session (2026-12-20)
ops-tab-extra-sessions = Séances supplémentaires
extra-mark = Séance supplémentaire
extra-type-makeup = Séance de rattrapage
extra-type-revision = Révision supplémentaire
extra-type-recitation-catchup = Rattrapage de mémorisation et de récitation
extra-type-activity-assessment = Activité ou évaluation
extra-type-other = Autre
extra-add-action = Ajouter une séance supplémentaire
extra-form-lead = Une séance ponctuelle en dehors de l'emploi du temps hebdomadaire
extra-form-back = Retour à mon emploi du temps
extra-form-back-list = Retour aux séances supplémentaires
extra-form-details = Détails de la séance
extra-step-when = Quand et où
extra-step-why = Type et note
extra-step-next = Continuer
extra-field-group = Groupe
extra-field-group-hint = Seulement vos groupes à cette date
extra-field-date = Date
extra-field-date-hint = D'aujourd'hui à la fin du trimestre
extra-field-start = Heure de début
extra-field-end = Heure de fin
extra-field-room = Salle (facultative)
extra-room-none = Sans salle
extra-field-teacher = Enseignant
extra-field-type = Type de séance
extra-field-reason = Motif (facultatif)
extra-field-reason-hint = Vu par la direction et gardé dans l'historique, jamais montré aux familles. N'écrivez ni détail de santé ni nom d'élève.
extra-field-note = Note aux élèves (facultative)
extra-field-note-hint = Affichée avec la séance dans la semaine de l'élève et dans le message aux familles. N'écrivez ni détail de santé ni nom d'élève.
extra-form-footer-teacher = La séance est ajoutée à l'emploi du temps du groupe pour cette date seulement ; l'emploi du temps hebdomadaire ne change pas. La direction et les familles sont prévenues tout de suite.
extra-form-footer-office = La séance est ajoutée pour cette date seulement ; l'emploi du temps hebdomadaire ne change pas. L'enseignant et les familles sont prévenus à la publication.
extra-submit = Ajouter la séance
extra-form-cancel = Annuler
extra-apply-now = Confirmer le changement
extra-save-draft = Enregistrer le brouillon
extra-check-title = Vérification des disponibilités
extra-check-ok = Aucun conflit à ce moment.
extra-check-blocked = Un conflit empêche l'enregistrement.
extra-check-teacher-busy-self = Vous avez une autre séance à ce moment.
extra-check-teacher-busy = { $teacher } a une autre séance à ce moment : « { $group } ».
extra-check-group-busy = « { $group } » a une autre séance à ce moment.
extra-check-room-taken-self = { $room } est occupée à ce moment. Choisissez une autre salle ou « Sans salle ».
extra-check-room-taken = { $room } est occupée à ce moment : « { $group } » avec { $teacher }.
extra-check-holiday = Ce jour est un congé ou une fermeture publiés : { $label }.
extra-check-outside-window = Choisissez un moment pas encore commencé, avant la fin du trimestre et dans la période d'activité du groupe.
extra-check-pupils-self = Certains de vos élèves ont une autre séance à ce moment : { $names }. Vous pouvez continuer.
extra-check-pupils = Ces élèves ont une autre séance à ce moment : { $names } (« { $groups } »). Vous pouvez continuer.
extra-check-outside-availability = Le moment est en dehors des heures de travail déclarées de l'enseignant. Vous pouvez continuer.
extra-check-rest-day = Ce jour est le jour de repos hebdomadaire de l'école. Vous pouvez continuer.
extra-check-programme-day-off = Le programme du groupe n'enseigne pas ce jour-là. Vous pouvez continuer.
extra-check-no-room = Aucune salle choisie, donc aucune salle n'est vérifiée.
extra-free-rooms = Salles libres à ce moment :
extra-teachers-free = Disponibles
extra-teachers-busy = Indisponibles
extra-teacher-why-busy = A une séance à ce moment
extra-teacher-why-availability = En dehors de ses heures de travail
extra-error-not-reachable = Vous ne pouvez pas ajouter de séance pour ce groupe à cette date.
extra-error-not-editable = Cette séance ne peut plus être modifiée ni annulée une fois commencée ou dès que son registre a une marque.
extra-error-type-inactive = Ce type n'est plus proposé. Choisissez-en un autre.
extra-error-types-limit = Gardez entre 1 et 12 types actifs.
extra-error-blocked = Non enregistré : il y a un conflit. Voir la vérification des disponibilités.
extra-error-note-length = La note compte 300 caractères au plus.
extra-error-reason-length = Le motif compte 500 caractères au plus.
extra-error-label-length = Un nom de type compte de 1 à 40 caractères.
extra-added-banner = Séance ajoutée, et la direction a été prévenue.
extra-added-banner-office = Séance ajoutée ; l'enseignant et les familles ont été prévenus.
extra-draft-banner = Brouillon enregistré. Publiez-le depuis « Versions et brouillons ».
extra-updated-banner = Séance modifiée.
extra-cancelled-banner = Séance annulée.
extra-list-title = Séances supplémentaires
extra-period-week = Cette semaine
extra-period-month = Ce mois-ci
extra-period-all = Toute la période
extra-filter-all = Toutes
extra-filter-unseen = Non revues
extra-filter-teachers = Ajoutées par les enseignants
extra-filter-office = Ajoutées par la direction
extra-filter-cancelled = Annulées
extra-summary-count =
    { $count ->
        [one] { $count } séance supplémentaire
       *[other] { $count } séances supplémentaires
    }
extra-summary-teachers = dont { $total } ajoutées par les enseignants
extra-summary-time = Total { $time }
extra-col-when = Quand
extra-col-group = Groupe
extra-col-teacher = Enseignant
extra-col-type = Type
extra-col-state = État
extra-state-new = Nouvelle
extra-state-office = Par la direction
extra-state-scheduled = Prévue
extra-state-taught = Tenue
extra-state-cancelled = Annulée
extra-state-needs-decision = Décision à prendre
extra-needs-decision-hint = L'enseignant n'est plus affecté au groupe à cette date.
extra-added-by = Ajoutée par { $name }
extra-seen = Vu
extra-seen-all = Tout marquer comme vu
extra-edit = Modifier
extra-cancel-session = Annuler la séance
extra-open-session = Ouvrir la séance
extra-close = Fermer
extra-empty = Aucune séance supplémentaire sur cette période.
extra-detail-type = Type
extra-detail-reason = Motif
extra-no-reason = L'enseignant n'a pas donné de motif.
extra-detail-note = Note aux élèves
extra-detail-check = Vérification
extra-detail-history = Historique
extra-event-added = Séance ajoutée
extra-event-edited = Séance modifiée
extra-event-cancelled = Séance annulée
extra-event-seen = Vue par la direction
extra-event-notice-sent = Familles prévenues
extra-event-update-sent = Mise à jour envoyée aux familles
extra-event-cancel-notice-sent = Familles prévenues de l'annulation
extra-event-flagged = Décision à prendre
extra-channel-web = sur le site
extra-channel-android = depuis l'application Android
extra-channel-iphone = depuis l'application iPhone
extra-channel-mcp = depuis l'assistant
extra-channel-system = automatiquement
extra-cancel-title = Annuler la séance supplémentaire
extra-cancel-lead = La séance reste dans les registres comme annulée, et les familles sont prévenues.
extra-cancel-keep = Revenir
extra-edit-title = Modifier la séance supplémentaire
extra-edit-submit = Enregistrer la modification
extra-edit-families-hint = Changer la date, l'heure ou la salle envoie une mise à jour aux familles.
extra-types-title = Types de séances supplémentaires
extra-types-lead = Gardez entre 1 et 12 types actifs. Masquer un type ne change pas les séances qui l'utilisent.
extra-types-add = Ajouter un type
extra-types-label = Nom du type
extra-types-rename = Renommer
extra-types-hide = Masquer
extra-types-show = Afficher
extra-types-hidden = Masqué
extra-types-save = Enregistrer
extra-notice-title = Séance supplémentaire pour « { $group } »
extra-notice-body = Une séance supplémentaire ({ $kind }) du groupe « { $group } » a lieu le { $date } de { $start } à { $to } en { $room }, avec { $teacher }.
extra-notice-body-no-room = Une séance supplémentaire ({ $kind }) du groupe « { $group } » a lieu le { $date } de { $start } à { $to }, avec { $teacher }.
extra-notice-body-no-teacher = Une séance supplémentaire ({ $kind }) du groupe « { $group } » a lieu le { $date } de { $start } à { $to } en { $room }.
extra-notice-body-no-room-teacher = Une séance supplémentaire ({ $kind }) du groupe « { $group } » a lieu le { $date } de { $start } à { $to }.
extra-error-teacher-required = Choisissez l'enseignant.
extra-choose-teacher = Choisissez l'enseignant
extra-notice-note = Note aux élèves : { $note }
extra-notice-week = La séance apparaît dans l'emploi du temps de la semaine.
extra-notice-update-title = La séance supplémentaire de « { $group } » a changé
extra-notice-update-lead = La séance supplémentaire a changé. Le nouveau moment :
extra-notice-cancel-title = La séance supplémentaire de « { $group } » est annulée
extra-notice-cancel-body = La séance supplémentaire prévue le { $date } de { $start } à { $to } est annulée.
extra-notice-follows = Ce message suit l'avis « { $label } ».
extra-card-word = Séance supplémentaire
extra-card-unseen-title =
    { $count ->
        [one] { $count } nouvelle séance supplémentaire
       *[other] { $count } nouvelles séances supplémentaires
    }
extra-card-unseen-status = Ajoutées par { $names }
extra-card-unseen-action = Voir les séances supplémentaires
extra-card-decision-title = Une séance supplémentaire demande une décision : « { $group } », { $date }
extra-card-decision-status = { $teacher } n'est plus affecté au groupe à cette date.
extra-card-decision-action = Examiner
extra-picker-title = Choisir l'enseignant


## 038 guardian presence request
presence-title-urgent = Demande de présence urgente
presence-title-meeting = Invitation à l’école
presence-waiting-place-default = Bureau de l’administration
presence-group-message = { $reason }. Merci de venir chercher votre enfant. Lieu d’attente : { $place }.
presence-slot = { $when } · { $minutes } min
presence-reason-teacher-absent = Enseignant absent, séance annulée
presence-reason-medical-emergency = Urgence de santé
presence-reason-programme-finished = L’élève a terminé son programme et doit partir
presence-reason-removed = Motif supprimé après la durée de conservation
presence-answer-coming =
    { $gender ->
        [female] En route · dans { $minutes } min
       *[male] En route · dans { $minutes } min
    }
presence-answer-coming-no-eta =
    { $gender ->
        [female] En route
       *[male] En route
    }
presence-answer-someone-else = Viendra : { $name } ({ $relationship }) · dans { $minutes } min
presence-answer-call-me = Appelez-moi
presence-answer-slot = Créneau choisi : { $slot }
presence-answer-propose = Créneau proposé : { $when }
presence-row-call-me = Demande un appel
presence-row-no-guardian = Aucun parent vérifié
presence-row-not-reached = Notification non reçue
presence-row-no-answer = Pas encore de réponse
presence-row-coming = En route
presence-row-someone-else = Une autre personne viendra
presence-row-answered = A répondu
presence-row-handed-over = Remis
presence-row-cancelled = Demande annulée
presence-row-closed = Clôturée
presence-state-open = En cours
presence-state-handed-over = Remis
presence-state-closed = Clôturée
presence-state-cancelled = Demande annulée
presence-replies = Réponses des parents { $answered }/{ $total }
presence-history-sent = Demande envoyée
presence-history-answered = { $who } : { $answer }
presence-history-answered-plain = Réponse du parent
presence-history-reminded = Rappel envoyé ({ $count })
presence-history-escalated = { $name } alerté pour appeler
presence-history-called = Appel à { $guardian } : { $outcome }
presence-history-printed = Liste de remise imprimée
presence-history-handed-over = Remis à { $collector }
presence-history-cancelled = Demande annulée : { $reason }
presence-history-closed = Demande clôturée
presence-history-reason-removed = Motif supprimé après la durée de conservation
presence-actor-system = Système
presence-call-no-outcome = Sans résultat pour l’instant
presence-button-coming =
    { $gender ->
        [female] J’arrive
       *[male] J’arrive
    }
presence-button-someone-else = Une autre personne viendra
presence-button-call-me = Appelez-moi
presence-waiting-for-you =
    { $gender ->
        [female] En attente de votre réponse
       *[male] En attente de votre réponse
    }
presence-card-word-urgent = Demande de présence urgente
presence-card-word-escalated = Appel nécessaire
presence-card-word-follow-up = Demande de présence à suivre
presence-card-call = Appeler
presence-card-replies = Réponses des parents
presence-card-open = Ouvrir la demande
presence-card-no-answer-since = Sans réponse depuis { $duration }
presence-duration-minutes =
    { $count ->
        [one] { $count } minute
       *[other] { $count } minutes
    }
presence-duration-hours =
    { $count ->
        [one] { $count } heure
       *[other] { $count } heures
    }
presence-duration-days =
    { $count ->
        [one] { $count } jour
       *[other] { $count } jours
    }
presence-duration-and = { $first } { $second }
presence-card-group = Séance { $group } annulée
presence-card-reply-by = Réponse attendue avant le { $date }
presence-excluded-other-session = A une autre séance plus tard aujourd’hui
presence-excluded-adult-learner = Apprenant adulte
presence-excluded-age-18 = A 18 ans ou plus
presence-problem-not-handler = Les demandes de présence sont réservées au directeur et aux administrateurs.
presence-problem-urgent-open = Cet élève a déjà une demande urgente en cours.
presence-problem-closed = Cette demande est close et n’accepte plus de réponse.
presence-problem-no-recipient = Aucun parent ne recevra de notification. Confirmez l’envoi pour enregistrer la demande ; l’école appellera.
presence-problem-reason-required = Choisissez le motif de la demande urgente.
presence-problem-slots-invalid = Vérifiez les créneaux proposés et la date limite de réponse.
presence-problem-answer-invalid = Cette réponse n’est pas possible pour cette demande.

## 038 guardian presence request (apps)
presence-app-title = Demande de présence
presence-app-compose-title = Demander la venue d’un parent
presence-app-tracking-title = Réponses des parents
presence-app-child-title = Demandes de l’école
presence-app-urgent = Urgent
presence-app-non-urgent = Non urgent
presence-app-reason = Motif
presence-app-waiting-place = Lieu d’attente
presence-app-note = Note (facultative)
presence-app-note-hint = N’écrivez aucun détail de santé ou médical.
presence-app-eta = Heure d’arrivée
presence-app-eta-15 = 15 min
presence-app-eta-30 = 30 min
presence-app-eta-60 = 1 heure
presence-app-other-name = Nom complet
presence-app-other-relationship = Lien avec l’enfant
presence-app-other-id = Une pièce d’identité sera demandée à la remise.
presence-app-send-answer = Envoyer la réponse
presence-app-answer-legend = Votre réponse
presence-app-your-answer = Votre réponse : { $answer }
presence-app-call-school = Appeler l’école
presence-app-co-guardians = Autres parents
presence-app-no-answer-yet = Pas encore de réponse
presence-app-cancelled-reason = Annulée : { $reason }
presence-app-collected = Récupéré par { $collector } · { $time }
presence-app-slots = Créneaux proposés
presence-app-pick-slot = Choisir ce créneau
presence-app-propose = Proposer un autre moment
presence-app-reply-privately = Répondre en privé à l’administration
presence-app-reply-by = Répondre avant le { $date }
presence-app-date = Date
presence-app-time = Heure (hh:mm)
presence-app-recipients = Destinataires
presence-app-flag-attendance = Reçoit les avis de présence
presence-app-flag-verified = Numéro vérifié
presence-app-flag-app = Application active
presence-app-flag-no-app = Sans l’application
presence-app-escalation-line = Sans réponse sous { $minutes } minutes, le responsable du suivi est alerté pour appeler.
presence-app-lock-preview = Sur l’écran verrouillé
presence-app-no-reachable = Aucun parent choisi ne peut recevoir d’alerte : la demande sera sur la liste d’appels.
presence-app-confirm-send = Je confirme l’envoi
presence-app-send = Envoyer la demande
presence-app-sent = Demande envoyée.
presence-app-open-urgent = Cet élève a déjà une demande urgente ouverte.
presence-app-open-existing = Ouvrir la demande
presence-app-subject = Objet
presence-app-message = Message
presence-app-add-slot = Ajouter un créneau
presence-app-remove-slot = Retirer
presence-app-policy-slots = Créneaux proposés seulement
presence-app-policy-slots-or-propose = Créneaux, ou le parent en propose un autre
presence-app-policy-guardian-proposes = Le parent propose un moment
presence-app-reply-by-label = Répondre avant le
presence-app-remind = Relancer ceux qui n’ont pas répondu
presence-app-reminded = Relance envoyée à { $total }
presence-app-reminded-some = Relance envoyée à { $total }. { $unreachable } ne reçoivent pas de notification : appelez-les.
presence-app-remind-nobody = Personne ne peut être relancé par l’application. Appelez le parent.
presence-app-handover = Remis
presence-app-handover-title = Qui a récupéré l’élève ?
presence-app-collector-guardian = Un parent sollicité
presence-app-collector-named = La personne indiquée dans la réponse
presence-app-collector-other = Une autre personne
presence-app-collector-name = Nom de la personne
presence-app-collector-relationship = Lien avec l’élève
presence-app-cancel = Annuler la demande
presence-app-cancel-reason = Motif de l’annulation
presence-app-close = Clore la demande
presence-app-call = Appeler
presence-app-history = Historique
presence-app-outcome-title = Comment s’est passé l’appel ?
presence-app-minutes-ago = { $minutes } min
presence-app-escalated-to = Alerté : { $name }
presence-app-group-ask = Demander aux parents de venir chercher leurs enfants
presence-app-group-counts = { $students } élèves · { $guardians } parents · { $total } sans l’application
presence-app-group-without-recipient =
    { $count ->
        [one] Un élève sans parent vérifié : contactez sa famille vous-même
       *[other] { $count } élèves sans parent vérifié : contactez leurs familles vous-même
    }
presence-app-group-excluded = Exclus
presence-app-waiting-place-hint = Vide : le bureau de l’administration
presence-app-message-preview = Ce que liront les parents
presence-app-quick-coming = J’arrive
presence-app-quick-call-me = Appelez-moi
presence-app-unavailable = Cette demande n’est plus disponible.
presence-app-err-eta = Choisissez une heure d’arrivée.
presence-app-err-answer = Indiquez le nom, le lien et l’heure d’arrivée.
presence-app-err-slots = Vérifiez la date et l’heure de chaque créneau (5 au plus).
presence-app-err-reason = Choisissez un motif.
presence-app-err-fields = Indiquez l’objet, le message et la date limite.
presence-app-err-confirm = Confirmez d’abord l’envoi.
presence-app-err-note = La note dépasse 280 caractères.
presence-app-err-collector = Indiquez qui a récupéré l’élève.
presence-app-err-cancel = Écrivez le motif de l’annulation.
presence-app-count-coming = En route { $total }
presence-app-count-someone-else = Autre personne { $total }
presence-app-count-call-me = Rappel demandé { $total }
presence-app-count-no-guardian = Sans parent vérifié { $total }
presence-app-count-no-answer = Sans réponse { $total }
presence-app-count-not-reached = Non joint { $total }
presence-app-count-handed-over = Remis { $total }

## 038 guardian presence request (ios)
presence-ios-change-answer = Changer la réponse
presence-ios-answer-sent = Votre réponse a été envoyée.
presence-ios-flag-unverified = Numéro non vérifié
presence-ios-slot-policy = Choix du créneau
presence-ios-slot-duration = Durée (min)
presence-ios-cancel-message = Les responsables verront que la demande est annulée.
presence-ios-group-title = Demande de présence groupée

## 038 guardian presence request (web)
presence-web-answered =
    { $gender ->
        [female] Vous avez répondu
       *[male] Vous avez répondu
    }
presence-web-ask = Demander la présence
presence-web-banner-urgent = Demande de présence urgente en cours
presence-web-banner-meeting = Invitation à l’école en cours
presence-web-child-empty = Aucune demande de l’école pour cet enfant.
presence-web-empty = Aucune demande de présence ici.
presence-web-list-title = Demandes de présence
presence-web-opened = Ouvert à { $time }
presence-web-past = Passées
presence-web-print = Imprimer la liste de remise
presence-web-print-title = Liste de remise
presence-web-sent-by = Envoyée par { $name } · { $time }

## 040 behaviour notes
behaviour-kind-praise = Félicitation
behaviour-kind-concern = Remarque
behaviour-kind-incident = Incident
behaviour-motive-praise-helped-classmate =
    { $gender ->
        [female] A aidé une camarade
       *[male] A aidé un camarade
    }
behaviour-motive-praise-participated =
    { $gender ->
        [female] A participé activement
       *[male] A participé activement
    }
behaviour-motive-praise-memorised =
    { $gender ->
        [female] A bien mémorisé sa leçon
       *[male] A bien mémorisé sa leçon
    }
behaviour-motive-praise-tidy =
    { $gender ->
        [female] A rangé sa place
       *[male] A rangé sa place
    }
behaviour-motive-praise-other = Autre
behaviour-motive-concern-talking = Bavardage pendant le cours
behaviour-motive-concern-no-homework =
    { $gender ->
        [female] N'a pas fait ses devoirs
       *[male] N'a pas fait ses devoirs
    }
behaviour-motive-concern-no-supplies =
    { $gender ->
        [female] N'a pas apporté ses affaires
       *[male] N'a pas apporté ses affaires
    }
behaviour-motive-concern-distracted = Inattention
behaviour-motive-concern-other = Autre
behaviour-motive-incident-minor-fight =
    { $gender ->
        [female] Petite dispute avec une camarade
       *[male] Petite dispute avec un camarade
    }
behaviour-motive-incident-damaged-items = Matériel abîmé
behaviour-motive-incident-left-without-permission =
    { $gender ->
        [female] Est sortie sans permission
       *[male] Est sorti sans permission
    }
behaviour-motive-incident-other = Autre
behaviour-note-button = Note
behaviour-note-button-count = Note ({ $count })
behaviour-note-action = Note de comportement
behaviour-note-selected = Note de comportement pour la sélection ({ $count })
behaviour-compose-title = Note de comportement
behaviour-compose-about = Pour : { $name }
behaviour-compose-about-many = Pour { $count } élèves
behaviour-compose-kind = Type
behaviour-compose-motives = Motifs
behaviour-compose-motives-count = Motifs ({ $count })
behaviour-compose-text = Texte (facultatif)
behaviour-compose-text-required = Texte (obligatoire avec « Autre »)
behaviour-compose-counter = { $count } / 280
behaviour-compose-hint-health = N'écrivez aucun détail de santé ou médical.
behaviour-compose-hint-others = Ne nommez pas d'autres élèves.
behaviour-compose-hint-wording = Le texte est envoyé tel quel ; choisissez une formulation sans accord de genre.
behaviour-compose-audience = Pour qui ?
behaviour-audience-direction = La direction seulement
behaviour-audience-guardians = Les responsables seulement
behaviour-audience-both = La direction et les responsables
behaviour-compose-audience-required = Choisissez à qui envoyer la note.
behaviour-compose-preview = Ce que la famille lira
behaviour-compose-recipients = { $count ->
        [zero] Aucun responsable
        [one] Un responsable
       *[other] { $count } responsables
    }
behaviour-compose-no-recipient = Cet élève n'a aucun responsable joignable ; la note n'ira qu'à la direction si vous la choisissez.
behaviour-compose-push-line = La famille reçoit une alerte générique, sans nom ni texte : « { $school } : vous avez une nouvelle alerte. »
behaviour-compose-next = Suivant
behaviour-compose-back = Retour
behaviour-compose-send = Envoyer
behaviour-compose-sent = Note envoyée.
behaviour-compose-queued = Note enregistrée ; elle partira avec l'appel au retour de la connexion.
behaviour-compose-refused = Note non envoyée : { $reason }
behaviour-error-motives = Choisissez au moins un motif.
behaviour-error-kind = Choisissez le type.
behaviour-error-body = Le texte est obligatoire avec « Autre », 280 caractères au plus.
behaviour-error-reach = Vous n'enseignez plus à cet élève.
behaviour-error-reason = Indiquez la raison (280 caractères au plus).
behaviour-error-window = La note ne peut plus être modifiée après sa lecture confirmée.
behaviour-error-stale = La note a changé ; rouvrez-la.
behaviour-error-withdrawn = Cette note a été retirée.
behaviour-error-too-many = Plus de 200 notes ; affinez le filtre.
behaviour-error-purpose = Indiquez le but de l'export.
behaviour-family-title = Notes des enseignants
behaviour-family-read = Lire la note
behaviour-family-read-praise = Lire la félicitation
behaviour-family-item-body = Note de l'école au sujet de votre enfant
behaviour-family-from =
    { $gender ->
        [female] De l'enseignante { $name }
       *[male] De l'enseignant { $name }
    }
behaviour-family-from-director =
    { $gender ->
        [female] De la directrice { $name }
       *[male] Du directeur { $name }
    }
behaviour-family-acknowledge = J'en ai pris connaissance
behaviour-family-acknowledged = Lecture confirmée
behaviour-family-reply = Réponse privée
behaviour-family-corrected = Correction importante
behaviour-family-history = Première version
behaviour-family-withdrawn =
    { $gender ->
        [female] L'enseignante a retiré cette note
       *[male] L'enseignant a retiré cette note
    }
behaviour-family-withdrawn-director =
    { $gender ->
        [female] La directrice a retiré cette note
       *[male] Le directeur a retiré cette note
    }
behaviour-family-direction-word = Mot de la direction
behaviour-feed-title = Notes de comportement
behaviour-mine-title = Mes notes
behaviour-feed-empty = Aucune note pour l'instant.
behaviour-feed-summary-total = Toutes les notes
behaviour-feed-summary-unread = Non lues
behaviour-feed-summary-incidents = Incidents en attente
behaviour-feed-summary-follow-ups = Suivis à faire
behaviour-filter-all = Toutes
behaviour-filter-unread = Non lues
behaviour-filter-kind = Type
behaviour-filter-follow-up = Suivi
behaviour-filter-group = Groupe
behaviour-filter-teacher = Enseignant
behaviour-col-pupil = Élève
behaviour-col-kind = Type
behaviour-col-motives = Motifs
behaviour-col-author = Auteur
behaviour-col-date = Date
behaviour-col-state = État
behaviour-more-motives = +{ $count }
behaviour-state-sent = Envoyée
behaviour-state-read-direction = Lue par la direction
behaviour-state-acknowledged-direction =
    { $gender ->
        [female] Vue par la directrice
       *[male] Vue par le directeur
    }
behaviour-state-forwarded = Transmise à la famille
behaviour-state-opened = Ouverte par la famille
behaviour-state-acknowledged = Lecture confirmée par la famille
behaviour-state-replied = La famille a répondu
behaviour-state-corrected = Corrigée
behaviour-state-withdrawn = Retirée
behaviour-state-follow-up = Suivi : { $date }
behaviour-unread = Nouvelle
behaviour-action-acknowledge = Vu
behaviour-action-reply-author = Répondre à l'auteur
behaviour-action-forward = Transmettre à la famille
behaviour-action-call = Appeler un responsable
behaviour-action-follow-up = Suivi
behaviour-action-follow-up-done = Suivi fait
behaviour-action-follow-up-change = Changer la date
behaviour-action-follow-up-clear = Annuler le suivi
behaviour-action-correct = Corriger
behaviour-action-withdraw = Retirer
behaviour-action-export = Exporter
behaviour-detail-title = Note au sujet de { $name }
behaviour-detail-history = Historique
behaviour-detail-staff-thread = Entre la direction et l'auteur
behaviour-detail-staff-placeholder = Écrire un message
behaviour-detail-send = Envoyer
behaviour-notice-follow-up-set = Date de suivi enregistrée.
behaviour-notice-message-sent = Message envoyé.
behaviour-notice-call-saved = Appel enregistré.
behaviour-event-direction-acknowledged = Vue par la direction
behaviour-event-forwarded = Transmise à la famille
behaviour-event-called = Appel : { $outcome }
behaviour-event-follow-up-set = Suivi le { $date }
behaviour-event-follow-up-done = Suivi fait
behaviour-event-follow-up-cleared = Suivi annulé
behaviour-event-withdrawn = Retirée : { $reason }
behaviour-event-written = Écrite
behaviour-event-corrected = Corrigée : { $reason }
behaviour-forward-title = Transmettre à la famille
behaviour-forward-recipients = Destinataires
behaviour-forward-word = Mot de la direction (facultatif)
behaviour-forward-ack = Demander une confirmation de lecture
behaviour-forward-unchanged = Le texte de l'auteur est transmis tel quel.
behaviour-forward-send = Transmettre
behaviour-follow-up-title = Date de suivi
behaviour-follow-up-hint = Rappel pour la direction seulement ; personne n'est prévenu.
behaviour-follow-up-clear-warning = Le suivi est annulé sans être noté comme fait.
behaviour-correct-title = Corriger la note
behaviour-correct-original = Version actuelle
behaviour-correct-reason = Raison de la correction
behaviour-correct-warning = La famille verra « Correction importante » et devra confirmer à nouveau.
behaviour-withdraw-title = Retirer la note
behaviour-withdraw-reason = Raison du retrait
behaviour-withdraw-warning = Aucune alerte n'est envoyée. Si la famille l'a ouverte, une ligne reste avec la raison.
behaviour-export-title = Exporter les notes
behaviour-export-purpose = But de l'export
behaviour-export-confidential = Confidentiel : notes de comportement sur des mineurs. À ne partager qu'avec les personnes convenues avec l'école.
behaviour-export-file = notes-comportement.csv
behaviour-tab = Comportement
behaviour-term-counts = Par trimestre
behaviour-term-row = { $term } : félicitations { $praise } · remarques { $concern } · incidents { $incident }
behaviour-card-incident = Incident pour la direction
behaviour-card-incident-status = { $author } · { $time }
behaviour-card-follow-up = Suivi à faire
behaviour-card-follow-up-status = Suivi : { $date }
behaviour-card-open = Ouvrir la note

creation-invite-guardian = Envoyer une invitation comme responsable légal
creation-invite-teacher = Envoyer une invitation comme enseignant
creation-invite-staff = Envoyer une invitation à utiliser l’application
students-invite-submitted = Élève inscrit et invitations envoyées aux responsables.
students-invite-held = Élève inscrit. Certaines invitations sont en attente à cause du quota quotidien.
students-invite-unconfirmed = Élève inscrit. L’envoi d’une invitation n’a pas pu être confirmé. Vérifiez les invitations avant de renvoyer.
students-invite-replayed = Élève déjà inscrit. Vérifiez les invitations avant de renvoyer.

# 041 · Browser notifications onboarding
web-push-offer = Activer les notifications de l’école sur cet appareil ?
web-push-later = Plus tard
web-push-install = Depuis le menu de partage, ajoutez l’école à l’écran d’accueil, puis ouvrez l’application pour activer les notifications.
web-push-blocked = Les notifications sont bloquées. Vous pouvez les autoriser dans les réglages du navigateur ou de l’appareil.
web-push-device = Notifications sur cet appareil
web-push-categories = Catégories de notifications
web-push-email = E-mail de secours
web-push-category-enable = Activer
web-push-category-disable = Désactiver

# 041 · Notification center
notification-center-title = Notifications
notification-center-all = Toutes
notification-center-unread = Non lues
notification-center-follow-up = À suivre
notification-center-read-all = Tout marquer comme lu
notification-center-empty = Aucune notification dans cette vue.
notification-center-urgent = Urgent
notification-center-more = Autres notifications
notification-center-presence = Demande de présence urgente à suivre
notification-center-cover = Remplacement mis à jour
notification-center-behaviour = Note de comportement reçue
notification-center-suggestion = Suggestion à examiner
notification-center-activity = Réponses à une activité
notification-center-extra-session = Séance exceptionnelle mise à jour

## Spotlight (feature 044)

spotlight-title = Recherche et actions
spotlight-open = Rechercher et agir
spotlight-placeholder = Chercher un nom ou une action
spotlight-best = Meilleur résultat
spotlight-suggested = Suggestions
spotlight-more = Autres résultats
spotlight-all = Tout afficher
spotlight-none = Aucun résultat
spotlight-none-hint = Essayez une partie du nom ou une autre action
spotlight-did-you-mean = Vouliez-vous dire
spotlight-failed = Recherche indisponible
spotlight-retry = Réessayer
spotlight-offline = Hors ligne. Ouvrez les pages depuis le menu.
spotlight-browse = Actions de la fiche
spotlight-back = Retour
spotlight-close = Fermer
spotlight-clear = Effacer la recherche
spotlight-move = Naviguer
spotlight-enter = Ouvrir
spotlight-page = Page
spotlight-kind-student = Élève
spotlight-kind-guardian = Parent
spotlight-kind-staff = Personnel
spotlight-kind-group = Groupe
spotlight-kind-session = Séance
spotlight-kind-receipt = Reçu
spotlight-kind-notice = Annonce
spotlight-choose-student = Choisir un élève
spotlight-choose-guardian = Choisir un parent
spotlight-choose-staff = Choisir un membre du personnel
spotlight-choose-group = Choisir un groupe
spotlight-choose-session = Choisir une séance
spotlight-task-register = Faire l’appel
spotlight-alias-register = présence absence حضور
spotlight-task-attendance = Présence et absence
spotlight-alias-attendance = absent غياب
spotlight-task-note = Ajouter une observation
spotlight-alias-note = comportement note ملاحظة
spotlight-task-pay = Enregistrer un paiement
spotlight-alias-pay = payer règlement دفع خلاص
spotlight-task-receipts = Voir les reçus
spotlight-alias-receipts = reçu quittance وصل
spotlight-task-child-progress = Progrès de mémorisation
spotlight-alias-child-progress = coran hifz حفظ
spotlight-task-child-attendance = Présence
spotlight-alias-child-attendance = absence غياب
spotlight-task-child-timetable = Emploi du temps
spotlight-alias-child-timetable = horaire جدول
spotlight-task-child-enquiry = Écrire à l’école
spotlight-alias-child-enquiry = contact message question administration مراسلة اتصال
spotlight-task-statement = Relevé de compte
spotlight-alias-statement = frais reçu paiement solde كشف رسوم
spotlight-task-enrol = Inscrire un élève
spotlight-alias-enrol = inscription ajouter تسجيل
spotlight-task-paper-print = Imprimer les feuilles de la semaine
spotlight-alias-paper-print = imprimer feuilles papier présence طباعة أوراق
spotlight-task-paper-enter = Saisir une feuille
spotlight-alias-paper-enter = saisir entrer feuille papier إدخال ورقة
spotlight-task-presence = Demander la présence du parent
spotlight-alias-presence = convocation استدعاء
spotlight-task-guardians = Contacter le parent
spotlight-alias-guardians = appeler téléphone اتصال
spotlight-task-progress = Suivi de l’élève
spotlight-alias-progress = progrès coran حفظ
spotlight-task-timetable = Emploi du temps de l’élève
spotlight-alias-timetable = horaire جدول
spotlight-task-guardian-record = Fiche du parent
spotlight-alias-guardian-record = appeler enfants اتصال
spotlight-task-staff-record = Fiche du personnel
spotlight-alias-staff-record = horaire remplacement جدول
spotlight-task-write-guardian = Écrire au tuteur
spotlight-alias-write-guardian = message écrire discussion parent
spotlight-task-write-staff = Écrire au collègue
spotlight-alias-write-staff = message écrire discussion personnel
spotlight-task-roster = Liste du groupe
spotlight-alias-roster = classe élèves فوج
spotlight-task-my-roster = Liste du groupe
spotlight-alias-my-roster = classe élèves فوج
spotlight-task-extra-session = Ajouter une séance
spotlight-alias-extra-session = cours حصة
spotlight-task-group-presence = Convocations du groupe
spotlight-alias-group-presence = convocation استدعاء
spotlight-alias-page-inbox = annonce message إعلان
spotlight-alias-page-profile = ma fiche
spotlight-alias-page-today = absences du jour غياب séances d'aujourd'hui recherche de séances
spotlight-alias-page-sessions = séance cours حصة
spotlight-alias-page-timetable = horaire جدول emplois du temps
spotlight-alias-page-groups = classe créer فوج groupe emploi du temps du groupe
spotlight-alias-page-group-week = semaine جدول
spotlight-alias-page-notification-center = alertes تنبيهات
spotlight-alias-page-conversations = discussion محادثة message
spotlight-alias-page-suggestions = idée اقتراح
spotlight-alias-page-behaviour-notes = comportement سلوك
spotlight-alias-page-calendar = vacances salle عطلة
spotlight-alias-page-late-registers = appels en retard سجلات registres
spotlight-alias-page-my-week = horaire جدول
spotlight-alias-page-children-timetable = horaire enfants جدول
spotlight-alias-page-students = élèves تلاميذ élève
spotlight-alias-page-my-groups = classes فوج
spotlight-alias-page-my-behaviour-notes = mes observations ملاحظات
spotlight-alias-page-staff = enseignants معلم
spotlight-alias-page-my-record = ma fiche
spotlight-alias-page-people = inviter دعوة personnes invitation utilisateur
spotlight-alias-page-employees = employé موظف personnel invitation
spotlight-alias-page-inventory = matériel معدات équipement
spotlight-alias-page-tuition = frais paiements مالية
spotlight-alias-page-pay = salaires رواتب
spotlight-alias-page-settings = paramètres إعدادات réglages de l’école identité
spotlight-count = Résultats :

# Stage 2: typed dates, amounts and audiences (FR-009, FR-013 to FR-017).
# Task titles and the words that find them (FR-006).
spotlight-task-cancel-lesson = Annuler une séance
spotlight-alias-cancel-lesson = annuler annulation séance cours cancel إلغاء الغاء حصة
spotlight-task-add-extra-lesson = Ajouter une séance exceptionnelle
spotlight-alias-add-extra-lesson = séance cours rattrapage supplémentaire extra lesson حصة استدراك إضافية
spotlight-task-change-timetable = Changer l'emploi du temps
spotlight-alias-change-timetable = changer modifier emploi du temps horaire timetable schedule تغيير الجدول
spotlight-task-move-lesson = Changer l'heure d'une séance
spotlight-alias-move-lesson = déplacer deplacer reporter horaire heure séance cours تأجيل تغيير موعد حصة
spotlight-task-cover-lesson = Remplacer une séance
spotlight-alias-cover-lesson = remplacement remplacer remplaçant séance cover تعويض بديل حصة
spotlight-task-teacher-absence = Signaler l'absence d'un enseignant
spotlight-alias-teacher-absence = absence absent enseignant professeur prof غياب معلم أستاذ
spotlight-task-group-notice = Annonce à un groupe ou un niveau
spotlight-alias-group-notice = annonce message information niveau année groupe classe إعلان رسالة مستوى فوج
spotlight-task-pupil-message = Message au sujet d'un élève
spotlight-alias-pupil-message = message contacter parent responsable رسالة مراسلة ولي
# Words the server reads as a date, a currency or recipients. Space-separated.
spotlight-words-yesterday = hier yesterday أمس امس البارح
spotlight-words-today = aujourd'hui auj today اليوم
spotlight-words-tomorrow = demain tomorrow غدا غداً غدوة
spotlight-words-currency-DZD = da dzd dinar dinars دج د.ج دينار
spotlight-words-currency-other = euro euros eur dollar dollars usd mad tnd يورو أورو دولار درهم
spotlight-words-guardians = parents responsables guardians أولياء اولياء الأولياء
spotlight-words-students = élèves eleves élève students pupils تلاميذ التلاميذ طلاب
spotlight-words-lesson = حصة الحصة حصص درس الدرس séance seance cours lesson class
spotlight-words-weekday-1 = الاثنين lundi monday
spotlight-words-weekday-2 = الثلاثاء mardi tuesday
spotlight-words-weekday-3 = الأربعاء mercredi wednesday
spotlight-words-weekday-4 = الخميس jeudi thursday
spotlight-words-weekday-5 = الجمعة vendredi friday
spotlight-words-weekday-6 = السبت samedi saturday
spotlight-words-weekday-7 = الأحد dimanche sunday
# Part labels: the recognised value as a chip.
spotlight-parts = Compris dans votre recherche
spotlight-part-date = { $day } { $date }
spotlight-part-recipients-guardians = Aux responsables
spotlight-part-recipients-students = Aux élèves
spotlight-part-recipients-both = Aux élèves et aux responsables
spotlight-part-recipients-missing = À qui ?
spotlight-part-kind-date = Date
spotlight-part-kind-time = Heure
spotlight-part-kind-amount = Montant
spotlight-part-kind-recipients = Destinataires
# Problems: why a value cannot be used as typed.
spotlight-problem-date-invalid = Cette date n'existe pas.
spotlight-problem-time-invalid = Cette heure n'existe pas.
spotlight-problem-time-two = Choisissez une seule heure.
spotlight-problem-time-unused = Aucune tâche ne prend cette heure.
spotlight-problem-date-two = Vous avez saisi deux dates. Choisissez-en une.
spotlight-problem-date-year = De quelle année s'agit-il ?
spotlight-problem-date-past = Une séance dont le jour est passé ne peut pas être modifiée.
spotlight-problem-date-unused = Cette action ne prend pas de date. Retirez la date ou choisissez une autre action.
spotlight-problem-amount-zero = Le montant doit être supérieur à zéro.
spotlight-problem-amount-negative = Un montant négatif n'est pas accepté. Pour rendre de l'argent, utilisez un remboursement.
spotlight-problem-amount-precision = Le montant a plus de décimales que la devise de l'école n'en permet.
spotlight-problem-amount-range = Le montant est trop élevé.
spotlight-problem-amount-two = Vous avez saisi deux nombres. Choisissez le montant.
spotlight-problem-amount-currency = Ce n'est pas la devise de l'école. Les montants ne sont pas convertis.
spotlight-problem-amount-separator = On ne sait pas si le séparateur marque les milliers ou les décimales. Choisissez le montant.
spotlight-problem-amount-record = Ce nombre est aussi un numéro d'élève. S'agit-il d'un montant ?
spotlight-problem-amount-unused = Cette action ne prend pas de montant. Retirez le montant ou tapez « paiement ».
spotlight-problem-recipients-missing = Choisissez qui reçoit le message.
spotlight-problem-recipients-unused = Cette action ne prend pas de destinataires.
# Choices and rows the stage 2 answer adds.
spotlight-choice-record = Numéro d'élève { $value }
spotlight-groups-all = Tous les groupes correspondants
spotlight-recipients-guardians = Responsables des élèves
spotlight-recipients-students = Élèves
spotlight-recipients-both = Élèves et leurs responsables
spotlight-lesson-open = Appel ouvert
spotlight-lesson-submitted = Appel envoyé
spotlight-message-announcement = Annonce aux responsables de l'élève
spotlight-message-private = Appel ou conversation avec un responsable
# Chips in the field (web and apps).
spotlight-chip-edit = Modifier { $label }
spotlight-chip-remove = Retirer { $label }
spotlight-chip-choose = Choisir
spotlight-chip-problem = À corriger
spotlight-stale = Le jour a changé depuis cette recherche. Nouvelle recherche.
# The register opened from Spotlight with a pupil and a suggested mark (FR-014).
spotlight-register-suggest = Noter l'absence de { $name } ?
spotlight-register-suggest-hint = Rien n'est encore enregistré. Touchez « Absent » pour l'enregistrer.
spotlight-register-already = L'absence de { $name } est déjà notée.
spotlight-register-submitted = Cet appel est envoyé. Une correction demande un motif.

# Feature 045: printable documents.
ops-metric-browser-ms = Temps navigateur (ms)
ops-metric-pdf-refused = Documents refusés, quota épuisé
ops-metric-emails-skipped = E-mails d’alerte abandonnés, quota épuisé
pdf-busy = Impossible de préparer le document pour le moment. Réessayez dans un instant.
pdf-footer = Document interne · imprimé par : { $name } · { $at }
pdf-footer-family = Imprimé par : { $name } · { $at }
pdf-page = Page
pdf-receipt-school-copy = Copie pour l’école
pdf-signature = Signature
pdf-filtered = Sélection
pdf-truncated = Liste longue : les { $count } premiers sont imprimés.
pdf-cards-batch = Lot de cartes

# 038 amendment 2026-12-22: cancelling a session from anywhere (FR-047 to FR-062).
presence-reason-session-cancelled = Séance annulée
session-cancel-reason-teacher = Annulée par l'enseignant.
session-cancel-action = Annuler la séance
session-cancel-lead = Seule cette séance est annulée ; l'emploi du temps hebdomadaire ne change pas. Rien n'est enregistré avant la confirmation.
session-cancel-why = Motif
session-cancel-why-optional = Motif (facultatif)
session-cancel-why-teacher-absence = Enseignant absent
session-cancel-why-school = Imprévu à l'école
session-cancel-why-few = Trop peu d'élèves
session-cancel-why-other = Autre motif
session-cancel-why-text = Écrivez le motif
session-cancel-why-hint = N'écrivez aucun détail médical. La direction et l'enseignant le lisent.
session-cancel-notify = Prévenir les parents de l'annulation
session-cancel-notify-count =
    { $count ->
        [one] Un parent reçoit l'avis.
       *[other] { $count } parents reçoivent l'avis.
    }
session-cancel-notify-once = Les parents appelés à venir ne reçoivent pas aussi cet avis.
session-cancel-extra-note = Tous ceux qui ont été prévenus de cette séance supplémentaire sont avertis automatiquement de l'annulation.
session-cancel-ended-note = L'heure de la séance est passée : rien n'est envoyé aux parents.
session-cancel-office-alert = Des élèves sont peut-être déjà à l'école. La direction est alertée tout de suite pour appeler les parents.
session-cancel-office-told = La direction est informée de l'annulation.
session-cancel-confirm = Confirmer l'annulation
session-cancel-open = Ouvrir la séance
session-cancel-reason-required = Choisissez un motif.
session-cancel-reason-text = Écrivez le motif en 3 à 280 caractères.
session-cancel-refused-forbidden = Vous ne pouvez pas annuler cette séance. Un enseignant n'annule que ses propres séances ; la direction peut toutes les annuler.
session-cancel-refused-call = Seule la direction peut appeler les parents.
session-cancel-refused-cancelled = Cette séance est déjà annulée.
session-cancel-refused-marks = Impossible d'annuler : le registre de la séance contient déjà des présences.
session-cancel-refused-started = La séance a commencé. Contactez la direction.
session-cancel-refused-closed = Cette séance ne peut plus être modifiée.
session-cancel-refused-changed = Cette séance a changé depuis l'ouverture de la page. Vérifiez les détails et confirmez à nouveau.
session-cancel-done = La séance est annulée.
session-cancel-record-absence = Enregistrer l'absence de l'enseignant
session-cancel-call = Demander aux parents de venir
session-cancel-call-lead = Les parents des élèves mineurs de ce groupe sont priés de venir chercher leurs enfants.
session-cancel-call-send = Envoyer la demande
session-cancel-call-none = Aucun élève n'a besoin d'une demande.
session-cancel-call-closed = Les parents ne peuvent pas être appelés pour cette séance maintenant.
session-restore-action = Rétablir la séance
session-restore-body = La séance a de nouveau lieu. L'enseignant et tous ceux qui ont reçu l'avis d'annulation sont prévenus.
session-restore-open-request = La demande aux parents est toujours ouverte. Annulez-la si elle n'est plus utile.
session-restore-done = La séance a de nouveau lieu.
session-restore-clash = Impossible de rétablir la séance : sa salle, son enseignant ou son groupe est occupé à cette heure.
session-cancel-slot-title = Annuler une séance de l'emploi du temps
session-cancel-slot-lead = Choisissez la date de la séance à annuler. Le créneau hebdomadaire reste inchangé les autres semaines.
session-cancel-slot-none = Ce créneau n'a aucune séance à venir.
session-cancel-slot-continue = Continuer
session-cancel-notice-title = La séance de « { $group } » est annulée
session-cancel-notice-body = La séance du { $day } { $date } de { $start } à { $to } est annulée.
session-cancel-notice-week = Les autres séances sont dans l'emploi du temps de la semaine.
session-cancel-notice-restored-title = La séance de « { $group } » a finalement lieu
session-cancel-notice-restored-body = La séance du { $day } { $date } de { $start } à { $to } a finalement lieu à son heure habituelle.
session-cancel-card-word = Séance annulée
session-cancel-card-status = Annulée par { $teacher } · { $reason }
session-cancel-card-view = Voir la séance
session-restore-open-request-action = Ouvrir la demande

## One data view for every list (046)
dv-views = Affichage
dv-all = Tous
dv-filter = Filtrer
dv-apply = Voir les résultats
dv-clear = Effacer les filtres
dv-remove = Retirer
dv-print = Imprimer
dv-print-selected = Imprimer la sélection
dv-sort-asc = Trier en ordre croissant
dv-sort-desc = Trier en ordre décroissant
dv-sort-off = Revenir à l'ordre habituel
dv-columns = Choisir les colonnes
dv-columns-recommended = Suggéré
dv-columns-sample = Aperçu
dv-columns-save = Enregistrer
dv-columns-reset = Rétablir la sélection suggérée
dv-print-title = Titre du document
dv-select = Sélectionner
dv-select-loaded = Sélectionner les lignes affichées
dv-selected = Sélection :
dv-select-all = Tout sélectionner
dv-unselect = Annuler la sélection
dv-actions = Actions
dv-more-actions = Autres actions
dv-more = Afficher la suite
dv-count = { $loaded } sur { $total }
dv-failed = La liste n’a pas pu être chargée.
dv-retry = Réessayer
dv-empty-filter = Aucun résultat avec ces filtres
dv-empty-filter-hint = Essayez un autre mot ou effacez les filtres.
dv-chip-search = Recherche : { $q }
dv-chip-order = Tri : { $column }
dv-chip-order-desc = Tri : { $column } (décroissant)
dv-chip-count = Nombre : { $count }
dv-chip-selected = Sélection seulement
tuition-instalments-empty = Aucune échéance.
tuition-open-charge = Ouvrir la créance
dv-view-with-balance = Avec un solde
dv-view-outstanding = À régler
dv-total = Total
students-view-archived = Archivés
students-col-group = Groupe
students-col-guardian = Responsable
students-col-missing = Manquant
students-filter-guardian-none = Sans responsable
students-filter-guardian-unverified = Responsable non vérifié
students-action-presence = Demander la venue du responsable
students-action-message = Écrire au responsable
students-action-call = Appeler le responsable
outstanding-view-unreminded = Enseignant non relancé
outstanding-search = Groupe ou enseignant
outstanding-open-register = Ouvrir la feuille
outstanding-open-teacher = Fiche de l’enseignant
outstanding-bulk-reminded = Rappels envoyés : { $count }
contact-view-to-call = À appeler
contact-col-followup = Suivi
contact-absent-search = Élève ou groupe
cover-view-to-decide = À décider
cover-view-decided = Décidées
cover-search = Chercher une classe ou un enseignant
absence-view-past = Passées
absence-search = Chercher un enseignant
absence-action-open = Ouvrir l’absence
presence-view-no-answer = Sans réponse
presence-view-answered = Répondu
presence-view-coming = Ils viennent
presence-search = Chercher un élève ou un parent
presence-remind = Relancer
presence-open = Ouvrir la demande
presence-manage-guardians = Gérer les parents
inbox-drafts-col-text = Annonce
inbox-drafts-search = Chercher un brouillon
inbox-drafts-open = Ouvrir le brouillon
inbox-drafts-publish = Publier
inbox-drafts-confirm-title = Publier ces brouillons ?
inbox-drafts-not-ready = Ouvrez ce brouillon pour le terminer
inbox-drafts-sent = { $sent } publié(s) sur { $total }
inbox-drafts-audience-all-guardians = Tous les parents
inbox-drafts-audience-all-staff = Tout le personnel
inbox-drafts-audience-teachers-only = Enseignants seulement
inbox-drafts-audience-selected-staff = Personnel choisi
inbox-drafts-audience-groups = Aucune classe choisie
inbox-drafts-audience-pupils = Élèves choisis
tuition-view-month = À payer ce mois
tuition-col-due = Échéance
suggestions-search = Chercher une suggestion
suggestions-open-one = Ouvrir la suggestion
import-filter-ready = Prêtes
dv-nothing-selected = Aucune ligne sélectionnée : rien n'a été fait.

## 046 directories-school
staff-view-current = En poste
staff-view-ending = Contrat bientôt terminé
staff-view-ended = Terminés
staff-action-timetable = Emploi du temps
staff-empty = Personne dans cette liste
guardians-view-all = Tous
guardians-view-unverified = Numéro non vérifié
guardians-col-children = Enfants
guardians-col-identity = Identité
guardians-col-number = Téléphone
guardians-col-phone-verification = Vérification du numéro
guardians-action-verify = Vérifier le numéro
people-view-all = Tous
people-view-without-email = Sans e-mail
people-view-address-unset = Civilité non définie
people-view-invited = Invités
groups-view-active = Actifs
groups-action-archive = Archiver le groupe
inventory-action-edit = Modifier
groups-roster-view-current = En cours
groups-roster-view-upcoming = À venir
groups-roster-view-ended = Partis
register-view-all = Tous
register-view-absent = Absents
register-view-late = En retard

# 046 settings lists
calendar-room-in-use = En service
calendar-room-archive-title = Archiver la salle
calendar-room-archive-body = La salle ne sera plus proposée pour les nouveaux créneaux. Les séances passées la conservent.
calendar-room-archive-used = { $count } séances à venir ont lieu dans cette salle et y restent tant qu'on ne les change pas. La salle ne sera plus proposée.
extra-types-empty = Aucun type pour le moment.
grant-reason-role-default = Attribuée avec le rôle
grant-col-granted = Accordée le
grant-details = Détails
support-col-from = Du
support-col-until = Au

## 046 day lists
sessions-view-late = Registre en retard
sessions-view-no-teacher = Sans enseignant
sessions-view-cancelled = Annulées
sessions-action-group-week = Semaine du groupe
sessions-filter-date = Date
sessions-field-to = Au
extra-view-upcoming = À venir
extra-view-past = Passées
extra-filter-by = Ajoutée par

# 047 school activities
activities-title = Activités
activities-new = Nouvelle activité
activities-edit = Modifier l’activité
activities-open = Ouvrir l’activité
activities-empty = Aucune activité ici.
activities-search = Nom de l’activité ou lieu
activities-view-upcoming = À venir
activities-view-drafts = Brouillons
activities-view-past = Terminées
activities-view-all = Tous
activities-col-activity = Activité
activities-col-students = Élèves
activities-col-confirmed = Présence confirmée
activities-col-state = État
activities-col-group = Groupe
activities-col-guardian = Responsable
activities-col-answer = Réponse
activities-col-departure = Départ
activities-col-return = Retour
activities-col-phones = Téléphone du responsable
activities-col-kind = Qualité
activities-confirmed-of = { $agreed } sur { $total }
activities-not-asked = Non demandée
activities-state-draft = Brouillon
activities-state-published = Publiée
activities-state-waiting = Réponses attendues
activities-state-past = Terminée
activities-state-cancelled = Annulée
activities-name = Nom de l’activité
activities-place = Lieu
activities-day = Date
activities-time = Horaire
activities-starts = Début
activities-ends = Fin
activities-description = Description pour les familles
activities-bring = À apporter
activities-consent = Accord des responsables
activities-consent-required = La participation demande l’accord du responsable
activities-consent-help = Conseillé pour toute sortie. Sans réponse, l’élève ne participe pas.
activities-reply-by = Date limite de réponse
activities-reply-before = Demandé, avant le { $day }
activities-section-details = Détails
activities-section-students = Élèves invités
activities-section-supervisors = Encadrants
activities-section-replies = Réponse des responsables
activities-classes = Groupes
activities-single-students = Choisir des élèves un par un
activities-add-supervisors = Choisir les encadrants
activities-search-students = Rechercher un élève
activities-search-supervisors = Rechercher par nom
activities-save-draft = Enregistrer le brouillon
activities-publish = Publier l’activité
activities-save = Enregistrer
activities-discard = Abandonner le brouillon
activities-discard-effect = Le brouillon disparaît des listes, son historique reste. Rien n’a été envoyé.
activities-draft-banner = Ceci est un brouillon. La direction le voit ; personne n’est encore prévenu.
activities-notice-saved = Brouillon enregistré.
activities-notice-published = Activité publiée. Rien n’a été envoyé aux familles.
activities-notice-discarded = Brouillon abandonné.
activities-notice-answered = Réponse enregistrée.
activities-tab-students = Élèves
activities-tab-supervisors = Encadrants
activities-tab-conversation = Discussion
activities-next-title = Étapes suivantes
activities-next-invite = Inviter les familles des élèves : { $count }
activities-next-ask = Prévenir les accompagnateurs : { $count }
activities-next-without-app = Sans l’application : { $count }. Le bureau enregistre leur réponse.
activities-next-group-supervisors = Créer le groupe des accompagnateurs
activities-next-group-families = Créer le groupe des familles des participants
activities-next-group-families-help = Aucun parent ne voit le nom d’un autre parent.
activities-next-send = Envoyer
activities-next-later = Plus tard
activities-next-nothing = Il ne reste aucune étape.
activities-notice-sent = C’est fait.
activities-group-supervisors = Groupe des accompagnateurs
activities-group-families = Groupe des familles des participants
activities-group-supervisors-name = Accompagnateurs : { $name }
activities-group-families-name = Familles : { $name }
activities-group-members = Membres : { $count }
activities-group-open = Ouvrir la discussion
activities-group-none = Aucune discussion pour cette activité.
activities-group-chat-off = Les discussions de groupe sont désactivées dans cette école.
activities-tab-details = Détails
activities-answer-agreed = Accord
activities-answer-declined = Refus
activities-answer-none = Sans réponse
activities-answer-agree = Participe
activities-answer-decline = Ne participe pas
activities-no-students = Aucun élève.
activities-no-guardian = Aucun responsable vérifié
activities-adult = Élève majeur
activities-call = Appeler { $name }
activities-record = Noter une réponse
activities-record-agree = Noter un accord
activities-record-decline = Noter un refus
activities-current-answer = Réponse actuelle
activities-channel = Réponse reçue par
activities-channel-phone = Téléphone
activities-channel-desk = À l’accueil
activities-channel-app = Application
activities-note = Remarque
activities-note-help = Visible par la direction et les encadrants du personnel. Jamais imprimée.
activities-kind-teacher = Enseignant
activities-kind-staff = Personnel
activities-kind-guardian = Responsable
activities-reply-accepted = A confirmé
activities-reply-declined = A décliné
activities-reply-none = Non confirmé
activities-clash = Séances à cette heure :
activities-clash-banner = Des encadrants ont des séances à cette heure. L’emploi du temps ne change pas tout seul.
activities-clash-action = Organiser le remplacement
activities-no-supervisors = Aucun encadrant.
activities-print = Imprimer la liste
activities-print-title = Liste de l’activité
activities-print-who = Qui figure sur la liste
activities-print-participants = Participants
activities-print-invited = Tous les invités
activities-print-phones = Ajouter les numéros des responsables
activities-print-supervisors = Encadrants confirmés
activities-error-check = Vérifiez les champs signalés.
activities-leave-title = Abandonner ce que vous avez saisi ?
activities-leave-discard = Abandonner
activities-leave-keep = Continuer la saisie
activities-error-name = Saisissez un nom, 120 caractères au plus.
activities-error-place = Saisissez le lieu, 120 caractères au plus.
activities-error-description = La description dépasse 2000 caractères.
activities-error-bring = Ce texte dépasse 280 caractères.
activities-error-day = Choisissez une date à partir d’aujourd’hui.
activities-error-time = Saisissez une heure valide.
activities-error-ends = La fin doit suivre le début.
activities-error-reply-by = Fixez une date limite au plus tard le jour de l’activité.
activities-error-note = La remarque dépasse 280 caractères.
activities-error-students = Choisissez au moins un élève.
activities-error-supervisor = Un encadrant n’est plus enseignant, membre du personnel ou responsable vérifié.
activities-error-guardian = Choisissez un responsable de cet élève.
activities-error-answer = Choisissez la réponse.
activities-error-channel = Indiquez comment la réponse est arrivée.
activities-invitation-title = Invitation : { $name }
activities-invitation-place = Lieu : { $place }
activities-invitation-bring = À apporter : { $bring }
activities-invitation-reply-before = Merci de répondre avant le { $day }.
activities-invite = Inviter les familles
activities-remind = Relancer les sans réponse
activities-remind-effect = Un rappel est envoyé aux familles sans réponse. Élèves : {$count}.
activities-print-with-phones = Imprimer avec les numéros
activities-remind-one = Relancer la famille
activities-notice-invited = Invitation envoyée. Élèves : { $count }.
activities-notice-reminded = Relance envoyée. Élèves : { $count }.
activities-family-title = Activités
activities-family-question = Autorisez-vous la participation de { $name } ?
activities-family-agree = J’autorise
activities-family-decline = Je refuse
activities-family-agreed = Participation autorisée
activities-family-declined = Ne participe pas
activities-family-waiting = En attente de votre réponse
activities-family-deadline = Réponse avant le { $day }. Vous pouvez la changer jusque-là.
activities-family-open-until = Vous pouvez changer la réponse jusqu’au début de l’activité.
activities-family-closed = Le délai de réponse est passé. Contactez l’école pour la changer.
activities-family-information = Pour information, aucune réponse n’est demandée.
activities-family-note = Note pour l’école (facultatif)
activities-family-change = Changer la réponse
activities-family-answered = Votre réponse est enregistrée.
activities-family-open = Voir l’activité
activities-family-child = Élève
activities-ask = Prévenir les accompagnateurs
activities-notice-asked = Accompagnateurs prévenus : { $count }.
activities-reply-not-asked = Pas encore prévenu
activities-reply-record-accept = Noter sa confirmation
activities-reply-record-decline = Noter son refus
activities-duty-title = Accompagnement : { $name }
activities-duty-section = Activités à accompagner
activities-duty-accept = J’accompagne
activities-duty-decline = Je ne peux pas
activities-duty-accepted = Vous avez confirmé
activities-duty-declined = Vous avez décliné
activities-duty-waiting = En attente de votre réponse
activities-duty-replied = Votre réponse est enregistrée.
activities-register-mark = En activité
activities-duty-after = La liste des élèves apparaît après votre confirmation.
activities-cancel = Annuler l’activité
activities-cancel-effect = Tous les invités et les accompagnateurs sollicités sont prévenus. C’est définitif.
activities-cancel-reason = Motif de l’annulation
activities-cancelled-banner = Activité annulée : { $reason }
activities-error-reason = Indiquez le motif de l’annulation (280 caractères au plus).
activities-save-changes = Enregistrer les modifications
activities-edit-published-help = Un changement de jour ou d’horaire redemande une réponse aux familles et aux accompagnateurs.
activities-notice-changed = Modifications enregistrées.
activities-notice-reasked = Modifications enregistrées et invitation renvoyée. Élèves : { $count }.
activities-notice-cancelled = Activité annulée.

## Navigation: places, tabs and administration rows (051)
place-today = Aujourd'hui
place-absent = Absents
place-cover = Absences et remplacements
place-cover-decide = À décider
place-cover-absences = Absences
place-release = Diffusion aux familles
place-versions = Versions et brouillons
place-settings = Identité et réglages
place-people = Personnes et invitations
place-inbox-settings = Réglages des messages
place-group-year = Année scolaire
place-group-accounts = Comptes et permissions
place-group-rules = Règles de fonctionnement
place-settings-hint = Nom, logo et couleurs
place-campuses-hint = Bâtiments et adresses
place-inventory-hint = Mobilier, appareils et livres
place-people-hint = Qui accède à la plateforme et avec quel rôle
place-grants-hint = Numéros, frais et salaires
place-attendance-hint = Délais, rappels et types de séances supplémentaires
place-group-roster = Élèves
place-group-progress = Suivi de mémorisation
place-waiting = en attente
spotlight-alias-page-absent = élèves absents
spotlight-alias-page-cover = remplacement absences enseignants
spotlight-alias-page-release = diffusion familles
spotlight-alias-page-activities = sortie activité
spotlight-alias-page-closures = calendrier structure congés
spotlight-alias-page-changes = brouillons publications versions
spotlight-alias-page-guardians = responsables parents
spotlight-alias-page-presence = demande de présence
spotlight-alias-page-tuition-reconciliation = caisse
spotlight-alias-page-tuition-schedules = frais mensuels
spotlight-alias-page-campuses = sites
spotlight-alias-page-years = calendrier structure année trimestre
spotlight-alias-page-programmes = calendrier structure programme
spotlight-alias-page-rooms = calendrier structure salle
spotlight-alias-page-grants = permissions
spotlight-alias-page-support = support
spotlight-alias-page-audit = journal
spotlight-alias-page-attendance-settings = réglages présence
spotlight-alias-page-progress-settings = déduction absences
spotlight-alias-page-tuition-settings = réglages frais
spotlight-alias-page-inbox-settings = réglages messages
spotlight-alias-page-registers = mes registres
spotlight-alias-page-my-absences = mes absences
spotlight-alias-page-attendance = présence
sessions-filter-from = Du
sessions-filter-to = Au
sessions-empty = Aucune séance sur ces jours.
## 050: notification lines (specs/050-email-notifications/contracts/content.md)
notify-urgent-request = Demande urgente : merci de venir à l’école pour { $child }
notify-urgent-request-reminded = Rappel urgent : nous vous attendons toujours pour { $child }
notify-urgent-cancelled = La demande concernant { $child } est annulée, inutile de venir
notify-urgent-notice = Annonce importante : { $name }. Merci de confirmer la lecture
notify-urgent-notice-corrected = Correction d’une annonce importante : { $name }. Merci de confirmer à nouveau
notify-urgent-notice-reminded = Rappel : vous n’avez pas encore confirmé la lecture de « { $name } »
notify-urgent-notice-untitled = Annonce importante de la direction. Merci de confirmer la lecture
notify-urgent-notice-corrected-untitled = Correction d’une annonce importante de la direction. Merci de confirmer à nouveau
notify-urgent-notice-reminded-untitled = Rappel : vous n’avez pas encore confirmé la lecture d’une annonce importante de la direction
notify-activity-change-changed = « { $name } » est déplacé au { $date }
notify-activity-change-cancelled = L’activité « { $name } » prévue { $date } est annulée
notify-notice = Nouvelle annonce : { $name }
notify-notice-corrected = Correction d’une annonce : { $name }
notify-notice-reminded = Rappel d’une annonce : { $name }
notify-notice-untitled = Nouvelle annonce de la direction
notify-notice-corrected-untitled = Correction d’une annonce de la direction
notify-notice-reminded-untitled = Rappel d’une annonce de la direction
notify-request = L’école vous demande de venir cette semaine au sujet de { $child }
notify-request-reminded = Rappel : l’école vous attend au sujet de { $child } avant { $date }
notify-extra-family = Séance supplémentaire pour { $child } : { $date } à { $time }
notify-extra-family-changed = La séance supplémentaire de { $child } est déplacée : { $date } à { $time }
notify-extra-family-cancelled = La séance supplémentaire de { $child } du { $date } est annulée
notify-session-family-cancelled = La séance de { $child } { $date } à { $time } est annulée
notify-session-family-restored = La séance de { $child } { $date } à { $time } est rétablie
notify-invitation = Invitation pour { $child } : « { $name } » { $date }
notify-invitation-reminded = Rappel : nous attendons votre réponse à l’invitation « { $name } »
notify-supervisor = On vous demande d’accompagner « { $name } »
notify-supervisor-changed = « { $name } », que vous accompagnez, est déplacé au { $date }
notify-supervisor-cancelled = L’activité « { $name } » que vous deviez accompagner est annulée
notify-attendance = Retard de { $child } noté à la séance d’aujourd’hui
notify-attendance-absent = Absence de { $child } notée à la séance d’aujourd’hui
notify-arrival = { $child } est à l’école depuis { $time }
notify-progress = Nouveau dans le suivi de { $child } : mémorisation et révision
notify-note = Nouvelle remarque de { $teacher } sur { $child }
notify-note-corrected = Correction de la remarque de { $teacher } sur { $child }. Merci de confirmer la lecture
notify-note-reminded = Rappel : vous n’avez pas encore confirmé la lecture d’une remarque sur { $child }
notify-note-answer = { $teacher } a répondu à votre message sur { $child }
notify-thread-office = Nouvelle réponse de la direction sur « { $name } »
notify-thread-guardian = Nouvelle réponse d’un parent sur « { $name } »
notify-thread-office-untitled = Nouvelle réponse de la direction dans les messages privés
notify-thread-guardian-untitled = Nouvelle réponse d’un parent dans les messages privés
notify-conversation = Nouveau message dans la conversation « { $name } »
notify-decision-adopted = Décision sur votre suggestion : adoptée
notify-decision-deferred = Décision sur votre suggestion : reportée
notify-cover = Remplacement : séance { $name } { $date } { $time }
notify-cover-changed = Remplacement modifié : séance { $name } { $date } { $time }
notify-cover-cancelled = Remplacement annulé : séance { $name } { $date } { $time }
notify-absence = Votre absence du { $date } est confirmée
notify-absence-withdrawn = Votre absence du { $date } a été retirée
notify-office-session-cancelled = La direction a annulé votre séance avec { $name } { $date } { $time }
notify-office-session-changed = La direction a modifié votre séance avec { $name } { $date } { $time }
notify-office-session-restored = La direction a rétabli votre séance avec { $name } { $date } { $time }
notify-register = Rappel : la feuille de présence de { $name } n’est pas encore remplie
notify-extra-teacher = La direction a ajouté une séance supplémentaire pour vous : { $date } { $time }
notify-extra-teacher-changed = La direction a modifié votre séance supplémentaire : { $date } { $time }
notify-extra-teacher-cancelled = La direction a annulé votre séance supplémentaire du { $date }
notify-note-reply = Le parent de { $child } a répondu à votre remarque
notify-note-reply-direction = La direction a répondu à votre remarque sur { $child }
notify-urgent-staff-notice = Annonce importante au personnel : { $name }
notify-urgent-staff-notice-untitled = Annonce importante de la direction au personnel
notify-staff-notice = Nouvelle annonce au personnel : { $name }
notify-staff-notice-untitled = Nouvelle annonce de la direction au personnel
notify-absence-reported =
    Absence de { $teacher } le { $date } : { $count ->
        [one] { $count } séance à remplacer
       *[other] { $count } séances à remplacer
    }
notify-teacher-cancel = { $teacher } a annulé la séance { $name } { $date } { $time }
notify-escalation = Aucune réponse à la demande urgente pour { $child } : il faut appeler
notify-escalation-call = Le parent de { $child } demande à être appelé au sujet de la demande urgente
notify-extra-direction = { $teacher } a ajouté une séance supplémentaire : { $date } { $time }
notify-extra-direction-changed = { $teacher } a modifié la séance supplémentaire : { $date } { $time }
notify-extra-direction-cancelled = { $teacher } a annulé la séance supplémentaire du { $date }
notify-note-direction = { $teacher } a envoyé à la direction une remarque sur { $child }
notify-note-direction-family = Un parent a répondu à une remarque sur { $child }
notify-new-suggestion =
    { $count ->
        [one] { $count } nouvelle suggestion à examiner
       *[other] { $count } nouvelles suggestions à examiner
    }
notify-enquiry = Nouvelle demande d’un parent : « { $name } »
notify-enquiry-assigned = Une demande vous est confiée : « { $name } »
notify-enquiry-untitled = Nouvelle demande d’un parent à attribuer
notify-enquiry-assigned-untitled = Une demande d’un parent vous est confiée
notify-teacher = { $name }
notify-today = aujourd’hui
notify-tomorrow = demain
notify-comma = ,{" "}
notify-before = avant { $date }
notify-sent-at = envoyé à { $time }
notify-session-at = séance de { $time }
notify-sessions =
    { $count ->
        [one] { $count } séance
       *[other] { $count } séances
    }
notify-office = La direction
notify-guardian = Le parent
notify-a-guardian = Un parent
notify-please-acknowledge = Merci de confirmer la lecture
notify-status-late = En retard
notify-status-absent =
    { $gender ->
        [female] Absente
       *[male] Absent
    }
notify-status-confirmed = Confirmée
notify-status-withdrawn = Retirée
notify-label-child = Élève
notify-label-time = Heure
notify-label-place = Lieu
notify-label-title = Titre
notify-label-from = De
notify-label-activity = Activité
notify-label-was = Avant
notify-label-now = Maintenant
notify-label-group = Groupe
notify-label-date = Date
notify-label-room = Salle
notify-label-status = État
notify-label-news = Nouveau
notify-label-teacher = Enseignant(e)
notify-label-required = À faire
notify-label-conversation = Conversation
notify-label-decision = Décision
notify-label-substitute =
    { $gender ->
        [female] Remplaçante
       *[male] Remplaçant
    }
notify-label-absent =
    { $gender ->
        [female] Absente
       *[male] Absent
    }
notify-label-sessions = Séances
notify-label-count = Nombre
notify-decision-adopted-word = Adoptée
notify-decision-deferred-word = Reportée

# 049 insurance status
insurance-col = Assurance
insurance-yes = Assuré
insurance-no = Non assuré
insurance-mark = Marquer assuré
insurance-unmark = Retirer l’assurance
insurance-changed = { $count ->
    [one] { $count } personne modifiée
   *[other] { $count } personnes modifiées
}
audit-action-insurance-set = Modification de l’assurance
school-line-week = Semaine, activités et fermetures
school-line-students = Tuteurs, comportement, demandes de présence
school-line-students-admin = Tuteurs, demandes de présence
school-line-groups = Listes et emploi du temps de chaque groupe
school-line-staff = Groupes, créneaux libres et contrats
school-line-paper = Imprimer et saisir les feuilles
school-line-employees = Administration et services
school-line-tuition = Frais et paiements
school-line-admin = Année, salles, droits et inventaire

# 050 email channel
notification-category-col = Catégorie
notification-channel-push = Notification
notification-channel-email = E-mail
notification-email-address = Les e-mails arrivent à { $email }
notification-email-unavailable = Ajoutez une adresse e-mail vérifiée à votre compte pour recevoir les e-mails.
notify-email-open = Ouvrir dans Manbitna
notify-email-reason = Vous recevez cet e-mail car vous avez activé l’e-mail pour « { $category } ».
notify-email-preferences = Préférences d’alertes
notify-email-powered = Propulsé par Manbitna

# 052 · Voice lessons
voice-title = Cours audio
voice-start = Activer le son
voice-open = Audio en direct
voice-open-lesson = Ouvrir le cours
voice-ended = Cours terminé
voice-ended-hint = La salle est fermée pour tout le monde.
voice-empty-group = Ce groupe ne compte aucun élève pour le moment.
voice-pupils = Élèves
voice-no-pupils = Aucun élève n’a encore rejoint le cours.
voice-audience = Qui participera au cours ?
voice-whole = Toute la classe
voice-selected = Élèves sélectionnés
voice-search = Rechercher un élève
voice-no-match = Aucun élève ne correspond à cette recherche.
voice-invited-count = Élèves invités
voice-audience-hint = L’alerte est envoyée aux élèves invités et à leurs responsables.
voice-policy-title = Paramètres des cours audio
voice-policy-hint = Une fois activés, les cours audio sont accessibles aux enseignants pour leurs groupes. La désactivation met fin aux cours en cours.
voice-policy-enabled = Activer les cours audio
voice-demo = Simulation de démonstration
voice-demo-hint = Simulation uniquement. Votre micro reste coupé et aucun son n’est envoyé.
voice-teacher = Enseignant
voice-child = Élève
voice-deadline = Fin du cours
voice-join-hint = Vous entrez avec le micro coupé. Les autres vous entendent lorsque l’enseignant vous donne la parole et que vous activez votre micro.
voice-join = Rejoindre pour écouter
voice-live-now = Audio en direct
voice-takeover-hint = Vous êtes déjà connecté sur un autre appareil. En rejoignant ici, vous fermerez la connexion précédente.
voice-takeover = Rejoindre sur cet appareil
voice-speaking = Parle
voice-granted = À vous de parler
voice-hand-pending = Main levée
voice-muted = Micro coupé
voice-raise = Lever la main
voice-lower = Baisser la main
voice-accept = Prendre la parole
voice-stop-speaking = Cesser de parler
voice-offer = Donner la parole
voice-end-turn = Retirer la parole
voice-leave = Quitter
voice-end = Arrêter la séance
voice-end-question = Arrêter la séance ?
voice-end-hint = Le son s’arrête pour tout le monde. Le cours reste à l’emploi du temps et l’appel ne change pas.
voice-refresh = Actualiser le cours
voice-error-roster = La liste des élèves a changé. Vérifiez votre sélection et réessayez.
voice-error-selection = Sélectionnez au moins un élève de ce groupe.
voice-error-limit = Vous avez atteint la limite de démarrages de la démonstration. Réessayez dans quelques instants.
voice-error-conflict = Le cours a changé depuis l’ouverture de cette page. Actualisez-la et réessayez.
voice-error-unavailable = Ce cours est indisponible.
notification-category-voice-lessons = Cours audio
notification-category-tuition = Frais de scolarité
notification-channel-cover = Remplacements et emploi du temps
notification-channel-messages = Messages et notes
notification-channel-updates = Mises à jour de l’école
notify-presence-answered = Le parent de { $child } a répondu à la demande de présence urgente
notify-activity-reply =
    { $count ->
        [one] Nouvelle réponse à l’activité « { $name } »
       *[other] { $count } nouvelles réponses à l’activité « { $name } »
    }
notify-tuition-payment = Un paiement a été enregistré sur votre compte. Consultez votre relevé.
voice-alert-started = Le cours audio de { $child } avec { $teacher } dans le groupe { $group } a commencé.
voice-alert-open = Ouvrir l’invitation
voice-mute = Couper le micro
voice-unmute = Réactiver le micro
voice-preparing = Préparation de la salle
voice-web-needs-script = Activez JavaScript dans votre navigateur pour rejoindre le cours audio.
voice-reconnect = Rejoindre à nouveau
voice-connecting = Connexion au cours…
voice-connected = Connecté au cours
voice-interrupted = La connexion a été interrompue. Rejoignez à nouveau le cours pour continuer.
voice-away-warning = Revenez au cours dans les deux minutes, sinon vous le quitterez.
voice-away-expired = Vous avez quitté le cours après une longue absence. Rejoignez-le pour continuer.
voice-mic-denied = Le micro est indisponible. Vous pouvez continuer à écouter.
voice-play-audio = Activer le son
voice-pupil-actions = Actions pour cet élève
voice-remove-pupil = Retirer de la séance
voice-restart = Relancer le son
voice-participants = Participants · { $count }
voice-requests = Demandes de parole · { $count }
voice-you = (vous)
voice-other-pupil = Un autre élève
voice-hand-order = Main levée · { $order }
voice-waiting-mic = En attente du micro
voice-mic-on = Micro ouvert
voice-absent = Pas connecté
voice-cancel-offer = Retirer la parole
voice-decline = Refuser

## 053 operator access
support-level-read = Lecture seule
support-level-act = Peut agir
support-bar-label = Accès du support Manbitna
support-bar-as = Vous agissez en tant que { $name } · { $level } · depuis le { $since }
support-bar-support = Vous êtes connecté en tant que support Manbitna · { $level } · depuis le { $since }
support-bar-switch = Changer de personne
support-bar-end = Mettre fin à l’accès
ops-access-title = Accès à l’école
ops-access-intro = Ouvrez un accès pour entrer dans cette école en tant que support Manbitna ou en tant que l’un de ses membres.
ops-access-open = Ouvrir un accès
ops-access-is-open = Votre accès est ouvert
ops-access-warning = Le directeur et les personnes qui gèrent l’école sont informés. Chaque page ouverte est enregistrée à votre nom. L’accès reste ouvert jusqu’à ce que vous ou l’école y mettiez fin.
ops-access-level = Ce que vous pouvez faire
ops-access-read-hint = Consulter les pages. Rien ne peut être modifié.
ops-access-act-hint = Faire ce que la personne choisie peut faire.
ops-access-reason = Motif
ops-access-reason-invalid = Écrivez un motif de 3 à 500 caractères.
ops-access-code = Code reçu par e-mail
ops-access-code-help = Demandez un nouveau code, puis saisissez-le ici.
ops-access-send-code = M’envoyer un code
ops-access-code-sent = Un code a été envoyé à { $email }.
ops-access-code-limit = Trop de codes ont été envoyés. Utilisez le plus récent ou réessayez dans 15 minutes.
ops-access-code-wrong = Ce code est incorrect ou a expiré. Demandez-en un nouveau.
ops-access-past = Accès précédents
ops-access-summary = Accès ouvert · { $level }
ops-access-as-support = Entrer en tant que support Manbitna
ops-access-members = Ou prendre la place d’un membre
ops-access-search = Rechercher un nom
ops-access-role = Rôle
ops-access-all-roles = Tous les rôles
ops-access-none = Aucun membre ne correspond.
ops-access-enter-go = Entrer
ops-access-entering = Ouverture de l’école…
ops-access-member-no-account = sans compte
ops-access-member-invited = invité, pas encore inscrit
notification-center-operator-access = Accès du support Manbitna
email-operator-opened = Le support Manbitna a ouvert un accès à { $school }
email-operator-ended = L’accès du support Manbitna à { $school } est terminé
email-operator-who = Opérateur
email-operator-level = Ce qu’il peut faire
email-operator-reason = Motif
email-operator-when = Quand
email-operator-see = Voir les accès et y mettre fin
demo-mailbox-kind-operator-access = Accès du support
support-end = Mettre fin à l’accès
support-end-body = L’opérateur est coupé aussitôt.
support-access-ended = L’accès est terminé.
support-status-ended = Terminé
support-open-line = { $name }, du support Manbitna, a votre école ouverte. Motif : { $reason }
email-operator-address = Le support Manbitna a modifié une adresse de connexion à { $school }
email-operator-permissions = Le support Manbitna a modifié les droits d’un responsable à { $school }
email-operator-person = Personne
problem-support-grants-removed = Les écoles n’accordent plus d’accès au support
support-col-impersonated = Au nom de
ops-access-app-empty = Aucun accès ouvert. Ouvrez-en un depuis la console sur le web.

## 061 paper teachers
paper-title = Suivi papier
paper-none-on-paper = Aucun enseignant ne travaille sur papier.
paper-print-week = Imprimer les feuilles de la semaine
paper-week-of = Semaine du
paper-print = Imprimer
paper-sheets = Feuilles imprimées
paper-sheets-empty = Aucune feuille imprimée.
paper-number = Numéro
paper-teacher = Enseignant
paper-group = Classe
paper-dates = Dates
paper-state = État
paper-state-unprinted = Non imprimée
paper-state-with-teacher = Chez l’enseignant
paper-state-not-returned = Non rendue
paper-state-returned = Rendue
paper-state-entered = Saisie
paper-way-of-working = Mode de travail
paper-on-paper = Sur papier
paper-on-app = Sur l’application
paper-use-app = Passer à l’application
paper-use-paper = Passer au papier
paper-sheet = Feuille n°
paper-sheet-recitation = Feuille de mémorisation et de répétition
paper-sheet-start = Feuille de départ
paper-how-recitation = Cochez le cercle. Ne mettez rien pour qui n’a pas récité.
paper-how-start = Choisissez pour chaque élève ce qu’il apprend à chaque fois, puis écrivez d’où il commence.
paper-col-owed = Répétitions de la fois précédente
paper-col-asked = Demandé
paper-col-all = Tout
paper-col-half = La moitié
paper-col-passage = Passage
paper-col-review = Révision
paper-col-next = À répéter pour la prochaine fois
paper-col-other = Autre passage
paper-col-how-much = Combien à chaque fois ?
paper-col-start = Commence à
paper-col-verse = Verset
paper-word-mastered = Maîtrisé
paper-word-memorized = Mémorisé
paper-word-revision = À réviser
paper-print-memorise = Feuilles de mémorisation pour ces classes
paper-exact-mark = Ou une note sur 20
paper-keep-open = Garder la feuille ouverte : des lignes manquent encore
paper-save = Enregistrer
paper-notice-saved = Feuille enregistrée.
paper-error-absent = Absent ce jour-là : pas de récitation.
paper-error-passage = Ce passage n’existe pas.
paper-error-done = Plus de répétitions que demandé.
paper-error-repeat = La répétition suivante demande un passage et un nombre de 1 à 999.
paper-error-mark = La note va de 0 à 20.
paper-error-unit = Choisissez l’unité, et le nombre de versets s’il le faut.
paper-next-pupil = Élève suivant
paper-previous-pupil = Précédent
paper-pupil-of = Élève {$position} sur {$total}
paper-done-count = Répétitions faites
paper-print-slips = Bons de remarque de comportement
paper-print-requests = Demande à la direction
paper-enter-form = Saisir une feuille sans numéro
paper-form-slip = Remarque de comportement
paper-form-request = Demande à la direction
paper-form-teacher = Enseignant :
paper-form-date = Date
paper-form-class = Classe
paper-form-what = Que s’est-il passé ?
paper-form-to = Pour qui ?
paper-form-slip-care = N’écrivez ni détails de santé ni noms d’autres élèves. Un élève par bon.
paper-form-away = Je serai absent
paper-form-day = Jour
paper-form-hours = Heure
paper-form-reason = Motif (sans détails de santé)
paper-form-extra = Séance supplémentaire
paper-form-cancel = Annuler une séance
paper-form-message = Message aux parents de la classe
paper-form-other = Suggestion ou autre demande
paper-form-continue = Continuer
paper-sheet-attendance = Feuille de présence
paper-how-attendance = Cochez le cercle. Ne cochez rien pour un élève présent. Après chaque séance, cochez la dernière ligne.
paper-pupil = Élève
paper-taken = J’ai fait l’appel de cette séance
paper-return = À rendre à l’administration à la fin de chaque journée.
paper-signature = Signature de l’enseignant
paper-mark-present = Présent
paper-mark-absent = Absent
paper-mark-late = En retard
paper-mark-excused = Excusé
paper-review = Vérifier
paper-confirm = Confirmer et envoyer
paper-review-counts = Présents : { $present } · autres : { $others }
paper-review-alerts = Les parents seront avertis des absences.
paper-review-quiet = Saisie tardive : les parents ne seront pas avertis.
paper-day-sent = L’appel de cette séance est envoyé.
paper-notice-sent = Présence enregistrée au nom de l’enseignant.
paper-error-nothing = Aucune séance saisie.
paper-error-not-allowed = Cette séance ne peut pas être saisie depuis cette feuille.
paper-error-cancelled = Cette séance est annulée.
paper-error-upcoming = Cette séance n’a pas encore eu lieu.
paper-error-sent = La présence de cette séance est déjà enregistrée.
paper-error-not-taken = Cochez « J’ai fait l’appel » comme sur la feuille.
paper-error-roster = Un élève n’était pas dans la classe ce jour-là.
paper-error-register = Impossible d’enregistrer la présence.
audit-action-paper-mode-set = Mode de travail d’un enseignant
audit-action-paper-sheets-printed = Impression d’une feuille
audit-action-paper-returned = Feuille rendue
audit-action-paper-entered = Saisie d’une feuille
audit-action-paper-choices-changed = Choix saisis depuis une feuille
audit-field-on-paper = Sur papier
audit-field-from-photo = Depuis une photo
audit-field-labels = Choix du bilan trimestriel
spotlight-alias-page-sheets = feuilles imprimées papier
paper-receive = Reçue
paper-receive-selected = Réceptionner la sélection
paper-received-many = { $count } feuilles reçues
paper-views-to-enter = À saisir
paper-slip-open = Billet ou demande
paper-slip-title = Billet ou demande manuscrits
paper-slip-what = Objet de la demande
paper-slip-opens-away = Ouvre une absence au nom de l’enseignant
paper-slip-opens-extra = Ouvre les séances supplémentaires
paper-slip-opens-cancel = Ouvre l’emploi du temps
paper-slip-opens-message = Ouvre les messages
paper-check-in = Réception des feuilles
paper-check-in-field = Numéro ou lien de la feuille
paper-check-in-add = Réceptionner
paper-check-in-undo = Annuler
paper-check-in-expected = Pas encore rendues
paper-check-in-count = { $returned } rendues sur { $expected }
paper-warning-entered = Cette feuille est déjà saisie.
paper-warning-next-week = Cette feuille est pour une semaine à venir.
paper-warning-page-missing = Il manque une page à cette feuille.
paper-error-unknown = Feuille inconnue.
paper-check-in-scan = Scanner une feuille
paper-kind-attendance = Présence
paper-this-week = Cette semaine
paper-next-week = La semaine prochaine
paper-chip-left = Reste { $day }
paper-chip-to-enter = À saisir
paper-chip-back = Rendue
paper-views-waiting = À saisir
paper-views-unprinted = Non imprimées
paper-search = Numéro de feuille ou enseignant
paper-scan-hint = Visez une carte d’élève ou le code d’une feuille
paper-enter-day = Saisir la présence de { $day }
paper-enter = Saisir
paper-scanned-back = { $name } : rendue
paper-returned-count = { $returned } rendues sur { $expected }
paper-undo-last = Annuler la dernière
paper-done = Terminé
paper-review-send = Vérifier et envoyer
paper-print-title = Imprimer les feuilles de la semaine
paper-week = Semaine
paper-teachers = Enseignants
paper-all-teachers = Tous ({ $count })
paper-part-attendance-hint = Une feuille par groupe
paper-print-pages =
    { $count ->
        [one] Imprimer { $count } page
   *[other] Imprimer { $count } pages
    }

# 171: notices reach people, private threads read as conversations (005 FR-037 to FR-044, 054 FR-017).
inbox-audience-nobody = Personne ne recevrait cette annonce.
inbox-excluded-unverified =
    { $count ->
        [one] Un responsable n’est pas inclus, car son lien avec l’élève n’est pas encore vérifié.
       *[other] { $count } responsables ne sont pas inclus, car leur lien avec l’élève n’est pas encore vérifié.
    }
inbox-verify-guardians = Vérifier les responsables
inbox-choose-audience = Choisissez qui reçoit l’annonce.
inbox-choose-one-class = Choisissez au moins une classe.
inbox-current-assignee = Responsable actuel : { $name }
inbox-thread-reassigned = La conversation est confiée à { $name }.
inbox-open-thread = Ouvrir la conversation
inbox-thread-kind-enquiry = Demande
inbox-thread-kind-reply = Réponse privée
inbox-thread-kind-contact = Message privé
inbox-thread-guardian-of = Responsable de { $child }
inbox-thread-sent-office = Envoyée à l’administration
inbox-thread-sent-person = Envoyée à { $name }
inbox-thread-about = Au sujet de { $child }
inbox-thread-from-notice = Annonce : { $subject }
inbox-thread-col-about = Objet
inbox-thread-older = Messages plus anciens
inbox-sent-to =
    { $count ->
        [one] L’annonce a été envoyée à une personne.
       *[other] L’annonce a été envoyée à { $count } personnes.
    }
inbox-draft-kept = L’annonce est enregistrée dans les brouillons.
inbox-remind-unopened = Relancer ceux qui ne l’ont pas ouverte
inbox-reminder-sent =
    { $count ->
        [one] La relance a été envoyée à une personne.
       *[other] La relance a été envoyée à { $count } personnes.
    }
inbox-correct-short = Corriger
inbox-archive-short = Archiver
inbox-written-by = Rédigée par { $name }
inbox-notice-to-class = Annonce à cette classe
inbox-student-ages-error = Écrivez les âges ainsi : 12-14, 16-18.
inbox-col-pupil = Élève

# 059 announced absence
absence-notice-action = Signaler une absence
absence-notice-title = Absences signalées
absence-notice-days = Jours d’absence
absence-notice-today = Aujourd’hui
absence-notice-tomorrow = Demain
absence-notice-other-days = Autres jours
absence-notice-from = Du
absence-notice-until = Au
absence-notice-range = Du { $from } au { $to }
absence-notice-reason = Motif
absence-notice-category-illness = Maladie
absence-notice-category-appointment = Rendez-vous
absence-notice-category-family = Raison familiale
absence-notice-category-travel = Voyage
absence-notice-category-other = Autre motif
absence-notice-hint = L’école est prévenue. C’est elle qui décide si l’absence est excusée.
absence-notice-send = Envoyer
absence-notice-sent = L’école a reçu votre message.
absence-notice-recorded = Absence enregistrée.
absence-notice-change = Modifier
absence-notice-change-title = Modifier l’absence signalée
absence-notice-save = Enregistrer
absence-notice-changed = L’absence signalée a été modifiée.
absence-notice-cancel = Annuler l’absence signalée
absence-notice-cancel-body = Cette absence n’apparaîtra plus chez les enseignants et l’administration.
absence-notice-cancel-started = Cette absence a commencé. Elle s’arrêtera à hier et les jours passés resteront.
absence-notice-cancelled = L’absence signalée a été annulée.
absence-notice-first-fixed = L’absence a commencé le { $date } ; ce premier jour ne change plus.
absence-notice-not-sent = Rien n’a été envoyé. Vérifiez la connexion.
absence-notice-empty = Aucune absence signalée.
absence-notice-history = Historique
absence-notice-state-active = En cours
absence-notice-state-over = Terminée
absence-notice-state-cancelled = Annulée
absence-notice-event-reported = Signalée
absence-notice-event-changed = Modifiée
absence-notice-event-cancelled = Annulée
absence-notice-by-you = Vous
absence-notice-by-guardian = Un autre responsable
absence-notice-by-office = L’administration
absence-notice-office-record = Enregistrer une absence signalée par la famille
absence-notice-office-reason = Motif de la modification ou de l’annulation
absence-notice-channel = Comment la famille a-t-elle prévenu ?
absence-notice-channel-app = Application
absence-notice-channel-web = Site web
absence-notice-channel-phone = Téléphone
absence-notice-channel-desk = Au bureau
absence-notice-channel-assistant = Assistant
absence-notice-register-mark = Absence signalée par la famille
absence-notice-problem-overlap = Une absence est déjà signalée pour ces jours. Modifiez-la au lieu d’en ajouter une.
absence-notice-problem-past = Choisissez aujourd’hui ou un jour suivant.
absence-notice-problem-order = Le dernier jour précède le premier.
absence-notice-problem-too-long = La durée dépasse 14 jours.
absence-notice-problem-too-far = Choisissez un jour dans les 60 prochains jours.
absence-notice-problem-stale = Cette absence a été modifiée entre-temps. Voici son état actuel.
absence-notice-problem-category = Choisissez le motif.
absence-notice-problem-channel = Indiquez comment la famille a prévenu.
absence-notice-problem-reason = Écrivez le motif de la modification ou de l’annulation.
contact-view-announced = Signalés
contact-announced = Signalée par la famille
contact-not-marked = Pas encore noté
home-info-announced = Absences signalées aujourd’hui : { $count }
home-info-announced-action = Voir la liste
notification-center-pupil-absence = Absence signalée par une famille
audit-action-pupil-absence-reported = Absence d’élève signalée
audit-action-pupil-absence-changed = Absence signalée modifiée
audit-action-pupil-absence-cancelled = Absence signalée annulée
audit-field-first-day = Premier jour
audit-field-last-day = Dernier jour
audit-field-channel = Moyen

## 002 and 003: groups where the office works, one record per parent (issue 170)

problem-no-payer-left = Cet élève n’aurait plus de payeur. Choisissez le nouveau payeur ou « Aucun payeur pour l’instant ».
problem-merge-flags-differ = Les deux responsables sont liés au même élève avec des droits différents. Indiquez s’il faut les réunir.
problem-guardian-merged = Cette fiche a été fusionnée avec un autre responsable.
links-field-new-payer = Qui paie ensuite ?
links-new-payer-help = À la même date. Le nouveau payeur voit les frais ; les frais passés restent à l’ancien payeur.
links-payer-none = Aucun payeur pour l’instant
students-filter-no-group = Sans groupe
students-filter-import = Import
groups-places = { $count }/{ $capacity }
groups-error-nobody-chosen = Aucun élève choisi.
groups-override-help = Le groupe est complet. Le motif est conservé avec l’inscription.
groups-add-from-help = Aujourd’hui ou plus tard.
groups-add-search-hint = Cherchez un nom ou un numéro scolaire, puis cochez les élèves à ajouter.
groups-already-member = Déjà dans le groupe
groups-notice-added-count =
    { $count ->
        [one] { $count } élève ajouté au groupe.
       *[other] { $count } élèves ajoutés au groupe.
    }
groups-notice-already =
    { $count ->
        [one] { $count } y était déjà.
       *[other] { $count } y étaient déjà.
    }
students-grouped-count =
    { $count ->
        [one] { $count } élève ajouté à { $group }.
       *[other] { $count } élèves ajoutés à { $group }.
    }
students-grouped = Ajouté au groupe.
students-selected-count =
    { $count ->
        [one] { $count } élève sélectionné
       *[other] { $count } élèves sélectionnés
    }
students-add-to-group = Ajouter à un groupe
students-field-group = Groupe (facultatif)
students-group-help = Sans groupe, il n’apparaît sur aucune feuille de présence.
students-accept = Accepter
students-decline = Refuser
students-photo-again = Choisissez à nouveau la photo : elle n’est pas gardée avec un formulaire refusé.
students-link-same-person =
    { $gender ->
        [female] C’est la même personne, la relier
       *[male] C’est la même personne, le relier
    }
status-reason-optional = Motif (facultatif)
guardians-in-school = Déjà à l’école
guardians-pick = Choisir
guardians-children-names = Enfants : { $names }
guardians-children-more = et { $count } autres
link-verified = Lien vérifié
link-unverified = Lien non vérifié
number-verified = Numéro vérifié
number-unverified = Numéro non vérifié
guardians-verify-now = Vérifier maintenant
presence-guardians-unverified = { $name } a un responsable dont le lien n’est pas encore vérifié. Les demandes ne partent qu’aux liens vérifiés.
import-field-student-group = Groupe
import-issue-group-unknown = Aucun groupe actif de ce nom. L’élève est créé sans groupe.
import-issue-group-ambiguous = Plusieurs groupes portent ce nom. L’élève est créé sans groupe.
import-issue-group-full = Le groupe est complet. L’élève a été créé sans groupe.
import-issue-group-archived = Le groupe a été archivé avant l’application. L’élève a été créé sans groupe.
import-left-out-download = Télécharger les lignes qui ne seront pas créées
import-left-out-note = Les noms sont effacés à la fin de l’import. Téléchargez la liste maintenant pour la corriger.
import-left-out-why = Motif
import-left-out-skipped = Vous avez choisi d’ignorer cette ligne.
import-left-out-undecided = Aucune décision pour cette ligne.
import-view-created = Voir les élèves importés
import-guardians-note = Les responsables importés ne reçoivent aucun avis avant d’être vérifiés et n’entrent pas dans l’application avant d’être invités.
import-guardians-verify = Les vérifier
audit-action-import-left-out-exported = Lignes non créées téléchargées
audit-action-guardian-merged = Fusion d’un responsable en double
students-first-guardian = Responsable
guardians-none = Aucun responsable
guardians-view-identity = Identité non vérifiée
guardians-verify-next = Vérifier et passer au suivant
guardians-verified-next = Vérifié. Voici le suivant.
guardians-merge-section = Fiche en double
guardians-merge-hint = Cette personne est enregistrée deux fois ? Fusionnez cette copie avec la fiche à garder.
guardians-merge-action = Fusionner avec un autre responsable
guardians-merge-title = Fusionner la copie : { $name }
guardians-merge-intro = Rien n’est supprimé. Les liens actuels passent aujourd’hui à la fiche gardée ; les frais, paiements et historiques passés restent sur cette copie.
guardians-merge-search = Chercher la fiche à garder
guardians-merge-keep = Fiche gardée
guardians-merge-other = Choisir une autre fiche
guardians-merge-children = Liens transférés
guardians-merge-no-children = Cette copie n’a aucun lien actuel. Elle disparaît seulement des recherches.
guardians-merge-shared = Lié aux deux fiches : seul le lien de la copie prend fin
guardians-merge-unite = La copie a des droits que la fiche gardée n’a pas. Que faire ?
guardians-merge-unite-yes = Les ajouter à la fiche gardée (présences, frais, paiement)
guardians-merge-unite-no = Garder les droits de la fiche gardée tels quels ; un élève peut rester sans payeur
guardians-merge-verify = J’ai vérifié le document du responsable maintenant
guardians-merge-verify-help = Sans cette vérification, les nouveaux liens ne sont pas vérifiés : avis et messages sur les enfants attendent la vérification.
guardians-merge-account = Cette copie a un compte : il perd l’accès aux enfants, et la personne gardée doit être invitée.
guardians-merge-invitation = L’invitation en attente de cette copie est annulée.
guardians-merge-balance = Le montant dû reste sur cette copie : { $amount }.
guardians-merge-confirm = Fusionner les fiches
guardians-merged = Fiches fusionnées. Voici la fiche gardée.
guardians-merge-final = La fusion ne peut pas être annulée depuis l’application.
guardians-merge-sure = Fusionner { $from } avec { $to } ?
invite-guardians-action = Inviter les responsables
invite-missing-action = Inviter ceux sans compte
invite-guardians-of = Responsables de { $name }
invite-guardians-all = Inviter tout le monde
invite-bulk-title = Vérifier les invitations
invite-bulk-intro = Aucune invitation n’est encore envoyée.
invite-bulk-now = Invités aujourd’hui
invite-bulk-later = Invités demain, la limite d’e-mails du jour étant atteinte
invite-bulk-no-email = Non invités : pas d’adresse e-mail
invite-bulk-already = Non invités : une invitation est déjà en attente
invite-bulk-account = Non invités : ils ont un compte
invite-bulk-unverified =
    { $count ->
        [one] Le lien de { $count } invité avec l’élève n’est pas vérifié : il ne reçoit aucun avis avant la vérification.
       *[other] Le lien de { $count } invités avec les élèves n’est pas vérifié : ils ne reçoivent aucun avis avant la vérification.
    }
invite-bulk-confirm =
    { $count ->
        [one] Envoyer { $count } invitation
       *[other] Envoyer { $count } invitations
    }
invite-bulk-none = Personne à inviter dans cette sélection.
invite-bulk-sending = Envoi des invitations
invite-bulk-left = Restants
invite-bulk-done = Résultat des invitations
invite-bulk-sent = Invités

## 001 FR-020a: the audit log in words
audit-action-other = Autre action
audit-action-school-created = Création de l’école
audit-action-school-activated = Activation de l’école
audit-action-activity-created = Création d’une activité
audit-action-activity-updated = Modification d’une activité
audit-action-activity-published = Publication d’une activité
audit-action-activity-discarded = Suppression d’un brouillon d’activité
audit-action-activity-invited = Invitation des familles à une activité
audit-action-activity-reminded = Rappel d’une activité aux familles
audit-action-activity-answer-recorded = Réponse d’une famille à une activité
audit-action-activity-supervisors-asked = Demande d’encadrement d’une activité
audit-action-activity-supervisor-replied = Réponse d’un accompagnateur
audit-action-activity-printed = Impression des participants d’une activité
audit-action-activity-cancelled = Annulation d’une activité
audit-action-extra-session-added = Ajout d’une séance supplémentaire
audit-action-extra-session-edited = Modification d’une séance supplémentaire
audit-action-extra-session-cancelled = Annulation d’une séance supplémentaire
audit-action-extra-session-seen = Séance supplémentaire vue
audit-action-extra-session-type-added = Ajout d’un type de séance supplémentaire
audit-action-extra-session-type-changed = Modification d’un type de séance supplémentaire
audit-action-behaviour-note-sent = Envoi d’une note d’enseignant
audit-action-behaviour-note-corrected = Correction d’une note d’enseignant
audit-action-behaviour-note-exported = Export des notes d’enseignants
audit-action-conversation-reviewed = Consultation d’une conversation directe
audit-action-thread-assigned = Attribution d’un échange privé
audit-action-thread-resolved = Clôture d’un échange privé
audit-action-notification-center-read = Notification marquée lue par un assistant
audit-action-notification-center-read-all = Toutes les notifications marquées lues par un assistant
audit-action-tuition-receipt-issued = Émission d’un reçu
audit-action-tuition-receipt-printed = Impression d’un reçu
audit-action-tuition-receipt-downloaded = Téléchargement d’un reçu
audit-action-voice-policy-changed = Modification de l’accès aux leçons vocales
audit-action-voice-lesson-prepared = Préparation d’une leçon vocale
audit-action-voice-lesson-started = Début d’une leçon vocale
audit-action-voice-lesson-action = Action pendant une leçon vocale
audit-action-voice-lesson-ended = Fin d’une leçon vocale
audit-action-mcp-token-created = Création d’un jeton d’accès d’assistant
audit-action-mcp-token-revoked = Révocation d’un jeton d’accès d’assistant
audit-action-support-entered = Entrée de l’opérateur dans l’école
audit-action-support-impersonation-started = L’opérateur agit au nom d’un membre
audit-action-support-members-listed = L’opérateur a consulté la liste des membres
audit-field-student = Élève
audit-field-other-student = Autre élève
audit-field-archived-student = Fiche archivée
audit-field-guardian = Responsable
audit-field-payer = Payeur
audit-field-staff-member = Membre du personnel
audit-field-teacher = Enseignant
audit-field-substitute = Remplaçant
audit-field-moderator = Modérateur
audit-field-assignee = Personne chargée
audit-field-supervisor = Accompagnateur
audit-field-group = Groupe
audit-field-programme = Programme
audit-field-term = Période
audit-field-academic-year = Année scolaire
audit-field-campus = Site
audit-field-session = Séance
audit-field-name = Nom
audit-field-title = Fonction
audit-field-name-ar = Nom en arabe
audit-field-name-latin = Nom en lettres latines
audit-field-start-time = Heure de début
audit-field-end-time = Heure de fin
audit-field-month = Mois
audit-field-archived = Archivé
audit-field-active = Disponible
audit-field-enabled = Activé
audit-field-level = Niveau d’accès
audit-field-page = Page
audit-field-relationship = Lien
audit-field-priority = Ordre d’appel
audit-field-receives-attendance = Reçoit les présences
audit-field-can-see-charges = Voit les frais
audit-field-is-payer = Paie les frais
audit-field-left-without-guardian = Élève laissé sans responsable
audit-field-contact-language = Langue de contact
audit-field-has-email = A une adresse e-mail
audit-field-email = E-mail
audit-field-number-verified = Numéro vérifié
audit-field-document = Document vérifié
audit-field-links = Liens vérifiés
audit-field-self = Élève majeur, son propre responsable
audit-field-school-number = Numéro scolaire
audit-field-sex = Sexe
audit-field-date-of-birth = Date de naissance
audit-field-insured = Assuré
audit-field-purpose = Objet
audit-field-source-format = Type de fichier
audit-field-rows = Lignes
audit-field-rows-to-create = Lignes à créer
audit-field-rows-skipped = Lignes ignorées
audit-field-rows-failed = Lignes en erreur
audit-field-students-created = Élèves créés
audit-field-guardians-created = Responsables créés
audit-field-guardians-linked = Responsables liés
audit-field-teaching = Enseigne
audit-field-assignments-ended = Affectations terminées
audit-field-windows = Disponibilités
audit-field-capacity = Capacité
audit-field-teaching-days = Jours de cours
audit-field-slots = Créneaux
audit-field-sessions-created = Séances créées
audit-field-sessions-updated = Séances modifiées
audit-field-sessions-withdrawn = Séances retirées
audit-field-sessions-cancelled = Séances annulées
audit-field-sessions-returned = Séances rétablies
audit-field-cancel-reason = Motif d’annulation
audit-field-mark = Marque
audit-field-on-behalf = Signalée par l’administration
audit-field-entered-after-start = Signalée après son début
audit-field-mark-labels = Libellés des marques
audit-field-duties = Personnes chargées des messages
audit-field-student-question-ages = Âges des élèves autorisés à poser des questions
audit-field-sender-corrections = Correction par l’expéditeur
audit-field-recipient-count = Destinataires
audit-field-group-chat-enabled = Conversations de groupe
audit-field-notice-discussions-enabled = Discussion sous les annonces
audit-field-staff = Personnel
audit-field-guardians = Responsables
audit-field-answer = Réponse
audit-field-accepted = Accepté
audit-field-supervisors = Accompagnateurs
audit-field-new-target = Objectif de nouvelle mémorisation
audit-field-revision-target = Objectif de révision
audit-field-amount = Montant
audit-field-approval-limit = Plafond sans approbation
audit-field-method = Mode de paiement
audit-field-posted = Frais créés
audit-field-legal-identifiers = Mentions légales du reçu
audit-field-directory = Liste
audit-status-pending = En attente
audit-status-accepted = Acceptée
audit-status-expired = Expirée
audit-status-revoked = Révoquée
audit-status-invited = Invité
audit-status-active = Actif
audit-status-ended = Terminé
audit-status-provisioning = En préparation
audit-status-draft = Brouillon
audit-status-published = Publié
audit-status-withdrawn = Retiré
audit-status-discarded = Supprimé
audit-status-reported = Signalé
audit-status-confirmed = Confirmé
audit-status-in-progress = En cours
audit-status-submitted = Envoyé
audit-status-scheduled = Prévu
audit-status-changed = Modifié
audit-status-taught = Effectué
audit-status-cancelled = Annulé
audit-status-uploading = En cours d’envoi
audit-status-analysed = À vérifier
audit-status-applying = En cours d’application
audit-status-applicant = Candidat
audit-status-enrolled = Inscrit
audit-status-student-withdrawn = Retiré de l’école
audit-status-graduated = Diplômé
audit-status-distinct = Personnes différentes
audit-status-duplicate-archived = Doublon archivé
audit-kind-staff-regular = Permanent
audit-kind-staff-occasional = Occasionnel
audit-kind-staff-external = Externe
audit-kind-holiday = Vacances
audit-kind-closure = Fermeture
audit-kind-timetable-regular = Normal
audit-kind-timetable-special = Période spéciale
audit-kind-cover-assigned = Remplaçant désigné
audit-kind-cover-cancelled = Séance annulée
audit-kind-cover-uncovered = Sans remplaçant
audit-kind-session-change-room = Changement de salle
audit-kind-session-change-time = Changement d’horaire
audit-kind-session-change-teacher = Changement d’enseignant
audit-kind-session-change-cancel = Séance annulée
audit-kind-session-change-restore = Séance rétablie
audit-kind-session-change-add = Séance supplémentaire
audit-kind-tuition-tuition = Frais de scolarité
audit-kind-tuition-opening-balance = Solde d’ouverture
audit-kind-tuition-other = Autres frais
audit-kind-tuition-discount = Remise
audit-kind-tuition-waiver = Exonération
audit-kind-tuition-cancellation = Annulation
audit-kind-tuition-correction = Correction
audit-kind-tuition-original = Original
audit-kind-tuition-copy = Copie
audit-level-read = Lecture seule
audit-level-act = Lecture et actions
audit-relationship-self = L’élève lui-même
audit-purpose-absence-follow-up = Suivi d’absence
audit-purpose-other = Autre objet
audit-cancel-holiday = Vacances
audit-cancel-closure = Fermeture de l’école
audit-cancel-office = Décision de l’administration
audit-cancel-teacher-absence = Absence de l’enseignant
audit-cancel-school-circumstance = Circonstance à l’école
audit-cancel-too-few-pupils = Trop peu d’élèves
audit-cancel-other = Autre motif
audit-answer-agree = Participe
audit-answer-decline = Ne participe pas
audit-reason-kept = Motif conservé avec la présence ou l’absence
audit-reason-added = Nouveau lien ajouté
audit-reason-reorder = Ordre d’appel modifié
audit-reason-enrolment = À l’inscription
audit-reason-confirmed-distinct-at-enrolment = Personnes différentes, confirmé à l’inscription
audit-reason-confirmed-distinct-at-import = Personnes différentes, confirmé à l’import
audit-reason-duplicate = Doublon
audit-reason-role-default = Permission liée au rôle
audit-reason-operator-access = Accès de l’opérateur
audit-reason-sign-out-all = Déconnexion de tous les appareils
audit-reason-assigned-by-office = Attribué par l’administration
audit-reason-resolved-by-assignee = Clôturé par la personne chargée
audit-reason-enabled = Activation
audit-reason-disabled = Désactivation
audit-reason-teacher-prepared = Préparée par l’enseignant
audit-reason-teacher-started = Commencée par l’enseignant
audit-reason-teacher-ended = Terminée par l’enseignant
audit-reason-opted-out = L’école a désactivé les leçons vocales
audit-reason-deadline = Durée maximale atteinte
audit-reason-host-absent = L’enseignant n’était plus là
audit-reason-authority-lost = L’enseignant n’était plus autorisé
audit-reason-withdrawn = Leçon retirée
audit-reason-provider-inactive = Service vocal interrompu
audit-reason-joined = Arrivée d’un élève
audit-reason-left = Départ d’un élève
audit-reason-host-rejoined = Retour de l’enseignant
audit-reason-host-left = Départ de l’enseignant
audit-reason-offered-turn = Tour de parole donné
audit-reason-ended-turn = Fin du tour de parole
audit-reason-removed = Élève retiré
audit-directory-students = Élèves
audit-directory-guardians = Responsables
audit-directory-staff = Personnel
audit-directory-student-cards = Cartes des élèves
audit-directory-class-roster = Élèves du groupe
audit-directory-groups = Groupes
audit-directory-payers = Payeurs
audit-directory-payer-account = Compte d’un payeur
audit-directory-audit = Journal d’audit
audit-directory-grants = Permissions
audit-directory-inventory = Inventaire
audit-directory-timetables = Emplois du temps
audit-directory-campuses = Sites
audit-directory-people = Personnes
audit-directory-class-progress = Progrès du groupe
audit-directory-fee-schedules = Barèmes de frais
audit-directory-reconciliation = Encaissements
audit-directory-statement = Relevé de compte
audit-directory-charge = Frais
audit-directory-notice-recipients = Destinataires d’une annonce
audit-directory-support-grants = Accès de l’opérateur
audit-directory-extra-session-types = Types de séances supplémentaires
audit-directory-my-groups = Groupes d’un enseignant
audit-directory-my-details = Fiche personnelle

## 008 FR-011, FR-012: the setup checklist and what a form still needs
setup-title = Mise en place de l’école
setup-progress = { $done } sur { $total }
setup-done = fait
setup-step-details = Coordonnées de l’école et jours de repos
setup-step-year = Année scolaire
setup-step-programme = Programme
setup-step-rooms = Salles (facultatif)
setup-step-teacher = Enseignants
setup-step-group = Groupes
setup-step-students = Élèves
setup-step-timetable = Emploi du temps
setup-step-fees = Frais de scolarité (facultatif)
setup-import = Importer un fichier
setup-web-only = Sur le web uniquement
missing-year = Aucune année scolaire pour l’instant.
missing-year-add = Ajouter une année scolaire
missing-programme = Aucun programme pour l’instant.
missing-programme-add = Ajouter un programme
missing-group = Aucun groupe pour l’instant.
missing-group-add = Ajouter un groupe
missing-fee-schedule = Aucun barème de frais pour l’instant.
missing-fee-schedule-add = Ajouter un barème de frais
audit-field-merged-from = Double fusionné
audit-field-merged-into = Fiche conservée
audit-field-flags-united = Droits réunis
audit-field-on = Date


links-order-current = Ordre actuel
links-order-proposed = Ordre proposé
links-order-no-longer-linked = Lien terminé
links-order-review-current = Revoir l’ordre actuel

paper-source-label = Source
paper-source-manual = Feuille { $number } · saisie par { $name }
paper-source-photo = Feuille { $number } · lue sur photo et confirmée par { $name }
paper-photo-method-label = Méthode
paper-photo-method-read = Lecture photo, puis confirmation
paper-photo-method-manual = Saisie manuelle

paper-photo-idle-hint = Orientez la caméra vers une carte élève ou une feuille
paper-photo-move-back = Reculez le téléphone pour montrer toute la feuille
paper-photo-reading-progress = { $done } sur { $total } lus, ne bougez pas
paper-photo-read-complete = Toute la feuille est lue
paper-photo-too-dark = Lumière trop faible : rapprochez-vous d’une source lumineuse
paper-photo-blurry = Image floue : stabilisez le téléphone
paper-photo-two-sheets = Deux feuilles visibles : montrez une seule feuille
paper-photo-private-note = La photo est lue sur ce téléphone et n’est pas enregistrée.
paper-photo-manual-entry = Saisie manuelle

paper-photo-page-title = Page { $page }
paper-photo-page-range = Élèves { $from } à { $to }
paper-photo-page-duplicate = Cette page { $shown } est déjà lue. Montrez la page { $next }
paper-photo-page-manual = Saisir la page { $page } manuellement

paper-photo-count-absent = Absents { $count }
paper-photo-count-late = En retard { $count }
paper-photo-count-excused = Excusés { $count }
paper-photo-count-present = Présents { $count }
paper-photo-count-confirm = À confirmer { $count }
paper-photo-another-sheet = Autre feuille
paper-photo-review = Vérifier

paper-photo-to-confirm-count = À confirmer : { $count }
paper-photo-clear-count = Lus clairement : { $count }
paper-photo-unread-count = Non lus : { $count }
paper-photo-fold-note = La feuille est pliée ici. Dépliez-la et montrez-la à la caméra, ou répondez manuellement.
paper-photo-reason-double = Deux marques
paper-photo-reason-double-underlined = Deux marques, dont une soulignée
paper-photo-reason-faint = Marque légère
paper-photo-reason-unread = Non lu
paper-photo-zoom-underline-hint = Si l’enseignant a souligné un cercle, c’est la bonne réponse.
paper-photo-confirm-choice = Confirmer : { $choice }
paper-photo-remaining-pupils =
    { $count ->
        [zero] Prêt à envoyer
        [one] 1 élève restant
       *[other] { $count } élèves restants
    }
paper-photo-rescan = Relire
paper-photo-joined-pupils = Élèves inscrits après l’impression

paper-photo-mostly-doubtful-title = La plupart des marques sont incertaines
paper-photo-mostly-doubtful-body = Le stylo est peut-être trop clair ou la feuille trop loin. Rapprochez-vous, ou saisissez directement depuis la feuille.
paper-photo-clear-of-total = { $clear } réponses claires sur { $total }
paper-photo-replaced-title = Remplacée par une autre feuille
paper-photo-replaced-body = La feuille { $number } l’a remplacée le { $date }. Rien n’a été lu sur celle-ci.
paper-photo-open-sheet = Ouvrir la feuille { $number }
paper-photo-layout-new-title = Cette feuille est plus récente que l’application
paper-photo-layout-new-body = La mise en page a changé depuis la dernière mise à jour. Mettez l’application à jour pour la lire. La saisie manuelle fonctionne déjà.
paper-photo-update-app = Mettre à jour
paper-photo-slip-title = Ce billet est manuscrit et n’est pas lu
paper-photo-slip-body = Rédigé à la main par { $teacher }. Ouvrez son formulaire pour le saisir ; l’enseignant est déjà choisi.
paper-photo-request-title = Cette demande est manuscrite et n’est pas lue
paper-photo-request-body = Rédigée à la main par { $teacher }. Ouvrez son formulaire pour la saisir ; l’enseignant est déjà choisi.
paper-photo-open-form = Ouvrir le formulaire
paper-photo-nocam-title = Accès à la caméra refusé
paper-photo-nocam-ios = Autorisez-le dans Réglages, puis Manbitna, puis Caméra. Sans caméra, utilisez Séances et Suivi papier.
paper-photo-nocam-android = Autorisez-le dans Paramètres, Applications, Manbitna, Autorisations. Sans caméra, utilisez Séances et Suivi papier.
paper-photo-open-settings = Ouvrir les réglages

paper-photo-pile-next = Lue. Présentez la feuille suivante
paper-photo-pile-confirm-count =
    { $count ->
        [zero] Confirmer les feuilles
        [one] Confirmer 1 feuille
       *[other] Confirmer { $count } feuilles
    }
paper-photo-queue-title = Confirmer les feuilles
paper-photo-queue-ready = Prête
paper-photo-queue-confirm =
    { $count ->
        [zero] Prête
        [one] 1 case à confirmer
       *[other] { $count } cases à confirmer
    }
paper-photo-queue-handwriting =
    { $count ->
        [zero] Aucun texte manuscrit
        [one] 1 texte manuscrit
       *[other] { $count } textes manuscrits
    }
paper-photo-queue-privacy = Rien n’est enregistré avant confirmation. Si vous fermez l’application, il faudra relire les feuilles.
paper-photo-queue-start = Commencer la confirmation
paper-photo-sent-next = Suivante
paper-photo-next-sheet = Feuille suivante
paper-photo-handwriting-count = Texte manuscrit : { $count }
paper-photo-handwriting-other = Autre passage manuscrit
paper-photo-handwriting-type = Saisir

# 063: web sheet photo reading
paper-photo-choose-image = Prendre une photo ou choisir un fichier
paper-photo-read-from-image = Lire depuis une photo ou un fichier
paper-photo-private-note-web = L’image est lue dans ce navigateur uniquement et n’est ni envoyée ni enregistrée.
paper-photo-queue-private-web = Rien n’est enregistré avant votre confirmation. Fermer ou recharger l’onglet efface les lectures non confirmées tout en conservant le pointage.
paper-photo-file-unsupported = Ce fichier n’est pas une image prise en charge. Choisissez un JPG, PNG ou WebP, ou saisissez la feuille manuellement.
paper-photo-file-too-dark = L’image est trop sombre. Choisissez une photo plus claire, essayez la caméra ou saisissez manuellement.
paper-photo-file-blurry = L’image est floue. Choisissez une photo plus nette, essayez la caméra ou saisissez manuellement.
paper-photo-file-missing-corners = Les quatre coins de la feuille ne sont pas tous visibles. Reculez ou choisissez une photo complète, ou saisissez manuellement.
paper-photo-file-unreadable = Impossible de lire cette image. Choisissez une autre image, essayez la caméra ou saisissez manuellement.
paper-photo-nocam-web = La caméra n’est pas autorisée. Autorisez-la dans les réglages du navigateur à côté de l’adresse du site, ou prenez une photo ou choisissez un fichier.
paper-photo-nocam-none = Aucune caméra détectée. Vous pouvez prendre une photo, choisir un fichier ou saisir manuellement.
paper-photo-layout-new-web = Cette feuille est plus récente que cette version. Rechargez la page ou attendez la mise à jour ; la saisie manuelle fonctionne maintenant.
paper-photo-layout-old-web = Le modèle de cette feuille est ancien et ne peut pas être lu automatiquement. Vous pouvez saisir manuellement maintenant.
paper-photo-sheet-progress = Lecture de la feuille en cours…
paper-photo-taken-unconfirmed = La dernière ligne n’est pas cochée. Confirmez que la séance a eu lieu avant l’envoi.
paper-photo-day-sent-locked = Ce jour a déjà été envoyé et est ignoré par la lecture.
paper-photo-back-to-form = Retour au formulaire
paper-photo-zoom-row = Agrandir la ligne avec ses voisines
paper-photo-rescan-missing = Relire les lignes manquantes
paper-photo-pages-progress = Pages lues : { $done } sur { $total }
paper-photo-missing-pages = Pages non lues : { $pages }
paper-photo-reading-error = Lecture impossible pour le moment. Réessayez ou saisissez manuellement.
paper-photo-conflict-sent = Ce registre a déjà été envoyé ailleurs. Le premier envoi fait foi.
paper-photo-clear-rows = Lignes claires ({ $count })
paper-photo-change-answer = Modifier la réponse
paper-photo-save-confirm = Confirmer et enregistrer
paper-photo-apply-to-form = Remplir le formulaire pour vérification
paper-photo-skip-sheet = Retirer de la file
paper-photo-check-in-camera = Démarrer la caméra de réception
paper-photo-check-in-only-code = Réception enregistrée sans lecture car les coins n’étaient pas tous visibles.
paper-photo-choose-option = Choisissez la bonne réponse
paper-photo-handwriting-empty = Recopiez ce qui apparaît sur l’image
paper-photo-clear-empty = Vide
paper-photo-drop-reading = Annuler la lecture
paper-photo-next-missing-page = Ajouter la page { $page }
paper-photo-sheet-named = Feuille { $number } · { $title } · { $teacher }
paper-photo-network-kept = Connexion perdue. La lecture reste sur cette page jusqu’au retour du réseau ou à la fermeture de l’onglet.
paper-photo-load-failed = Impossible de charger le lecteur. Vérifiez la connexion ou saisissez manuellement.
paper-photo-other-pages = Choisir une autre image
paper-photo-try-camera = Essayer la caméra
paper-photo-send-day = Confirmer et envoyer la journée
paper-photo-review-day = Vérifier avant envoi
paper-photo-open-register = Ouvrir le registre
paper-photo-unknown-sheet = Aucune feuille trouvée pour ce code.

# 061 phase 5: exercises, end of term, availability and choices
paper-sheet-exercises = Feuille d’exercices
paper-sheet-term = Feuille de fin de trimestre
paper-sheet-availability = Feuille de disponibilités
paper-kind-recitation = Mémorisation
paper-kind-start = Départ
paper-kind-exercises = Exercices
paper-kind-term = Fin de trimestre
paper-kind-availability = Disponibilités
paper-how-exercises = Cochez le cercle pour chaque élève ayant rendu l’exercice. Écrivez les nouveaux exercices en bas.
paper-how-term = Cochez les phrases adaptées à chaque élève, ou ajoutez une note au verso.
paper-how-availability = Cochez les heures où vous pouvez enseigner chaque semaine.
paper-print-exercises = Feuilles d’exercices
paper-print-term = Feuilles de fin de trimestre
paper-print-availability = Feuille de disponibilités
paper-choices-title = Phrases de fin de trimestre
paper-choices-hint = Neuf phrases en trois groupes, jusqu’à 30 caractères chacune.
paper-choices-saved = Phrases de fin de trimestre enregistrées.
paper-choices-error = Saisissez 9 phrases, chacune de 1 à 30 caractères.
paper-term-group-well = A bien réussi
paper-term-group-improve = À améliorer
paper-term-group-home = À la maison
paper-term-preview = Ce que lira le tuteur
paper-term-feedback = Note complémentaire
paper-term-home-activity = Activité à la maison
paper-term-goal-new = Objectif nouveau
paper-term-goal-review = Objectif révision
paper-term-back-note = Note
paper-exercises-new = Nouveaux exercices
paper-exercises-title = Titre
paper-exercises-subject = Matière
paper-exercises-due = Échéance
paper-exercises-done = Rendu
paper-availability-day = Jour
paper-availability-hint = Sélectionnez les heures disponibles pour chaque jour de la semaine.
paper-error-note-long = La note dépasse 280 caractères.
paper-error-exercise = Vérifiez les informations de l’exercice.
paper-error-availability = Impossible d’enregistrer les disponibilités.

# 066: changing a lesson from the week
change-time = Déplacer à une autre heure
change-teacher = Changer l’enseignant
change-room = Changer la salle
change-cancel = L’annuler
change-now = Actuellement : { $value }
change-open-lesson = Page de la séance et présences
change-times-title = Horaires possibles
change-times-empty = Aucun horaire possible cette semaine.
change-swaps-title = Échanger avec une autre séance
change-swap-with = Échanger avec { $group }
change-other-time = Autre horaire
change-field-date = Jour
change-field-start = De
change-field-end = À
change-continue = Continuer
change-when = Quand ?
change-once = Cette fois seulement
change-once-date = Le { $date } seulement
change-weekly = Chaque semaine
change-weekly-from = À partir du { $date }
change-weekly-until = Du { $date } au { $until }
change-before = Avant
change-after = Après
change-notify-families = Prévenir les parents de { $groups } ({ $count } élèves)
change-teachers-told = Seront prévenus : { $names }
change-notice-delay = La notification part dans cinq minutes.
change-notice-now = La notification part tout de suite, la séance est proche.
change-single-title = Changements déjà faits sur des séances à venir
change-single-keep = Les garder
change-single-replace = Les remplacer
change-teacher-joins = Le groupe devient l’un de ses groupes à partir du { $date }.
change-prepared-also = Change aussi dans l’emploi du temps en préparation.
change-prepared-kept = L’emploi du temps en préparation garde sa version.
change-confirm-once = Confirmer : cette fois seulement
change-confirm-weekly = Confirmer : chaque semaine
change-done = Changement enregistré.
change-undo = Annuler le changement
change-undone = Changement annulé.
change-recent-title = Derniers changements
change-recent-empty = Aucun changement sur des séances à venir.
change-not-saved = Le changement n’a pas été enregistré. Réessayez.
change-preparing = Un emploi du temps est en préparation.
change-section-free = Disponibles
change-section-outside = Hors de leurs horaires
change-section-busy = Occupés
change-section-other = Autres employés
change-room-free = Salles libres
change-room-busy = Occupées
change-busy-until = { $who } jusqu’à { $time }
change-moved-room = Salle proposée : { $room }
change-fits = Possible
change-group-busy = Le groupe a déjà une séance
change-teacher-busy = L’enseignant est pris : { $who }
change-room-taken = La salle est prise : { $who }
change-day-off = Jour de congé
change-outside-period = Hors de la période du groupe
change-outside-hours = Hors des heures de cours
change-outside-availability = Hors des horaires de l’enseignant
change-rest-day = Jour de repos hebdomadaire
change-programme-day-off = Le programme n’a pas cours ce jour
change-pupil-overlap = Des élèves ont une autre séance
change-error-lesson-changed = La séance a changé depuis. Voici son état actuel.
change-error-place-taken = La place n’est plus libre.
change-error-lesson-started = La séance a commencé, elle ne peut plus être modifiée ici.
change-error-register-marked = Les présences de cette séance sont notées.
change-error-already-undone = Ce changement a déjà été annulé.
change-mark = Modifiée
change-error-nothing = Rien n’a changé.
change-undo-reason = Changement d’emploi du temps annulé
change-sentence-move = { $group } : déplacée de { $before } à { $after }
change-sentence-teacher = { $group }, { $when } : { $after } à la place de { $before }
change-sentence-room = { $group }, { $when } : salle { $after } à la place de { $before }
change-sentence-swap = { $group } et { $other } ont échangé leurs horaires
change-sentence-cancel = { $group }, { $when } : annulée
change-sentence-add = { $group }, { $when } : séance ajoutée
change-sentence-weekly = Chaque semaine à partir du { $date } : { $text }
change-nobody = personne
change-no-room = sans salle
change-show = Emploi du temps affiché
change-add-title = Ajouter un cours
change-add-once-hint = Une seule fois. L’emploi du temps hebdomadaire ne change pas et les familles sont prévenues.
change-add-confirm-once = Ajouter : cette fois seulement
change-add-confirm-weekly = Ajouter : chaque semaine
change-add-done = Cours ajouté.
change-card-title = L’emploi du temps de { $child } a changé
change-card-moved = { $group } : { $when } au lieu de { $slot }
change-card-new = { $group } : { $when }
change-card-cancelled = { $when } : annulée
change-card-room = Salle : { $room }
change-card-once = Cette fois seulement
change-card-weekly = Chaque semaine, à partir du { $date }
change-card-more = Autres changements : { $count }
change-card-open = Emploi du temps de { $child }
change-card-seen = J’ai compris
change-channel-urgent = Changements de cours urgents
change-lesson-of = Cours de { $group }
change-who-teaches = Qui assurera ce cours ?
change-which-room = Dans quelle salle ?
change-find-teacher = Chercher un enseignant ou une matière
change-find-room = Chercher une salle
change-find-none = Aucun résultat. Essayez un autre mot.
change-report-absence = Enseignant absent ? Signaler l’absence et trouver un remplaçant
change-move-ask = À quelle heure déplacer le cours de { $group } ? Appuyez sur le nouvel horaire.
change-type-time = Saisir l’horaire
change-move-stop = Ne pas déplacer
change-regular-link = Emplois du temps habituels
change-moved-to = Déplacé au { $when }
change-clash-week = Conflit la semaine du { $date }.
change-show-school = Toute l’école
change-show-button = Afficher

# 066: push and email of a changed lesson (FR-031).
lesson-alert-changed = La séance de « { $group } » a désormais lieu le { $date }, de { $start } à { $to }
lesson-alert-added = Nouvelle séance pour « { $group } » le { $date }, de { $start } à { $to }
lesson-alert-cancelled = La séance de « { $group } » du { $date }, de { $start } à { $to }, est annulée
lesson-alert-room = , en { $room }
lesson-alert-teacher = , avec { $teacher }
lesson-alert-was = , au lieu de { $before }
lesson-alert-weekly = Chaque semaine à partir du { $from } : { $text }
lesson-alert-undone = La modification précédente est annulée. { $text }
lesson-alert-child = { $child } : { $text }
change-taken = Occupé
# 064: Public website (manbitna.com)
vitrine-meta-title = Manbitna · Logiciel gratuit pour gérer votre école musulmane en arabe
vitrine-meta-description = Projet caritatif gratuit pour les écoles musulmanes indépendantes : appel, remplacements, mémorisation du Coran, échanges avec les parents et application iPhone et Android.
vitrine-ld-description = Plateforme gratuite en arabe de gestion scolaire et de communication avec les familles pour les écoles musulmanes indépendantes.
vitrine-brand = Manbitna
vitrine-skip = Aller au contenu principal
vitrine-theme-label = Changer le thème clair ou sombre
vitrine-lang-group = Langue
vitrine-menu = Menu
vitrine-enlarge = Agrandir
vitrine-dismiss = Fermer
vitrine-nav-day = Au quotidien
vitrine-nav-progress = Suivi du Coran
vitrine-nav-comms = Messages
vitrine-nav-mobile = Sur téléphone
vitrine-nav-start = Premiers pas
vitrine-nav-faq = Questions
vitrine-cta-demo = Essayer Manbitna
vitrine-cta-connect = Accéder à mon école
vitrine-cta-connect-short = Mon école
vitrine-cta-contact = Nous écrire pour démarrer
vitrine-hero-line1 = Votre école musulmane,
vitrine-hero-line2 = de l’appel à la
vitrine-hero-em = mémorisation du Coran.
vitrine-hero-lead = Avec Manbitna, la direction, les enseignants et les familles suivent gratuitement la journée de classe et les progrès de chaque élève.
vitrine-hero-note = Explorez une école fictive sans créer de compte.
vitrine-hero-phone-alt = Sur iPhone · La carte des 30 Juz côté parent
vitrine-day-h2 = Une journée avec Manbitna
vitrine-day-lead = Le matin, la direction vérifie les absences et les cours qui nécessitent un remplacement.
vitrine-day-tab-home = Accueil · Direction
vitrine-day-cap-home = La directrice ouvre sa journée sur ce qui attend une action : absences, demandes de sortie et notes.
vitrine-day-tab-today = Séances du jour
vitrine-day-cap-today = Séances du jour, appels en retard, élèves absents et remplacements sur un seul écran.
vitrine-day-tab-register = Appel en classe
vitrine-day-cap-register = L’enseignante pointe les élèves, lit leurs cartes ou marque le reste présent en un clic.
vitrine-day-tab-finance = Frais de scolarité
vitrine-day-cap-finance = Suivi des règlements et des reçus dans un livre séparé de la paie des enseignants.
vitrine-progress-h2 = Suivi du Coran entre l’enseignant et les parents
vitrine-progress-lead = L’enseignant note la récitation et les répétitions en classe ; les parents consultent aussitôt l’avancement de leur enfant et le conseil de révision à la maison, sans classement entre élèves.
vitrine-progress-tab-mem = Carte des 30 Juz
vitrine-progress-cap-mem = Visualisation claire des pages acquises, en cours ou à réviser sur les trente Juz.
vitrine-progress-tab-sum = Bilan du mois
vitrine-progress-cap-sum = Note de mémorisation, répétitions, absences, objectifs et activité proposée à la maison.
vitrine-progress-tab-rep = Carte des répétitions
vitrine-progress-cap-rep = Carte dédiée au suivi de la consolidation et des répétitions.
vitrine-progress-tab-rec = Feuille de l’enseignante
vitrine-progress-cap-rec = Saisie fluide élève après élève pendant la séance de récitation.
vitrine-comms-h2 = Messages avec les parents et au sein de l’école
vitrine-comms-lead = Discussions de groupe, messages privés, annonces officielles et demandes de venue au portail sont réunis au même endroit, sans jamais exposer les numéros de téléphone des familles.
vitrine-comms-tab-group = Groupes et sondages
vitrine-comms-cap-group = Groupes de classe et d’équipe avec sondages simples et modération.
vitrine-comms-tab-dm = Messages privés
vitrine-comms-cap-dm = Échange direct entre un membre de l’école et un collègue ou un parent.
vitrine-comms-tab-disc = Questions sous une annonce
vitrine-comms-cap-disc = Les questions pratiques sur une sortie reçoivent une réponse visible par tous les parents concernés.
vitrine-comms-tab-pres = Demande de venue au portail
vitrine-comms-cap-pres = Suivi en direct des réponses des parents lorsqu’un cours est annulé ou en cas d’urgence.
vitrine-mobile-h2 = Manbitna sur votre téléphone
vitrine-mobile-lead = Choisissez un rôle et passez de l’iPhone à Android pour découvrir les écrans.
vitrine-mobile-platforms-label = Type de téléphone
vitrine-platform-iphone = iPhone
vitrine-platform-android = Android
vitrine-role-director = Directrice
vitrine-role-director-ios = iPhone · Accueil direction et décisions du matin
vitrine-role-director-android = Android · Recherche rapide et action immédiate à une main
vitrine-role-guardian = Parent d’élève
vitrine-role-guardian-ios = iPhone · Choix de l’enfant, présences de la semaine et alertes
vitrine-role-guardian-android = Android · Carte de mémorisation des 30 Juz
vitrine-role-teacher = Enseignante
vitrine-role-teacher-ios = iPhone · Appel en classe à une main (même sans internet)
vitrine-role-teacher-android = Android · Feuille de récitation du groupe
vitrine-role-admin = Administration
vitrine-role-admin-ios = iPhone · Lecture des cartes d’élèves à l’entrée
vitrine-role-admin-android = Android · Annuaire des élèves et coordonnées parents
vitrine-role-finance = Finances
vitrine-role-finance-ios = iPhone · Résumé des encaissements récents
vitrine-role-finance-android = Android · Suivi des échéances et saisie d’un règlement
vitrine-start-h2 = Gardez vos habitudes de travail
vitrine-start-step1 = Importez les listes des élèves et des parents depuis Excel et vérifiez les doublons.
vitrine-start-step2 = Imprimez la feuille d’appel hebdomadaire pour les enseignants qui préfèrent le papier.
vitrine-start-step3 = Photographiez la feuille remplie. Vérifiez les données lues avant de confirmer l’appel.
vitrine-start-sheet-alt = Feuille d’appel hebdomadaire
vitrine-start-scan-alt = Lecture de la feuille avec le téléphone
vitrine-identity-h2 = Le nom et les couleurs de votre école
vitrine-identity-lead = Chaque établissement choisit sa palette, son calendrier et sa devise sur sa propre adresse. Cliquez sur les huit palettes pour voir l’écran réel s’adapter :
vitrine-palettes-label = Palettes de couleurs de l’école
vitrine-pal-sidr = Sidr
vitrine-pal-nour = Nour
vitrine-pal-zaytoun = Zaytoun
vitrine-pal-rumman = Rumman
vitrine-pal-bahr = Bahr
vitrine-pal-layl = Layl
vitrine-pal-teen = Teen
vitrine-pal-khuzama = Khuzama
vitrine-about-h2 = Pourquoi Manbitna ?
vitrine-about-story = Manbitna est un projet caritatif au service des écoles musulmanes indépendantes. Les responsables du projet en couvrent les frais. Pour inscrire votre école, écrivez à
vitrine-commit-1-h3 = Gratuit, sans formule payante
vitrine-commit-1-p = C’est un projet caritatif : aucune école ne paie d’abonnement ni de frais d’inscription.
vitrine-commit-2-h3 = Les données de chaque école restent séparées
vitrine-commit-2-p = Une école ne voit jamais les dossiers d’une autre. Si une aide technique est ouverte, le directeur en est informé et peut la fermer aussitôt.
vitrine-commit-3-h3 = Les écritures passées ne sont pas effacées
vitrine-commit-3-p = Les appels envoyés et les reçus restent intacts. En cas d’erreur, une correction datée est ajoutée avec son motif.
vitrine-commit-4-h3 = Utilisable même avec une connexion faible
vitrine-commit-4-p = Les pages sont légères sur les téléphones courants, et l’enseignant peut faire l’appel sans internet puis envoyer plus tard.
vitrine-faq-h2 = Questions courantes
vitrine-faq-lead = Quelques réponses simples avant d’essayer la démo ou de nous écrire.
vitrine-faq-1-q = Pourquoi le logiciel est-il gratuit ? Deviendra-t-il payant ?
vitrine-faq-1-a = Manbitna est un projet caritatif destiné aux écoles islamiques indépendantes, avec des coûts de fonctionnement légers pris en charge par le projet. Il n’y a pas d’abonnement, ni maintenant ni plus tard.
vitrine-faq-2-q = L’application téléphone est-elle seulement pour les parents ?
vitrine-faq-2-a = Non, elle sert aussi au directeur, à l’administration, aux enseignants, au responsable financier et aux élèves, sur iPhone et Android.
vitrine-faq-3-q = Où les enseignants et les parents se connectent-ils ?
vitrine-faq-3-a = Il n’y a pas de connexion sur manbitna.com. Chaque école reçoit sa propre adresse (comme nour.manbitna.com) et chacun entre avec un code reçu par e-mail, ou depuis l’application mobile.
vitrine-closing-h2 = Explorer l’école de démonstration
vitrine-closing-sub = L’école de démonstration ouvre exactement ces écrans avec des données fictives, pour tester chaque rôle sans créer de compte.
vitrine-footer-member-note = Vous faites déjà partie d’une école qui utilise Manbitna ?
vitrine-footer-tagline = Manbitna · منبتنا (« notre lieu pour grandir »)
vitrine-footer-demo = École de démonstration
vitrine-footer-privacy = Politique de confidentialité
vitrine-ov-all = الكل
vitrine-ov-direct = الخاصة
vitrine-ov-groups = المجموعات
vitrine-ov-discussions = النقاشات
vitrine-ov-search-name = بحث بالاسم
vitrine-ov-search-today = المجموعة أو المعلّم
vitrine-ov-from = من
vitrine-ov-to = إلى
vitrine-ov-month = الشهر
vitrine-ov-group = المجموعة
vitrine-ov-view = العرض
vitrine-ov-teacher = المعلّم
vitrine-ov-room = القاعة
vitrine-ov-status = الحالة

# 065 · Connect to your school (manbitna.com/connect)
connect-title = Accéder à votre école
connect-back-home = Retour à l’accueil
connect-intro = Saisissez votre adresse e-mail pour recevoir un code et ouvrir directement votre école.
connect-code-title = Saisie du code
connect-code-intro = Si votre adresse est enregistrée, nous lui avons envoyé un code à six chiffres. Il est valable { $count } minutes.
connect-choose-title = Choisissez votre école
connect-choose-intro = Votre compte est lié à plusieurs écoles. Choisissez celle que vous souhaitez ouvrir.
connect-handoff-title = Ouverture de votre école
connect-handoff-body = Ouverture de { $school }…
connect-handoff-go = Ouvrir l’école maintenant
connect-handoff-note = Aucun cookie n’est enregistré sur manbitna.com ; votre session reste limitée à votre école.
connect-empty-title = Aucun rôle actif
connect-expired-title = Sélection expirée
connect-expired-body = Ce choix d’école a expiré ou a déjà été utilisé. Veuillez recommencer.
connect-start-again = Recommencer
connect-tagline = Manbitna · منبتنا (« notre lieu pour grandir »)

# 067 · Unified weekly timetable and overview
wg-view-week = Semaine
wg-view-focus = Focus jour
wg-view-label = Mode d’affichage
wg-zoom-day = Zoomer sur { $day }
wg-back-to-week = Retour à la semaine
wg-cluster-count =
    { $count ->
        [one] { $count } séance
       *[other] { $count } séances
    }
wg-cluster-title =
    { $count ->
        [one] { $count } séance simultanée
       *[other] { $count } séances simultanées
    }
wg-cluster-more = +{ $count } autres
wg-cluster-zoom = Zoomer sur { $day }
subject-week-version-label = Version de l’emploi du temps
wg-recurring-summary = { $sessions } récurrentes · { $groups }
wg-legend-lesson = Séance
wg-legend-cluster = 3+ séances simultanées
wg-legend-closed = Hors horaires
wg-legend-unavail = Indisponible
wg-hint-overview = Cliquez sur une séance pour la modifier ou sur un groupe pour tout afficher et zoomer sur le jour
wg-hint-focus = Vue détaillée du { $day } · Cliquez sur un autre jour pour y passer ou sur « Semaine » pour revenir
wg-hint-readonly = Cliquez sur un jour pour afficher ses détails
wg-regular-scope-note = Toute modification ici s’applique chaque semaine à l’emploi du temps habituel.
schedule-week-prev-short = Préc.
schedule-week-next-short = Suiv.
wg-month-tag-span = { $from } / { $to } { $year }
change-past-weekly-only = Cette séance a déjà commencé ou son appel est enregistré ; la modification s'appliquera uniquement aux semaines à venir.

# 068 paper sheets page
paper-tab-sheets = Feuilles
paper-tab-teachers = Enseignants sur papier
paper-print-week-action = Imprimer la semaine
paper-enter-sheet = Saisir une feuille
paper-kind = Type
paper-print-what = À imprimer
paper-print-attendance-included = Présence — toujours imprimée
paper-print-none = Rien à imprimer. Choisissez un enseignant ou une feuille.
paper-print-too-many = Plus de { $max } pages. Imprimez en plusieurs fois.
paper-print-left-out = Aucune feuille numérotée cette semaine : { $names }
paper-teacher-groups = Groupes
paper-check-in-type = Saisir le numéro
paper-choose-teachers = Choisir les enseignants
paper-photo-image = Choisir une image
paper-print-every-week = Chaque semaine
paper-print-per-class = Par classe
paper-print-for-teacher = Pour l’enseignant
paper-print-memorisation = Feuilles de mémorisation
paper-pick-count = { $chosen } sur { $total }
paper-pick-search = Chercher par nom
