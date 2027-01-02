# Manbitna · منبتنا — English catalog, feature 001. Translation of ar.ftl (the source of truth).
#
# TODO(T087): the Arabic catalog still needs review by an Arabic-speaking school user; this file
# follows it and must be re-checked when the Arabic wording changes. Same message ids as ar.ftl.
# English plural categories: one, other. English is the default Android resource set (values/).

## Application shell

app-name = Manbitna
provider-endorsement = Powered by Manbitna
skip-to-content = Skip to content
header-school = School
header-role = Role
nav-home = Home
nav-account = My account
nav-switch-context = Switch school or role
nav-administration = School administration
nav-label = Main navigation
nav-more = More
nav-more-title = More pages
nav-inbox-short = Messages
nav-timetable-short = Timetables
nav-calendar-short = Calendar
nav-section-today = Today and planning
nav-section-community = School community
nav-section-admin = Administration
search-label = Search for a student, family or staff member
search-title = Search
search-hint = Type at least two characters of a name or a number.
search-none = No results for this search.
search-none-kind = No one.
search-guardians = Guardians
search-all = View all
language-direction-note = The page reads from right to left
form-failed-rejected = Not saved. This change was not accepted. Check the fields, then save again.
form-failed-unconfirmed = We could not confirm that this was saved. What you entered is still here. Check first, so nothing is done twice.
form-failed-check = Check what was saved
form-failed-retry = Send again

## Common actions

action-send = Send
action-save = Save
action-cancel = Cancel
action-confirm = Confirm
action-back = Back
action-continue = Continue
action-add = Add
action-open = Open
action-close = Close
action-search = Search
action-revoke = Revoke
action-resend = Resend
action-end = End
action-grant = Grant
action-upload = Upload
action-archive = Archive
action-sign-out = Sign out
action-sign-out-all = Sign out of all devices
action-return-home = Back to home
contact-office-hint = Contact the school office.
loading = Loading
saved-notice = Saved.

## Common fields and statuses

field-email = Email address
field-name-ar = Name in Arabic
field-name-latin = Name in Latin letters (optional)
field-role = Role
field-reason = Reason
field-reason-required = Reason (required)
field-date = Date
field-status = Status
field-person = Person
status-invited = Invited
status-active = Active
status-ended = Ended
status-none = None

## Roles (FR-011)

role-director = School director
role-administrator = Administrator
role-teacher = Teacher
role-student = Student
role-guardian = Guardian
role-finance-officer = Finance officer
role-operator = Platform operator
role-teacher-gendered =
    { $gender ->
        [female] Teacher (female)
       *[male] Teacher (male)
    }
role-student-gendered =
    { $gender ->
        [female] Student (female)
       *[male] Student (male)
    }
field-form-of-address = Form of address
form-of-address-f = Feminine (directrice, enseignante in French)
form-of-address-m = Masculine (directeur, enseignant in French)
role-director-gendered =
    { $gender ->
        [female] Director
       *[male] Director
    }
role-administrator-gendered =
    { $gender ->
        [female] Administrator
       *[male] Administrator
    }
role-guardian-gendered =
    { $gender ->
        [female] Guardian
       *[male] Guardian
    }
role-finance-officer-gendered =
    { $gender ->
        [female] Finance officer
       *[male] Finance officer
    }

## Sensitive permissions (FR-017)

permission-manage-roles = Manage roles and permissions
permission-tuition = Handle tuition fees
permission-salary-visibility = See salaries
permission-contact-visibility = See phone numbers
permission-cover-announcements = Post cover announcements
permission-card-scanning = Scan student cards at the entrance
permission-contact-visibility-hint = Phone numbers of guardians and staff.
permission-salary-visibility-hint = Never granted automatically to any role, not even the director.

## Sign-in (FR-008, FR-009)

sign-in-title = Sign in
sign-in-intro = Enter your email address to receive a sign-in code.
sign-in-email-label = Email address
sign-in-submit = Send code
sign-in-code-title = Enter the code
sign-in-code-intro =
    { $count ->
        [one] If your address is registered, we sent it a six-digit code. It is valid for { $count } minute.
       *[other] If your address is registered, we sent it a six-digit code. It is valid for { $count } minutes.
    }
sign-in-code-label = Code
sign-in-code-submit = Confirm code
sign-in-code-resend = Resend code
sign-in-code-requested = If this address is registered, check your inbox and use the latest code you received.
sign-in-code-resend-wait =
    { $count ->
        [one] You can resend the code in { $count } second.
       *[other] You can resend the code in { $count } seconds.
    }
sign-in-change-email = Change email address
sign-in-no-account-hint = Accounts are created by invitation from the school office.
sign-in-device-label = Device name

## Context switcher (FR-013, FR-014)

choose-title = Choose school and role
choose-intro = Choose the context you want to work in.
choose-empty = You have no active role right now. Contact the school office.
context-current = Current
context-switch = Switch

## Role homes (FR-012): section titles and empty states

home-title = Home

section-todays-groups = Today's groups
empty-todays-groups = No groups today.
section-uncovered-sessions = Uncovered sessions
empty-uncovered-sessions = No uncovered sessions.
section-missing-registers = Missing registers
empty-missing-registers = No missing registers.
section-notices = Notices
empty-notices = No notices.
section-authorised-balances = Balances you can see
empty-authorised-balances = Balances are not available in this version.

section-enrolment-queue = Enrolment requests
empty-enrolment-queue = No enrolment requests.
section-timetable = Timetable
empty-timetable = The timetable has not been set up yet.
section-cover-desk = Cover desk
empty-cover-desk = No sessions need cover.
section-office-inbox = Office inbox
empty-office-inbox = The office inbox is empty.

section-next-session = Next session
empty-next-session = No upcoming session.
section-registers-due = Registers due
empty-registers-due = No registers due.

section-todays-classes = Today's classes
empty-todays-classes = No classes today.
section-class-notices = Class notices
empty-class-notices = No class notices.
section-my-attendance = My attendance
empty-my-attendance = No attendance published yet.

section-child-chooser = Choose a child
empty-child-chooser = No children are linked to your account. Contact the school office.
section-child-attendance = Attendance
empty-child-attendance = No attendance published yet.
section-child-notices = Notices
empty-child-notices = No notices.
section-child-statement = Statement
empty-child-statement = No entries in the statement.
family-profile-title = Details
student-record-title = My record

section-due-instalments = Instalments due
empty-due-instalments = Instalments are not available in this version.
section-receipts = Receipts
empty-receipts = Receipts are not available in this version.
section-open-pay-records = Open pay records
empty-open-pay-records = Pay records are not available in this version.

## Error pages

forbidden-title = This page cannot be opened
forbidden-body = Your current role does not allow access to this page. Go back to home or switch role.
not-found-title = Page not found
not-found-body = Check the link or go back to home.
invitation-gone-title = This invitation is no longer available
invitation-gone-body = The invitation has expired, been used or been revoked. Contact the school office to get a new invitation.
rate-limited-title = Too many requests
rate-limited-body = Wait a moment, then try again.
server-error-title = The request did not go through
server-error-body = Try again in a moment. If it keeps happening, contact the school office.
request-timeout-title = The request took too long
request-timeout-read = Try again in a moment.
request-timeout-write = We could not confirm the result. Check whether the change was saved before submitting it again.
database-unavailable-title = The database is temporarily unavailable
request-reference = Request reference
staff-save-unconfirmed = We couldn’t confirm the save. Check the staff directory before trying again.

## Invitation landing (FR-006, FR-007)

invitation-title = Invitation
invitation-intro = { $school } invites you to join as { $role }.
invitation-name = Name: { $name }
invitation-accept = Accept invitation
invitation-accept-note = After accepting, you sign in with a code sent to your email address.

## Account (FR-010)

account-title = My account
account-email = Email address
account-preferences-title = Preferences
account-language = Language
language-default = School language
language-ar = العربية
language-fr = Français
language-en = English
account-appearance = Appearance
appearance-system = Match device
appearance-light = Light
appearance-dark = Dark
account-preferences-saved = Preferences saved.
account-details = My details
account-details-schools = In your schools
account-details-note = The school office corrects your name and role.
account-devices = Signed-in devices
account-sessions-title = Active sessions
account-sessions-count =
    { $count ->
        [one] { $count } active session
       *[other] { $count } active sessions
    }
account-session-device = Device
account-session-last-seen = Last used
account-session-current = This device
account-sign-out-all-confirm = You will be signed out of all your devices, including this one.
account-signed-out-all = You are signed out of all devices.

## Administration: shared

admin-title = School administration
admin-nav-settings = Settings
admin-nav-campuses = Campuses
admin-nav-people = People
admin-nav-invitations = Invitations
admin-nav-grants = Permissions
admin-nav-audit = Audit trail
admin-nav-support = Support access

## Administration: people

people-title = People
people-list-label = People list
people-search-label = Search by name
people-empty = No matching people.
people-col-name = Name
people-col-roles = Roles
people-col-status = Status
people-col-grants = Permissions
people-add = Add a person
person-form-title = New person
person-created = The person was added.
person-email-needed-hint = Add an email address so the person can create an account.
person-option-no-email = no email address
person-pick-search-label = Find the person to invite
person-pick-more = More people match. Narrow the search.
people-filter-label = Show
people-filter-staff = Staff
people-filter-guardians = Guardians
people-filter-students = Students
people-filter-all = Everyone

## Administration: invitations

invitations-title = Invitations
invitations-empty = No invitations.
invite-form-title = Invite a person
invite-submit = Send invitation
invite-role-label = Role
invite-initial-grants-label = Initial permissions
invite-sent = The invitation was sent.
invite-queued = The invitation will be sent later because the daily email limit has been reached.
invite-no-email = This person has no email address. Add one, then invite again.
invite-expires-in =
    { $count ->
        [one] The invitation expires in { $count } day
       *[other] The invitation expires in { $count } days
    }
invite-revoke = Revoke invitation
invite-revoked = The invitation was revoked.
invite-resend = Send a new invitation
invite-resent = A new invitation was sent. The previous link no longer works.
invite-status-pending = Pending
invite-status-accepted = Accepted
invite-status-expired = Expired
invite-status-revoked = Revoked

## Administration: ending a role (FR-018, FR-019)

membership-end-title = End role
membership-end-warning = The person will lose the access tied to this role. Their other roles stay as they are.
membership-end-date-label = End date
membership-end-reason-label = Reason (required)
membership-end-submit = End role
membership-ended = The role has ended.
end-sessions-action = End the person's sessions
end-sessions-confirm = The person will be signed out of all their devices for this school.
end-sessions-done = The person's sessions were ended.

## Administration: grants (FR-017)

grants-title = Sensitive permissions
grants-empty = No permissions granted.
grant-add = Grant a permission
grant-holder-label = Holder
grant-permission-label = Permission
grant-reason-label = Reason for granting (required)
grant-ends-label = End date (optional)
grant-submit = Grant permission
grant-created = The permission was granted.
grant-revoke = Revoke permission
grant-revoke-reason-label = Reason for revoking (required)
grant-revoked = The permission was revoked.

## Administration: audit trail (FR-020)

audit-title = Audit trail
audit-empty = No matching events.
audit-filter-person = Person
audit-filter-action = Action
audit-filter-from = From
audit-filter-to = To
audit-col-when = When
audit-col-who = By
audit-col-action = Action
audit-col-reason = Reason
audit-col-details = Details
audit-actor-operator = Manbitna support
audit-actor-operator-as = Manbitna support as { $name }
audit-action-support-opened = Operator access opened
audit-action-support-ended = Operator access ended
audit-action-support-request = Page opened or action by the operator
audit-actor-system = System
audit-action-person-created = Person added
audit-action-invitation-sent = Invitation sent
audit-action-invitation-revoked = Invitation revoked
audit-action-membership-ended = Role ended
audit-action-sessions-ended = Sessions ended
audit-action-grant-created = Permission granted
audit-action-grant-revoked = Permission revoked
audit-action-settings-updated = Settings changed
audit-action-support-grant-created = Support access granted
audit-action-support-grant-revoked = Support access revoked
audit-action-support-access = Support access to records

## Administration: support grants (FR-022)

support-title = Support access
support-intro = Manbitna operators open your school to fix problems. You are told each time, you see every access here, and you can end one at once.
support-purpose-label = Purpose (required)
support-operator-label = Platform operator
support-empty = Nobody from Manbitna has opened your school.
support-status-active = Active

## Administration: settings (FR-003 to FR-005)

settings-title = School settings
settings-section-identity = School identity
settings-section-calendar = Calendar and digits
settings-section-languages = Languages
settings-section-attendance = Attendance
setting-name-ar = School name in Arabic
setting-name-latin = School name in Latin letters
setting-logo = Logo
setting-logo-hint = PNG, SVG or WebP, up to 512 KB.
setting-palette = Colour palette
setting-palette-hint = Choose only from the palettes shown.
setting-contact-phone = School phone
setting-contact-email = School email
setting-contact-address = School address
setting-timezone = Time zone
setting-currency = Currency
setting-weekend-days = Weekend days
setting-digit-system = Digit style
digit-arab = Arabic-Indic digits (٠١٢٣)
digit-latn = Western digits (0123)
setting-month-names = Month names
month-names-maghreb = جانفي، فيفري، مارس (Maghreb)
month-names-mashreq = كانون الثاني، شباط، آذار (Mashreq)
month-names-egyptian = يناير، فبراير، مارس (Egypt and Gulf)
setting-calendar-display = Date display
calendar-gregorian = Gregorian
calendar-hijri = Hijri
calendar-both = Gregorian and Hijri
hijri-era-suffix = AH
setting-default-language = School language
setting-enabled-languages = Available languages
setting-attendance-mode = Attendance mode
attendance-daily = One register per day
attendance-per-session = One register per session
settings-saved = Settings saved.
settings-save = Save school settings
weekday-1 = Monday
weekday-2 = Tuesday
weekday-3 = Wednesday
weekday-4 = Thursday
weekday-5 = Friday
weekday-6 = Saturday
weekday-7 = Sunday

## Administration: campuses (FR-002)

campuses-title = Campuses
campuses-empty = No campuses added.
campus-add = Add a campus
campus-name-label = Campus name
campus-archive-confirm = Archive { $name }?
campus-archive-effect = This campus will no longer be an active choice. Its past records will be kept.
campus-added = The campus was added.
campus-archived = The campus was archived.

## 013 add actions and people
erg-invite-action = Invite a person
erg-group-add-help = Membership starts on the chosen date. Earlier rosters stay unchanged.
erg-directory-subtitle = People, their contact details and their access to the school
erg-person-relation = School relationship
erg-person-access = Access
erg-account-linked = Account linked
erg-account-invited = Awaiting acceptance
erg-account-none = No account
erg-account-needs-email = Needs an email to invite
erg-account-not-invited = No invitation sent
erg-person-added = Added person
erg-email-hidden = Email not available to you
erg-email-unset = No email added
erg-address-unset = Not set
erg-facets-label = Filter the directory
erg-filter-all = All ({ $count })
erg-filter-without-email = Without email ({ $count })
erg-filter-address-unset = Form of address not set ({ $count })
erg-filter-invited = Invited ({ $count })
erg-person-edit = Edit person details
erg-contact-email-help = Optional contact address held by this school.
erg-address-help = For wording only. The masculine form is used when not set.
erg-contact-save-help = Saving does not create an account, send an invitation or grant access. Send a separate invitation to allow sign-in.
erg-sign-in-unchanged = Only the school’s contact email changes. Sign-in still uses the account’s address.
erg-memberships-title = Roles and invitations
erg-save-contact = Save changes
erg-contact-saved = Person details saved.
erg-contact-saved-person = Details saved for { $name }.
erg-view-saved-person = View saved person
erg-directory-help = Form of address is optional and affects wording only. Adding an email does not create an account or send an invitation.
erg-stat-linked = With a linked account

## Administration: school settings, logo and campuses (feature 001 US2)

settings-section-contacts = Contact details
settings-section-branding = Appearance
setting-phone-region = Country of phone numbers
setting-phone-region-hint = Two capital letters, for example DZ or FR.
setting-currency-hint = Three capital letters, for example DZD.
setting-weekend-days-hint = Choose at most three days.
settings-weekend-none = None
settings-preview-title = How dates and times appear
settings-preview-date = Today's date
settings-preview-time = The time now in the school's zone
settings-preview-offset = Offset from UTC
settings-preview-weekend = Weekend
logo-choose = Choose an image
logo-empty = No image chosen
logo-current = Current logo
logo-none = No logo. The Manbitna icon is shown in the school's colours.
logo-alt = Logo of { $school }
logo-saved = Logo saved.
logo-removed = Logo removed.
logo-remove = Remove the logo
logo-type-error = This file is not a PNG, SVG or WebP image.
logo-size-error = The file is larger than 512 KB. Choose a smaller image.
logo-unsafe-svg = This SVG contains elements that are not allowed, such as scripts, styles or links. Export a plain SVG or use a PNG.
logo-size-label = 512 KB
logo-required = Choose an image first.
branding-preview-label = Preview
branding-preview-button = Confirm reading
branding-preview-notice = New announcement from the office
campus-archived-badge = Archived
campus-name-taken = An active campus already has this name.
audit-action-campus-created = Campus added
audit-action-campus-archived = Campus archived
validation-too-long = The text is too long.
validation-timezone-unsupported = This time zone is not available. Choose from the list.
validation-currency-invalid = Enter the currency code in three capital letters, for example DZD.
validation-weekend-days = Choose at most three days, without repeats.
validation-choice-invalid = This choice is not available. Choose from the list.
validation-phone-region-invalid = Enter the country code in two capital letters, for example DZ.
validation-contact-phone-invalid = Enter a valid phone number.
month-1 = January
month-2 = February
month-3 = March
month-4 = April
month-5 = May
month-6 = June
month-7 = July
month-8 = August
month-9 = September
month-10 = October
month-11 = November
month-12 = December

## Validation messages

validation-required = This field is required.
validation-email-invalid = Enter a valid email address.
validation-name-required = Enter the name in Arabic or in Latin letters.
validation-reason-required = Write the reason.
validation-code-format = Enter the six-digit code.
validation-palette-not-offered = This palette is not available. Choose a palette from the list.
validation-language-not-enabled = The default language must be one of the available languages.
validation-date-invalid = Enter a valid date.
validation-format-invalid = This is not in the right format. Check the value.

## Problem titles (one per `code` in contracts/openapi.yaml)

problem-code-invalid = The code is incorrect. Enter it again.
problem-code-attempts-left =
    { $count ->
        [one] { $count } attempt left.
       *[other] { $count } attempts left.
    }
problem-code-expired = The code has expired. Request a new code.
problem-code-locked = Too many attempts with this code. Request a new code.
problem-rate-limited = Too many requests. Wait a moment, then try again.
problem-invitation-unavailable = This invitation is no longer available. Contact the school office.
problem-unauthenticated = Sign in to continue.
problem-forbidden = You do not have permission to open this page.
problem-membership-ended = Your role in this school has ended. Choose another role or sign out.
problem-school-suspended = The school is temporarily suspended. Contact the school office.
problem-validation-failed = Check the highlighted fields, then try again.
problem-last-manager = This role cannot be ended because the school always needs someone who manages roles. Grant that permission to another person first.
problem-file-too-large = The file is larger than { $size }. Choose a smaller file.
problem-guardian-required = The student needs at least one guardian before being enrolled.
problem-possible-duplicate = A matching student already exists in the school. Review the matches, then confirm they are two different people.
problem-phone-in-use = This number is already registered for another guardian. Confirm you want to use it to save it.
problem-phone-invalid = The phone number is not valid. Enter it in national or international format.
problem-school-number-taken = This school ID is already used by another student. Choose another one.
problem-invalid-status-transition = The status cannot change to this one from the current status.
problem-status-date-invalid = The date of a status change cannot be in the future or before the previous change.
problem-effective-date-in-past = The effective date must be today or later.
problem-link-overlap = Another period of this link overlaps the dates entered.
problem-last-guardian = This is the student's last current guardian. Confirm to end the link.
problem-self-link-invalid = The "student themselves" relationship is only for an adult learner.
problem-import-open-exists = An import is already open. Finish or cancel it before starting another.
problem-import-too-large = The file is over the maximum number of rows for one import.
problem-import-unresolved = Some rows need a decision before the import is applied.
problem-import-invalid-state = This action is not possible at this stage of the import.

## Students and families (feature 002): shared vocabulary

student-status-applicant = Applicant
student-status-enrolled =
    { $gender ->
        [female] Enrolled
       *[male] Enrolled
    }
student-status-withdrawn =
    { $gender ->
        [female] Withdrawn
       *[male] Withdrawn
    }
student-status-graduated =
    { $gender ->
        [female] Graduated
       *[male] Graduated
    }
sex-male = Male
sex-female = Female
contact-language-ar = Arabic
contact-language-fr = French
contact-language-en = English
relationship-mother = Mother
relationship-father = Father
relationship-grandmother = Grandmother
relationship-grandfather = Grandfather
relationship-aunt = Aunt
relationship-uncle = Uncle
relationship-sibling = Brother or sister
relationship-legal-guardian = Legal guardian
relationship-other = Other relative
relationship-self =
    { $gender ->
        [female] The student herself
       *[male] The student himself
    }
guardian-of-student =
    { $gender ->
        [female] Guardian of { $name }
       *[male] Guardian of { $name }
    }
verification-document-id-card = ID card
verification-document-family-booklet = Family booklet
verified-chip-verified = Verified
verified-chip-unverified = Not verified

## Email: invitation

email-invitation-subject = Invitation to join { $school }
email-invitation-greeting = Hello { $name },
email-invitation-body = { $school } invites you to join Manbitna as { $role }. Open the link below to accept the invitation.
email-invitation-link = { $link }
email-invitation-expiry =
    { $count ->
        [one] The invitation expires in { $count } day.
       *[other] The invitation expires in { $count } days.
    }
email-invitation-ignore = If you were not expecting this invitation, ignore this message.

## Email: sign-in code

email-code-subject = Your Manbitna sign-in code
email-code-greeting = Hello,
email-code-body = Your sign-in code is { $code }
email-code-expiry =
    { $count ->
        [one] The code is valid for { $count } minute.
       *[other] The code is valid for { $count } minutes.
    }
email-code-ignore = If you did not request this code, ignore this message and do not share it with anyone.

## Sign-in, people and invitations: additions of user story 1

action-choose = Choose
home-no-access = No access has been granted yet to show data here. Contact the school office.
date-open = Open calendar
date-prev-month = Previous month
date-next-month = Next month
date-to = To date
date-choose = Choose the date
date-choose-month = Choose the month and year
date-year = Year
date-month = Month
date-clear = Clear the date
time-choose = Choose the time
time-hour = Hour
time-minute = Minute
membership-window = From { $from } to { $to }
invite-status-queued = Held until tomorrow
invite-revoke-body = The link of this invitation will stop working.
invite-starts-on = Role starts on (optional)
invite-ends-on = Role ends on (optional)
invite-ends-help = The first day the person no longer holds this role.
invite-action = Invite
invite-record-action = Invite to sign in
invite-account-column = Account
invite-state-none = No account
invite-state-no-email = No email
invite-state-sent = Invitation sent
invite-state-account = Has an account
invite-sent-to = Invitation sent to { $name }.
invite-queued-to = The invitation to { $name } will be sent later.
invite-undo = Undo
invite-title = Invite
invite-who = Person
invite-who-placeholder = Type a name
invite-change-person = Change person
invite-no-match = No one has that name.
invite-email-guardian = The email is added by someone who may see phone numbers.
invite-more = More permissions and options
invite-more-note = Exceptional: most invitations do not need them.
validation-email-taken = This address already belongs to another person of the school.
validation-role-exists = This person already holds this role or has an invitation to it.
validation-window-invalid = The end date must be after the start date.

## Students and families (feature 002, user story 1): enrolment, the record and the guardians

students-new-title = Enrol a student
students-edit-title = Edit the student's details
students-tabs-label = Sections of the student record
students-tab-overview = Overview
students-follow-up = Follow-up
students-record-data = Details
students-tile-attendance = Attendance
students-tile-timetable = Timetable
students-tile-progress = Hifz
students-tile-presence = Summon
students-tab-guardians = Guardians
students-search-before-add = Search before adding
students-search-label = Search by name or school ID
students-search-none = No match. Go on with enrolling the new student.
students-search-students = Enrolled students
students-search-people = Guardians and people of the school
students-section-student = Student details
students-section-guardians = Guardians
students-field-sex = Sex
students-field-dob = Date of birth
students-field-school-number = School ID
students-school-number-help = Leave empty to generate one.
students-field-adult = Adult learner
students-adult-help = An adult learner is their own contact and payer and needs no guardian.
students-field-status = Enrolment status
students-submit-enrol = Enrol the student
students-submit-save = Save changes
students-created = The student is enrolled.
students-detail-school-number = School ID
students-detail-name = Name
students-detail-latin = Name in Latin letters
students-detail-sex = Sex
students-detail-dob = Date of birth
students-detail-age = Age
students-detail-age-years =
    { $count ->
        [one] { $years } year
       *[other] { $years } years
    }
students-detail-since = { $status } since
guardians-first = First guardian
students-detail-status = Status
students-detail-account = Sign-in account
students-account-none = No account
students-status-since = Since { $date }
students-edit-action = Edit details
students-reason-help = Say why. A reason is required if you change anything other than the name.
students-conflict-duplicate = A student has the same or a very similar name and the same date of birth:
students-conflict-phone = This number is already registered to another guardian:
students-conflict-hint = Nothing is saved yet. Confirm, then submit again.
students-confirm-distinct = They are not the same person
students-confirm-phone = I confirm that several guardians share this number
students-warning-dob = The student's age is unusual. Check the date of birth.
students-warning-email = The guardian's email belongs to another person of the school, so it was not saved.
students-warning-phone = The guardian already has a registered number, so it was not changed.
students-validation-dob = The date of birth must be between 1930 and today.
students-validation-number = The school ID has 1 to 20 characters: digits, Latin letters, dot, dash, slash or underscore.
guardians-section-n = Guardian { $number }
guardians-section-hint = Leave the sections you do not need empty.
guardians-add-title = Add a guardian
guardians-add-action = Add a guardian
guardians-add-submit = Add
guardians-added = The guardian is added.
guardians-empty = No guardian is linked to this student.
guardians-field-relationship = Relationship
guardians-field-phone = Phone number
guardians-phone-help = In local or international format.
guardians-field-language = Language of messages
guardians-flags-label = Link options
guardians-flag-attendance = Receives attendance notices
guardians-flag-charges = Sees the charges
guardians-flag-payer = Payer
guardians-flag-yes = Yes
guardians-flag-no = No
guardians-verify = I checked the identity at the desk
guardians-verify-document = Document seen
guardians-verified-by = { $document }, by { $name }
guardians-existing-note = Registered guardian: { $name }
guardians-person-note = Person already registered in the school: { $name }
guardians-register-child = Enrol a student for this guardian
guardians-use-for-student = Add to this student
guardians-same-person = Is this the same person?
guardians-search-label = Search for a guardian or a person of the school
guardians-search-none = Nobody under this name. Enter the guardian as a new person.
guardians-priority-label = Call priority { $number }
guardians-children-count =
    { $count ->
        [one] { $count } student
       *[other] { $count } students
    }
## Students and families (feature 002): the directory, the call sheet and the family views (user story 2)

students-directory-title = Students
students-directory-search-label = Search by student or guardian name, or school ID
students-directory-search-label-contact = Search by student or guardian name, guardian phone, or school ID
students-filter-status-label = Student status
students-filter-current = Current
students-filter-archived = Archived
students-filter-all = All
students-filter-attention-label = Needs attention
students-filter-attention-any = All students
students-filter-apply = Apply
students-list-label = Students
students-row-guardian = { $relationship }: { $name }
students-via-name = Via: { $relationship } { $name }
students-via-phone = Via number of: { $relationship } { $name }
students-empty-office = No students yet. Start by enrolling the first one.
students-empty-teacher = No students in your groups yet.
students-empty-query = No results for "{ $q }".
students-empty-hint = Try part of the name without vowel marks, or the last digits of a guardian's phone.
students-empty-filter = No students with this status.
students-more = Show more
attention-no-guardian = No guardian
attention-no-phone = No number
attention-unverified-phone = Number not verified
attention-unverified-link = Relationship not verified
attention-no-payer = No payer
call-action = Call
call-action-aria = Call { $name }
call-sheet-title = Call the guardian
call-sheet-who = { $relationship } — { $name }
call-sheet-close = Close
call-no-number = No number on file
guardians-directory-title = Guardians
guardians-directory-search-label = Search by guardian name
guardians-directory-search-label-contact = Search by guardian name or phone
guardians-directory-empty = No matching guardians.
guardians-directory-list-label = Guardians
guardians-identity-verified = Identity verified
guardians-identity-unverified = Identity not verified
family-not-enrolled = Not enrolled
family-child-history-only = This student is no longer enrolled, so only their history is shown.

## Students and families (feature 002, user story 3): importing a roster from a spreadsheet

import-action = Import
import-title = Import a roster
import-intro = Choose a CSV or XLSX file with your students. The file is read on your device, and nothing is created until you confirm.
import-open-banner = An import is open: { $file }
import-open-resume = Open it
import-file-label = File
import-file-choose = Choose a file
import-file-empty = No file chosen
import-file-help = Choose an Excel workbook (XLSX) or CSV. We read only the first sheet, up to { $max } rows.
import-file-type-error = Choose a CSV or XLSX file.
import-file-size-error = The file is larger than 5 MB. Remove the empty rows and columns, or split it.
import-mapping-title = Match the columns
import-mapping-hint = The columns were matched from their headings. Check each one before you continue.
import-mapping-read = Rows read: { $n }
import-mapping-none = Not in the file
import-field-student-name-ar = Student name (Arabic)
import-field-student-name-latin = Student name (Latin letters)
import-field-student-date-of-birth = Date of birth
import-field-student-sex = Sex
import-field-student-school-number = School ID
import-field-student-enrolled-on = Enrolment date
import-field-student-adult-learner = Adult learner
import-guardian-section = Guardian { $slot }
import-field-guardian-name-ar = Name (Arabic)
import-field-guardian-name-latin = Name (Latin letters)
import-field-guardian-relationship = Relationship
import-field-guardian-phone = Phone number
import-field-guardian-email = Email
import-field-guardian-is-payer = Pays the fees
import-phone-ignored = The phone column is ignored and nothing of it is stored, because you do not hold the permission to see contact details.
import-date-format-label = How dates are written
import-date-format-auto = Detect (ambiguous dates are flagged)
import-date-format-dmy = Day / month / year
import-date-format-mdy = Month / day / year
import-date-format-ymd = Year / month / day
import-start = Upload and analyse
import-progress-upload = Rows uploaded: { $done } of { $total }
import-progress-analyse = Analysing the rows…
import-progress-apply = Rows processed: { $done } of { $total }
import-error-open = An import is already open. Finish or cancel it first.
import-error-large = The file has more rows than one import can take.
import-error-unreadable = The file could not be read. Try an Excel workbook (XLSX) or a CSV saved as UTF-8 or Windows-1256.
import-error-failed = The operation could not be completed. Try again.
import-history-title = Previous imports
import-history-empty = No import yet.
import-history-by = { $name } · { $date }
import-history-counts = Students created: { $students } · Guardians: { $guardians }
import-status-uploading = Uploading
import-status-analysed = To review
import-status-applying = Being applied
import-status-completed = Completed
import-status-cancelled = Cancelled
import-batch-title = Import: { $file }
import-uploading-note = The upload did not finish. Cancel this import and choose the file again.
import-summary = { $ready } ready · { $review } to review · { $error } with errors
import-preview-title = Preview
import-preview-hint = Nothing has been created yet. Decide the flagged rows, then confirm.
import-filter-label = Show rows
import-filter-all = All
import-filter-review = To review
import-filter-error = Errors
import-col-file = File
import-col-row = Row
import-col-student = Student
import-col-status = Status
import-col-issues = Notes
import-col-decision = Decision
import-decision-none = Choose
import-decision-default = Create
import-decision-create = Create anyway
import-decision-skip = Skip
import-decision-label = Decision for row { $row }
import-rows-more = Show more rows
import-rows-empty = No rows to show.
import-rows-label = Rows of the file
import-undecided =
    { $count ->
        [one] { $count } row still needs a decision.
       *[other] { $count } rows still need a decision.
    }
import-confirm-open = Confirm the import
import-confirm-title = Confirm the import
import-confirm-body = Students to create: { $create }. Rows skipped: { $skip }. Rows with errors are skipped. Afterwards each record is edited from its own page.
import-confirm-yes = Create the records
import-cancel-open = Cancel the import
import-cancel-title = Cancel the import
import-cancel-body = Nothing has been created. The uploaded data is erased.
import-cancel-yes = Cancel the import
import-resume = Continue
import-applying-note = The import is being applied. You can leave and continue later, from any session.
import-done-title = The import is complete
import-cancelled-note = The import was cancelled. Nothing was created and the uploaded data was erased.
import-purged-note = The uploaded data was erased when the import ended; only the outcomes are kept.
import-outcome-pending = Waiting
import-outcome-created = Created
import-outcome-skipped = Skipped
import-outcome-failed = Failed
import-row-status-pending = Not analysed
import-row-status-ready = Ready
import-row-status-needs-review = To review
import-row-status-error = Error
import-count-students = Students created
import-count-guardians = Guardians created
import-count-linked = Guardians linked
import-count-links = Links created
import-count-skipped = Rows skipped
import-count-failed = Rows failed
import-issue-name-missing = The name is missing.
import-issue-dob-invalid = The date of birth is not a valid date.
import-issue-dob-ambiguous = The date of birth could mean two dates. Choose the date format and upload again, or skip this row.
import-issue-dob-serial = The date of birth is a bare number, not a date. Format the column as dates in the spreadsheet.
import-issue-sex-invalid = The sex is missing or not recognised.
import-issue-phone-invalid = A phone number is not valid.
import-issue-relationship-invalid = A relationship is not recognised.
import-issue-enrolled-on-invalid = The enrolment date is not valid or is in the future.
import-issue-school-number-invalid = The school ID has characters that are not allowed.
import-issue-school-number-taken = This school ID is already used by another student.
import-issue-school-number-in-file = The same school ID appears in row { $row }.
import-issue-no-guardian = The student has no guardian. A minor needs one.
import-issue-dob-implausible = The age is unusual for a student.
import-issue-possible-duplicate = Possibly the same student as { $name }.
import-issue-duplicate-in-file = The same student appears in row { $row }.
import-issue-phone-shared = A guardian's number is also used by another guardian. Decide whether they are different people.
import-issue-phone-name-mismatch = The number belongs to the guardian { $name }, but the name is different.
import-issue-email-in-use = An email is already used by someone else, so the guardian is created without it.
import-proposal-student-existing = Looks like the existing student { $name }.
import-proposal-guardian-create = Guardian { $slot }: a new guardian is created.
import-proposal-guardian-link-existing = Guardian { $slot }: linked to the existing guardian { $name }.
import-proposal-guardian-link-in-file = Guardian { $slot }: the same guardian as in row { $row }.
import-proposal-guardian-create-shared = Guardian { $slot }: a new guardian is created (the number is shared).
audit-action-import-started = Import started
audit-action-import-confirmed = Import confirmed
audit-action-import-completed = Import completed
audit-action-import-cancelled = Import cancelled

## Context switching, ending roles, account and audit: additions of user stories 4 and 5

account-session-client-web = Web browser
account-session-client-android = Android app
account-session-client-ios = iPhone app
account-session-client-mcp = AI assistant (MCP)
account-mcp-title = AI assistant access tokens (MCP)
account-mcp-help = Create a director access token to connect your AI assistant to a single school. The token is shown once upon creation and can be revoked at any time.
account-mcp-school = School
account-mcp-label = Token name
account-mcp-label-placeholder = e.g. Claude Desktop
account-mcp-expiry = Validity (days)
account-mcp-create = Create access token
account-mcp-revoke = Revoke token
account-mcp-created-notice = Token created. Copy it now — it will not be shown again:
account-mcp-revoked-notice = Access token revoked.
account-mcp-expires = Expires
account-mcp-empty = No active access tokens.
validation-mcp-token-label = Enter a token name (up to 80 characters).
validation-mcp-token-expiry = Choose a validity between 1 and 365 days.
validation-language-unavailable = This language is not available in your schools. Choose one from the list.
validation-appearance-invalid = Choose an appearance from the list: follow the device, light or dark.
validation-end-date-invalid = The end date cannot be in the future or before the role began.
membership-end-not-active = This role cannot be ended because it is not active.
audit-filter-submit = Filter
audit-filter-clear = Clear filter
audit-person-any = Everyone
audit-action-any = All actions
audit-actor-unknown = Unknown
audit-action-invitation-created = Invitation created
audit-action-invitation-resent = Invitation sent again
audit-action-invitation-accepted = Invitation accepted
audit-action-sessions-revoked = Sessions ended
audit-action-person-updated = Person updated
audit-field-status = Status
audit-field-ends-on = End date
audit-field-role = Role
audit-field-revoked-sessions = Sessions ended
audit-change-set = { $name }: { $to }
audit-change-from-to = { $name }: from { $from } to { $to }

## User stories 6 and 7: sensitive permissions, support grants and the operator console

admin-nav-label = Administration sections
grants-intro = Sensitive permissions are separate, and nobody holds any automatically except what the school grants. A permission applies from the person's next request.
grant-ends-help = The first day the permission no longer applies. Leave empty if it has no end.
grant-revoke-body = The holder loses the permission on their next request, and the reason is written to the audit trail.
grant-state-active = In force
grant-state-expired = Expired
grant-state-revoked = Revoked
grant-scoped = Limited to one group
grant-detail-reason = Reason: { $reason }
grant-detail-by = Granted by { $name } on { $date }
grant-detail-by-default = Granted with the role on { $date }
grant-detail-ends = Ends on { $date }
grant-detail-revoked = Revoked on { $date }: { $reason }
grant-error-membership-ended = This person's role has ended, so they cannot be granted a permission.
grant-error-not-applicable = This permission does not apply to this person's role.
grant-error-ends-past = The end date must be in the future.
grant-error-already-granted = This person already has this permission.
grant-error-not-active = This permission has already expired or been revoked.
audit-field-permission = Permission
audit-field-route = Authority
audit-field-ends-at = End date
audit-field-operator = Platform operator
audit-field-starts-at = Start
audit-route-manage-roles = Role management
audit-route-cover-desk = Cover desk
support-audit-link = View the support access trail
ops-title = Platform console
ops-brand = Manbitna
ops-person = Operator
ops-account = Account
ops-school-about = The school
ops-health-title = School health (last 30 days)
ops-health-email-sent = Emails sent
ops-health-email-failed = Emails failed
ops-health-push-sent = Pushes sent
ops-health-push-failed = Pushes failed
ops-health-queued = Work queued
ops-health-stuck = Work stuck
ops-nav-label = Console sections
ops-nav-schools = Schools
ops-nav-usage = Usage
ops-nav-push = Push
ops-push-title = Push monitoring
ops-push-intro = Counts only: delivery status, live device reachability and click-through rates. No names, contacts or message content.
ops-push-period = Period
ops-push-days-1 = Last 24 hours
ops-push-days-7 = Last 7 days
ops-push-days-30 = Last 30 days
ops-push-school = School
ops-push-all-schools = All schools
ops-push-apply = Apply
ops-push-kpis-title = Summary
ops-push-kpi-sent = Sent
ops-push-kpi-opened = Opened (CTR)
ops-push-kpi-failed = Failed
ops-push-kpi-expired = Expired tokens
ops-push-kpi-skipped = Skipped
ops-push-kpi-stuck = Stuck in queue
ops-push-reach-title = Device reachability by role
ops-push-funnel-title = Delivery funnel by event and channel
ops-push-col-role = Role
ops-push-col-members = Active members
ops-push-col-reachable = With live device
ops-push-col-fcm = Android
ops-push-col-apns = iPhone
ops-push-col-web = Web Push
ops-push-col-event = Event
ops-push-col-category = Category
ops-push-col-channel = Channel
ops-push-col-sent = Sent
ops-push-col-opened = Opened (CTR)
ops-push-col-failed = Failed
ops-push-col-expired = Expired
ops-push-col-skipped = Skipped
ops-push-empty = No push data for this selection.
ops-schools-title = Schools
ops-schools-intro = School metadata only. To see a school's records, open an access on its page; the school is told.
ops-schools-empty = No schools.
ops-schools-search = Search for a school
ops-status-provisioning = Being set up
ops-status-active = Active
ops-status-suspended = Suspended
ops-status-closed = Closed
ops-support-none = No support access
ops-school-detail-slug = Identifier
ops-school-detail-status = Status
ops-school-detail-created = Created on
ops-school-no-grant = You cannot view this school's records. The school must give you time-limited support access for a stated purpose.
ops-back = Back to the schools
ops-usage-title = Service usage
ops-usage-intro = Daily free limits. An alert shows at 70 percent or more of any limit, which is the signal for the upgrade decision.
ops-usage-col-metric = Metric
ops-usage-col-day = Day
ops-usage-col-value = Value
ops-usage-col-limit = Free limit
ops-usage-col-percent = Share
ops-usage-col-status = Status
ops-usage-alert = Alert
ops-usage-ok = Within the limit
ops-usage-none = No figures yet
ops-usage-alert-banner = Usage of "{ $metric }" has reached { $percent } percent of its free limit.
ops-usage-percent = { $percent } percent
ops-metric-worker-requests = Worker requests
ops-metric-hyperdrive-queries = Database queries
ops-metric-emails-sent = Emails sent
ops-metric-queue-ops = Queue operations
area-tuition-title = Tuition
area-tuition-empty = Tuition balances are not available in this version.
area-pay-title = Teacher pay
area-pay-empty = Teacher pay records are not available in this version.
area-back = Back to the home page

## Staff, groups and timetable: foundation and calendar (feature 003)
action-edit = Edit
problem-slot-clash = This slot overlaps an existing booking of the group, the room or the teacher.
problem-teacher-not-assigned = This teacher is not assigned to the group. Assign them first.
problem-outside-teaching-days = This day is not a teaching day of the group's programme.
problem-stale-revision = Someone else changed this slot after you opened it. Reload the page, then try again.
problem-timetable-stale = The timetable changed after the preview. Review the preview again before publishing.
problem-capacity-exceeded = The group would go over its capacity. Write a reason to continue.
problem-group-in-use = The group cannot be archived because it has sessions from today on.
problem-session-not-editable = This session can no longer be changed because it has started, been taught or been locked.
problem-session-has-marks = This session cannot be cancelled because it has marks in the register.
problem-term-has-taught-sessions = The term cannot be shortened because taught sessions would fall outside the new dates.
problem-teacher-inactive = This teacher is not active on that date.
problem-draft-exists = A timetable draft is already open. Publish or discard it before starting another.
problem-not-a-draft = This item is no longer a draft and cannot be changed.
problem-timetable-started = This timetable has already taken effect and cannot be withdrawn.
problem-timetable-overlap = This timetable's period overlaps another published timetable of the same kind.
problem-enrolment-overlap = The student already has a membership in this group that overlaps these dates.
problem-publication-blocked = Publishing is blocked until the blocking items shown are resolved.
problem-page-body = Go back to the previous page, check the details, then try again.
session-status-scheduled = Scheduled
session-status-changed = Changed
session-status-cancelled = Cancelled
session-status-taught = Taught
sched-empty-years = No academic year has been added yet.
sched-empty-terms = This year has no terms yet.
sched-empty-exceptions = No holidays or closures.
sched-empty-programmes = No programme has been added yet.
sched-empty-rooms = No room has been added yet.
sched-empty-staff = No matching staff.
sched-empty-assignments = No teacher is assigned to this group.
sched-empty-groups = No groups found.
sched-empty-roster = No students in this group on this date.
sched-empty-history = No history yet.
sched-empty-timetables = No timetable has been created yet.
sched-empty-slots = No slots on this day.
sched-empty-sessions = No sessions in this period.
sched-empty-changes = No changes waiting to be published.
sched-reason-hint = Write a reason of at least three characters. It is kept in the audit trail.
calendar-title = Calendar and structure
calendar-tabs-label = Calendar sections
calendar-tab-years = Years and terms
calendar-tab-exceptions = Holidays and closures
calendar-tab-programmes = Programmes
calendar-tab-rooms = Rooms
calendar-range = From { $from } to { $to }
calendar-label = Label
calendar-first-day = First day
calendar-last-day = Until (last day)
calendar-year-add = Add an academic year
calendar-terms = Terms
calendar-term-add = Add a term
calendar-exceptions-help = A holiday or closure stays a draft until it is published from the drafts page.
calendar-exception-add = Add a holiday or closure
calendar-exception-draft = Save as draft
calendar-exception-kind = Kind
calendar-exception-programme = Programme
calendar-all-programmes = All programmes
calendar-kind-holiday = Holiday
calendar-kind-closure = Closure
calendar-status-draft = Draft
calendar-status-published = Published
calendar-status-withdrawn = Withdrawn
calendar-exception-discard = Discard the draft
calendar-exception-discard-title = Discard this draft?
calendar-exception-discard-body = No session is affected. The reason stays in the audit trail.
calendar-programme-add = Add a programme
calendar-programme-name = Programme name
calendar-programme-days = Teaching days
calendar-programme-days-help = Leave all unticked to use the school's usual days: every day except the weekend.
calendar-programme-default = school's usual days
calendar-programme-enabled = Programme enabled
calendar-programme-enabled-help = A disabled programme takes no new groups; its existing groups continue.
calendar-programme-disabled = Disabled
calendar-room-add = Add a room
calendar-room-name = Room name
calendar-room-campus = Campus
calendar-room-no-campus = No campus
calendar-room-archived = Archived
calendar-notice-year-added = The academic year was added.
calendar-notice-year-saved = The academic year was saved.
calendar-notice-term-added = The term was added.
calendar-notice-term-saved = The term was saved.
calendar-notice-exception-drafted = The draft was saved.
calendar-notice-exception-saved = The draft was updated.
calendar-notice-exception-discarded = The draft was discarded.
calendar-notice-programme-added = The programme was added.
calendar-notice-programme-saved = The programme was saved.
calendar-notice-room-added = The room was added.
calendar-notice-room-saved = The room was saved.
calendar-notice-room-archived = The room was archived.
calendar-error-date-invalid = Enter a valid date.
calendar-error-range-order = The last day cannot be before the first day.
calendar-error-term-overlap = This term overlaps another term of the school.
calendar-error-term-outside-year = The term must lie inside the academic year.
calendar-error-year-excludes-terms = Some terms of the year would fall outside the new dates.
calendar-error-label-taken = An item already has this label.
calendar-error-name-taken = An active item already has this name.
calendar-error-kind-invalid = Choose holiday or closure.
calendar-error-days-invalid = Choose valid days of the week.

staff-title = Staff
staff-list-label = Staff list
staff-add = Add a staff member
staff-add-title = Add a staff member
staff-search-label = Search by name
staff-filter-kind = Type
staff-filter-all-kinds = All types
staff-filter-on = Active on
staff-kind-regular = Regular
staff-kind-occasional = Occasional
staff-kind-external = External
staff-kind-label = Kind of work
staff-title-label = Job title
staff-starts-label = Start date
staff-ends-label = Until (last day)
staff-ends-help = Required for occasional and external staff.
staff-person-section = Person
staff-person-search-label = Find a person of the school
staff-person-existing = A person already in the school
staff-person-new = New person
staff-person-new-help = Choose a registered person, or leave the choice empty and enter a new person.
staff-dates-open = Since { $from }
staff-dates-range = From { $from } to { $to }
staff-ended-chip = Ended
staff-leaving-chip = Leaving soon
staff-no-account = No account
staff-roles-label = Roles in the system
staff-groups-label = Current groups
staff-no-groups = No groups
staff-other-employees = Other employees
staff-detail-kind = Type
staff-detail-title = Title
staff-detail-dates = Period of work
staff-detail-roles = Roles
staff-detail-ended-reason = Reason for the end
staff-detail-none = –
staff-tab-overview = Overview
staff-tab-groups = Groups
staff-tab-availability = Free times
staff-group-current = Current
staff-group-ended = Ended
staff-group-since = Since { $from }
staff-group-range = From { $from } to { $to }
staff-group-pupils =
    { $count ->
        [one] { $count } student
       *[other] { $count } students
    }
staff-assignments = Group assignments
staff-change = Edit details
staff-end = End work
staff-end-title = End this staff member's work?
staff-end-body = Their group assignments end the day after the last day. Later sessions keep their name and show in the list of sessions that need a teacher.
staff-end-date = Last day of work
staff-availability = Weekly availability
staff-availability-help = Leave the table empty if availability is not declared: no warning is shown then.
staff-availability-day = Day
staff-availability-from = From
staff-availability-to = To
staff-availability-none = Availability is not declared.
staff-availability-save = Save availability
staff-availability-drag = Drag over empty hours to add a time. Select a time to change it.
staff-availability-times = Times as numbers
staff-availability-copy = Copy to other days
staff-availability-delete = Delete
staff-availability-unsaved = Unsaved changes
staff-availability-discard = Discard
staff-availability-hold = Press and hold, then drag to add a time. Tap a time to change it.
staff-availability-add = Add a time
staff-availability-edit = Change the time
staff-contact = Phone number
staff-contact-none = No number is registered.
staff-contact-verified = Verified
staff-contact-unverified = Not verified
staff-contact-field = Phone number
staff-contact-help = In local or international form. The old number stays in the history.
staff-contact-reason = Reason for changing the number
staff-contact-save = Save the number
staff-planned-end-reason = Limited period set when added
staff-notice-added = The staff member was added.
staff-add-without-login = Add without login
staff-access-role = App access role
staff-access-help = Choose a role to invite this person at their email address.
staff-invite-submitted = Employee added and invitation sent.
staff-invite-held = Staff member added. The invitation will go out later because the daily email limit has been reached.
staff-invite-unconfirmed = Staff member added, but sending the invitation could not be confirmed. Check the existing invitation and resend it if needed.
staff-invite-replayed = Staff member already added. Check the existing invitation before resending it.
staff-invite-review = Review invitation
staff-notice-saved = The details were saved.
staff-notice-ended = The work has ended. Later sessions that need a teacher: { $count }.
staff-left-sessions = { $count } coming sessions still carry this teacher's name and need a teacher. The list shows { $from } to { $to }.
staff-left-sessions-show = Show the sessions
staff-no-assignments = Not assigned to any group yet.
staff-assign-group = Assign to a group
staff-notice-availability = The availability was saved.
staff-notice-contact = The phone number was saved.
staff-error-end-required = An end date is required for occasional and external staff.
staff-error-end-order = The last day must be after the start date.
staff-error-end-later = The end cannot be moved later than the date already set.
staff-error-end-before-start = The end cannot be before the start.
staff-error-start-locked = The start date of work that has begun does not change.
staff-error-overlap = This person already has another period of work that overlaps these dates.
staff-error-window-day = Choose a valid day of the week.
staff-error-window-order = The start time must be before the end time.
staff-error-window-overlap = Two windows overlap on the same day.
staff-error-time-invalid = Enter a valid time such as 08:30.
staff-me-title = My details
staff-me-help = These are your own details only: you do not see your colleagues'.

groups-title = Groups
groups-list-label = Group list
groups-add = Add a group
groups-search-label = Search by group name
groups-filter-term = Term
groups-filter-programme = Programme
groups-filter-all-terms = All terms
groups-filter-all-programmes = All programmes
groups-filter-archived = Show archived groups
groups-field-programme = Programme
groups-field-term = Term
groups-field-label = Group name
groups-field-capacity = Capacity
groups-capacity-help = Optional. It is only a warning: it can be exceeded with a written reason.
groups-choose = Choose…
groups-teachers-label = Teachers
groups-count-plain = { $count } students
groups-col-students = Students
groups-count-of = { $count } of { $capacity }
groups-full-chip = Full
groups-archived-chip = Archived
groups-fact-programme = Programme
groups-fact-term = Term
groups-fact-capacity = Capacity
groups-fact-today = Students today
groups-capacity-none = No limit
groups-notice-created = The group was added.
groups-notice-saved = The group's details were saved.
groups-notice-archived = The group was archived.
groups-notice-assigned = The teacher was assigned to the group.
groups-notice-assignment-ended = The teacher's assignment has ended.
groups-notice-added = The student was added to the group.
groups-notice-enrolment-ended = The student's membership of the group has ended.
groups-notice-transferred = The student was moved to the new group.
groups-change = Edit the group
groups-archive = Archive the group
groups-archive-title = Archive this group?
groups-archive-body = A group that has sessions from today onwards cannot be archived. Past rosters and registers stay as they are.
groups-teachers-section = Teachers
groups-assignment-open = { $name }: since { $from }
groups-assignment-range = { $name }: from { $from } to { $to }
groups-assignment-end = End the assignment
groups-end-from = First day not covered
groups-end-from-help = Today or later. Rosters before this date do not change.
groups-assign-title = Assign a teacher
groups-assign-staff = Teacher
groups-assign-from = Starts on
groups-assign-button = Assign the teacher
groups-roster-title = Student roster
groups-roster-on = Roster on
groups-roster-show = Show the roster
groups-roster-count = { $count } students on { $date }
groups-add-student-title = Add a student
groups-student-search = Search for a student
groups-student-field = Student
groups-add-from = Joins the group on
groups-capacity-warning = The group is full: { $count } of { $capacity } on that date. Write a reason if you want to continue.
groups-override-reason = Reason for exceeding the capacity
groups-add-button = Add the student
groups-history-title = Membership history
groups-membership-open = { $name }: since { $from }
groups-membership-range = { $name }: from { $from } to { $to }
groups-membership-transferred = Moved from another group
groups-membership-reason = Reason
groups-membership-override = Reason for exceeding the capacity
groups-membership-end = End the membership
groups-transfer = Transfer
groups-transfer-title = Move a student to another group
groups-transfer-from = Current group
groups-transfer-to = New group
groups-transfer-date = First day in the new group
groups-transfer-date-help = Today or later.
groups-transfer-stays = In { $group }, every roster, session and register before this date stays as it is. The student appears in the new group only from this date. Their other groups do not change.
groups-transfer-button = Move the student
groups-student-title = Groups of { $name }
groups-student-empty = This student has not been added to any group yet.
groups-teacher-title = My groups
groups-teacher-empty = No group is assigned to you today.
groups-teacher-roster-help = Student names only.
groups-error-capacity = Enter a positive whole number or leave the field empty.
groups-error-label-taken = A group with this name already exists for this programme and period.
groups-error-programme-disabled = This programme is disabled and takes no new groups.
groups-error-assignment-overlap = This teacher is already assigned to the group over a period that overlaps these dates.
groups-error-archived = The group is archived and takes no change.
groups-error-student-inactive = A withdrawn or graduated student cannot be added to a group.
groups-error-same-group = Choose a group other than the current one.
groups-error-not-in-group = The student is not in this group on that date.
groups-error-end-before-start = The end cannot be before the start.
groups-error-end-later = The end cannot be moved later than the date already set.
students-tab-groups = Groups

## The weekly timetable (feature 003, user story 4): versions, the editor, the preview and the publication
timetable-title = Weekly timetables
timetable-section-current = Current timetable
timetable-section-drafts = Draft
timetable-section-special = Special-period timetables
timetable-section-history = History
timetable-no-draft = No draft is open.
timetable-no-special = No special-period timetable.
timetable-new = New timetable
timetable-create = Create the draft
timetable-kind-regular = Regular
timetable-kind-special = Special period
timetable-status-draft = Draft
timetable-status-published = Published
timetable-status-superseded = Replaced by a newer one
timetable-status-discarded = Discarded
timetable-status-withdrawn = Withdrawn
timetable-field-kind = Type
timetable-field-label = Name
timetable-field-from = First day
timetable-field-from-help = Today or later.
timetable-field-to = Last day
timetable-field-to-help = Required for a special period. Leave empty for a regular timetable.
timetable-field-source = Start from
timetable-source-blank = An empty timetable
timetable-dates-open = since { $from }
timetable-dates-range = from { $from } to { $to }
timetable-slot-count = Slots: { $count }
timetable-notice-created = The draft was created.
timetable-notice-saved = The change was saved.
timetable-notice-discarded = The draft was discarded.
timetable-notice-slot-added = The slot was added.
timetable-notice-slot-saved = The slot was saved.
timetable-notice-slot-removed = The slot was removed from the draft.
timetable-notice-published = The timetable was published.
timetable-notice-withdrawn = The timetable was withdrawn.
timetable-change = Change the name or the dates
timetable-discard = Discard the draft
timetable-discard-title = Discard the draft?
timetable-discard-body = The draft and its slots are discarded. The published timetable is not touched.
timetable-withdraw = Withdraw the timetable
timetable-withdraw-title = Withdraw this timetable?
timetable-withdraw-body = It has not taken effect yet. The previous timetable is current again as it was, and the sessions this one created are withdrawn. Write the reason.
timetable-fact-kind = Type
timetable-fact-dates = Period
timetable-fact-slots = Number of slots
timetable-days-title = Days of the week
timetable-grid-label = Week grid
timetable-slot-add = Add a slot
timetable-slot-change = Change the slot
timetable-slot-remove = Remove
timetable-choose = Choose…
timetable-none = None
timetable-field-group = Group
timetable-field-day = Day
timetable-field-start = From
timetable-field-end = To
timetable-field-teacher = Teacher
timetable-field-room = Room
timetable-assign-continue = Assign this teacher and continue
timetable-blocking-title = Items that block publishing
timetable-blocking-help = Resolve these items before publishing the timetable.
timetable-warnings-title = Warnings
timetable-warnings-help = These warnings block neither saving nor publishing. Review them before publishing.
timetable-warning-teacher_outside_availability = Slots outside the teacher's availability: { $count }
timetable-warning-student_overlap = Students in two groups that meet at the same time: { $count }
timetable-warning-no_teacher = Slots with no teacher: { $count }
timetable-warning-no_room = Slots with no room: { $count }
timetable-warning-teacher_ends_during = Slots of a teacher whose employment ends during the period: { $count }
timetable-warning-group_term_ends = Slots for a group that ends during the period: { $count }
timetable-warning-outside_teaching_days = Slots on a day that is no longer a teaching day: { $count }
timetable-mark-teacher_outside_availability = Outside availability
timetable-mark-student_overlap = Shared students
timetable-mark-no_teacher = No teacher
timetable-mark-no_room = No room
timetable-mark-teacher_ends_during = Employment ends
timetable-mark-group_term_ends = Group ends
timetable-mark-outside_teaching_days = Not a teaching day
timetable-clash-group = Group { $name } already meets { $day } { $time }.
timetable-clash-room = Room { $name } is already booked { $day } { $time } for group { $group }.
timetable-clash-teacher = Teacher { $name } is already assigned { $day } { $time } to group { $group }.
timetable-blocking-teacher_not_assigned = { $teacher } is not assigned to group { $group } ({ $day } { $time }).
timetable-blocking-teacher_inactive = { $teacher } is not employed on the timetable's first day ({ $group }, { $day } { $time }).
timetable-blocking-slot_clash = Double booking of group { $group } ({ $day } { $time }).
timetable-error-time-invalid = Write the time as hours:minutes, for example 08:30.
timetable-error-time-order = The end time must be after the start time.
timetable-error-time-step = Choose a time in steps of five minutes.
timetable-error-regular-open = A regular timetable has no end date: publishing a newer one ends it.
timetable-error-group-term = The group is inactive throughout this timetable period.
timetable-error-not-published = Only a published timetable can be withdrawn.
timetable-error-confirm-one-offs = This publication will drop { $count } one-off session change(s). Confirm to continue.
timetable-preview-title = Publication preview
timetable-preview-publish = Preview and publish
timetable-publish = Publish the timetable
timetable-preview-affected = Who is affected
timetable-preview-replaces = Replaces
timetable-preview-replaces-none = Nothing: a new timetable starts
timetable-preview-students = Students
timetable-preview-guardians = Guardians
timetable-preview-teachers = Teachers
timetable-preview-groups = Groups
timetable-preview-changes = Slot changes
timetable-preview-no-changes = No slot differs from the current timetable.
timetable-preview-before = Before
timetable-preview-after = After
timetable-change-added = Added
timetable-change-removed = Removed
timetable-change-changed = Changed
timetable-preview-people = Teachers and groups
timetable-preview-sessions = Sessions
timetable-preview-create = Sessions created
timetable-preview-update = Sessions updated
timetable-preview-withdraw = Sessions withdrawn
timetable-preview-cancel = Sessions cancelled for a holiday
timetable-preview-one-offs = One-off changes kept: { $kept }. Changes that fall because their slot no longer exists: { $orphaned }.
timetable-preview-confirm-one-offs = I confirm that one-off changes whose slot no longer exists are dropped
publication-title = Publication history
publication-empty = No timetable has been published yet.
publication-changes = Session changes
publication-by = Published by { $name } on { $when }
publication-progress-pending = Generating the sessions…
publication-progress-until = Generating the sessions… done up to { $date }
publication-progress-done = Session generation is finished.
## 002 US4 and US5: links over time, the guardian record, status, history, duplicates

links-change-action = Change
links-end-action = End
links-change-title = Change the link of { $name }
links-end-title = End the link of { $name }
links-change-page-title = Change a guardian’s link to the student { $name }
links-end-page-title = End a guardian’s link to the student { $name }
links-change-confirm = Save the change
links-end-confirm = End the link
links-field-relationship = Relationship
links-field-effective-on = Takes effect on
links-effective-help = Today or later. The past does not change.
links-field-ends-on = First day the link no longer applies
links-ends-help = Today or later. The guardian loses access to the student from this day.
links-last-guardian-warning = This is the last current guardian of an enrolled student. After the link ends the student appears in the “No guardian” list.
links-last-guardian-confirm = I confirm: the link ends and the student is left without a guardian
links-last-guardian-banner = This is the student’s last current guardian. Confirm to end the link.
links-order-mismatch = List every current guardian exactly once.
links-priority-today = A new place in the contact order applies from today only.
links-order-stale = The contact order has changed. Return to the current list and review it before saving.
links-order-edit = Edit contact order
links-move-up = Move up in the contact order
links-move-down = Move down in the contact order
links-changed = The link was changed.
links-changed-scheduled = The change is scheduled. Its effective date shows under the guardian.
links-ended = The link has ended.
links-reordered = The contact order is saved.
links-effect-from = From { $date }: { $effect }
links-effect-ends = The link ends on { $date }
links-effect-relationship = Relationship: { $who }
links-effect-payer-on =
    { $gender ->
        [female] { $who } is the payer
       *[male] { $who } is the payer
    }
links-effect-payer-off =
    { $gender ->
        [female] { $who } is not the payer
       *[male] { $who } is not the payer
    }
links-effect-attendance-on =
    { $gender ->
        [female] { $who } receives attendance notices
       *[male] { $who } receives attendance notices
    }
links-effect-attendance-off =
    { $gender ->
        [female] { $who } no longer receives attendance notices
       *[male] { $who } no longer receives attendance notices
    }
links-effect-charges-on =
    { $gender ->
        [female] { $who } sees the charges
       *[male] { $who } sees the charges
    }
links-effect-charges-off =
    { $gender ->
        [female] { $who } does not see the charges
       *[male] { $who } does not see the charges
    }
links-effect-priority =
    { $gender ->
        [female] Contact order of { $who }: { $priority }
       *[male] Contact order of { $who }: { $priority }
    }

problem-link-ended = This link has ended or has no open period.
problem-nothing-to-change = Nothing changes: the values sent are the ones already in force.
problem-email-in-use = This email address belongs to another person of the school.
problem-duplicate-reviewed = This pair of students has already been reviewed.

guardians-section-details = Details
guardians-section-comms = Communication
guardians-section-children = Children
guardians-section-number = Phone number
guardians-section-verify = Desk verification
guardians-section-correct = Correct the details
guardians-detail-language = Contact language
guardians-detail-email = Email
guardians-detail-none = Not recorded
guardians-field-email = Email
guardians-invitation-link = Invitation and account
guardians-no-children = No linked children
guardians-saved = The details are saved.
guardians-number-change = Change the number
guardians-number-change-confirm = Save the new number
guardians-number-changed = The number is changed. The new number is unverified until the desk checks it.
guardians-number-unchanged = This is already the registered number: nothing was written.
guardians-number-unverified-help = The old number stays in the history; the new one starts unverified.
guardians-number-history = Past and current numbers
guardians-number-open = { $number } since { $from }
guardians-number-range = { $number } from { $from } to { $to }
guardians-number-empty = { $number }: corrected the same day ({ $from })
guardians-number-conflict = This number is already registered to another guardian. Each keeps their own links and access.
guardians-number-confirm-shared = I confirm that this number is shared between two families
guardians-shared-notice = Another guardian shares this number:
guardians-verify-open = Record a desk verification
guardians-verify-covers = This check covers:
guardians-verify-identity = The guardian’s identity
guardians-verify-link = The relationship and payer role
guardians-verify-number = The current phone number
guardians-verify-confirm = Record the verification
guardians-verified = Verification recorded: who, when and which kind of document. The document number is never stored.
guardians-correct-open = Change the name, language and email

status-activate = Activate enrolment
status-decline = Decline the application
status-withdraw = Record the withdrawal
status-graduate = Record graduation
status-reenrol = Re-enrol
status-activate-title =
    { $gender ->
        [female] Activate the enrolment of { $name }
       *[male] Activate the enrolment of { $name }
    }
status-decline-title =
    { $gender ->
        [female] Decline the application of { $name }
       *[male] Decline the application of { $name }
    }
status-withdraw-title =
    { $gender ->
        [female] Withdrawal of { $name }
       *[male] Withdrawal of { $name }
    }
status-graduate-title =
    { $gender ->
        [female] Graduation of { $name }
       *[male] Graduation of { $name }
    }
status-reenrol-title =
    { $gender ->
        [female] Re-enrol { $name }
       *[male] Re-enrol { $name }
    }
status-activate-body =
    { $gender ->
        [female] A current guardian is needed, unless the student is an adult.
       *[male] A current guardian is needed, unless the student is an adult.
    }
status-decline-body =
    { $gender ->
        [female] The student is archived and the record is kept.
       *[male] The student is archived and the record is kept.
    }
status-withdraw-body =
    { $gender ->
        [female] Open group memberships end and the student leaves the current rosters. Past registers, notices and receipts stay as they are.
       *[male] Open group memberships end and the student leaves the current rosters. Past registers, notices and receipts stay as they are.
    }
status-graduate-body =
    { $gender ->
        [female] Open group memberships end; the student is archived and the record stays.
       *[male] Open group memberships end; the student is archived and the record stays.
    }
status-reenrol-body =
    { $gender ->
        [female] The same record, school ID and guardians are used. A current guardian is needed, unless the student is an adult.
       *[male] The same record, school ID and guardians are used. A current guardian is needed, unless the student is an adult.
    }
status-activate-confirm = Activate enrolment
status-decline-confirm = Decline the application
status-withdraw-confirm = Confirm the withdrawal
status-graduate-confirm = Confirm graduation
status-reenrol-confirm = Confirm re-enrolment
status-field-effective-on = Effective date
status-effective-help = Today or earlier, and not before the previous status change.
status-changed = The status is changed.
students-reenrol-action =
    { $gender ->
        [female] Re-enrol the student
       *[male] Re-enrol the student
    }
students-tab-history = History
students-adult-chip = Adult learner

history-empty = No events yet.
history-more = More
history-reason = Reason
history-periods-title = Enrolment periods
history-period-open = Enrolled since { $from }
history-period-ended = Enrolment period from { $from } to { $to } ({ $status })
history-student-created =
    { $gender ->
        [female] Student recorded with the status { $status }
       *[male] Student recorded with the status { $status }
    }
history-status-changed =
    { $gender ->
        [female] Student status changed from { $from } to { $to }
       *[male] Student status changed from { $from } to { $to }
    }
history-link-created = { $name } added as a guardian ({ $relationship })
history-link-changed = New period of the link of { $name } ({ $relationship }) { $flags }
history-link-reordered = Contact order of { $name }: { $priority }
history-link-ended = Link of { $name } ended ({ $relationship })
history-number-added = Phone number added for { $name }, ending in { $number }
history-number-changed = Phone number of { $name } changed to one ending in { $number }
history-verified = The desk verified { $covers } of { $name } on a document: { $document }
history-covers-identity = the identity
history-covers-relationship = the relationship and payer role
history-covers-number = the number
history-group-joined =
    { $gender ->
        [female] Joined the group { $group }
       *[male] Joined the group { $group }
    }
history-group-left =
    { $gender ->
        [female] Left the group { $group }
       *[male] Left the group { $group }
    }
reason-enrolment = Enrolment
reason-import = Import
reason-added = Guardian added
reason-reorder = Contact order changed
reason-duplicate = Duplicate
reason-adult-learner = Adult learner
reason-confirmed-distinct-at-enrolment = Confirmed at enrolment: two different people

duplicates-title = Possible duplicates
duplicates-intro = Pairs of students with the same date of birth and identical or similar names that nobody has reviewed. The review is advisory: there is no merge and no earlier record is changed.
duplicates-empty = No pairs are waiting for review.
duplicates-basis-same = Same name and same date of birth
duplicates-basis-similar = Similar names and same date of birth
duplicates-distinct = They are not the same person
duplicates-archive-first = The first record is a duplicate
duplicates-archive-second = The second record is a duplicate
duplicates-resolved = The review is recorded.

students-groups-full = Full group history

## One-off changes, holidays and personal timetables (feature 003, US5 and US6)
changes-title = Drafts to publish
changes-drafts-link = Drafts to publish
changes-drafts-count-label = drafts waiting
changes-drafts-waiting = { $count } drafts wait to be published.
changes-new-session = Add an extra session
changes-new-title = Add an extra session
changes-change-session = Change
changes-change-title = Change a session
changes-form-title = What changes?
changes-choose-group = Choose a group
changes-no-teacher = No teacher
changes-no-room = No room
changes-discard = Discard
changes-draft-action = Save the draft
changes-error-empty = Choose at least one draft to publish.
changes-error-nothing = Nothing changed in this session.
changes-help-fields = Change the room, the time or the teacher. Everything you change is applied together.
changes-notify-families = Notify the guardians
changes-notify-help = The teachers concerned are always told. The notice gives the group, day, time and room, never the reason.
change-notice-holiday-title = Holiday: { $label }
change-notice-holiday-day = No sessions on { $from }: “{ $label }”.
change-notice-holiday-days = No sessions from { $from } to { $to }: “{ $label }”.
choice-room-archived = { $name } (archived)
choice-teacher-left = { $name } (left)
changes-error-outside-term = The date is outside the group's active period.
changes-exception-withdraw = Withdraw
changes-exception-withdraw-title = Withdraw this holiday or closure?
changes-exception-withdraw-body = The sessions it cancelled return, unless they have already started. The reason is kept in the audit trail.
changes-exceptions-edit = Edit the drafts in the calendar
changes-field-kind = What do you want to do?
changes-field-room = Room
changes-field-teacher = Teacher
changes-field-group = Group
changes-field-date = Date
changes-field-start = Start time
changes-field-end = End time
changes-help-room = Used when you change the room. Choose "No room" to clear it.
changes-help-teacher = Used when you change the teacher. Choose "No teacher" to leave the session without one.
changes-help-time = Used when you change the time, in 5-minute steps.
changes-kind-room = Change the room
changes-kind-time = Change the time
changes-kind-teacher = Change the teacher
changes-kind-cancel = Cancel the session
changes-kind-restore = Restore the session
changes-kind-add = Extra session
changes-notice-drafted = The change was saved as a draft. Nothing is published until you publish it.
changes-notice-discarded = The draft was discarded.
changes-notice-published = The changes were published.
changes-preview-action = Preview and publish
changes-preview-title = Preview of the publication
changes-preview-items = What will be published
changes-preview-period = Period
changes-preview-updated = Sessions changed or restored
changes-preview-cancelled = Sessions cancelled
changes-preview-created = Sessions added
changes-publish-action = Publish now
changes-reason-line = Reason: { $reason }
changes-section-sessions = Session changes
changes-section-exceptions = Holidays and closures
changes-summary-room = Room: { $room }
changes-summary-room-none = No room
changes-summary-time = New time: { $time }
changes-summary-teacher = Teacher: { $name }
changes-summary-teacher-none = No teacher
changes-summary-cancel = Cancel the session
changes-summary-restore = Restore the session
changes-summary-add = Extra session at { $time }, room: { $room }, teacher: { $name }
sessions-title = Sessions
sessions-week-view = Weekly session calendar
sessions-list-view = Session list
sessions-filter = Filters
sessions-filter-apply = Show sessions
sessions-field-from = From
sessions-field-to-help = Last day shown, at most 31 days.
sessions-field-group = Group
sessions-field-teacher = Teacher
sessions-field-room = Room
sessions-field-status = Status
sessions-all-groups = All groups
sessions-all-teachers = All teachers
sessions-all-rooms = All rooms
sessions-all-statuses = All statuses
today-title = Today’s sessions
today-groups = Groups meeting today
today-groups-count = { $count } groups meet today.
today-needs-teacher = Needs a teacher
today-needs-count = { $count } sessions need a teacher.
today-needs-none = Every session today has a teacher.
today-counts = { $scheduled } scheduled, { $changed } changed, { $cancelled } cancelled
today-empty = No group meets today.
today-all-sessions = All the sessions of the day
schedule-chip-changed = Changed
schedule-chip-cancelled = Cancelled
schedule-chip-extra = Extra
schedule-mark-room = { $room } instead of { $usual }
schedule-mark-room-new = { $room } (no usual room)
schedule-mark-room-removed = No room instead of { $usual }
schedule-mark-moved = Moved from { $date }
schedule-mark-time = { $time } instead of { $usual }
schedule-mark-teacher = Teacher { $name } instead of { $usual }
schedule-mark-teacher-new = Teacher { $name }
schedule-mark-teacher-removed = No teacher instead of { $usual }
schedule-cancel-note = Reason: { $note }
schedule-cancel-absence = The teacher is absent
schedule-banner-holiday = Holiday: { $label }
schedule-banner-closure = Closure: { $label }
schedule-needs-unassigned = No teacher
schedule-needs-teacher-ended = The teacher has left
schedule-no-room = No room
schedule-no-teacher = No teacher
schedule-next-on = Next session: { $date }
schedule-week-link = Weekly timetable
schedule-week-nav = Weeks
schedule-week-prev = Previous week
schedule-week-next = Next week
schedule-week-label = Week of { $from } to { $to }
schedule-week-back = Back to this week
schedule-teacher-title = My timetable
schedule-teacher-empty = You have no session this week.
schedule-family-title = Class timetable
schedule-family-empty = No sessions this week.
schedule-family-no-child = No child is linked to your account today.
schedule-error-window = The period must be between one and 31 days.
## 019 timetables where you look for them
subject-timetable-action = Timetable
nav-children-timetable = Children's timetables
subject-week-title-group = { $name } timetable
subject-week-title-teacher = Teacher { $name } timetable
subject-week-title-student = { $name } timetable
subject-week-title-room = { $name } timetable
subject-week-inactive = This is no longer active. The timetable shows the weeks when it was.
subject-week-empty = No sessions this week.
subject-week-add-help = The lesson is added to the timetable draft and shows here once it is published.
subject-week-versions = Timetable version
subject-week-in-force = Timetable in force
subject-week-draft = Draft
subject-week-draft-label = { $name } (starts { $start })
subject-week-overlap = Overlap
subject-week-other = Other timetables
subject-week-in-force-now = In use now
subject-week-draft-starts = Draft · starts { $start }
subject-week-draft-warning = Unpublished draft · starts { $start }
subject-week-child = Child
## 013 week tables and timetables page

wg-current-week = Current week
wg-choose-day = Choose a day
wg-time-axis = Time
wg-today = Today
wg-rest-day = Weekly rest day
wg-day-empty = No sessions
wg-partial-closure = { $name } ({ $programme } programme)
wg-cancelled = Cancelled
wg-room-changed = Room changed
wg-time-changed = Time changed
wg-cover = Cover
wg-substitute = Teacher changed
wg-session-details = Session details
wg-overflow =
    { $count ->
        [one] One session, show details
       *[other] { $count } sessions, show details
    }
tt-in-force = Timetable in force now
tt-no-current = No timetable is in force now.
tt-preparing = In preparation
tt-no-draft = No draft in preparation.
tt-periods = Special periods and upcoming dates
tt-no-periods = No special periods or upcoming timetables.
tt-past = Past timetables
tt-history-log = Publication log
tt-prepare = Prepare a new timetable
tt-changed-none = Nothing changed yet
tt-changed = Changes: { $count }
tt-hours = Lesson hours
tt-hours-help = Change the times here and every lesson follows, on every day.
tt-taken-by = The time is taken: { $who }
tt-hours-overlap = These two hours overlap: { $first } and { $second }.
tt-full = View the full timetable
tt-preview = Preview before publishing
tt-source-current = Copy of the timetable in force: { $name }
tt-source-copy = Copy of: { $name }
tt-source-unknown = Copy of a previous timetable
tt-source-blank = Blank timetable
tt-no-source = No timetable is in force. Start with a blank draft.
tt-regular-draft = A regular draft already exists. Continue it or prepare a special period.
tt-continue-draft = Continue the draft
tt-scheduled = Scheduled
tt-stats = { $sessions } · { $groups }
tt-weekly-count =
    { $count ->
        [one] One weekly session
       *[other] { $count } weekly sessions
    }
tt-group-count =
    { $count ->
        [one] One group
       *[other] { $count } groups
    }
tt-since = In force since { $date }
tt-reference-week = Preview of this week’s days, not dated sessions.

## Demo school (feature 010): the entrance, the demo bar and the demo's refusals

demo-title = Demo school
demo-entrance-title = Try the Manbitna school
demo-entrance-intro = This is a fictional demo school. Pick a role and work in it as if you belonged there: every visitor has their own copy, which nobody else sees.
demo-entrance-warning = Do not type real personal data. Everything here is invented, and your copy is erased after 7 days without use.
demo-entrance-pick = Pick a role
demo-entrance-continue = You have a copy of the school. Pick a role to continue where you left off.
demo-entrance-ended = Your copy of the demo school has ended. Pick a role to start a new one.
demo-entrance-busy = The demo school is very busy right now. Try again in a moment.
demo-entrance-limited = You started a lot of copies within an hour. Try again in a moment.
demo-entrance-unknown = That role is not available. Pick a role from the list.
demo-entrance-language = Language
demo-entrance-roles = Roles
demo-persona-director = The director
demo-persona-administrator = The administrator
demo-persona-finance_officer = The finance officer
demo-persona-teacher = The teacher
demo-persona-guardian = The guardian
demo-persona-student = The student
demo-persona-adult_learner = The adult learner
demo-persona-director-line = Runs the school: calendar, staff, groups, the timetable and everyone's access.
demo-persona-administrator-line = Enrols students, imports rosters, organises groups and follows the families.
demo-persona-finance_officer-line = Can look up students in the limited directory available to finance staff.
demo-persona-teacher-line = Sees only her three groups, her timetable and her students.
demo-persona-guardian-line = Sees her two children: their timetable and records, and nobody else's.
demo-persona-student-line = Sees only his own timetable, groups and record.
demo-persona-adult_learner-line = An adult learner who is their own guardian: sees their timetable and record.
demo-bar-label = Demo school
demo-bar-warning = Do not type real data
demo-bar-role = Change role
demo-bar-role-go = Go
demo-bar-menu = Demo school menu
demo-bar-start-over = Start over
demo-start-over-title = Start over?
demo-start-over-body = Your current copy is erased with all its changes, and a new copy of the school is made with the same role.
demo-start-over-confirm = Start over
demo-invitation-notice = Accepting invitations is not available in the demo school. Pick a role from the home page to try it.
demo-invitation-home = Back to the demo school

## Demo school: the demo mailbox, things to try and the sample imports (feature 010 US4 to US6)
demo-bar-mailbox = Demo mailbox
demo-mailbox-title = Demo mailbox
demo-mailbox-intro = Messages the school would have sent appear here, newest first. Nothing is ever sent from the demo school.
demo-mailbox-empty = No messages yet.
demo-mailbox-empty-detail = Invite a person to a role, and their invitation will appear here.
demo-mailbox-message = Message
demo-mailbox-to = To
demo-mailbox-kind = Kind
demo-mailbox-time = Time
demo-mailbox-time-unavailable = Time unavailable
demo-mailbox-kind-invitation = Invitation
demo-mailbox-kind-sign-in-code = Sign-in code
demo-try-title = Things to try
demo-try-intro = Pick a role above, then open "Things to try" in the demo bar to go straight to these pages.
demo-try-bar = Things to try
demo-try-today = See today's sessions and what needs attention
demo-try-enrol = Enrol a student with two guardians
demo-try-import = Import a roster from a sample file
demo-try-duplicates = Review possible duplicate students
demo-try-groups = Open a group and move a student to another group
demo-try-timetable = Open the weekly timetable
demo-try-invite = Invite a teacher, then read the invitation in the demo mailbox
demo-try-audit = Read the audit trail of what was done
demo-try-tuition = Open the tuition area
demo-try-students = Browse the students directory
demo-try-my-week = See my week
demo-try-my-groups = Open my groups
demo-try-my-record = Open my staff record
demo-try-home-children = See my children
demo-try-profile = Open my profile
demo-import-title = Sample rosters
demo-import-intro = The demo school imports only its sample rosters: pick one to import it into your copy. Files of your own are refused, so no real data comes in.
demo-import-sample-csv = Import the sample roster (CSV)
demo-import-sample-xlsx = Import the sample roster (spreadsheet)
demo-import-sample-semicolon = The sample roster (CSV with semicolons)
demo-import-sample-windows = The sample roster (CSV in Windows-1256)
demo-import-only-samples = The demo school imports only its sample rosters. Pick one of the sample files.
ops-demo-title = The demo school
ops-demo-live = Live copies: { $count }
ops-demo-col-created = Copies created
ops-demo-col-erased = Copies erased
ops-demo-col-busy = Refused: demo full
ops-demo-col-limited = Refused: address limit
ops-demo-none = No copy has been made yet.
## Teacher absence, cover and student attendance: shared strings (feature 004)
problem-scan-id-reused = This scan was already sent with different content.
problem-batch-id-reused = This batch was already sent with different content. Try again with a new batch.
problem-session-cancelled = This session is cancelled: no attendance is recorded for it.
problem-session-in-future = This session has not started yet: its attendance cannot be recorded.
problem-no-register-for-session = There is no register for this session. The daily register belongs to the group's first session of the day.
problem-register-submitted = This register was already submitted and cannot be edited. Record a correction and give the reason.
problem-register-not-submitted = The register is not submitted yet: only a submitted register is corrected.
problem-roster-incomplete = Some pupils on the roster have no mark. Complete the marks, then submit the register.
problem-correction-window-closed = The correction window for this register has closed. Ask the office to correct it.
problem-cover-access-ended = Your cover of this session has ended and you can no longer open its roster.
problem-mark-changed = This pupil's mark changed after you saw it. Check the current mark, then try again.
register-excuse-refused = You cannot change “{ $absent }” to “{ $excused }”. Ask the administration to do it.
problem-absence-overlaps = Another absence of this teacher overlaps the dates entered.
problem-absence-status-invalid = The absence's current state does not allow this action.
problem-late-reason-required = The absence is entered after it began. Say why it is entered late.
problem-reason-required = Give a reason to continue.
problem-cover-conflict = Someone else decided on this session before you. Check the current decision, then try again.
problem-substitute-unavailable = This teacher cannot be assigned to the session: they are absent, not active on that date, or they are the absent teacher.
problem-override-reason-required = This teacher is busy or outside their declared availability. Give a reason to assign them.
problem-guardian-link-ended = This guardian no longer has a current link to the pupil, so they cannot be called.
problem-outcome-already-recorded = The outcome of this call is already recorded. Record a new call if what was recorded is wrong.
mark-present = Present
mark-absent = Absent
mark-late = Late
mark-excused = Excused
mark-excused-short = Excused
mark-unmarked = Not marked
register-status-untouched = Not started
register-not-started = Marking has not started
register-status-in-progress = In progress
register-status-submitted = Submitted
sync-saved-local = Saved on this phone, not yet received by the school
sync-sending = Sending…
sync-sent = Received by the school at { $time }
sync-failed = Sending failed. The marks stay saved on this phone.
sync-submitted-local = Register submitted from this phone, not yet received by the school
sync-retry = Try again
offline-issue-title = Can't reach the school
offline-issue-offline = This phone is not connected to the internet. Check the connection, then try again.
offline-issue-timeout = The school did not answer in time. Try again in a moment.
offline-issue-server = The school's service is not available right now. Try again in a moment.
offline-issue-unrecognized = An unexpected answer came back. If the Wi-Fi asks you to sign in, open it first, then try again.
offline-banner = No connection to the school: this screen shows what is saved on this phone, and new marks stay on it until they arrive.
offline-signout-title = Marks have not reached the school
offline-signout-all-unconfirmed = The school hasn’t confirmed that all devices are signed out. Try again when connected, or sign out of this phone only.
offline-signout-unknown = This phone cannot check whether all marks reached the school. Signing out will delete any marks saved only here. Cancel to keep them and check the register first.
offline-signout-body =
    { $count ->
        [one] One mark is saved only on this phone and has not reached the school. Signing out deletes it from this phone.
       *[other] { $n } marks are saved only on this phone and have not reached the school. Signing out deletes them from this phone.
    }
offline-signout-confirm = Delete them and sign out
offline-ended-role-body = Marks for { $group } on { $date } did not reach the school before this role ended. Give them to the school office, then delete them from this phone.
offline-ended-role-discard = Delete from this phone
attendance-labels-error-key = Only the wording of the four marks can be changed: present, absent, late and excused.
attendance-labels-error-length = The wording is longer than allowed (24 characters).
attendance-settings-error-window = The correction window is from { $min } to { $max } teaching days.
attendance-settings-error-grace = The grace after a session ends is from { $min } to { $max } minutes.
attendance-settings-error-cutoff = Enter a time, for example 10:00.
attendance-settings-check-in-title = Student card attendance
attendance-settings-self-check-in = Teachers and office staff scan student cards
attendance-settings-arrival-notifications = Notify guardians on arrival
attendance-settings-check-in-lead = Minutes before the start when a scan is accepted
attendance-settings-error-check-in-lead = The lead time is { $min } to { $max } minutes.
attendance-settings-error-excuse-roles = Only the administrator and the teacher can be allowed to convert an absence to excused.

## Feature 004 US1: absences and attendance settings
absence-view-upcoming = Upcoming
register-view-todo = To do
register-view-sent = Sent
register-view-upcoming = Upcoming
register-view-closed = Closed
register-closed-note = The time to take this register has passed. The administration records it.
register-closed-short = time passed, the administration records it
absence-my-title = My absences
absence-office-title = Teacher absences
absence-new-title = Report an absence
absence-on-behalf-title = Enter an absence on behalf of a teacher
absence-detail-title = Absence details
absence-status-reported = Reported
absence-status-confirmed = Confirmed
absence-status-withdrawn = Withdrawn
absence-field-teacher = Teacher
absence-field-starts = Starts
absence-field-ends = Ends
absence-field-reason = Reason (optional)
absence-reason-hint = Do not write health or medical details.
absence-field-late-reason = Reason for late entry
absence-field-change-reason = Reason for change
absence-field-withdraw-reason = Reason for withdrawal
absence-action-report = Submit report
absence-action-save = Save changes
absence-action-confirm = Confirm absence
absence-action-withdraw = Withdraw absence
absence-action-amend = Amend confirmed absence
absence-action-decide = Decide
absence-on-behalf-note = Entered on behalf by { $by }
absence-entered-late-note = Entered after start
absence-reported-by = Reported by { $by }
absence-whole-day = { $day } · the whole day
absence-range = { $from } to { $to }
absence-field-period = Absence period
absence-record = Record an absence
absence-day-all = The whole of today
absence-day-tomorrow = Tomorrow
absence-teacher-required = Choose the teacher.
absence-late-reason-hint = Required when a session it affects has already started.
absence-confirmed-by = Confirmed by { $by }
absence-affected-title = Affected sessions
absence-affected-empty = No sessions are affected in this range.
absence-affected-none-open = Every affected session has a decision.
absence-affected-none-decided = No affected session has a decision yet.
absence-empty = No absences recorded.
absence-saved-toast = Absence recorded.
absence-confirmed-toast = Absence confirmed.
absence-withdrawn-toast = Absence withdrawn.
absence-amended-toast = Confirmed absence amended.
desk-state-pending_confirmation = Pending confirmation
desk-state-pending = Pending decision
desk-state-assigned = Covered
desk-state-cancelled = Cancelled
desk-state-uncovered = Uncovered · decided
home-uncovered-count = Sessions without a decision: { $count }
home-pending-confirmation-count = Absences awaiting confirmation: { $count }
home-open-cover-desk = Open cover desk
home-open-inbox = Open inbox
home-open-outstanding = Open outstanding registers
home-marks-details = Attendance details
attendance-settings-title = Attendance & cover settings
attendance-settings-saved = Attendance settings saved.
attendance-settings-mode-label = Attendance mode
attendance-settings-mode-daily = One daily register per group
attendance-settings-mode-per-session = One register per session
attendance-settings-mode-note = Changed in school settings; takes effect the next school day without rewriting past days.
attendance-settings-mode-link = Open school settings
attendance-settings-release-label = Family visibility policy
attendance-settings-release-on-submission = On register submission
attendance-settings-release-office-review = After office review
attendance-settings-window-label = Teacher correction window (teaching days)
attendance-settings-cutoff-label = Daily register cutoff time
attendance-settings-grace-label = Per-session grace after end (minutes)
attendance-settings-excuse-label = Roles allowed to convert absent to excused (director always allowed)
attendance-settings-labels-title = Custom mark wording (optional)
attendance-settings-coordinator-title = Cover coordinator
attendance-settings-coordinator-current = Current coordinator: { $name }
attendance-settings-coordinator-none = No coordinator designated (reports go to administrators and the director)
attendance-settings-coordinator-select = Choose cover coordinator
attendance-settings-coordinator-reason = Reason for changing or ending designation
attendance-settings-save = Save settings
## Feature 004 US2: cover desk, options, decisions and history
cover-desk-title = Cover desk
cover-desk-empty = No sessions need a cover decision on this date.
cover-options-title = Cover options
cover-options-free = Available teachers
cover-options-override = Others (override reason required)
cover-options-blocked = Unavailable
cover-options-no-account = No account
cover-options-invite-email = Email to invite substitute for the cover window
cover-options-allow-announcements = Allow sending announcements for this group
cover-options-override-reason = Override reason
cover-options-change-reason = Reason for change
cover-options-late-reason = Reason for the late decision
cover-options-unconfirmed = This absence is not confirmed yet.
cover-options-uncovered-note = Note for leaving uncovered
cover-action-assign = Assign substitute
cover-action-cancel = Cancel session (teacher absence)
cover-action-uncovered = Leave uncovered · decided
cover-action-history = Decision history
cover-notify-families = Notify the group's guardians
cover-history-title = Cover decision history
cover-history-empty = No cover decision has been taken for this session yet.
cover-badge = Cover
cover-needs-absent-uncovered = Absent teacher without cover
cover-decided-toast = Cover decision saved.
cover-flag-busy = Overlapping session
cover-flag-outside_availability = Outside availability
cover-blocked-absent_themselves = Absent teacher
cover-blocked-confirmed_absence = Confirmed absence
cover-blocked-not_active = Not active on this date
## Feature 004 US3–US7: registers, outstanding, release, family, contact & modes
register-my-title = My registers
register-empty = No registers due in this range.
android-register-date-unavailable = Register date unavailable
register-scope-day = Daily register
register-scope-session = Session register
register-mark-remaining = Mark remaining present
register-over = Register · { $date }
register-pupils = Pupils: { $count }
register-progress-of = of { $total } marked
register-progress-rest = { $count } left
register-progress-done = Everyone is marked
register-progress-marked = { $marked } of { $total } marked
register-unmarked-title = Not marked yet
register-marked-title = Marked
register-marked-hint = Absences and lates first
register-empty-roster = No pupils are enrolled in this group yet, so there is nothing to mark. Add pupils to the group first.
register-undo = Undo
register-submit = Submit register
register-submitted-toast = Register submitted.
register-conflict-banner = Some marks changed on the server. Review current marks or record a correction.
register-conflict-names = The school kept a different mark for: { $names }. Check them, then send the register again.
register-already-matching = The register was already sent, and your marks match it.
register-differs = { $name }: “{ $school }” in the school register, “{ $phone }” on this phone.
offline-signout-differ = The register was already sent, and this phone keeps marks that differ from the school register. Signing out deletes them.
register-submitted-elsewhere-banner = This register was already submitted elsewhere. You can propose corrections with a reason.
register-correct-action = Correct
register-correct-reason = Reason for correction
register-correct-save = Save correction
register-draft-received = The school received the marks. The register is still open.
register-draft-received-at = The school received the marks at { $time }. The register is still open.
register-final-received-at = The school received the final register at { $time }.
register-sync-auth = Your sign-in expired. Sign in with the same account, then try again. Your marks are still on this phone.
register-sync-unconfirmed = The school’s receipt could not be confirmed. Try again when you’re connected.
register-sync-storage = This phone couldn’t save your changes. Keep this page open and try again.
register-legacy-help = This browser has data from the previous version. We couldn’t verify which account saved it, so it hasn’t been shown or sent. If you’re missing marks, check the school’s register and contact the office before clearing browser data.
android-register-legacy-help = This phone has register data from the previous version of the app. We couldn’t verify which account saved it, so it hasn’t been shown or sent. If you’re missing marks, check the school’s register and contact the office before clearing the app’s data or uninstalling it.
register-sync-not-on-roster = Marks for pupils who are no longer on the roster are still on this phone.
register-sync-review-roster = Refresh the roster
register-discard-pending = Discard unsent marks
register-discard-confirm = Discard unsent marks for this register from this phone?
register-proposed-mark = Unsent mark:
register-proposed-ask-office = The register was already submitted. Some marks are still on this phone. Ask the office to correct them.
register-correct-current = Current mark
register-correct-replacement = New mark
register-correct-choose = Choose the new mark
register-correct-unchanged = Choose a different mark from the current one.
register-correct-success = Correction saved.
register-corrected-flag = Corrected
register-history-title = Correction history
register-history-empty = No corrections on this register.
register-stale-unsent = Unsent marks are older than 72 hours. Send them now or discard manually.
outstanding-title = Late attendance registers
outstanding-empty = All expected registers have been submitted.
outstanding-overdue = Overdue
outstanding-remind = Remind
outstanding-reminded-toast = Reminder sent to teacher.
outstanding-totals = Submitted on time: { $on_time } of { $expected }
release-queue-title = Registers awaiting release
release-queue-empty = No registers awaiting release.
release-action = Release to families
release-done-toast = Register released to families.
family-attendance-title = Attendance
family-attendance-empty = No published attendance yet.
contact-absent-title = Absent pupils today
contact-absent-empty = No absent or late pupils today.
contact-not-called = Not called
contact-called = Called
contact-call-sheet-title = Call guardian
contact-call-action = Call
contact-log-action = Log a call
contact-unverified = Unverified number
contact-outcome-reached = Reached
contact-outcome-no_answer = No answer
contact-outcome-wrong_number = Wrong number
contact-outcome-left_message = Left message
contact-outcome-save = Save outcome
contact-attempts-title = Previous contact attempts
contact-attempts-empty = No contact attempts recorded.
pupil-attendance-title = Pupil attendance

## 013 readable records
records-not-started = Register not started
records-in-progress = Register in progress
records-sent = Register sent
records-sent-by = Sent by
records-submitter-unknown = Sender’s name unavailable
records-not-sent-note = The register has not been sent yet.
records-teacher = Teacher of record
records-room = Room
records-pupil = Pupil
records-pupils = Pupil count
records-counts = Counts by state
records-counts-provisional = Provisional counts, register not sent
records-recorded-at = Recorded at
records-time-unrecorded = Not recorded
records-late-duration-unrecorded = Late duration not recorded
records-correction-note = Correction note
records-no-note = No note
records-no-pupils = No pupils in this session.
records-before-after = Before then after correction
records-corrected-by = Corrected by
records-corrected-at = Correction time
records-changed-to = Changed to
records-correction-preserves-history = A correction creates a new record preserving the original mark, the actor, time and reason.
records-session = Session
records-decision = Decision
records-substitute = Substitute
records-person = Person
records-relationship = Relationship
records-when = When
records-reason = Reason
records-original-mark = Original mark
records-notice = Notice
records-roster-title = Register pupils
records-recorded-not-arrival = Recording time, not arrival time
records-cover-end-replaced = Replaced by a new decision
records-cover-end-absence_withdrawn = Ended when the absence was withdrawn
records-cover-end-absence_amended = Ended when the absence was amended

# Feature 005
inbox-title = School messages
inbox-office = School office
inbox-received = Received
inbox-sent = Sent
inbox-drafts = Drafts
inbox-view-unread = Unread
inbox-thread-open = Open
inbox-archive = Archive
inbox-unread = Unread: { $count }
inbox-no-notices = No notices here
inbox-no-drafts = No drafts
inbox-empty-draft = Empty draft
inbox-more = Show more
inbox-new-draft = New draft
inbox-compose = Compose a notice
inbox-body = Notice text
inbox-audience = Audience
inbox-staff-scope = Which staff?
inbox-search-groups = Search for a group to add
inbox-search-staff = Search for a staff member to add
inbox-search-empty = No matching results
inbox-groups = Groups
inbox-group-recipients = Group recipients
inbox-guardians = Guardians
inbox-students = Students
inbox-both = Guardians and students
inbox-all-staff = All staff
inbox-teachers-only = Teachers only
inbox-selected-staff = Selected staff
inbox-all-guardians = All authorized guardians
inbox-display-options = Notice options
inbox-important = Important
inbox-pinned = Pinned
inbox-request-ack = Request acknowledgement
inbox-pin-until = Pin until
inbox-preview = Review before sending
inbox-preview-count = Recipients: { $count }
inbox-preview-unavailable = Enter the notice text and choose an audience you can address.
inbox-publish = Confirm and send
inbox-save = Save as draft
inbox-saved = Draft saved
inbox-pending = Waiting to save
inbox-notice = School notice
problem-inbox-revision = The draft changed. Review it before saving or publishing.
problem-inbox-audience = The audience changed. Review a new preview.
problem-inbox-key-reused = This request key was already used with different data.
demo-mailbox-kind-inbox-push = Push notification
demo-mailbox-kind-inbox-email = Inbox email
inbox-filter-child = Filter by child
inbox-all-children = All children
inbox-filter = Filter
inbox-mark-opened = Mark as opened
inbox-acknowledge = Acknowledge
inbox-acknowledged = Acknowledged
problem-inbox-acknowledgement-unavailable = This notice cannot be acknowledged now.
inbox-threads = Private threads
inbox-thread = Private thread
inbox-no-threads = No private threads
inbox-office-enquiry = Private enquiry to the office
inbox-post = Message
inbox-send = Send
inbox-private-reply = Private reply
inbox-thread-reviewed = Office review
inbox-thread-resolved = Resolved
inbox-thread-assigned = Thread assigned
inbox-thread-opened = Thread opened
inbox-review-reason = Reason for reviewing the thread
inbox-review = Record reason and open thread
inbox-assignee = Assignee
inbox-assign = Assign thread
inbox-resolve = Resolve thread
inbox-recipient-status = Recipient status
inbox-not-opened = Not opened
inbox-opened = Opened
inbox-no-recipients = No recipients in your scope
inbox-history = Notice history
inbox-minor-correction = Minor correction
inbox-significant-correction = Significant correction
inbox-archived = Notice archived
inbox-published = Notice published
inbox-correct = Correct notice
inbox-change-reason = Reason
inbox-fresh-ack = Request fresh acknowledgement for the significant correction
inbox-archive-notice = Archive notice
inbox-settings = Inbox settings
inbox-office-primary = Office enquiry lead
inbox-office-backup = Office enquiry backup
inbox-urgent-primary = Urgent follow-up lead
inbox-urgent-backup = Urgent follow-up backup
inbox-default-assignment = Default assignment
inbox-student-ages = Ages allowed to ask questions
inbox-student-ages-hint = Use a hyphen for each range and commas between ranges. Leave blank to disable student questions.
inbox-author-corrections = Let senders correct their notices

inbox-alert-prompt = You have a new school inbox alert.
notification-school-alert = You have a new school alert.
inbox-att-absence-reported = A teacher absence was reported for { $date }. Open the cover desk to handle it.
inbox-att-absence-confirmed = The office confirmed your absence on { $date }.
inbox-att-absence-withdrawn = The absence recorded for { $date } was withdrawn. Check your timetable.
inbox-att-cover-decided = The cover for { $group } on { $date } at { $time } changed. Check your timetable.
inbox-att-register-reminder = The register for { $group } on { $date } has not been sent yet.
inbox-att-visible = Attendance for { $child }: { $mark }, { $group }, on { $date }.
inbox-att-arrived = { $child } has checked in: { $group }, { $date }, { $time }.
inbox-alert-open = Open the school inbox
inbox-remind = Remind recipients who have yet to acknowledge
inbox-reminded = Reminder sent

inbox-alert-preferences = Alert preferences
inbox-email-enable = Enable fallback email
inbox-email-disable = Disable fallback email
inbox-push-enable = Enable push alerts
inbox-first-login-explanation = Receive alerts about important school updates. You can change optional alerts later in your account preferences.
inbox-push-disable = Disable push alerts
inbox-push-unavailable = Push alerts are unavailable on this device.
inbox-push-still-in-inbox = You will not receive push alerts, but school notices stay available in the school inbox.
inbox-no-longer-available = This notice is no longer available to you.

inbox-office-queue = Office queue
inbox-handover = Handover
inbox-claim-thread = Take this enquiry
inbox-link-account = Open this alert with the account and school role that received it.
inbox-install = Install the school app
inbox-install-browser = In your browser menu, choose Install app or Add to Home Screen. Accept the invitation here to open your school.
inbox-contact-guardian = Start a private message to a guardian
inbox-family = Child and guardian

inbox-request-failed = The inbox request could not be completed.
inbox-corrected = Corrected notice
inbox-reload-draft = Load the latest revision and keep my edits
inbox-settings-enquiries = Family enquiries
inbox-settings-enquiries-help = Who reads and answers private enquiries sent to the office.
inbox-settings-urgent = Urgent announcements
inbox-settings-urgent-help = Who calls families that have not yet read an urgent announcement.
inbox-settings-in-charge = In charge
inbox-settings-backup = Backup
inbox-settings-default-admin = Default: the administrator
inbox-settings-default-director = Default: the director
inbox-settings-questions = Student questions
inbox-settings-questions-help = Students of these ages can ask staff a private question.
inbox-settings-questions-off = No student can ask a question.
inbox-settings-age-band = From { $from } to { $to } years
inbox-settings-add-ages = Add an age group
inbox-settings-age-from = From age
inbox-settings-age-to = To age
inbox-settings-remove-ages = Remove age group
inbox-settings-corrections = Correcting announcements
inbox-settings-corrections-help = Whoever sent an announcement can correct it afterwards, and recipients see that it was corrected.
inbox-settings-saved = Inbox settings saved
inbox-thread-active = Open conversation
inbox-thread-unassigned = Unassigned
inbox-log-call = Record contact attempt and open phone dialer
inbox-dialer-unavailable = The phone dialer is unavailable on this device.
inbox-review-reference = Review a private thread by reference
inbox-thread-reference = Thread reference

# 011 — UI/UX cohesion, tabular workspaces and localized audit actions
ui-empty-cell = –
ui-col-name = Name
ui-col-id = School ID
ui-col-details = Details
ui-col-status = Status
ui-col-session = Sessions
ui-col-actions = Actions
ui-col-date = Date
ui-col-time = Time
ui-col-group = Group
ui-col-programme = Programme
ui-col-term = Term
ui-col-room = Room
ui-col-teacher = Teacher
ui-col-capacity = Enrolled / Capacity
ui-col-role = Title & contract
ui-col-roles = System roles
ui-col-email = Email
ui-col-phone = Verification
ui-col-children = Linked children
ui-col-since = Since
ui-col-period = Period

daily-ops-nav-label = Daily operations
ops-tab-today = Today
ops-tab-sessions = Sessions
ops-tab-cover = Cover desk
ops-tab-outstanding = Outstanding registers
ops-tab-absent = Absent pupils
ops-tab-absences = Staff absences
ops-tab-release = Release attendance
ops-tab-settings = Attendance settings

inbox-new-notice = Write a notice
enrol-guardian-2-toggle = Add a second guardian (optional)
enrol-guardian-3-toggle = Add third guardian (optional)
roster-ended-toggle = Past ended memberships

audit-action-student-created = Student enrolled
audit-action-student-updated = Student record updated
audit-action-student-status-changed = Student status changed
audit-action-guardian-created = Guardian added
audit-action-guardian-updated = Guardian updated
audit-action-guardian-verified = Guardian identity verified
audit-action-guardian-link-created = Guardian linked to student
audit-action-guardian-link-changed = Guardian relationship updated
audit-action-guardian-link-ended = Guardian relationship ended
audit-action-guardian-link-reordered = Contact priority reordered
audit-action-contact-number-added = Phone number added
audit-action-contact-number-changed = Phone number updated
audit-action-duplicate-resolved = Duplicate candidate resolved
audit-action-group-created = Group created
audit-action-group-updated = Group updated
audit-action-group-archived = Group archived
audit-action-teaching-assignment-created = Teaching assignment added
audit-action-teaching-assignment-ended = Teaching assignment ended
audit-action-group-enrolment-created = Group enrolment added
audit-action-group-enrolment-ended = Group enrolment ended
audit-action-group-enrolment-transferred = Student transferred between groups
audit-action-group-enrolment-capacity-overridden = Group capacity overridden
audit-action-staff-created = Staff member added
audit-action-staff-updated = Staff record updated
audit-action-staff-ended = Staff stint ended
audit-action-staff-availability-replaced = Staff availability updated
audit-action-academic-year-created = Academic year created
audit-action-academic-year-updated = Academic year updated
audit-action-term-created = Term created
audit-action-term-updated = Term updated
audit-action-programme-created = Programme created
audit-action-programme-updated = Programme updated
audit-action-room-created = Room added
audit-action-room-updated = Room updated
audit-action-room-archived = Room archived
audit-action-calendar-exception-drafted = Calendar exception drafted
audit-action-calendar-exception-updated = Calendar exception updated
audit-action-calendar-exception-discarded = Calendar exception discarded
audit-action-calendar-exception-published = Calendar exception published
audit-action-calendar-exception-withdrawn = Calendar exception withdrawn
audit-action-timetable-cloned = Timetable cloned
audit-action-timetable-discarded = Draft timetable discarded
audit-action-timetable-published = Timetable published
audit-action-timetable-withdrawn = Timetable withdrawn
audit-action-timetable-materialised = Timetable sessions generated
audit-action-session-change-published = Session change published
audit-action-session-cancelled = Session cancelled
audit-action-session-reinstated = Session reinstated
audit-action-timetable-change-applied = Timetable change applied
audit-action-timetable-change-undone = Timetable change undone
audit-field-timetable-change = Change
audit-field-timetable-scope = Weeks
audit-timetable-change-move = Move
audit-timetable-change-teacher = Teacher
audit-timetable-change-room = Room
audit-timetable-change-swap = Swap
audit-timetable-change-cancel = Cancel
audit-timetable-change-add = Add
audit-timetable-change-undo = Undo
audit-timetable-scope-once = This time only
audit-timetable-scope-weekly = Every week
audit-action-absence-reported = Staff absence reported
audit-action-absence-updated = Staff absence updated
audit-action-absence-confirmed = Staff absence confirmed
audit-action-absence-withdrawn = Staff absence withdrawn
audit-action-absence-amended = Confirmed absence amended
audit-action-register-submitted = Attendance register submitted
audit-action-register-submitted-late = Late register submitted
audit-action-register-released = Attendance released to families
audit-action-register-reminded = Register reminder sent
audit-action-attendance-corrected = Attendance mark corrected
audit-action-cover-decided = Cover decision recorded
audit-action-cover-changed = Cover decision updated
audit-action-attendance-settings-updated = Attendance settings updated
audit-action-cover-coordinator-designated = Cover coordinator designated
audit-action-cover-coordinator-ended = Cover coordinator ended
audit-action-contact-attempted = Family contact attempt logged
audit-action-notice-published = School notice published
audit-action-notice-corrected = School notice corrected
audit-action-notice-archived = School notice archived
audit-action-notice-reminded = Acknowledgement reminder sent
audit-action-thread-opened = Private thread opened
audit-action-thread-reviewed = Private thread reviewed
audit-action-inbox-settings-updated = Inbox settings updated
audit-action-student-enrolled = Student enrolment activated
audit-action-student-withdrawn = Student withdrawn
audit-action-school-provisioned = School workspace provisioned

## Homes in the Waha layout (012 FR-021 to FR-027)

home-greeting-morning = Good morning, { $name }
home-greeting-evening = Good afternoon, { $name }
home-now = Now { $time }
home-action-enrol = Enrol a student
home-action-new-notice = Write a notice
home-decisions-title = What needs your attention
home-decisions-calm = Nothing needs you right now; all is well.
home-decision-registers = Registers not sent this week
home-decision-registers-oldest = Oldest: { $group } · { $date } · { $time }
home-decision-registers-action = Review registers
home-remind = Remind teacher
home-remind-submitted = This register has just been sent.
home-decision-absent = Absent pupils whose family has not been contacted
home-decision-absent-action = Review
home-decision-enrolment = Enrolment requests awaiting your decision
home-decision-enrolment-unverified = Requests with a guardian's number or link not yet confirmed: { $count }
home-decision-enrolment-action = Review requests
home-decision-uncovered = Uncovered sessions
home-decision-uncovered-none = Every session today has a teacher; nothing needs cover.
home-decision-uncovered-some = Some of today's sessions need a substitute.
home-decision-uncovered-action = Cover desk
home-decision-notice = Families who have not read the latest notice
home-decision-notice-action = Follow up
home-decision-contracts = Contracts ending within 120 days
home-decision-contracts-action = Staff
home-marks-title = Today's attendance
home-marks-of = present of { $expected } expected
home-marks-unexcused = Unexcused absences: { $count }
home-marks-absent-list = Absent list
home-marks-empty = No register has been sent today yet.
home-marks-expected = expected today
home-and-more-people = and { $count } more
home-and-more-groups = and { $count } more
home-info-contract = { $name }, ends { $date }
home-open-groups = All groups
home-timeline-title = Today's sessions
home-timeline-done = Sessions over today: { $count }
home-timeline-empty = No sessions left today.
home-groups-count = Groups: { $count }
home-groups-full = Full
home-groups-seats = Seats taken { $seats } · full groups: { $full }
home-notice-title = Latest notice
home-notice-read = Read by { $opened } of { $families } families
home-finance-empty = Tuition and pay figures are not available in this version.
home-details = Details
home-decision-uncovered-first = First: { $group } · { $time }
home-marks-hint = Expected: students of today's sessions that have started.
home-open-today = All of today's sessions
home-open-notice = Open notice

## Family homes (012 FR-023, FR-024)

family-today-title = Today, { $date }
family-today-word = Today
family-today-present =
    { $gender ->
        [female] Arrived on time for { $group }.
       *[male] Arrived on time for { $group }.
    }
family-today-late =
    { $gender ->
        [female] Arrived late for { $group }.
       *[male] Arrived late for { $group }.
    }
family-today-absent =
    { $gender ->
        [female] Absent from { $group }.
       *[male] Absent from { $group }.
    }
family-today-excused =
    { $gender ->
        [female] Excused from { $group }.
       *[male] Excused from { $group }.
    }
family-today-none = No attendance recorded today yet.
family-week-title = This week
family-next-title = Next school day
family-next-none = No sessions planned in the coming days.
family-call = Call the school
family-message = Message the school

## List summaries (012 FR-031)

students-stat-enrolled = Enrolled
students-stat-applicants = Awaiting enrolment
students-stat-attention = Need follow-up
staff-stat-active = Current staff
staff-stat-limited = Occasional and external
staff-stat-ending = Contracts ending within 120 days
staff-stat-starting = Starting soon
groups-stat-open = Open groups
groups-stat-seats = Seats taken
groups-stat-full = Full groups
people-stat-persons = People on file
people-stat-active = With an active role
people-stat-invited = Invitations awaiting an answer

# 012 android: register, family and teacher homes, bottom bar (feature 012 US2, US3, US6)
register-overline = Register · { $date }
register-marked-of-total = { $done } of { $total } marked
register-remaining = { $n } left
register-all-marked = Everyone is marked
register-section-unmarked = Not marked yet
register-section-marked = Marked
register-section-marked-hint = Absences and lates first
nav-registers = Registers
nav-week = Week
nav-attendance = Attendance
nav-messages = Messages
greeting-morning = Good morning, { $name }
greeting-evening = Good evening, { $name }
list-pair = { $who } and { $name }
family-today-overline = Today, { $date }
family-today-detail = { $group } session · { $time }
family-today-not-published = Today’s attendance is not published yet
family-today-no-class = No classes today.
android-report-my-absence = Report my absence
android-family-records = My children’s records
android-my-school-record = My school record
android-own-staff-record = My staff record
android-school-work-unavailable = Could not load this page.
family-not-published-short = Not yet
family-this-week = This week
family-today-short = Today
family-action-call = Call the school
family-action-message = Message the school

## 015 Android: dates, failures, family, absences and timetables (native presentation)
android-selected = Selected
android-unread-count = { $count } unread
android-failure-session = Your session has ended. Sign in again.
android-failure-denied = Your current role cannot open this page.
android-home-unreadable = Some items cannot be shown in this version.
android-family-unavailable = Today’s details could not be loaded. Try again.
android-family-no-class-short = No class
android-absence-span-label = Duration
android-absence-all-day = All day
android-absence-hours = Specific hours
android-absence-start-date = Start date
android-absence-end-date = End date
android-absence-start-time = Start time
android-absence-end-time = End time
android-absence-zone-note = School time zone: { $zone }
android-absence-error-order = The end must be after the start.
android-absence-error-late-reason = Write why the absence is entered after it started.
## end 015 Android native presentation, part 1

## 015 Android: inbox, enquiry, register and account (native presentation)
android-enquiry-unavailable = You cannot write to the school from this account. Call the school.
android-enquiry-about = About which child?
android-enquiry-about-one = About: { $name }
android-notification-settings = Open notification settings
android-register-missing = Still to mark: { $names }
android-register-needs-mark = Needs a mark
android-register-role-ended = You can no longer send this register. Give the marks to the school office, then delete them from this phone.
android-correction-reason-required = Write a reason of at least three characters.
## end 015 Android native presentation, part 2

## 015 Android: unavailable data and failures (native presentation)
android-schedule-unavailable = The timetable could not be loaded.
android-failure-other = Something went wrong. Try again in a moment.
android-invite-start-date = Start date
## end 015 Android native presentation, part 3
family-notice-title = Notice from the school
family-notice-new = New notice from the school
family-notice-open = Read
family-next-sessions-title = Next sessions · { $date }
family-no-next-sessions = No sessions in the coming days
family-all-attendance = All attendance
family-guardian-of =
    { $gender ->
        [female] Guardian of { $who }
       *[male] Guardian of { $who }
    }
register-pupil-count =
    { $count ->
        [one] { $n } pupil
       *[other] { $n } pupils
    }

# 015 T006: office daily work, cover choices, calls and notices (FR-013, FR-026 to FR-029)
home-action-report-absence = Report my absence
cover-action-decide = Decide cover
cover-options-intro = Choose what happens to this session while its teacher is away: assign a substitute, leave it uncovered with a note, or cancel it.
cover-options-current = Current decision: { $status }
cover-options-none-free = No teacher is available without an exception.
cover-section-assign = Assign a substitute
cover-section-uncovered = Leave it uncovered
cover-section-uncovered-hint = The session stays on the cover desk as still needing cover. A note is required.
cover-section-cancel = Cancel the session
cover-section-cancel-hint = Use this when the session will not take place. You are asked to confirm on the next step.
cover-cancel-confirm-title = Confirm the cancellation
cover-cancel-confirm-what = Cancel { $group } on { $date } ({ $time })?
cover-cancel-confirm-note = The cancellation is recorded with your name and the time, and stays in the decision history. Nothing changes until you confirm.
cover-cancel-confirm-action = Cancel the session
cover-cancel-keep = Keep the session
problem-absence-confirm-refused = This absence can no longer be confirmed. Its current state is shown on this page.
attendance-settings-mode-ask = Ask the director to change it.
guardians-invitation-ask = The director can invite this person and manage the account.
contact-outcome-label = How the call went
contact-outcome-choose = Choose the outcome
contact-record-outcome = Record the outcome
contact-pending-outcome = Called at { $time } · outcome not recorded yet
contact-col-guardian = Guardian
contact-saved-toast = Call saved.

ops-setup-title = Create a school
ops-setup-intro = Create the school and invite its first director. The school becomes active when the director accepts the invitation.
ops-setup-name-ar = School name in Arabic
ops-setup-name-latin = School name in Latin characters (optional)
ops-setup-slug = School address
ops-setup-slug-help = This identifier becomes the school’s address on manbitna.com.
ops-setup-slug-invalid = Use 3 to 40 lowercase Latin letters, digits or hyphens. Start and end with a letter or digit; reserved addresses and xn-- prefixes are not allowed.
ops-setup-slug-taken = This school address is already taken. Choose another address.
ops-setup-timezone = Time zone
ops-setup-currency = Currency
ops-setup-currency-help = Enter a three-letter uppercase currency code. Decimal places are set automatically.
ops-setup-director = First director
ops-setup-director-name-ar = Director’s name in Arabic
ops-setup-director-name-latin = Director’s name in Latin characters (optional)
ops-setup-director-email = Director’s email address
ops-setup-submit = Create the school and send the invitation
ops-setup-working = Creating the school and queuing its invitation…
ops-first-title = First director’s invitation
ops-first-email = Invitation email address
ops-first-state = Invitation status
ops-first-queued = Queued
ops-first-sent = Sent
ops-first-none = This school has no first-director invitation.
ops-first-resend = Send a new link
ops-first-resend-help = The new link replaces the previous one. Leave the email field blank to use the current address.
ops-first-corrected-email = Corrected email address (optional)
ops-first-working = Queuing the new invitation…
ops-first-send-failed = The invitation could not be queued. The school is saved; send a new link below.

# 018 — School directories
teachers-directory-title = Teachers
employees-directory-title = Employees
teachers-directory-add = Add a teacher
directory-print-action = Print list
directory-print-empty = No results to print
directory-print-next = Next print batch
audit-action-directory-printed = Prepared a directory for printing
directory-more = Show more

## 046 phone data view (DataView.kt, DataView.swift)
mobile-data-view-select = Select
mobile-data-view-selected = { $n } selected
mobile-data-view-select-all = Select all ({ $n })
mobile-data-view-unselect = Clear selection
mobile-data-view-print-selected = Print selection
mobile-data-view-sheet = Filter and sort
mobile-data-view-results = Show results ({ $n })
mobile-data-view-results-plain = Show results
mobile-data-view-clear = Clear
mobile-data-view-sort = Order
mobile-data-view-sort-default = Usual order
mobile-data-view-none = No results with this filter
mobile-data-view-none-hint = Try another word or clear the filter.
mobile-data-view-failed = The list could not be loaded.
mobile-data-view-more = More actions · { $name }
mobile-data-view-count = { $shown } of { $total }
mobile-data-view-remove = Remove { $name }
mobile-data-view-views = View

# 006 family tuition
finance-nav-label = Finance sections
tuition-followup-title = Tuition follow-up
tuition-payer-title = Payer account
tuition-charge-title = Charge
tuition-new-charge-title = New charge
tuition-schedules-title = Fee schedules
tuition-generate-title = Generate the month's charges
tuition-reconciliation-title = Reconciliation
tuition-statement-title = Statement
tuition-settings-title = Tuition settings
tuition-status-due = Due
tuition-status-overdue = Overdue
tuition-status-paid = Paid
tuition-status-waived = Waived
tuition-status-partly-paid = Partly paid
tuition-kind-tuition = Tuition
tuition-kind-opening-balance = Opening balance
tuition-kind-other = Other fee
tuition-adjustment-discount = Discount
tuition-adjustment-waiver = Waiver
tuition-adjustment-cancellation = Cancellation
tuition-adjustment-correction = Correction
tuition-payment-kind-payment = Payment
tuition-payment-kind-reversal = Reversal
tuition-payment-kind-refund = Refund
tuition-method-cash = Cash
tuition-method-transfer = Transfer
tuition-filter-status = Status
tuition-filter-group = Group
tuition-filter-month = Month
tuition-months = Months
tuition-filter-search = Search by name
tuition-filter-apply = Apply
tuition-summary-charged = Charged
tuition-summary-collected = Collected
tuition-summary-overdue = Overdue
tuition-preview-new = New
tuition-preview-already-charged = Already charged
tuition-preview-no-payer = No payer
problem-amount-invalid = Enter a valid amount above zero.
problem-allocation-exceeds-payment = The allocation is more than the payment.
problem-allocation-exceeds-outstanding = The allocation is more than what is still owed.
problem-allocation-wrong-payer = This charge belongs to another payer.
problem-refund-exceeds-credit = The refund is more than the payer's credit.
problem-already-reversed = This entry is already reversed.
problem-above-approval-limit = Above the approval limit: the director must approve it.
problem-adjustment-below-paid = The charge cannot go below what was paid.
problem-instalments-mismatch = The instalments do not add up to the amount.
problem-preview-changed = The list changed since the preview. Check it and confirm again.
problem-no-payer = This student has no payer.
nav-tuition = Tuition
section-recent-payments = Recent payments
empty-recent-payments = No payments recorded yet.
currency-DZD = DZD
audit-action-tuition-charges-posted = Month's charges generated
audit-action-tuition-charge-added = Charge added
audit-action-tuition-charge-adjusted = Charge adjusted
audit-action-tuition-payment-recorded = Payment recorded
audit-action-tuition-payment-allocated = Payment allocated
audit-action-tuition-payment-reversed = Payment reversed
audit-action-tuition-refund-recorded = Refund recorded
audit-action-tuition-schedule-created = Fee schedule created
audit-action-tuition-schedule-archived = Fee schedule archived
audit-action-tuition-settings-updated = Tuition settings updated
tuition-adjust = Adjust the charge
tuition-adjust-amount-help = The reduction. For a correction, type the difference, with a leading - to lower it.
tuition-adjusted-amount = Amount after adjustments
tuition-adjustment = Adjustment
tuition-adjustments = Adjustments
tuition-adjustments-empty = No adjustments.
tuition-allocations = Payments applied
tuition-allocations-empty = Nothing paid on this charge yet.
tuition-amount = Amount
tuition-approval-limit = Approval limit
tuition-approval-limit-help = Above this amount only the director records an adjustment. Zero means every adjustment needs the director.
tuition-approval-limit-note = Approval limit: { $limit }. Above it, only the director records it.
tuition-approved-by = Approved by
tuition-date = Date
tuition-description = Description
tuition-due-day = Day { $day } of the month
tuition-due-day-help = From 1 to 28.
tuition-due-day-label = Due day
tuition-due-on = Due date
tuition-due-on-help = Example: 2026-10-05. Leave empty when you split into instalments.
tuition-error-description = Enter a description of at most 120 characters.
tuition-error-due-day = Choose a day from 1 to 28.
tuition-error-due-on = Enter the due date or the instalments.
tuition-error-instalment-line = Give every instalment an amount and a date.
tuition-error-month = Choose the month.
tuition-error-name = Enter a name of at most 80 characters.
tuition-error-payer = Choose the payer.
tuition-error-source = An opening balance needs its reference in the old records.
tuition-error-target = Choose a programme or a group.
tuition-instalment = Instalment
tuition-instalments = Instalments
tuition-instalments-help = Optional. The instalments must add up to the amount.
tuition-kind = Kind
tuition-month-help = Example: 2026-10.
tuition-notice-adjusted = Adjustment recorded.
tuition-notice-charge-added = Charge added.
tuition-notice-posted = The month's charges were added: { $count }, { $amount } in total.
tuition-notice-schedule-archived = Fee schedule archived.
tuition-notice-schedule-saved = Fee schedule added.
tuition-outstanding = Outstanding
tuition-paid-amount = Paid
tuition-payer = Payer
tuition-preview = Preview
tuition-preview-empty = No students enrolled on the first day of this month.
tuition-reason = Reason
tuition-schedule-add = Add a fee schedule
tuition-schedule-archive = Archive
tuition-schedule-archive-effect = It is no longer used to generate charges. Past charges stay.
tuition-schedule-name = Fee schedule
tuition-schedule-pick = Choose a fee schedule
tuition-schedule-target = Programme or group
tuition-schedule-target-group = Group
tuition-schedule-target-pick = Choose
tuition-schedule-target-programme = Programme
tuition-schedules-empty = No fee schedules yet.
tuition-source-reference = Reference in the old records
tuition-source-reference-help = For an opening balance only.
tuition-student = Student
tuition-student-none = No student found.
tuition-student-search-help = Type the student's name or school number.
tuition-generate-confirm =
    { $count ->
        [one] Add { $count } charge
       *[other] Add { $count } charges
    }
tuition-children = Children
tuition-credit = Credit
tuition-allocated = Allocated
tuition-method = Method
tuition-reference = Reference
tuition-received-on = Received on
tuition-date-help = For example 2026-10-05
tuition-record-payment = Record a payment
tuition-record-and-receipt = Record payment and view receipt
tuition-pay-action = Pay
tuition-refund = Refund
tuition-refund-title = Refund from credit
tuition-allocate-credit = Allocate credit
tuition-charges = Charges
tuition-charges-empty = No charges for this payer.
tuition-payments = Payments
tuition-payments-empty = No payments yet.
tuition-open-charges-empty = No open charges: the whole amount stays as credit.
tuition-fill = Spread the amount
tuition-remainder-credit = Left as credit
tuition-billed-to-other = billed to another payer
tuition-reverse = Reverse
tuition-reverse-title = Reverse a payment
tuition-reverse-and-replace = Reverse and record the right payment
tuition-reversed = Reversed
tuition-replaced-by = Replaced by
tuition-open-account = Payer's account
tuition-notice-payment = Payment recorded.
tuition-notice-allocated = Credit allocated.
tuition-notice-reversed = Payment reversed; it stays visible.
tuition-notice-refund = Refund recorded.
tuition-unallocated-confirm = Some of the amount is not allocated while charges are still open. Check the lines, then record again.
tuition-keep-credit = Keep the rest as credit
tuition-payment-repeated = This payment is already recorded. No new payment was created.
tuition-open-total = Total still open
tuition-pay-all = Pay everything due
tuition-record-only = Record without showing the receipt
tuition-received-net = Received
tuition-refunded-total = Refunded
tuition-reversed-total = Reversed
tuition-net-total = Net
tuition-range-today = Today
tuition-range-month = This month
tuition-view-family = By family
tuition-write-payer = Message the guardian
tuition-reminder-draft = A reminder that { $amount } is overdue for { $months }.
tuition-nothing-due = Nothing is due for this pupil.
tuition-generate-sum = { $count } to add, { $amount } in total
tuition-generate-skipped = { $count } without a paying guardian
tuition-above-limit = Above the approval limit ({ $limit }): the director must decide.
tuition-write-director = Message the director
tuition-limit-draft = Please decide on a { $kind } of { $amount } on “{ $charge }” for { $student }. Reason: { $reason }
tuition-charge-add = Add the charge
tuition-payer-search = Payer or pupil name, or school number
tuition-payer-search-contact = Payer or pupil name, school number or phone
receipt-two-copies = Two copies are printed: guardian and school
tuition-error-allocation-empty = Enter an amount for at least one charge.
tuition-error-date = Enter a date like 2026-10-05.
tuition-error-reference = Reference too long (80 characters at most).
tuition-filter-any = All
tuition-filter-programme = Programme
tuition-view = View
tuition-view-charge = By charge
tuition-view-student = By student
tuition-found = Matches
tuition-followup-empty = No charges match.
tuition-next-page = Next page
tuition-pick-payer = Choose the payer
tuition-payers-empty = No payer by that name.
tuition-from = From
tuition-to = To
tuition-home-title = Tuition
tuition-home-overdue = Overdue
tuition-home-recent = Recent payments
tuition-home-open = Open the follow-up

# 020: the teacher's check-in code

# 020: the student's scan
check-in-scan = Scan student card
check-in-again = Scan next card
check-in-sending = Recording attendance…
check-in-unavailable = Camera unavailable. You can mark attendance manually.
check-in-outcome-accepted = Marked present.
check-in-outcome-already-recorded = Already scanned.
check-in-outcome-already-taken = Attendance already marked.
check-in-outcome-not-on-roster = This pupil is outside this register’s roster.
check-in-outcome-invalid = This code does not match a student card from your school.
check-in-outcome-closed = Scanning is closed for this register.
check-in-outcome-disabled = The school has turned off card scanning.

## 021: school inventory
inventory-title = Inventory
inventory-add = Add items
inventory-number = Number
inventory-number-help = Leave empty for the next number: { $next }
inventory-quantity = Quantity
inventory-quantity-help = For identical items, { $min } to { $max }, numbered consecutively
inventory-type = Type
inventory-room = Room
inventory-no-room = No room
inventory-condition = Condition
inventory-condition-good = Good
inventory-condition-repair = Needs repair
inventory-note = Note
inventory-count = Items: { $count }
inventory-empty = No items
inventory-filter-all-rooms = All rooms
inventory-filter-all-types = All types
inventory-state-service = Everything in service
inventory-state-retired = Retired
inventory-notice-added = Added
inventory-notice-saved = Saved
inventory-notice-retired = Item retired
inventory-notice-restored = Item restored
inventory-bulk-move = Move to a room
inventory-bulk-condition = Change the condition
inventory-bulk-retire = Retire
inventory-notice-changed = Items changed: { $count }
inventory-save = Save
inventory-retire = Retire
inventory-retire-effect = For an item that is broken, lost or given away. Its number and history stay.
inventory-restore = Restore
inventory-reason = Reason
inventory-retired-note = This item is retired
inventory-history = History
inventory-error-number = Enter a whole number from { $min } to { $max }
inventory-error-taken = This number is taken
inventory-error-quantity = Enter a quantity from { $min } to { $max }
inventory-error-type = Enter the type, { $max } characters at most
inventory-error-note = The note is { $max } characters at most
inventory-error-contact = Do not put an email address or a phone number here
inventory-error-room = Choose a room from the list
inventory-error-condition = Choose good or needs repair
inventory-error-reason = Give a reason of 3 to 200 characters
audit-action-inventory-item-created = Inventory item added
audit-action-inventory-item-updated = Inventory item updated
audit-action-inventory-item-retired = Inventory item retired
audit-action-inventory-item-restored = Inventory item restored
audit-field-item-number = Number
audit-field-type = Type
audit-field-room = Room
audit-field-needs-repair = Needs repair
audit-field-note = Note
audit-value-yes = Yes
audit-value-no = No


# 022 FR-014: the empty right pane of a list and detail layout on a tablet.
master-detail-choose = Choose an item in the list to see its details.
# 017 iPhone: UX audit of 2026-12-12
tuition-payment-uncertain = We are not sure the payment was recorded. Check the account before trying again.
tuition-payment-check = Check the account
tuition-statement-empty = No statement: no charges or payments in your name.
register-scope-daily = Daily register
check-in-explain = Point the camera at the student card’s code.
check-in-when = Scanning requires a connection. Manual marking is also available.
family-today-group = { $group } session

## 023 — Desktop installation
email-invitation-google-play = Manbitna for Android is available on Google Play.
email-invitation-app-store = Manbitna for iPhone is available on the App Store.
email-invitation-both-stores = Manbitna for phones is available on Google Play and the App Store.
school-native-title = Manbitna for your phone
school-native-preview = Coming soon. You can keep using your browser for now.
school-native-android-soon = Coming soon to Google Play
school-native-iphone-soon = Coming soon to the App Store
school-native-intro = After installing, sign in with the same email address to access your school.
school-native-android = Get it on Google Play
school-native-iphone = Download on the App Store

email-invitation-install = After activating your account, you can install the school app on your computer and open it from its icon without remembering the web address.
school-install-title = Open your school in one click
school-install-intro = Install your school on this computer and open it with one click.
school-install-safari-hint = In Safari, choose File, then Add to Dock.
school-install-action = Install app
school-install-later = Later
attendance-cards-print = Print student cards
attendance-card-qr = Student card QR
attendance-cards-unavailable = Printing attendance cards is currently unavailable.
register-scanned-flag = Scanned

attendance-card-my = My attendance card
attendance-card-show-hint = Show this QR code to your teacher or school staff.
attendance-card-not-available = Your attendance card is currently unavailable.

groups-field-year = Academic year
groups-filter-all-years = All academic years
groups-field-active-from = First active day (optional)
groups-field-active-until = First day inactive (optional)
groups-error-activity-period = Use dates within the academic year. The last active day must fall before the first inactive day.
calendar-error-year-excludes-groups = Some groups would fall outside the new academic year dates.
profile-photo-optional = Profile photo (optional)
profile-photo-change = Change the photo
profile-photo-save = Save photo
profile-photo-remove = Remove photo
profile-photo-invalid = This image could not be used. Choose another still photo.
profile-photo-unavailable = The photo could not be saved or loaded right now. Try again.

attendance-card-label = Student card
attendance-card-provider = Manbitna

# Office rail and return destinations (feature 027)
nav-section-office = Office
nav-section-daily = Daily follow-up
nav-section-planning = Planning
# 033: the School tab, its sections and its favourites row.
nav-school = School
nav-section-attendance = Attendance
nav-section-finance = Finance
school-search-services = Search services
school-search-people = Find a person
school-search-people-detail = Students, families and staff
school-search-none = No results
school-favourites = Favourites
nav-section-comms = Communication and administration
nav-sessions-search = Session search
nav-sessions-short = Sessions
nav-late-short = Late
nav-group-week = Group week
nav-group-week-short = Group week
return-home = Back to home
return-late-registers = Back to late registers
return-today = Back to today’s sessions
return-sessions = Back to today
return-timetables = Back to the weekly timetable
return-group-week = Back to the group week

# Group week picker (feature 027)
groups-pick-week = Choose a group to see its week.

# Office home (feature 027)
home-quick-title = Quick tasks
home-quick-group = Open a group
home-quick-week = Week timetable

# Office session rows (feature 027)
office-register-upcoming = Not started yet
office-open-session = Open session
office-col-register = Register

# Office today (feature 027)
today-overdue = { $count } overdue attendance registers to review.
today-overdue-none = No overdue registers. Every register that was due has been sent.
today-search-other-day = Search another day
today-summary = Summary of the day
today-recent-entrances = Recent entrances
today-recent-entrances-empty = No entrance recorded yet.

# Late registers (feature 027)
outstanding-range-label = Period
outstanding-range-today = Today
outstanding-range-week = Last { $days } days
outstanding-range-custom = Choose a period
outstanding-range-day = Period: { $date }
outstanding-range = Period: { $from } to { $to }
outstanding-range-invalid = Invalid period: pick a start before the end, within { $max } days. The last { $days } days are shown.
outstanding-total = Overdue registers: { $count }
outstanding-reminded-total = Teachers reminded: { $count }
outstanding-reminded = Reminded
outstanding-reminded-at = { $when }
outstanding-empty-period = No overdue registers in this period. Every register that was due has been sent.
outstanding-col-progress = Progress
outstanding-review-title = Review the reminder
outstanding-review-to = Teacher who will receive it
outstanding-review-message = Message
outstanding-review-note = The reminder does not mark or submit the register.
outstanding-review-send = Send the reminder

# Session search (feature 027)
sessions-search-label = Group or teacher
sessions-search-more = Search by room or status
sessions-reset = Reset the search
sessions-result-count = Sessions: { $count }
sessions-no-results = No session matches this search.
sessions-no-results-detail = Change the date or the word, or reset to see today again.

# office home as in the mockup (feature 027)
home-quick-enrol-hint = Open a new file
home-quick-group-hint = Roster and timetable
home-quick-week-hint = Times for every group
home-open-details = View details
home-day-hint = Choose a group to open its session and register.
home-fees-clear = No overdue fees.

# office pages as in the mockup (feature 027)
outstanding-sub = Sessions that have ended and whose register the teacher has not sent appear here.
outstanding-col-reminder = Reminder
outstanding-foot = The reminder reaches the teacher only. The register stays here until it is sent.
today-hint = Choose “Open session” to see the roster and record attendance.
sessions-sub = Choose the period or type a group or teacher name.

# today panel title (feature 027)
today-panel-title = Today's sessions ({ $count })

# Office home fees panel (feature 027) (feature 027)
home-fees-title = Tuition fees
home-fees-collected-month = Collected this month
home-receipts-today = Received today
home-receipts-none = Nothing received today.

# 027: card scanners (entrance and class)
scan-entrance-title = Scan cards at the entrance
scan-entrance-auto = Session chosen automatically
scan-class-title = Scan cards of group
scan-open-action = Scan student cards
scan-start = Start scanning
scan-stop = Stop scanning
scan-frame-hint = Place the card inside the frame
scan-camera-label = Camera
scan-sound = Sound
scan-online = Online
scan-offline = No connection. Nothing is recorded until it is back.
scan-pending = Not confirmed yet. Checking without recording twice.
scan-denied = The camera is blocked. Allow it in the browser settings, then press Start.
scan-unsupported = This device or browser cannot scan with the camera. Use another device, or finish the register by hand if you are allowed to.
scan-busy = The camera is in use by another app or unavailable.
scan-ready = Camera ready
scan-stopped = Scanning stopped
scan-retry = Try again
scan-result-accepted = Marked present
scan-result-invalid = Unknown card
scan-result-not-on-roster = Card is not on this session’s list
scan-result-no-session = No session available for this card
scan-result-closed = Session cancelled or register already submitted
scan-result-recorded = Card or status already recorded
scan-result-choose = Which session is the pupil attending?
scan-result-stale = The available sessions changed. Choose again.
scan-result-disabled = Card scanning is switched off at this school
scan-result-not-authorised = You are no longer allowed to scan cards
scan-choice-dismiss = Dismiss without recording
scan-class-closed = Scanning ended at { $time }. You can finish the register by hand.
scan-class-not-open = Scanning opens at { $time }.
scan-class-cancelled = The session is cancelled. Scanning is not possible.
scan-class-submitted = The register was already submitted. Scanning is not possible.
scan-manual-fallback = Finish the register by hand
scan-recent-title = Recent entrances
scan-recent-count = Cards: { $count }
scan-recent-empty = No scans yet
scan-recent-open = Open session

# Office session page and register (feature 027 view 10) (feature 027)
session-title = Session { $group }
session-manage = Manage session
session-roster-title = Student list
session-upcoming-note = The session has not started. The list is read-only until the session time.
session-cancelled-title = Session cancelled
session-cancelled-text = No attendance is taken and no absence is counted.
session-cancel-reason-office = Cancelled by the office.
session-cancel-reason-teacher_absence = Cancelled for the teacher's absence.
session-scan-opens = Card scanning opens at { $time }.
session-scan-closed = Scanning ended at { $time }. You can finish the register by hand.
register-review-open = Review and send
register-review-title = Review the register before sending
register-review-exceptions = Exceptions
register-review-none = No exceptions: everyone is present.
register-review-unmarked = Not marked yet: { $count }. Mark them before sending.
register-review-confirm = Confirm and send
register-review-back = Back to editing
register-origin-entrance = Card at the entrance
register-origin-session = Card in the session
register-origin-manual = By hand
register-origin-title = How it was recorded

# Office register facts (feature 027) (feature 027)
records-scope = Register type

# weekly overview (feature 027)
tt-overview-count =
    { $count ->
       *[other] { $count } sessions
    }
tt-overview-details = Show names
tt-overview-hint = Choose a time to see the sessions held together.
tt-overview-hint-open = Choose a session to open it.
tt-overview-hint-empty = No sessions this week.
tt-overview-pick-title = Sessions on { $day }
tt-overview-cancelled = Cancelled
tt-overview-group-week = Group timetable
tt-overview-groups = View a group's timetable
tt-overview-today = Today
tt-overview-title = { $count } across { $groups }
tt-overview-more = Drafts and upcoming timetables
tt-overview-past = Past timetables and publication log
scan-offline-state = Offline
scan-sound-on = Sound on
scan-sound-off = Sound off
scan-recent-title-class = Recent scans
scan-class-progress = Attendance recorded for { $marked } of { $total }
scan-next-ready = Ready for the next card
scan-choose-body = Nothing is recorded yet. Choose one session.

# session dialog (feature 027)
session-stale = The session changed since this page opened. Check its current state and try again.
session-apply-note = The change applies to this session only, not the recurring timetable, and stays on record with its reason.
session-apply-confirm = Confirm the change
session-changed-notice = The change was applied to the session.

# group week (feature 027)
subject-week-no-class-today = No session today for this group. Choose a session of the week to open its details and register.

# session state (feature 027)
session-upcoming-title = The session has not started
session-no-teacher = No teacher
session-no-room = No room

# school messages (US4) (feature 027)
inbox-empty-received = No incoming messages
inbox-empty-received-hint = Notices addressed to you appear here. To see what you sent to families, open Sent.
inbox-empty-sent = No notice sent yet
inbox-empty-sent-hint = Notices you sent appear here with read status. Start with a new draft.
inbox-empty-archived = The archive is empty
inbox-empty-archived-hint = Archived notices move here and stay readable.
inbox-empty-drafts-hint = Notices you have not sent are kept here so you can finish them.
inbox-open-sent = Open Sent
inbox-open-received = Open Inbox
inbox-open-drafts = Open Drafts
inbox-settings-below = Message and alert settings
inbox-review-title = Review before sending
inbox-school = School
inbox-edit-notice = Edit the notice

# group page (US4) (feature 027)
groups-info-title = Group information
groups-current-teacher = Responsible teacher
groups-no-teacher = No teacher assigned at the moment.
groups-manage = Manage group
groups-manage-hint = Name, capacity, teacher assignment and archiving. Everyday roster work stays above.
groups-choose-other = Choose another group
groups-days-none = No sessions scheduled soon
groups-roster-search = Search by student name

# calendar (US4) (feature 027)
calendar-year-edit = Edit the year
calendar-state-current = Current
calendar-state-upcoming = Upcoming
calendar-state-past = Past

# group week (US4) (feature 027)
groups-back-to-group = Back to the group

# threads empty (US4) (feature 027)
inbox-empty-threads-hint = Private conversations with families and staff appear here. Start one from a student record or by replying to a notice.

# group week view 7 (feature 027)
schedule-week-prev-label = Previous week
schedule-week-this-label = This week
schedule-week-next-label = Next week

# membership review (US4) (feature 027)
groups-review-title = Review before confirming
groups-review-pupil = Pupil
groups-review-group = Group
groups-review-back = Back
groups-review-confirm-transfer = Confirm transfer
groups-review-confirm-end = Confirm end of membership
groups-review-transfer-effect = Membership in { $from } ends and membership in { $to } starts on { $date }. Other groups stay as they are and the earlier record is kept.
groups-review-end-effect = Membership in { $group } ends on { $date }. The earlier record is kept.

# compose title (US4) (feature 027)
item-title-label = Title (optional)
item-title-hint = The title shows on lock screens and in email. Leave private details out of it.
inbox-title-hint = The first line of the text is the notice’s title in the review.

# Receipts (006, receipts milestone). The layout is the one approved on 2026-12-15.
receipt-number = Receipt no.
receipt-pupil = Pupil's full name
receipt-group = Group
receipt-received-from = Received from
receipt-tuition-month = Tuition for { $month } { $year }
receipt-tuition-month-label = Tuition for
receipt-charge-label = Description
receipt-amount-paid = Amount paid
receipt-amount-words = Amount in words
receipt-words-phrase = { $words }
receipt-payment-date = Payment date
receipt-payment-method = Payment method
receipt-reference = Reference
receipt-signature = Signature and stamp
receipt-copy-mark = COPY
receipt-reversed-mark = REVERSED
receipt-reversed-on = Reversed on { $date }
receipt-replaced-by = Replaced by receipt no. { $number }
receipt-credit = Unapplied credit
receipt-total-received = Total received
receipt-col-pupil = Pupil
receipt-col-charge = Charge
receipt-col-amount = Amount
receipt-caption = Receipt lines
receipt-phone = Phone
receipt-email = Email
receipt-title = Receipt no. { $number }
receipt-print = Print receipt
receipt-view = View receipt
receipt-endorsement = Issued with Manbitna
receipt-continued = Continued
receipt-print-original-hint = The first print at the desk is the original, every later print is a copy.
tuition-receipt-number = Receipt no.
tuition-receipt-none = No receipt
tuition-legal-identifiers = Details printed on receipts
tuition-legal-label = Label
tuition-legal-value = Value
tuition-legal-hint = For example the tax number or the trade register number. Up to five lines, printed as they are on every new receipt.
tuition-legal-saved = The receipt details are saved.
tuition-legal-error = Enter a label and a value together, up to five lines.

# Feature 029: student progress.
progress-open = Progress
progress-month = { $month } { $year }
progress-absence = Absences
progress-open-report = Open report
progress-deducted = Points deducted
progress-deducted-help = Only unexcused absences take points away. Memorisation and repetition are not affected.
progress-absent-days = Days absent
progress-absence-value = { $unexcused } unexcused · { $excused } excused
progress-memorization = Memorization
progress-mark-value = { $mark } out of { $max }
progress-no-mark = Not assessed
progress-repetition = Repetition
progress-repeat-value = { $done } of { $target }
progress-unassigned = Not assigned
progress-lessons = Recitations
progress-empty = No recitations recorded yet.
progress-add = Record a recitation
progress-save = Save
progress-date = Date
progress-kind = Kind
progress-kind-new = New memorization
progress-kind-recent = Recent review
progress-kind-distant = Distant review
progress-passage = Passage
progress-page = Page
progress-page-help = A page of the Warsh mushaf, or choose the surah and verses below.
progress-surah = Surah
progress-surah-none = None
progress-from = From verse
progress-to = To verse
progress-verse-one = { $surah } { $from }
progress-verse-range = { $surah } { $from } – { $to }
progress-verse-across = { $surah } { $from } – { $other } { $to }
progress-passage-page = Page { $page } · { $range }
progress-mark = Memorization mark out of { $max }
progress-mark-short = Mark
progress-mark-help = Leave empty if you did not assess the passage.
progress-slips = Errors and prompts
progress-slips-value = { $errors } errors · { $prompts } prompts
progress-errors = Errors
progress-prompts = Prompts
progress-target = Repetitions assigned
progress-target-help = Enter zero if you assign no repetitions.
progress-count = Number of repetitions
progress-count-help = To take some back, enter a negative number and a reason.
progress-add-practice = Add repetitions
progress-corrected = Corrected
progress-correct = Correct this recitation
progress-reason = Reason
progress-void = Void this recitation
progress-void-effect = It no longer counts in any result and stays in the history.
progress-notice-recorded = Recitation recorded.
progress-term-of-year = { $label } · { $year }
progress-period-label = Period
progress-period-month = Month
progress-period-term = Term
progress-period-year = Year
progress-period-earlier = Previous period
progress-period-later = Next period
progress-period-before = Previous: { $period }
progress-no-period = The school has no term or year for this date.
progress-absence-deducted = { $days } · points deducted: { $shown }
progress-note = Teacher’s note
progress-feedback = Feedback
progress-home-activity = To practise at home
progress-note-empty = No note for this period.
progress-note-write = Write the term’s note
progress-notice-noted = The note was saved.
progress-error-note-long = No more than { $max } characters.
progress-error-note-empty = Write the feedback or an activity.
progress-print-action = Print
progress-print = Printable report
progress-print-more = And { $shown } more.
progress-result = Result
progress-this-period = This period
progress-pupil = Pupil
progress-roster = Group progress
progress-roster-empty = No pupil matches.
progress-filter-label = Show
progress-filter-all = All pupils
progress-filter-incomplete = Practice incomplete
progress-filter-absent = Absent twice or more
progress-goals = Goals
progress-goals-empty = No goal for this kind of period.
progress-goals-set = Set goals
progress-goal-new = New passages
progress-goal-revision = Revision passages
progress-goal-line = {$label}: {$done} of {$target}
progress-awards = Recognition
progress-awards-empty = Nothing earned in this period yet.
progress-award-attendance = Attendance star
progress-award-juz = Keeper of a juz
progress-award-revision = Revision champion
progress-award-flawless = Flawless recitation
progress-award-progress = Notable progress
progress-certificate = Certificate of recognition
progress-certificate-to = Awarded to
progress-notice-goals = Goals saved.
progress-filter-homework = Homework missing
progress-view-attention = Needs attention
progress-view-repetition = Missing repetition
progress-homework = Homework
progress-homework-empty = No homework in this period.
progress-outstanding = Outstanding
progress-subject-count = {$subject}: {$done} of {$all} handed in
progress-exercises = Exercises
progress-exercises-empty = No exercise yet.
progress-exercise = Exercise
progress-exercise-add = New exercise
progress-subject = Subject
progress-due = Due date
progress-handed-in = Handed in
progress-not-handed-in = Not handed in
progress-all-handed-in = Everyone has handed it in.
progress-none-handed-in = Nobody yet.
progress-record-handins = Record as handed in
progress-undo-handin = Undo hand-in
progress-withdraw = Withdraw exercise
progress-withdraw-effect = It leaves every report. The record is kept.
progress-notice-homework = Saved.
recitation-title = Group recitation
recitation-save = Save and next
recitation-recorded = Recorded
recitation-errors = Errors
recitation-prompts = Prompts
recitation-previous = Previous passage
recitation-next = Next passage
recitation-no-passage = No passage chosen
recitation-again = Record another passage
recitation-show-date = Show date
recitation-reused = This recitation was already recorded with other values. Check it, then correct it from the pupil’s page.
# The apps, when a write did not reach the school (FR-036).
recitation-not-saved = Not saved. Check the connection, then send again.
recitation-resend = Send again
progress-absence-days = { $count ->
    [one] { $shown } day
   *[other] { $shown } days
}
progress-absence-detail = Points deducted: { $shown }
progress-goal-reached = { $label } · goal reached
progress-error-exercise-title = Enter a title of at most 120 characters.
progress-error-subject = Enter a subject of at most 60 characters.
progress-error-due = Choose a due date.
progress-settings = Absence deduction
progress-deduction = Points per unexcused day
progress-deduction-help = From 0 to { $max }. Excused days cost nothing.
progress-error-deduction = Enter a whole number from 0 to { $max }.
progress-notice-settings = The deduction was saved.
progress-notice-corrected = Correction saved.
progress-notice-voided = Recitation voided.
progress-notice-practised = Repetitions recorded.
progress-error-passage = Give a valid page, or a surah and valid verses, not both.
progress-error-date = The date is invalid or in the future.
progress-error-absent = The pupil is recorded absent that day.
progress-error-kind = Choose a kind.
progress-error-mark = A mark from { $min } to { $max }.
progress-error-slips = A number from { $min } to { $max }.
progress-error-target = A number from { $min } to { $max }.
progress-error-count = The total cannot pass the repetitions assigned or go below zero.
progress-error-reason = Give a reason of { $min } to { $max } characters.
progress-destinations = Progress
progress-report = Summary
progress-map-memorization = Memorization
progress-map-repetition = Repetition
progress-unit = Learning unit
progress-units-small = Surahs, verses and pages
progress-unit-scope = The choice applies to this pupil’s memorization and repetition. Earlier assignments keep their passages.
progress-unit-view-only = This only changes what you see. The teacher or the school sets the learning unit.
progress-unit-example = Example from the map
progress-unit-jump = Start from the short surahs · hizb 60
progress-unit-current = Learning unit: { $unit }
progress-unit-change = Change the unit
progress-unit-size = Verses per group
progress-unit-size-help = Used for groups of verses. The last group stops at the end of the surah.
progress-unit-preview = Show an example
progress-unit-apply = Apply to this pupil
progress-unit-missing = Learning unit not set
progress-unit-missing-map = Unit not set · map shown by page
progress-start = Starting surah
progress-start-verse = Starting verse
progress-group-missing = Pupils without a learning unit: { $shown }
progress-group-apply = Apply to those without one
progress-notice-group-unit = The unit was applied to the pupils who had none.
progress-unit-surah = Whole surah
progress-unit-verses = Verses in groups of { $shown }
progress-unit-page = Page
progress-unit-eighth = Eighth of a hizb
progress-unit-quarter = Quarter of a hizb
progress-unit-half = Half of a hizb
progress-unit-hizb = Whole hizb
progress-unit-choice-surah = Whole surah
progress-unit-choice-verses = Part of a surah
progress-unit-choice-page = Page
progress-unit-choice-eighth = Eighth of a hizb
progress-unit-choice-quarter = Quarter of a hizb
progress-unit-choice-half = Half of a hizb
progress-unit-choice-hizb = Whole hizb
progress-short-surahs = Short surahs of hizb { $hizb }
progress-view-change = Change the view
progress-preview = Preview
progress-example = Example
progress-preview-only = This preview changes nothing for anyone else.
progress-preview-back = Return to the teacher’s setting
progress-juz-label = The 30 juz
progress-division = Hizb division
progress-division-help = Each cell is one eighth. Choose a group to see its passage.
progress-log-mark = Memorization { $mark } of { $max }
progress-log-repeat = Repetition { $done } of { $target }
progress-log = Recitation log
progress-log-all = All passages ({ $count })
progress-done-actual = Repetitions done
progress-done-counted = Repetitions counted
progress-counting-rule = Repetitions count up to each passage’s target. One passage never makes up for another.
progress-map-help = Choose a juz number to see its passages · Warsh reading
progress-juz-previous = Previous juz
progress-juz-next = Next juz
progress-juz-choose = Choose the juz
progress-title-juz = Juz { $number }
progress-juz-name = Juz { $number }: { $state }
progress-hizb-label = The two hizb of the juz
progress-title-surah = Surah { $surah }
progress-title-page = Page { $page }
progress-title-eighth = Eighth { $number } · hizb { $hizb }
progress-title-quarter = Quarter { $number } · hizb { $hizb }
progress-title-half = Half { $number } · hizb { $hizb }
progress-title-hizb = Hizb { $hizb }
progress-state-untouched = Not started
progress-state-learning = Learning
progress-state-revision = Needs revision
progress-state-memorized = Memorized
progress-state-mastered = Mastered
progress-repeats-unassigned = Not assigned
progress-repeats-pending = Pending
progress-repeats-partial = Partly done
progress-repeats-complete = Complete
progress-memorized-total = Memorized
progress-period-total = Period total
progress-total-line = Period total: { $value }
progress-hizb-memorized = This hizb: { $done } of { $total } memorized
progress-hizb-repeated = This hizb: { $value }
progress-next = Next unfinished passage
progress-plan = Recitation plan
progress-revise = Suggested revision
progress-days-since = { $count ->
    [one] One day since the last recitation
   *[other] { $shown } days since the last recitation
}
progress-verse-rest = { $verse } (rest)
progress-verse-start = { $verse } (beginning)
progress-passage-other = Choose another passage
progress-notice-unit = The learning unit was changed.
progress-no-absence = No absence this month.
progress-excused = Excused absence
progress-unexcused = Unexcused absence
progress-sources = Divisions and licences
progress-scheme = Eighths that begin inside a verse
progress-scheme-help = Readings follow Warsh. These eighths share a verse with the one before; each shows the rest of it.
progress-starts-inside = { $surah }, inside verse { $verse }
progress-licences = Licences
progress-credit-eighths = Eighth boundaries: Noureddine El-Ahmadi, ma-mushaf-muhammadi-data v1.0.0 (2026), licensed CC BY 4.0, converted here to verse numbers and positions.
progress-credit-pages = Pages, hizb and surahs: quran-meta 7.1.0 by Quran-Center, MIT licence.
audit-action-progress-lesson-corrected = Recitation corrected
audit-action-progress-lesson-voided = Recitation voided
audit-action-progress-practice-reversed = Repetitions taken back
audit-action-progress-unit-changed = Learning unit changed
audit-action-progress-settings-changed = Absence deduction changed
audit-action-progress-exercise-withdrawn = Exercise withdrawn
audit-action-progress-handin-reversed = Hand-in reversed
audit-action-progress-goals-changed = Goals changed
audit-field-learning-unit = Learning unit
audit-field-verse-group-size = Verses per group
audit-field-absence-deduction = Points per unexcused day
audit-field-lesson-passage = Passage
audit-field-lesson-date = Date
audit-field-lesson-kind = Kind
audit-field-memorization-mark = Mark
audit-field-lesson-errors = Errors
audit-field-lesson-prompts = Prompts
audit-field-repetitions = Repetitions

# Suggestion box (030).
suggestions-title = Suggestion box
suggestions-col-sender = Sender
suggestions-one = Suggestion
suggestions-prompt = { $gender ->
    [female] What would you improve?
   *[male] What would you improve?
}
suggestions-field = Your suggestion
suggestions-privacy = The school’s directors see your name and suggestion. So can Manbitna support when it helps the school.
suggestions-warning = Do not name pupils or give personal details. For urgent matters, contact the school directly.
suggestions-send = Send suggestion
suggestions-sent = Your suggestion reached the directors
suggestions-mine = My suggestions
suggestions-empty = No suggestions here
suggestions-more = More
suggestions-unseen = New answer
suggestions-state-received = Received
suggestions-state-review = Under review
suggestions-state-adopted = Adopted
suggestions-state-deferred = Deferred
suggestions-open = Awaiting a decision
suggestions-answered = Answered
suggestions-reply = The school’s answer
suggestions-start-review = Start review
suggestions-decide = Decision
suggestions-correct = Correct the decision
suggestions-decision = Decision
suggestions-explanation = What will change? Or why is it deferred?
suggestions-correction-reason = Reason for the correction
suggestions-save = Send decision
suggestions-decision-saved = The decision was sent to the author
suggestions-stale = This suggestion changed since you opened it. Check its current state and try again.
suggestions-who = Who can send a suggestion
suggestions-who-teachers = Teachers with a teaching or cover assignment always can.
suggestions-who-staff = Office staff
suggestions-who-guardians = Guardians
suggestions-who-save = Save
suggestions-who-saved = Choice saved
suggestions-reason = Reason for the change
suggestions-error-text = Write 1 to 1000 characters.
suggestions-error-explanation = Write an explanation of 1 to 1000 characters.
suggestions-error-reason = Give the reason.
audit-action-suggestion-participation-changed = Changed who can send suggestions

## 028 mobile redesign
nav-timetable = Timetable
more-search-hint = Search services
more-no-results = No results
more-clear-search = Clear search
today-sessions-title = Today's classes
fees-follow-up-title = Fee follow-up
week-schedule-title = Weekly timetable
school-messages-title = School messages
absent-today-title = Absent today
home-running-title = Happening now
home-running-tag = Now
home-running-until = Until { $time }
home-registers-done = Completed registers
home-registers-done-count = { $done } of { $expected }
home-running-count =
    { $count ->
        [one] { $count } class now
       *[other] { $count } classes now
    }

# 028: office attendance screens on the phones.
home-overdue-ended = Classes ended at { $time }
home-review = Review
today-all-covered = Every class has a teacher
today-earlier = Earlier classes
session-upcoming = Upcoming
outstanding-open = Open register
outstanding-late-count = Overdue: { $number }
outstanding-remind-send = Send reminder
week-today = Today
week-published = Published
week-no-sessions = No classes on this day
week-back-to-today = Back to today
week-warnings = Planning warnings
week-warnings-count = Warnings: { $number }
week-warnings-note = The timetable can be saved and published with these warnings.
week-year-published = School year { $year } · published on { $date }
more-people-search = Find a person
more-people-search-detail = Pupils, families and staff
register-not-open-yet = Attendance is not open yet.
register-roster-title = Pupil list
home-overdue-count =
    { $count ->
        [one] { $count } register to complete
        *[other] { $count } registers to complete
    }
sessions-count =
    { $count ->
        [one] { $count } class
        *[other] { $count } classes
    }
register-pupils-count =
    { $count ->
        [one] { $count } pupil
        *[other] { $count } pupils
    }
register-title = Attendance

# 028: messages, composer and recipient picker.
inbox-options = Options
inbox-announcements = Announcements
inbox-choose-recipients = Choose recipients
inbox-change-recipients = Change recipients
inbox-confirm-selection = Confirm selection
inbox-search-recipients = Search by name
inbox-back-to-received = Back to inbox

# 028: messages review action.
inbox-review-action = Review

# 028 (iPhone): composer review, fee statement and groups.
inbox-review-notice-title = Review the notice

# 028: fee follow-up.
tuition-no-match = No fees match this search

# 028: late scan context (FR-027).
scan-late = The class ended at { $time }. A scan still records attendance in this register.
scan-late-no-alert = The class ended at { $time }. A scan still records attendance, but no arrival alert will be sent.

# 028: groups list.
groups-totals = { $groups } groups · { $seats } seats taken
groups-search-or-teacher = Search by group or teacher
suggestions-board-title = School suggestions
suggestions-directors-only = Directors only
suggestions-oldest-first = Oldest first
suggestions-newest-first = Latest decision first
suggestions-follow-up = Follow up
suggestions-private-reply = The reply goes to the author and the school directors. Manbitna support can also read it when it helps the school.
suggestions-action-adopt = Adopt the suggestion
suggestions-action-defer = Defer
suggestions-adopt-note = Adopting is a commitment to carry the idea out. Explain the next step.
suggestions-defer-note = Tell the author why it is deferred.

# 028: pupil profile.
students-tab-manage = Manage
group-next-lessons = Upcoming classes
students-photo-action = Change photo
students-attendance-register = Attendance record
subject-timetable-action-pupil = Pupil timetable
students-tab-brief = Summary
students-tab-family = Family
calendar-programmes-title = Study programmes
calendar-programme-different-days = Choose different days
calendar-programme-days-required = Choose at least one day.
calendar-programme-save = Save programme
tuition-school-total = Total remaining for the school
tuition-summary-overdue-part = of which overdue
tuition-student-file = Pupil record
groups-no-match = No group matches this search
inbox-new-announcement = New announcement

# 028: scanner on the phone.
nav-scan = Scan
scan-camera-denied = Camera access is off. Allow it in the phone settings, or complete the register by hand.
scan-camera-denied-entrance = Camera access is off. Allow it in the phone settings.
scan-open-settings = Open settings
scan-open-registers = Open today’s registers
scan-camera-missing = This phone has no camera. Complete the register by hand.
scan-camera-failed = The camera did not start.
scan-camera-switch = Switch camera
scan-reconcile = Check the result

## 028 iPhone scanner (wave B)
scan-attendance = Scan attendance
scan-this-class = Scan cards for this class
home-start-attendance = Start attendance
register-remaining-of = { $remaining } of { $total } left

## 028 iPhone wave C
register-mark-rest = Mark the rest present
scan-late-no-alert-manual = The class ended. You can scan without an arrival alert being sent, or complete the register by hand.

# 028: group page.
groups-lessons-title = Upcoming lessons
groups-lessons-empty = No lessons in the next two weeks
# Feature 031: school conversations
conversations-title = Chats
conversations-nav = Chats
conversations-create = Create
conversations-new-group = New group
conversations-new-notice = New notice
conversations-filter-private = Private
conversations-filter-button = Filter
conversations-filter-unread-only = Unread
conversations-filter-enquiries = Office enquiries
conversations-filter-handover = Waiting to be taken over
conversations-search-conversations = Conversations
conversations-search-people = People you can write to
conversations-search-messages = Messages
conversations-older = Show older
conversations-kind-room = Group
conversations-kind-discussion = Official discussion
conversations-kind-thread = Earlier thread
conversations-search-placeholder = Search conversations
conversations-search-empty = No results
conversations-filter-all = All
conversations-filter-notices = Official discussions
messages-announcements = Announcements
conversations-filter-groups = Groups
conversations-empty = No conversations yet
conversations-empty-chat = Start the conversation
conversations-empty-discussion = Be the first to ask a question
conversations-tab-discussion = Discussion
conversations-tab-private = Private reply
conversations-private-only = This notice allows private replies only.
conversations-private-to = Private conversation with
conversations-private-warning = Other recipients cannot see your reply. School leadership may review the thread with a logged reason visible to you.
conversations-public-warning = All eligible notice recipients see this reply. Avoid sharing personal information.
conversations-guardian-warning = Use public replies for shared information only and avoid posting personal details.
conversations-guardian-label = Guardian
conversations-direct-new = New message
conversations-direct-private = A private conversation between you two. The administration opens it only with a recorded reason, which you both see.
conversations-direct-readonly = Messages can no longer be sent here. Earlier messages stay visible.
conversations-direct-not-joined = Not joined yet
conversations-direct-call = Call
conversations-write = Message
conversations-write-guardian = Message guardian
conversations-profile = Profile
conversations-direct-search = Search by name
conversations-direct-staff = School staff
conversations-direct-guardians = Guardians
conversations-direct-none = No one you can write to has that name
conversations-direct-more = The list is longer. Type a name to search.
conversations-direct-not-joined-error = This person has not joined yet, so you cannot write to them.
conversations-review-notice = The administration read this conversation: { $actor } · { $when } · Reason: { $reason }
conversations-direct-reports = Reports on private conversations
conversations-direct-review = Read the conversation
conversations-direct-review-reason = Reason for reading
conversations-direct-review-warning = Your reason is recorded and shown to both people.
conversations-direct-report-reviewed = Handled
conversations-direct-report-dismissed = Dismiss report
conversations-direct-reports-empty = No open reports
conversations-direct-report-closed = Report closed
conversations-direct-review-upto = Messages up to the time of this reading
conversations-official-answer = Official answer
conversations-useful = Useful
conversations-like = Like
conversations-reply = Reply
conversations-quote = Quote
conversations-replying-to = Replying to
conversations-cancel = Cancel
conversations-send-chat = Send
conversations-send-public = Post to discussion
conversations-send-private = Send privately
conversations-placeholder-chat = Write a message to the group…
conversations-placeholder-question = Ask a question or join the discussion…
conversations-placeholder-answer = Write your reply…
conversations-placeholder-private = Write a private message…
conversations-mute = Mute alerts
conversations-unmute = Unmute alerts
conversations-muted = Muted
conversations-pinned = Pinned
conversations-pin = Pin
conversations-unpin = Unpin
conversations-close = Close discussion
conversations-reopen = Reopen discussion
conversations-archive = Archive
conversations-closed-banner = Discussion is closed. You can still send a private reply.
conversations-paused-banner = Posting is paused until an active staff moderator is assigned.
conversations-archived-banner = This conversation is archived and read-only.
conversations-disabled-banner = School settings have paused new shared posts here; authorised history remains readable.
conversations-report = Report
conversations-report-reason = Reason for report
conversations-report-sent = Report sent to moderators
conversations-reports-title = Open reports
conversations-hide = Hide post
conversations-hide-reason = Reason for hiding
conversations-hidden-placeholder = This post was hidden by a moderator.
conversations-correct = Correct
conversations-correction-label = Correction to an earlier post
conversations-correction-reason = Reason for correction
conversations-moderator = Moderator
conversations-assign-moderator = Change moderator
conversations-members-count = participants
conversations-unread = Unread
conversations-poll-create = Create poll
conversations-poll-question = Poll question
conversations-poll-option = Option
conversations-poll-votes = Votes
conversations-poll-vote-hint = Choose one option (you can change your vote while open)
conversations-room-name = Group name
conversations-room-purpose = Group purpose
conversations-room-segments = Choose one or more segments
conversations-seg-all-staff = All school staff
conversations-seg-teachers-only = School teachers
conversations-seg-group-teachers = Group teachers
conversations-seg-group-guardians = Group guardians
conversations-seg-committee = Named committee members
conversations-preview-reach = Unique recipients
conversations-preview-btn = Preview reach
conversations-create-btn = Create group
conversations-new-title = New message
conversations-new-notice-hint = An official message from the school to the people you choose; replies stay private
conversations-new-discussion-hint = An announcement its recipients can discuss
conversations-new-discussion-off = Discussions are turned off for the school.
conversations-new-group-hint = A group chat to coordinate with its members
conversations-audience-search = Search a class or a staff member
conversations-audience-school = Whole school
conversations-audience-guardians = Class guardians
conversations-audience-teachers = Class teachers
conversations-audience-chosen = Selected: { $n }
conversations-audience-of = { $done } of { $total }
conversations-audience-select-all = Select all
conversations-audience-clear-all = Clear all
conversations-audience-all-classes = All classes
conversations-audience-remove = Remove { $label }
conversations-audience-none = No audience chosen yet
conversations-policy-label = Notice reply policy
conversations-policy-private-only = Private replies only (default)
conversations-policy-discussion = Recipient discussion plus private reply
conversations-settings-title = Conversation settings
conversations-settings-group-chat = Enable group chat
conversations-settings-discussions = Enable public notice discussions
conversations-settings-reason = Reason for change
conversations-settings-saved = Conversation settings saved
conversations-pending = Sending…
conversations-failed = Send failed
conversations-retry = Retry
conversations-refresh = Refresh
conversations-live-connected = Live updates on
conversations-live-offline = Manual refresh
conversations-error-invalid = Check the required fields and try again.
conversations-error-closed = This conversation is closed or paused.
conversations-error-conflict = The preview changed or the action conflicted. Please try again.
conversations-error-denied = You no longer have access to this conversation.
conversations-alert-title = New conversation activity
conversations-alert-body = There is a new post in a school conversation you can access.
conversations-time-now = Now
conversations-time-secs = { $n }s ago
conversations-time-mins = { $n }m ago
conversations-time-hours = { $n }h ago
conversations-time-days = { $n }d ago
audit-action-conversation-settings-updated = Updated conversation settings
audit-action-conversation-room-created = Created conversation group
audit-action-conversation-moderated = Moderated conversation
audit-action-conversation-corrected = Corrected conversation post


## 034 Google Play store screenshots (captions above each screen)

store-shot-guardian-home = Follow your children’s attendance every day
store-shot-register = Take the register with one tap per student
store-shot-scan = Scan a student’s card to record them present
store-shot-school = Your whole school in your pocket
store-shot-office-home = Everything that needs you today, on one page
store-shot-tuition = Clear tuition accounts for every family

## 035 Privacy policy page (/privacy)

privacy-title = Privacy policy
privacy-version = Version 1, in effect from 19 December 2026
privacy-intro = This policy explains what Manbitna collects when a school uses it, why, and who can see it. Manbitna is run by its founder. For any question, write to privacy@manbitna.com.
privacy-language = Language
privacy-s1-title = Who is responsible
privacy-s1-p1 = Manbitna provides a school management service to schools. Each school is responsible for the data of its pupils, families and staff and decides what is entered. Manbitna processes this data on the school’s behalf and for no other purpose.
privacy-s2-title = What we collect
privacy-s2-p1 = Depending on your role in the school, Manbitna holds:
privacy-s2-li1 = Identity and contact details: names, email addresses, phone numbers and your role in the school.
privacy-s2-li2 = Pupil records: enrolment, groups, guardians and their relationship to the pupil, and a profile photo if the school adds one.
privacy-s2-li3 = School life: timetables, attendance marks and their corrections, student card scans, absences and cover, and learning progress records.
privacy-s2-li4 = Communication: notices and who acknowledged them, conversations and suggestions.
privacy-s2-li5 = Money: tuition charges, payments and their reversals, and teacher pay.
privacy-s2-li6 = School equipment records.
privacy-s2-li7 = Sign-in and device data: one-time sign-in codes sent by email, a cookie that keeps you signed in, the name of the device you signed in on, and a token used to send you push notifications.
privacy-s2-li8 = Crash and error reports from the apps. They contain no personal details.
privacy-s2-li9 = The emails we send you: sign-in codes, invitations and, when chosen, notices.
privacy-s3-title = Why we use it
privacy-s3-p1 = Only to run the school’s service (registers, notices, fees and timetables), to sign you in securely, to send the messages you or your school ask for, and to keep the service working and fix faults.
privacy-s4-title = Who can see it
privacy-s4-p1 = What each person sees depends on their role and permissions in their school. One school never sees another school’s data. Families never see other families’ contact details. Manbitna’s staff access a school’s data only to give support the school asked for, and that access is recorded.
privacy-s5-title = What we never do
privacy-s5-p1 = We do not sell data, show advertising, use advertising or analytics trackers, or use data to profile anyone.
privacy-s6-title = Service providers
privacy-s6-p1 = To run the service we use providers for hosting and the database, email delivery, push notifications and crash reporting. They act only to provide the service. Some of them operate outside your country.
privacy-s7-title = How long we keep it
privacy-s7-p1 = Data is kept as long as the school uses Manbitna and as agreed with the school. Corrections never erase history: they are added as new records. When a school leaves, it has 90 days to export its data, after which its data is deleted.
privacy-s8-title = Your rights
privacy-s8-p1 = You can ask to see, correct or delete data about you or your child. Ask your school first, or write to privacy@manbitna.com: we answer or pass your request to the school. To have your account deleted, write to the same address.
privacy-s9-title = Children
privacy-s9-p1 = Data about pupils, who are often children, is entered by their school. Children do not create accounts themselves. Guardians see only their own children.
privacy-s10-title = Security
privacy-s10-p1 = Data is encrypted in transit. Sign-in uses one-time codes sent by email, not passwords. Each school’s data is kept apart and access is checked on every request. Sensitive actions are recorded.
privacy-s11-title = Cookies
privacy-s11-p1 = We use one cookie, to keep you signed in. We use no other cookies.
privacy-s12-title = Changes
privacy-s12-p1 = When this policy changes, the new version is published here with its date. Schools are told of important changes before they take effect.
privacy-s13-title = Contact
privacy-s13-p1 = For any question about your data, write to privacy@manbitna.com.
privacy-link = Privacy policy
privacy-v2-version = Version 2, in effect from 24 December 2026
privacy-v2-changes = What changed in this version: it describes the technical logs of the service, what they keep when a request is refused, who reads them, and that a log monitoring provider helps us.
privacy-v2-s2-li10 = Technical logs of requests to the service, with the address requested, the IP address, and the browser or app used. When the service refuses a form or a request as invalid, the log also keeps what was sent, including details about pupils and guardians, and the message shown back. Sign-in codes and session cookies are never kept.
privacy-v2-s4-p1 = What each person sees depends on their role and permissions in their school. One school never sees another school’s data. Families never see other families’ contact details. Manbitna’s staff access a school’s records only to give support the school asked for, and that access is recorded. Manbitna’s founder also reads the technical logs described above to find and fix faults, without a request from the school.
privacy-v2-s6-p1 = To run the service we use providers for hosting and the database, email delivery, push notifications, crash reporting and log monitoring. They act only to provide the service. Some of them operate outside your country.
privacy-v2-s7-p1 = Data is kept as long as the school uses Manbitna and as agreed with the school. Corrections never erase history: they are added as new records. When a school leaves, it has 90 days to export its data, after which its data is deleted. Technical logs are kept for a short time and then deleted automatically.
privacy-v1-link = Earlier version: version 1
privacy-v1-ended = This version is no longer in effect.
privacy-current-link = Read the current policy
privacy-v3-version = Version 3, in effect from 25 December 2026
privacy-v3-changes = What changed in this version: crash and error reports now say who was affected.
privacy-v3-s2-li8 = Crash and error reports from the apps and the website. When you are signed in, they carry your email address, your account and membership numbers, your school and your role, so we can tell who was affected. They also list the recent screens and actions, and the device or browser. They never hold what you typed, names or phone numbers.
privacy-v4-version = Version 4, in effect from 26 December 2026
privacy-v4-changes = What changed in this version: an error on the website can now send a masked recording of the page.
privacy-v4-s2-li8 = Crash and error reports from the apps and the website. When you are signed in, they carry your email address, your account and membership numbers, your school and your role, so we can tell who was affected. They also list the recent screens and actions, and the device or browser. They never hold what you typed, names or phone numbers. On the website, when you are signed in and a page fails, a recording of about the last minute of that page is sent too. Text, typed values and pictures are hidden on your device before it is sent.
privacy-v5-version = Version 5, in effect from 27 December 2026
privacy-v5-changes = What changed in this version: Manbitna support can now open a school without the school asking.
privacy-v5-s4-p1 = What each person sees depends on their role and permissions in their school. One school never sees another school’s data. Families never see other families’ contact details. Manbitna’s staff can open a school to give support and fix faults, without the school asking first. They can then see and do what any member of the school can, including reading private messages, fees, pay and phone numbers. The school’s director and the people who manage the school are told each time, can see every access and can end it at once, and every page opened and action taken is recorded. Manbitna’s founder also reads the technical logs described above to find and fix faults, without a request from the school.
privacy-v6-version = Version 6, in effect from 29 December 2026
privacy-v6-changes = What changed in this version: it names the cookies that keep your display choices on your device, and the reason a family chooses when it reports an absence.
privacy-v6-s2-li3 = School life: timetables, attendance marks and their corrections, student card scans, absences and cover, and learning progress records. When a family reports an absence, we keep its days and one reason from a short list, which can be illness, with no detail. Only the school office and the pupil’s verified guardians see the reason. It is erased 90 days after the last day of absence.
privacy-v6-s11-p1 = We use one cookie to keep you signed in, and others that only keep display choices on your device, such as the columns of a list or the last child you opened. No cookie is used for tracking or advertising.
privacy-v5-link = Earlier version: version 5
privacy-v5-ended = This version is no longer in effect.
privacy-v4-link = Earlier version: version 4
privacy-v4-ended = This version is no longer in effect.
privacy-v3-link = Earlier version: version 3
privacy-v3-ended = This version is no longer in effect.
privacy-v2-link = Earlier version: version 2
privacy-v2-ended = This version is no longer in effect.
privacy-unknown = This version of the policy does not exist.

# 037: mobile notification categories
notification-category-essential-notices = Essential notices
notification-category-cover-action = Absence and cover
notification-category-school-notices = School notices
notification-category-private-messages = Private messages
notification-category-register-reminders = Register reminders
notification-category-attendance = Attendance
notification-category-conversations = Conversations
notification-category-suggestions = Suggestions
notification-category-student-progress = Student progress
notification-category-required = Required

## Foundation 038–040 (2026-12-20)
## 037 FR-015 to FR-022: categories and push wording
notification-category-urgent-presence-requests = Urgent presence requests
notification-category-teacher-notes = Teachers' notes
notification-category-extra-sessions = Extra sessions
push-urgent-request = Urgent request: please come to { $school }
push-urgent-cancelled = The urgent request is cancelled, no need to come.
push-urgent-escalation = An urgent presence request needs your follow-up.
push-neutral = You have a new alert from { $school }.
## 037 T051: optional alerts switch
inbox-push-optional-off = Turn off optional alerts
inbox-push-optional-off-hint = Required alerts stay on, including urgent presence requests.
inbox-push-optional-on = Turn optional alerts back on
## 005 FR-033: child-specific items on Home and the child's page
child-items-title = From the school
child-items-open = Open
child-items-current = Current
child-items-past = Past
child-items-urgent = Urgent
## 005 FR-029 and FR-030: per-pupil audience in the web composer
inbox-pupils = Guardians of selected pupils
inbox-search-pupils = Search for a pupil to add
inbox-pupil-no-recipient = No recipient for this pupil.
inbox-guardian-excluded = Excluded
inbox-guardian-exclude = Exclude
inbox-guardian-include = Include
inbox-confirm-no-recipient = I confirm publishing although a pupil has no recipient
## 005 T075
inbox-audience-pupils-readonly = Selected pupils ({ $count })
inbox-audience-pupils-web-hint = These recipients are changed on the school's website.
inbox-publish-pupils-no-recipient = This notice can't be published from the phone: at least one pupil reaches no guardian. Finish on the school's website.
## 027 FR-028 to FR-033: the office home's needs-attention list
attention-title = Needs attention
attention-show-all = Show all ({ $count })
attention-kind-generic = Alert
## 039 exceptional session (2026-12-20)
ops-tab-extra-sessions = Extra sessions
extra-mark = Extra session
extra-type-makeup = Make-up session
extra-type-revision = Extra revision
extra-type-recitation-catchup = Memorisation and recitation catch-up
extra-type-activity-assessment = Activity or assessment
extra-type-other = Other
extra-add-action = Add an extra session
extra-form-lead = A one-off session outside the weekly timetable
extra-form-back = Back to my timetable
extra-form-back-list = Back to extra sessions
extra-form-details = Session details
extra-step-when = When and where
extra-step-why = Type and note
extra-step-next = Continue
extra-field-group = Group
extra-field-group-hint = Only your groups on this date
extra-field-date = Date
extra-field-date-hint = From today to the end of the term
extra-field-start = Start time
extra-field-end = End time
extra-field-room = Room (optional)
extra-room-none = No room
extra-field-teacher = Teacher
extra-field-type = Session type
extra-field-reason = Reason (optional)
extra-field-reason-hint = Seen by the direction and kept in the history, never shown to families. Do not write health details or pupils' names.
extra-field-note = Note to pupils (optional)
extra-field-note-hint = Shown with the session in the pupil's week and in the families' message. Do not write health details or pupils' names.
extra-form-footer-teacher = The session is added to the group's timetable for this date only; the weekly timetable does not change. The direction and the families are told at once.
extra-form-footer-office = The session is added for this date only; the weekly timetable does not change. The teacher and the families are told when it is published.
extra-submit = Add the session
extra-form-cancel = Cancel
extra-apply-now = Confirm the change
extra-save-draft = Save the draft
extra-check-title = Availability check
extra-check-ok = No conflict at this time.
extra-check-blocked = A conflict prevents saving.
extra-check-teacher-busy-self = You have another session at this time.
extra-check-teacher-busy = { $teacher } has another session at this time: “{ $group }”.
extra-check-group-busy = “{ $group }” has another session at this time.
extra-check-room-taken-self = { $room } is taken at this time. Pick another room or “No room”.
extra-check-room-taken = { $room } is taken at this time: “{ $group }” with { $teacher }.
extra-check-holiday = This day is a published holiday or closure: { $label }.
extra-check-outside-window = Pick a time that has not started yet, before the end of the term and inside the group's activity period.
extra-check-pupils-self = Some of your pupils have another session at this time: { $names }. You can go ahead.
extra-check-pupils = These pupils have another session at this time: { $names } (“{ $groups }”). You can go ahead.
extra-check-outside-availability = The time is outside the teacher's declared working hours. You can go ahead.
extra-check-rest-day = This day is the school's weekly rest day. You can go ahead.
extra-check-programme-day-off = The group's programme does not teach on this day. You can go ahead.
extra-check-no-room = No room chosen, so no room is checked.
extra-free-rooms = Rooms free at this time:
extra-teachers-free = Free
extra-teachers-busy = Not free
extra-teacher-why-busy = Has a session at this time
extra-teacher-why-availability = Outside working hours
extra-error-not-reachable = You cannot add a session for this group on this date.
extra-error-not-editable = This session cannot be changed or cancelled once it has started or its register has a mark.
extra-error-type-inactive = This type is no longer offered. Pick another type.
extra-error-types-limit = Keep between 1 and 12 active types.
extra-error-blocked = Not saved: there is a conflict. See the availability check.
extra-error-note-length = The note is 300 characters at most.
extra-error-reason-length = The reason is 500 characters at most.
extra-error-label-length = A type name is 1 to 40 characters.
extra-added-banner = Session added, and the direction was told.
extra-added-banner-office = Session added; the teacher and the families were told.
extra-draft-banner = Draft saved. Publish it from “Versions and drafts”.
extra-updated-banner = Session changed.
extra-cancelled-banner = Session cancelled.
extra-list-title = Extra sessions
extra-period-week = This week
extra-period-month = This month
extra-period-all = All time
extra-filter-all = All
extra-filter-unseen = Not reviewed
extra-filter-teachers = Added by teachers
extra-filter-office = Added by the direction
extra-filter-cancelled = Cancelled
extra-summary-count =
    { $count ->
        [one] { $count } extra session
       *[other] { $count } extra sessions
    }
extra-summary-teachers = { $total } added by teachers
extra-summary-time = Total { $time }
extra-col-when = When
extra-col-group = Group
extra-col-teacher = Teacher
extra-col-type = Type
extra-col-state = Status
extra-state-new = New
extra-state-office = By the direction
extra-state-scheduled = Scheduled
extra-state-taught = Held
extra-state-cancelled = Cancelled
extra-state-needs-decision = Needs a decision
extra-needs-decision-hint = The teacher is no longer assigned to the group on this date.
extra-added-by = Added by { $name }
extra-seen = Seen
extra-seen-all = Mark all as seen
extra-edit = Edit
extra-cancel-session = Cancel the session
extra-open-session = Open the session
extra-close = Close
extra-empty = No extra sessions in this period.
extra-detail-type = Type
extra-detail-reason = Reason
extra-no-reason = The teacher gave no reason.
extra-detail-note = Note to pupils
extra-detail-check = Check
extra-detail-history = History
extra-event-added = Session added
extra-event-edited = Session changed
extra-event-cancelled = Session cancelled
extra-event-seen = Seen by the direction
extra-event-notice-sent = Families told
extra-event-update-sent = Update sent to families
extra-event-cancel-notice-sent = Families told of the cancellation
extra-event-flagged = Needs a decision
extra-channel-web = on the website
extra-channel-android = from the Android app
extra-channel-iphone = from the iPhone app
extra-channel-mcp = from the assistant
extra-channel-system = automatically
extra-cancel-title = Cancel the extra session
extra-cancel-lead = The session stays in the records as cancelled, and the families are told.
extra-cancel-keep = Go back
extra-edit-title = Change the extra session
extra-edit-submit = Save the change
extra-edit-families-hint = Changing the date, time or room sends the families an update.
extra-types-title = Extra session types
extra-types-lead = Keep between 1 and 12 active types. Hiding a type does not change the sessions that use it.
extra-types-add = Add a type
extra-types-label = Type name
extra-types-rename = Rename
extra-types-hide = Hide
extra-types-show = Show
extra-types-hidden = Hidden
extra-types-save = Save
extra-notice-title = Extra session for “{ $group }”
extra-notice-body = An extra session ({ $kind }) for the group “{ $group }” takes place on { $date } from { $start } to { $to } in { $room }, with { $teacher }.
extra-notice-body-no-room = An extra session ({ $kind }) for the group “{ $group }” takes place on { $date } from { $start } to { $to }, with { $teacher }.
extra-notice-body-no-teacher = An extra session ({ $kind }) for the group “{ $group }” takes place on { $date } from { $start } to { $to } in { $room }.
extra-notice-body-no-room-teacher = An extra session ({ $kind }) for the group “{ $group }” takes place on { $date } from { $start } to { $to }.
extra-error-teacher-required = Choose the teacher.
extra-choose-teacher = Choose the teacher
extra-notice-note = Note to pupils: { $note }
extra-notice-week = The session shows in the week's timetable.
extra-notice-update-title = The extra session for “{ $group }” has moved
extra-notice-update-lead = The extra session has moved. The new time:
extra-notice-cancel-title = The extra session for “{ $group }” is cancelled
extra-notice-cancel-body = The extra session planned on { $date } from { $start } to { $to } is cancelled.
extra-notice-follows = This message follows the notice “{ $label }”.
extra-card-word = Extra session
extra-card-unseen-title =
    { $count ->
        [one] { $count } new extra session
       *[other] { $count } new extra sessions
    }
extra-card-unseen-status = Added by { $names }
extra-card-unseen-action = See the extra sessions
extra-card-decision-title = An extra session needs a decision: “{ $group }”, { $date }
extra-card-decision-status = { $teacher } is no longer assigned to the group on this date.
extra-card-decision-action = Review
extra-picker-title = Choose the teacher


## 038 guardian presence request
presence-title-urgent = Urgent presence request
presence-title-meeting = Invitation to the school
presence-waiting-place-default = Administration office
presence-group-message = { $reason }. Please come and collect your child. Waiting place: { $place }.
presence-slot = { $when } · { $minutes } min
presence-reason-teacher-absent = Teacher absent, session cancelled
presence-reason-medical-emergency = Health emergency
presence-reason-programme-finished = The pupil finished their programme and must leave
presence-reason-removed = Reason removed after the retention period
presence-answer-coming =
    { $gender ->
        [female] On her way · in { $minutes } min
       *[male] On his way · in { $minutes } min
    }
presence-answer-coming-no-eta =
    { $gender ->
        [female] On her way
       *[male] On his way
    }
presence-answer-someone-else = Coming: { $name } ({ $relationship }) · in { $minutes } min
presence-answer-call-me = Call me
presence-answer-slot = Chosen slot: { $slot }
presence-answer-propose = Proposed time: { $when }
presence-row-call-me = Asked to be called
presence-row-no-guardian = No verified guardian
presence-row-not-reached = Not reached
presence-row-no-answer = No answer yet
presence-row-coming = On the way
presence-row-someone-else = Someone else is coming
presence-row-answered = Answered
presence-row-handed-over = Handed over
presence-row-cancelled = Request cancelled
presence-row-closed = Closed
presence-state-open = Open
presence-state-handed-over = Handed over
presence-state-closed = Closed
presence-state-cancelled = Request cancelled
presence-replies = Guardian replies { $answered }/{ $total }
presence-history-sent = Request sent
presence-history-answered = { $who }: { $answer }
presence-history-answered-plain = Guardian answered
presence-history-reminded = Reminder sent ({ $count })
presence-history-escalated = { $name } alerted to call
presence-history-called = Call to { $guardian }: { $outcome }
presence-history-printed = Collection list printed
presence-history-handed-over = Handed over to { $collector }
presence-history-cancelled = Request cancelled: { $reason }
presence-history-closed = Request closed
presence-history-reason-removed = Reason removed after the retention period
presence-actor-system = System
presence-call-no-outcome = No outcome yet
presence-button-coming =
    { $gender ->
        [female] I’m coming
       *[male] I’m coming
    }
presence-button-someone-else = Someone else is coming
presence-button-call-me = Call me
presence-waiting-for-you =
    { $gender ->
        [female] Waiting for your answer
       *[male] Waiting for your answer
    }
presence-card-word-urgent = Urgent presence request
presence-card-word-escalated = Needs a call
presence-card-word-follow-up = Presence request to follow up
presence-card-call = Call
presence-card-replies = Guardian replies
presence-card-open = Open the request
presence-card-no-answer-since = No answer for { $duration }
presence-duration-minutes =
    { $count ->
        [one] { $count } minute
       *[other] { $count } minutes
    }
presence-duration-hours =
    { $count ->
        [one] { $count } hour
       *[other] { $count } hours
    }
presence-duration-days =
    { $count ->
        [one] { $count } day
       *[other] { $count } days
    }
presence-duration-and = { $first } { $second }
presence-card-group = Cancelled session { $group }
presence-card-reply-by = Reply by { $date }
presence-excluded-other-session = Has another session later today
presence-excluded-adult-learner = Adult learner
presence-excluded-age-18 = 18 or over
presence-problem-not-handler = Presence requests are for the director and administrators.
presence-problem-urgent-open = This pupil already has an open urgent request.
presence-problem-closed = This request is closed and no longer takes answers.
presence-problem-no-recipient = No guardian will get a notification. Confirm to record the request; the school will call.
presence-problem-reason-required = Choose the reason for the urgent request.
presence-problem-slots-invalid = Check the proposed slots and the reply-by date.
presence-problem-answer-invalid = This answer is not available for this request.

## 038 guardian presence request (apps)
presence-app-title = Presence request
presence-app-compose-title = Ask a guardian to come
presence-app-tracking-title = Guardians’ replies
presence-app-child-title = School requests
presence-app-urgent = Urgent
presence-app-non-urgent = Not urgent
presence-app-reason = Reason
presence-app-waiting-place = Waiting place
presence-app-note = Note (optional)
presence-app-note-hint = Do not write health or medical details.
presence-app-eta = Arrival time
presence-app-eta-15 = 15 min
presence-app-eta-30 = 30 min
presence-app-eta-60 = 1 hour
presence-app-other-name = Full name
presence-app-other-relationship = Relationship to the child
presence-app-other-id = They will be asked for an ID at hand-over.
presence-app-send-answer = Send the answer
presence-app-answer-legend = Your answer
presence-app-your-answer = Your answer: { $answer }
presence-app-call-school = Call the school
presence-app-co-guardians = Other guardians
presence-app-no-answer-yet = No answer yet
presence-app-cancelled-reason = Cancelled: { $reason }
presence-app-collected = Collected by { $collector } · { $time }
presence-app-slots = Proposed times
presence-app-pick-slot = Choose this time
presence-app-propose = Propose another time
presence-app-reply-privately = Reply privately to the office
presence-app-reply-by = Reply by { $date }
presence-app-date = Date
presence-app-time = Time (hh:mm)
presence-app-recipients = Recipients
presence-app-flag-attendance = Receives attendance updates
presence-app-flag-verified = Verified number
presence-app-flag-app = App active
presence-app-flag-no-app = No app
presence-app-escalation-line = If nobody answers within { $minutes } minutes, the follow-up owner is alerted to call.
presence-app-lock-preview = On the lock screen
presence-app-no-reachable = No selected guardian can get an alert: the request will be on the call list.
presence-app-confirm-send = I confirm sending
presence-app-send = Send the request
presence-app-sent = Request sent.
presence-app-open-urgent = This pupil already has an open urgent request.
presence-app-open-existing = Open the request
presence-app-subject = Subject
presence-app-message = Message
presence-app-add-slot = Add a time
presence-app-remove-slot = Remove
presence-app-policy-slots = Proposed times only
presence-app-policy-slots-or-propose = Times, or the guardian proposes another
presence-app-policy-guardian-proposes = The guardian proposes a time
presence-app-reply-by-label = Reply by
presence-app-remind = Remind those who have not answered
presence-app-reminded = Reminder sent to { $total }
presence-app-reminded-some = Reminder sent to { $total }. { $unreachable } get no notification: call them.
presence-app-remind-nobody = Nobody can be reminded through the app. Call the guardian.
presence-app-handover = Handed over
presence-app-handover-title = Who collected the pupil?
presence-app-collector-guardian = A guardian who was asked
presence-app-collector-named = The person named in the answer
presence-app-collector-other = Someone else
presence-app-collector-name = Name of the person
presence-app-collector-relationship = Relationship to the pupil
presence-app-cancel = Cancel the request
presence-app-cancel-reason = Reason for cancelling
presence-app-close = Close the request
presence-app-call = Call
presence-app-history = History
presence-app-outcome-title = How did the call go?
presence-app-minutes-ago = { $minutes } min
presence-app-escalated-to = Alerted: { $name }
presence-app-group-ask = Ask the guardians to come and collect their children
presence-app-group-counts = { $students } pupils · { $guardians } guardians · { $total } without the app
presence-app-group-without-recipient =
    { $count ->
        [one] One pupil has no verified guardian: contact the family yourself
       *[other] { $count } pupils have no verified guardian: contact their families yourself
    }
presence-app-group-excluded = Left out
presence-app-waiting-place-hint = Empty: the administration office
presence-app-message-preview = What guardians will read
presence-app-quick-coming = I’m coming
presence-app-quick-call-me = Call me
presence-app-unavailable = This request is no longer available.
presence-app-err-eta = Choose an arrival time.
presence-app-err-answer = Fill in the name, the relationship and the arrival time.
presence-app-err-slots = Check the date and time of each proposed slot (at most 5).
presence-app-err-reason = Choose a reason.
presence-app-err-fields = Fill in the subject, the message and the reply-by date.
presence-app-err-confirm = Confirm sending first.
presence-app-err-note = The note is longer than 280 characters.
presence-app-err-collector = Say who collected the pupil.
presence-app-err-cancel = Write the reason for cancelling.
presence-app-count-coming = On the way { $total }
presence-app-count-someone-else = Someone else { $total }
presence-app-count-call-me = Call me { $total }
presence-app-count-no-guardian = No verified guardian { $total }
presence-app-count-no-answer = No answer { $total }
presence-app-count-not-reached = Not reached { $total }
presence-app-count-handed-over = Handed over { $total }

## 038 guardian presence request (ios)
presence-ios-change-answer = Change answer
presence-ios-answer-sent = Your answer was sent.
presence-ios-flag-unverified = Unverified number
presence-ios-slot-policy = How to pick a time
presence-ios-slot-duration = Duration (min)
presence-ios-cancel-message = Guardians will see the request is cancelled.
presence-ios-group-title = Group presence request

## 038 guardian presence request (web)
presence-web-answered =
    { $gender ->
        [female] You answered
       *[male] You answered
    }
presence-web-ask = Ask to come
presence-web-banner-urgent = Urgent presence request running
presence-web-banner-meeting = Invitation to the school running
presence-web-child-empty = No requests from the school for this child.
presence-web-empty = No presence requests here.
presence-web-list-title = Presence requests
presence-web-opened = Opened at { $time }
presence-web-past = Past
presence-web-print = Print the collection list
presence-web-print-title = Collection list
presence-web-sent-by = Sent by { $name } · { $time }

## 040 behaviour notes
behaviour-kind-praise = Praise
behaviour-kind-concern = Concern
behaviour-kind-incident = Incident
behaviour-motive-praise-helped-classmate =
    { $gender ->
        [female] Helped a classmate
       *[male] Helped a classmate
    }
behaviour-motive-praise-participated =
    { $gender ->
        [female] Took an active part
       *[male] Took an active part
    }
behaviour-motive-praise-memorised =
    { $gender ->
        [female] Memorised well
       *[male] Memorised well
    }
behaviour-motive-praise-tidy =
    { $gender ->
        [female] Tidied their place
       *[male] Tidied their place
    }
behaviour-motive-praise-other = Other
behaviour-motive-concern-talking = Talking during the lesson
behaviour-motive-concern-no-homework =
    { $gender ->
        [female] Did not bring the homework
       *[male] Did not bring the homework
    }
behaviour-motive-concern-no-supplies =
    { $gender ->
        [female] Did not bring their things
       *[male] Did not bring their things
    }
behaviour-motive-concern-distracted = Not paying attention
behaviour-motive-concern-other = Other
behaviour-motive-incident-minor-fight =
    { $gender ->
        [female] Minor fight with a classmate
       *[male] Minor fight with a classmate
    }
behaviour-motive-incident-damaged-items = Damaged equipment
behaviour-motive-incident-left-without-permission =
    { $gender ->
        [female] Left without permission
       *[male] Left without permission
    }
behaviour-motive-incident-other = Other
behaviour-note-button = Note
behaviour-note-button-count = Note ({ $count })
behaviour-note-action = Behaviour note
behaviour-note-selected = Behaviour note for selected ({ $count })
behaviour-compose-title = Behaviour note
behaviour-compose-about = About: { $name }
behaviour-compose-about-many = About { $count } pupils
behaviour-compose-kind = Kind
behaviour-compose-motives = Reasons
behaviour-compose-motives-count = Reasons ({ $count })
behaviour-compose-text = Text (optional)
behaviour-compose-text-required = Text (required with "Other")
behaviour-compose-counter = { $count } / 280
behaviour-compose-hint-health = Do not write health or medical details.
behaviour-compose-hint-others = Do not name other pupils.
behaviour-compose-hint-wording = The text is sent as written; choose wording that needs no gender agreement.
behaviour-compose-audience = Who is it for?
behaviour-audience-direction = The direction only
behaviour-audience-guardians = Guardians only
behaviour-audience-both = The direction and guardians
behaviour-compose-audience-required = Choose who the note goes to.
behaviour-compose-preview = What the family will read
behaviour-compose-recipients = { $count ->
        [zero] No guardian
        [one] One guardian
       *[other] { $count } guardians
    }
behaviour-compose-no-recipient = This pupil reaches no guardian; the note goes to the direction only if you choose it.
behaviour-compose-push-line = The family gets a generic alert with no name or text: "You have a new alert from { $school }."
behaviour-compose-next = Next
behaviour-compose-back = Back
behaviour-compose-send = Send
behaviour-compose-sent = Note sent.
behaviour-compose-queued = Note saved; it will be sent with the register when the connection returns.
behaviour-compose-refused = Note not sent: { $reason }
behaviour-error-motives = Choose at least one reason.
behaviour-error-kind = Choose the type.
behaviour-error-body = Text is required with "Other", at most 280 characters.
behaviour-error-reach = You no longer teach this pupil.
behaviour-error-reason = Write the reason (at most 280 characters).
behaviour-error-window = The note cannot change once it has been acknowledged.
behaviour-error-stale = The note changed; open it again.
behaviour-error-withdrawn = This note was withdrawn.
behaviour-error-too-many = More than 200 notes; narrow the filter.
behaviour-error-purpose = Write the purpose of the export.
behaviour-family-title = Teachers' notes
behaviour-family-read = Read the note
behaviour-family-read-praise = Read the praise
behaviour-family-item-body = A note from the school about your child
behaviour-family-from =
    { $gender ->
        [female] From { $name }
       *[male] From { $name }
    }
behaviour-family-from-director =
    { $gender ->
        [female] From the director { $name }
       *[male] From the director { $name }
    }
behaviour-family-acknowledge = I have read it
behaviour-family-acknowledged = Read confirmed
behaviour-family-reply = Private reply
behaviour-family-corrected = Important correction
behaviour-family-history = First version
behaviour-family-withdrawn =
    { $gender ->
        [female] The teacher withdrew this note
       *[male] The teacher withdrew this note
    }
behaviour-family-withdrawn-director =
    { $gender ->
        [female] The director withdrew this note
       *[male] The director withdrew this note
    }
behaviour-family-direction-word = A word from the direction
behaviour-feed-title = Behaviour notes
behaviour-mine-title = My notes
behaviour-feed-empty = No notes yet.
behaviour-feed-summary-total = All notes
behaviour-feed-summary-unread = Unread
behaviour-feed-summary-incidents = Incidents waiting
behaviour-feed-summary-follow-ups = Follow-ups due
behaviour-filter-all = All
behaviour-filter-unread = Unread
behaviour-filter-kind = Kind
behaviour-filter-follow-up = Follow-up
behaviour-filter-group = Group
behaviour-filter-teacher = Teacher
behaviour-col-pupil = Pupil
behaviour-col-kind = Kind
behaviour-col-motives = Reasons
behaviour-col-author = Author
behaviour-col-date = Date
behaviour-col-state = State
behaviour-more-motives = +{ $count }
behaviour-state-sent = Sent
behaviour-state-read-direction = Read by the direction
behaviour-state-acknowledged-direction =
    { $gender ->
        [female] Seen by the director
       *[male] Seen by the director
    }
behaviour-state-forwarded = Forwarded to the family
behaviour-state-opened = Opened by the family
behaviour-state-acknowledged = Family confirmed reading
behaviour-state-replied = Family replied
behaviour-state-corrected = Corrected
behaviour-state-withdrawn = Withdrawn
behaviour-state-follow-up = Follow-up: { $date }
behaviour-unread = New
behaviour-action-acknowledge = Seen
behaviour-action-reply-author = Reply to the author
behaviour-action-forward = Forward to the family
behaviour-action-call = Call a guardian
behaviour-action-follow-up = Follow up
behaviour-action-follow-up-done = Follow-up done
behaviour-action-follow-up-change = Change the date
behaviour-action-follow-up-clear = Clear follow-up
behaviour-action-correct = Correct
behaviour-action-withdraw = Withdraw
behaviour-action-export = Export
behaviour-detail-title = Note about { $name }
behaviour-detail-history = History
behaviour-detail-staff-thread = Between the direction and the author
behaviour-detail-staff-placeholder = Write a message
behaviour-detail-send = Send
behaviour-notice-follow-up-set = Follow-up date saved.
behaviour-notice-message-sent = Message sent.
behaviour-notice-call-saved = Call recorded.
behaviour-event-direction-acknowledged = Seen by the direction
behaviour-event-forwarded = Forwarded to the family
behaviour-event-called = Call: { $outcome }
behaviour-event-follow-up-set = Follow-up on { $date }
behaviour-event-follow-up-done = Follow-up done
behaviour-event-follow-up-cleared = Follow-up cleared
behaviour-event-withdrawn = Withdrawn: { $reason }
behaviour-event-written = Written
behaviour-event-corrected = Corrected: { $reason }
behaviour-forward-title = Forward to the family
behaviour-forward-recipients = Recipients
behaviour-forward-word = A word from the direction (optional)
behaviour-forward-ack = Ask for confirmation of reading
behaviour-forward-unchanged = The author's text is sent unchanged.
behaviour-forward-send = Forward
behaviour-follow-up-title = Follow-up date
behaviour-follow-up-hint = A reminder for the direction only; nobody is told.
behaviour-follow-up-clear-warning = The follow-up is cancelled without being recorded as done.
behaviour-correct-title = Correct the note
behaviour-correct-original = Current version
behaviour-correct-reason = Reason for the correction
behaviour-correct-warning = The family sees "Important correction" and is asked to confirm again.
behaviour-withdraw-title = Withdraw the note
behaviour-withdraw-reason = Reason for withdrawing
behaviour-withdraw-warning = No alert is sent. If the family opened it, one line stays with the reason.
behaviour-export-title = Export notes
behaviour-export-purpose = Purpose of the export
behaviour-export-confidential = Confidential: behaviour notes about minors. Share only with those agreed with the school.
behaviour-export-file = behaviour-notes.csv
behaviour-tab = Behaviour
behaviour-term-counts = By term
behaviour-term-row = { $term }: praise { $praise } · concerns { $concern } · incidents { $incident }
behaviour-card-incident = Incident for the direction
behaviour-card-incident-status = { $author } · { $time }
behaviour-card-follow-up = Follow-up due
behaviour-card-follow-up-status = Follow-up: { $date }
behaviour-card-open = Open the note

creation-invite-guardian = Email an invitation as a guardian
creation-invite-teacher = Email an invitation as a teacher
creation-invite-staff = Email an app invitation
students-invite-submitted = Student enrolled and guardian invitations sent.
students-invite-held = Student enrolled. Some guardian invitations are held by the daily email limit.
students-invite-unconfirmed = Student enrolled. Sending a guardian invitation could not be confirmed. Check Invitations before resending.
students-invite-replayed = Student already enrolled. Check Invitations before resending.

# 041 · Browser notifications onboarding
web-push-offer = Enable school notifications on this device?
web-push-later = Later
web-push-install = From the Share menu, add the school to your Home Screen, then open the app to enable notifications.
web-push-blocked = Notifications are blocked. You can allow them in your browser or device settings.
web-push-device = Notifications on this device
web-push-categories = Notification categories
web-push-email = Fallback email
web-push-category-enable = Enable
web-push-category-disable = Turn off

# 041 · Notification center
notification-center-title = Notifications
notification-center-all = All
notification-center-unread = Unread
notification-center-follow-up = Needs follow-up
notification-center-read-all = Mark all as read
notification-center-empty = No notifications in this view.
notification-center-urgent = Urgent
notification-center-more = More notifications
notification-center-presence = Urgent presence request needs follow-up
notification-center-cover = Teacher cover update
notification-center-behaviour = Behaviour note received
notification-center-suggestion = Suggestion awaiting review
notification-center-activity = Replies about an activity
notification-center-extra-session = Extra session update

## Spotlight (feature 044)

spotlight-title = Search and actions
spotlight-open = Search and actions
spotlight-placeholder = Find a name or type an action
spotlight-best = Best match
spotlight-suggested = Suggested for you
spotlight-more = More results
spotlight-all = Show all
spotlight-none = No results
spotlight-none-hint = Try part of the name or another action
spotlight-did-you-mean = Did you mean
spotlight-failed = Search is unavailable
spotlight-retry = Try again
spotlight-offline = You are offline. Open pages from the menu.
spotlight-browse = Actions for this record
spotlight-back = Back
spotlight-close = Close
spotlight-clear = Clear search
spotlight-move = Move
spotlight-enter = Open
spotlight-page = Page
spotlight-kind-student = Pupil
spotlight-kind-guardian = Guardian
spotlight-kind-staff = Staff
spotlight-kind-group = Group
spotlight-kind-session = Lesson
spotlight-kind-receipt = Receipt
spotlight-kind-notice = Notice
spotlight-choose-student = Choose a pupil
spotlight-choose-guardian = Choose a guardian
spotlight-choose-staff = Choose a staff member
spotlight-choose-group = Choose a group
spotlight-choose-session = Choose a lesson
spotlight-task-register = Take the register
spotlight-alias-register = attendance absence roll حضور
spotlight-task-attendance = Attendance and absence
spotlight-alias-attendance = absent غياب حضور
spotlight-task-note = Add a note
spotlight-alias-note = behaviour praise ملاحظة سلوك
spotlight-task-pay = Record a payment
spotlight-alias-pay = pay paiement دفع خلاص
spotlight-task-receipts = View receipts
spotlight-alias-receipts = receipt وصل
spotlight-task-child-progress = Memorisation progress
spotlight-alias-child-progress = quran hifz حفظ
spotlight-task-child-attendance = Attendance
spotlight-alias-child-attendance = absence غياب
spotlight-task-child-timetable = Timetable
spotlight-alias-child-timetable = schedule جدول
spotlight-task-child-enquiry = Write to the school
spotlight-alias-child-enquiry = contact message question office مراسلة اتصال
spotlight-task-statement = Statement of account
spotlight-alias-statement = fees receipt payment balance كشف رسوم
spotlight-task-enrol = Enrol a new pupil
spotlight-alias-enrol = enrol add تسجيل
spotlight-task-paper-print = Print the week's sheets
spotlight-alias-paper-print = print paper sheets attendance طباعة أوراق
spotlight-task-paper-enter = Enter a sheet
spotlight-alias-paper-enter = enter type paper sheet إدخال ورقة
spotlight-task-presence = Ask a guardian to come in
spotlight-alias-presence = summon استدعاء
spotlight-task-guardians = Contact the guardian
spotlight-alias-guardians = call phone اتصال
spotlight-task-progress = Pupil progress
spotlight-alias-progress = memorisation quran حفظ
spotlight-task-timetable = Pupil timetable
spotlight-alias-timetable = schedule جدول
spotlight-task-guardian-record = Guardian file
spotlight-alias-guardian-record = call children اتصال
spotlight-task-staff-record = Staff file
spotlight-alias-staff-record = timetable cover جدول
spotlight-task-write-guardian = Message guardian
spotlight-alias-write-guardian = message chat write parent
spotlight-task-write-staff = Message colleague
spotlight-alias-write-staff = message chat write staff
spotlight-task-roster = Group roster
spotlight-alias-roster = class pupils فوج
spotlight-task-my-roster = Group roster
spotlight-alias-my-roster = class pupils فوج
spotlight-task-extra-session = Add an extra session
spotlight-alias-extra-session = lesson حصة
spotlight-task-group-presence = Group presence requests
spotlight-alias-group-presence = summon استدعاء
spotlight-alias-page-inbox = notice message إعلان
spotlight-alias-page-profile = my file
spotlight-alias-page-today = absences today غياب today's sessions session search
spotlight-alias-page-sessions = lesson session حصة
spotlight-alias-page-timetable = schedule جدول weekly timetables
spotlight-alias-page-groups = class create فوج group group week
spotlight-alias-page-group-week = week جدول
spotlight-alias-page-notification-center = alerts تنبيهات
spotlight-alias-page-conversations = chat messages محادثة message
spotlight-alias-page-suggestions = idea اقتراح
spotlight-alias-page-behaviour-notes = behaviour سلوك
spotlight-alias-page-calendar = holiday room عطلة
spotlight-alias-page-late-registers = late registers سجلات
spotlight-alias-page-my-week = timetable schedule جدول
spotlight-alias-page-children-timetable = children timetable جدول
spotlight-alias-page-students = pupils students تلاميذ pupil
spotlight-alias-page-my-groups = classes فوج
spotlight-alias-page-my-behaviour-notes = my notes ملاحظات
spotlight-alias-page-staff = teachers invite معلم
spotlight-alias-page-my-record = my file
spotlight-alias-page-people = invite people دعوة user
spotlight-alias-page-employees = employee invite موظف staff
spotlight-alias-page-inventory = equipment معدات
spotlight-alias-page-tuition = finance fees مالية
spotlight-alias-page-pay = salary رواتب
spotlight-alias-page-settings = preferences إعدادات school settings identity
spotlight-count = Results:

# Stage 2: typed dates, amounts and audiences (FR-009, FR-013 to FR-017).
# Task titles and the words that find them (FR-006).
spotlight-task-cancel-lesson = Cancel a lesson
spotlight-alias-cancel-lesson = cancel lesson annuler إلغاء الغاء حصة
spotlight-task-add-extra-lesson = Add an extra lesson
spotlight-alias-add-extra-lesson = extra lesson session catch-up rattrapage séance حصة استدراك إضافية
spotlight-task-change-timetable = Change the timetable
spotlight-alias-change-timetable = change edit timetable schedule emploi du temps تغيير الجدول
spotlight-task-move-lesson = Change a lesson's time
spotlight-alias-move-lesson = move reschedule postpone time lesson déplacer تأجيل تغيير موعد حصة
spotlight-task-cover-lesson = Cover a lesson
spotlight-alias-cover-lesson = cover substitute replacement remplacement تعويض بديل حصة
spotlight-task-teacher-absence = Report a teacher's absence
spotlight-alias-teacher-absence = absence absent teacher enseignant غياب معلم أستاذ
spotlight-task-group-notice = Notice to a group or year
spotlight-alias-group-notice = notice message announcement year group annonce إعلان رسالة مستوى فوج
spotlight-task-pupil-message = Message about a pupil
spotlight-alias-pupil-message = message contact parent guardian رسالة مراسلة ولي
# Words the server reads as a date, a currency or recipients. Space-separated.
spotlight-words-yesterday = yesterday hier أمس امس البارح
spotlight-words-today = today aujourd'hui اليوم
spotlight-words-tomorrow = tomorrow demain غدا غداً غدوة
spotlight-words-currency-DZD = dzd da dinar dinars دج د.ج دينار
spotlight-words-currency-other = euro euros eur dollar dollars usd mad tnd يورو أورو دولار درهم
spotlight-words-guardians = guardians parents responsables أولياء اولياء الأولياء
spotlight-words-students = students pupils élèves eleves تلاميذ التلاميذ طلاب
spotlight-words-lesson = حصة الحصة حصص درس الدرس séance seance cours lesson class
spotlight-words-weekday-1 = الاثنين lundi monday
spotlight-words-weekday-2 = الثلاثاء mardi tuesday
spotlight-words-weekday-3 = الأربعاء mercredi wednesday
spotlight-words-weekday-4 = الخميس jeudi thursday
spotlight-words-weekday-5 = الجمعة vendredi friday
spotlight-words-weekday-6 = السبت samedi saturday
spotlight-words-weekday-7 = الأحد dimanche sunday
# Part labels: the recognised value as a chip.
spotlight-parts = Understood from your search
spotlight-part-date = { $day } { $date }
spotlight-part-recipients-guardians = To guardians
spotlight-part-recipients-students = To students
spotlight-part-recipients-both = To students and guardians
spotlight-part-recipients-missing = To whom?
spotlight-part-kind-date = Date
spotlight-part-kind-time = Time
spotlight-part-kind-amount = Amount
spotlight-part-kind-recipients = Recipients
# Problems: why a value cannot be used as typed.
spotlight-problem-date-invalid = This date does not exist.
spotlight-problem-time-invalid = This time does not exist.
spotlight-problem-time-two = Choose one time.
spotlight-problem-time-unused = No task takes this time.
spotlight-problem-date-two = You typed two dates. Choose one.
spotlight-problem-date-year = Which year do you mean?
spotlight-problem-date-past = A lesson whose day has passed cannot be changed.
spotlight-problem-date-unused = This task does not take a date. Remove the date or choose another task.
spotlight-problem-amount-zero = The amount must be more than zero.
spotlight-problem-amount-negative = A negative amount is not accepted. Use a refund to return money.
spotlight-problem-amount-precision = The amount has more decimal places than the school's currency allows.
spotlight-problem-amount-range = The amount is too large.
spotlight-problem-amount-two = You typed two numbers. Choose the amount.
spotlight-problem-amount-currency = This is not the school's currency. Amounts are not converted.
spotlight-problem-amount-separator = It is unclear whether the separator marks thousands or decimals. Choose the amount.
spotlight-problem-amount-record = This number is also a student number. Did you mean an amount?
spotlight-problem-amount-unused = This task does not take an amount. Remove the amount or type "payment".
spotlight-problem-recipients-missing = Choose who receives the message.
spotlight-problem-recipients-unused = This task does not take recipients.
# Choices and rows the stage 2 answer adds.
spotlight-choice-record = Student number { $value }
spotlight-groups-all = All matching groups
spotlight-recipients-guardians = Students' guardians
spotlight-recipients-students = Students
spotlight-recipients-both = Students and their guardians
spotlight-lesson-open = Register open
spotlight-lesson-submitted = Register submitted
spotlight-message-announcement = Notice to the student's guardians
spotlight-message-private = Call or conversation with a guardian
# Chips in the field (web and apps).
spotlight-chip-edit = Change { $label }
spotlight-chip-remove = Remove { $label }
spotlight-chip-choose = Choose
spotlight-chip-problem = Needs a correction
spotlight-stale = The day has changed since this search. Searching again.
# The register opened from Spotlight with a pupil and a suggested mark (FR-014).
spotlight-register-suggest = Mark { $name } absent?
spotlight-register-suggest-hint = Nothing is recorded yet. Tap "Absent" to record it.
spotlight-register-already = { $name } is already marked absent.
spotlight-register-submitted = This register is submitted. A correction needs a reason.

# Feature 045: printable documents.
ops-metric-browser-ms = Browser time (ms)
ops-metric-pdf-refused = Documents refused, allowance used up
ops-metric-emails-skipped = Alert emails dropped, allowance used up
pdf-busy = The document could not be prepared just now. Try again shortly.
pdf-footer = Internal document · printed by { $name } · { $at }
pdf-footer-family = Printed by { $name } · { $at }
pdf-page = Page
pdf-receipt-school-copy = School copy
pdf-signature = Signature
pdf-filtered = Selection
pdf-truncated = Long list: the first { $count } are printed.
pdf-cards-batch = Card batch

# 038 amendment 2026-12-22: cancelling a session from anywhere (FR-047 to FR-062).
presence-reason-session-cancelled = Session cancelled
session-cancel-reason-teacher = Cancelled by the teacher.
session-cancel-action = Cancel the session
session-cancel-lead = Only this session is cancelled; the weekly timetable does not change. Nothing is saved before you confirm.
session-cancel-why = Reason
session-cancel-why-optional = Reason (optional)
session-cancel-why-teacher-absence = Teacher absent
session-cancel-why-school = Something at the school
session-cancel-why-few = Too few pupils
session-cancel-why-other = Another reason
session-cancel-why-text = Write the reason
session-cancel-why-hint = Do not write health or medical details. The office and the teacher read it.
session-cancel-notify = Tell the pupils' guardians it is cancelled
session-cancel-notify-count =
    { $count ->
        [one] One guardian gets the notice.
       *[other] { $count } guardians get the notice.
    }
session-cancel-notify-once = Guardians asked to come do not get this notice too.
session-cancel-extra-note = Everyone told about this extra session is told automatically that it is cancelled.
session-cancel-ended-note = The session time is over, so nothing is sent to guardians.
session-cancel-office-alert = Some pupils may be at school now. The office is alerted at once to call the guardians.
session-cancel-office-told = The office is told about the cancellation.
session-cancel-confirm = Confirm cancellation
session-cancel-open = Open the session
session-cancel-reason-required = Choose a reason.
session-cancel-reason-text = Write the reason in 3 to 280 characters.
session-cancel-refused-forbidden = You cannot cancel this session. Teachers cancel only their own sessions; the office can cancel any.
session-cancel-refused-call = Only the office can call the guardians.
session-cancel-refused-cancelled = This session is already cancelled.
session-cancel-refused-marks = The session cannot be cancelled: its register already has marks.
session-cancel-refused-started = The session has started. Contact the office.
session-cancel-refused-closed = This session can no longer be changed.
session-cancel-refused-changed = This session changed after you opened the page. Check the details and confirm again.
session-cancel-done = The session is cancelled.
session-cancel-record-absence = Record the teacher's absence
session-cancel-call = Ask the guardians to come
session-cancel-call-lead = The guardians of this group's minor pupils are asked to come and collect their children.
session-cancel-call-send = Send the request
session-cancel-call-none = No pupil needs a request.
session-cancel-call-closed = The guardians cannot be called for this session now.
session-restore-action = Restore the session
session-restore-body = The session takes place again. The teacher and everyone who got the cancellation notice are told.
session-restore-open-request = The request to the guardians is still open. Cancel it if it is no longer needed.
session-restore-done = The session takes place again.
session-restore-clash = The session cannot be restored: its room, teacher or group is busy at that time.
session-cancel-slot-title = Cancel one session of the weekly timetable
session-cancel-slot-lead = Choose the date of the session to cancel. The weekly slot stays as it is in the other weeks.
session-cancel-slot-none = This slot has no session to come.
session-cancel-slot-continue = Continue
session-cancel-notice-title = The session of “{ $group }” is cancelled
session-cancel-notice-body = The session on { $day } { $date } from { $start } to { $to } is cancelled.
session-cancel-notice-week = The other sessions are in the week's timetable.
session-cancel-notice-restored-title = The session of “{ $group }” takes place after all
session-cancel-notice-restored-body = The session on { $day } { $date } from { $start } to { $to } takes place at its usual time after all.
session-cancel-card-word = Session cancelled
session-cancel-card-status = Cancelled by { $teacher } · { $reason }
session-cancel-card-view = View the session
session-restore-open-request-action = Open the request

## One data view for every list (046)
dv-views = View
dv-all = All
dv-filter = Filter
dv-apply = Show results
dv-clear = Clear filters
dv-remove = Remove
dv-print = Print
dv-print-selected = Print selected
dv-sort-asc = Sort ascending
dv-sort-desc = Sort descending
dv-sort-off = Back to the usual order
dv-columns = Choose columns
dv-columns-recommended = Suggested
dv-columns-sample = Preview
dv-columns-save = Save
dv-columns-reset = Restore suggested
dv-print-title = Document title
dv-select = Select
dv-select-loaded = Select the rows shown
dv-selected = Selected:
dv-select-all = Select all
dv-unselect = Clear selection
dv-actions = Actions
dv-more-actions = More actions
dv-more = Show more
dv-count = { $loaded } of { $total }
dv-failed = The list could not be loaded.
dv-retry = Try again
dv-empty-filter = Nothing matches these filters
dv-empty-filter-hint = Try another word or clear the filters.
dv-chip-search = Search: { $q }
dv-chip-order = Order: { $column }
dv-chip-order-desc = Order: { $column } (descending)
dv-chip-count = Count: { $count }
dv-chip-selected = Selection only
tuition-instalments-empty = No instalments.
tuition-open-charge = Open charge
dv-view-with-balance = With a balance
dv-view-outstanding = Outstanding
dv-total = Total
students-view-archived = Archived
students-col-group = Group
students-col-guardian = Guardian
students-col-missing = Missing
students-filter-guardian-none = No guardian
students-filter-guardian-unverified = Guardian not verified
students-action-presence = Ask the guardian to come
students-action-message = Message the guardian
students-action-call = Call the guardian
outstanding-view-unreminded = Teacher not reminded
outstanding-search = Group or teacher
outstanding-open-register = Open the register
outstanding-open-teacher = Teacher's page
outstanding-bulk-reminded = Reminders sent: { $count }
contact-view-to-call = To call
contact-col-followup = Follow-up
contact-absent-search = Pupil or group
cover-view-to-decide = To decide
cover-view-decided = Decided
cover-search = Search the class or teacher
absence-view-past = Past
absence-search = Search the teacher
absence-action-open = Open the absence
presence-view-no-answer = No answer
presence-view-answered = Answered
presence-view-coming = Coming
presence-search = Search the pupil or guardian
presence-remind = Remind
presence-open = Open the request
presence-manage-guardians = Manage guardians
inbox-drafts-col-text = Notice
inbox-drafts-search = Search drafts
inbox-drafts-open = Open the draft
inbox-drafts-publish = Publish
inbox-drafts-confirm-title = Publish these drafts?
inbox-drafts-not-ready = Open this draft to finish it
inbox-drafts-sent = Published { $sent } of { $total }
inbox-drafts-audience-all-guardians = All guardians
inbox-drafts-audience-all-staff = All staff
inbox-drafts-audience-teachers-only = Teachers only
inbox-drafts-audience-selected-staff = Selected staff
inbox-drafts-audience-groups = No class chosen
inbox-drafts-audience-pupils = Selected pupils
tuition-view-month = Due this month
tuition-col-due = Due date
suggestions-search = Search suggestions
suggestions-open-one = Open the suggestion
import-filter-ready = Ready
dv-nothing-selected = No row is selected, so nothing was done.

## 046 directories-school
staff-view-current = Current
staff-view-ending = Contract ending
staff-view-ended = Ended
staff-action-timetable = Weekly timetable
staff-empty = No one in this list
guardians-view-all = All
guardians-view-unverified = Number not verified
guardians-col-children = Children
guardians-col-identity = Identity
guardians-col-number = Phone
guardians-col-phone-verification = Phone verification
guardians-action-verify = Verify the number
people-view-all = Everyone
people-view-without-email = No email
people-view-address-unset = Form of address unset
people-view-invited = Invited
groups-view-active = Active
groups-action-archive = Archive the group
inventory-action-edit = Edit
groups-roster-view-current = Current
groups-roster-view-upcoming = Joining later
groups-roster-view-ended = Left
register-view-all = All
register-view-absent = Absent
register-view-late = Late

# 046 settings lists
calendar-room-in-use = In use
calendar-room-archive-title = Archive the room
calendar-room-archive-body = The room is no longer offered for new slots. Past sessions keep it.
calendar-room-archive-used = { $count } coming sessions use this room and keep it until they are changed. The room is no longer offered.
extra-types-empty = No types yet.
grant-reason-role-default = Part of the role
grant-col-granted = Granted
grant-details = Details
support-col-from = From
support-col-until = Until

## 046 day lists
sessions-view-late = Register late
sessions-view-no-teacher = No teacher
sessions-view-cancelled = Cancelled
sessions-action-group-week = Group week
sessions-filter-date = Date
sessions-field-to = To
extra-view-upcoming = Upcoming
extra-view-past = Past
extra-filter-by = Added by

# 047 school activities
activities-title = Activities
activities-new = New activity
activities-edit = Edit activity
activities-open = Open activity
activities-empty = No activities here.
activities-search = Activity name or place
activities-view-upcoming = Upcoming
activities-view-drafts = Drafts
activities-view-past = Past
activities-view-all = All
activities-col-activity = Activity
activities-col-students = Students
activities-col-confirmed = Confirmed
activities-col-state = Status
activities-col-group = Group
activities-col-guardian = Guardian
activities-col-answer = Answer
activities-col-departure = Departure
activities-col-return = Return
activities-col-phones = Guardian phone
activities-col-kind = Role
activities-confirmed-of = { $agreed } of { $total }
activities-not-asked = Not asked
activities-state-draft = Draft
activities-state-published = Published
activities-state-waiting = Awaiting answers
activities-state-past = Past
activities-state-cancelled = Cancelled
activities-name = Activity name
activities-place = Place
activities-day = Date
activities-time = Time
activities-starts = Starts
activities-ends = Ends
activities-description = Description for families
activities-bring = What to bring
activities-consent = Guardian approval
activities-consent-required = Attendance needs a guardian’s approval
activities-consent-help = Recommended for outings. No answer means the student does not go.
activities-reply-by = Answer by
activities-reply-before = Required, by { $day }
activities-section-details = Details
activities-section-students = Invited students
activities-section-supervisors = Supervisors
activities-section-replies = Guardian answers
activities-classes = Groups
activities-single-students = Pick individual students
activities-add-supervisors = Choose supervisors
activities-search-students = Search students by name
activities-search-supervisors = Search by name
activities-save-draft = Save draft
activities-publish = Publish activity
activities-save = Save
activities-discard = Discard draft
activities-discard-effect = The draft leaves every list and its history stays. Nothing was sent to anyone.
activities-draft-banner = This is a draft. The direction sees it; nobody is told yet.
activities-notice-saved = Draft saved.
activities-notice-published = Activity published. Nothing was sent to families.
activities-notice-discarded = Draft discarded.
activities-notice-answered = Answer recorded.
activities-tab-students = Students
activities-tab-supervisors = Supervisors
activities-tab-conversation = Conversation
activities-next-title = Next steps
activities-next-invite = Invite the pupils’ families: { $count }
activities-next-ask = Notify supervisors: { $count }
activities-next-without-app = Without the app: { $count }. The office records their reply.
activities-next-group-supervisors = Create the supervisors’ group
activities-next-group-families = Create the participants’ families group
activities-next-group-families-help = No guardian sees another guardian’s name.
activities-next-send = Send
activities-next-later = Later
activities-next-nothing = No step is left.
activities-notice-sent = Done.
activities-group-supervisors = Supervisors’ group
activities-group-families = Participants’ families group
activities-group-supervisors-name = Supervisors: { $name }
activities-group-families-name = Families: { $name }
activities-group-members = Members: { $count }
activities-group-open = Open the conversation
activities-group-none = No conversation for this activity.
activities-group-chat-off = Group chat is turned off for this school.
activities-tab-details = Details
activities-answer-agreed = Approved
activities-answer-declined = Declined
activities-answer-none = No answer
activities-answer-agree = Will attend
activities-answer-decline = Will not attend
activities-no-students = No students.
activities-no-guardian = No verified guardian
activities-adult = Adult student
activities-call = Call { $name }
activities-record = Record an answer
activities-record-agree = Record approval
activities-record-decline = Record refusal
activities-current-answer = Current answer
activities-channel = Received
activities-channel-phone = By phone
activities-channel-desk = At the desk
activities-channel-app = In the app
activities-note = Note
activities-note-help = Read by the direction and staff supervisors. Never printed.
activities-kind-teacher = Teacher
activities-kind-staff = Staff
activities-kind-guardian = Guardian
activities-reply-accepted = Confirmed
activities-reply-declined = Declined
activities-reply-none = Not confirmed
activities-clash = Has sessions at this time:
activities-clash-banner = Some supervisors have sessions at this time. Nothing in the timetable changes by itself.
activities-clash-action = Arrange cover
activities-no-supervisors = No supervisors.
activities-print = Print list
activities-print-title = Activity list
activities-print-who = Who is on the list
activities-print-participants = Participants
activities-print-invited = All invited
activities-print-phones = Include guardian phone numbers
activities-print-supervisors = Confirmed supervisors
activities-error-check = Check the marked fields.
activities-leave-title = Discard what you typed?
activities-leave-discard = Discard
activities-leave-keep = Keep writing
activities-error-name = Enter a name of at most 120 characters.
activities-error-place = Enter a place of at most 120 characters.
activities-error-description = The description is over 2000 characters.
activities-error-bring = This text is over 280 characters.
activities-error-day = Choose today or a later date.
activities-error-time = Enter a valid time.
activities-error-ends = The end must be after the start.
activities-error-reply-by = Set a deadline no later than the activity day.
activities-error-note = The note is over 280 characters.
activities-error-students = Choose at least one student.
activities-error-supervisor = A supervisor is no longer a teacher, staff member or verified guardian.
activities-error-guardian = Choose one of this student’s guardians.
activities-error-answer = Choose the answer.
activities-error-channel = Say how the answer arrived.
activities-invitation-title = Invitation: { $name }
activities-invitation-place = Place: { $place }
activities-invitation-bring = To bring: { $bring }
activities-invitation-reply-before = Please reply before { $day }.
activities-invite = Invite families
activities-remind = Remind the unanswered
activities-remind-effect = A reminder goes to the families who have not answered. Students: {$count}.
activities-print-with-phones = Print with phone numbers
activities-remind-one = Remind the family
activities-notice-invited = Invitation sent. Pupils: { $count }.
activities-notice-reminded = Reminder sent. Pupils: { $count }.
activities-family-title = Activities
activities-family-question = Do you agree to { $name } taking part?
activities-family-agree = I agree
activities-family-decline = I decline
activities-family-agreed = Participation approved
activities-family-declined = Not taking part
activities-family-waiting = Waiting for your answer
activities-family-deadline = Reply before { $day }. You can change it until then.
activities-family-open-until = You can change the answer until the activity starts.
activities-family-closed = The time to reply has passed. Contact the school to change it.
activities-family-information = For information only, no answer is needed.
activities-family-note = Note to the school (optional)
activities-family-change = Change the answer
activities-family-answered = Your answer is saved.
activities-family-open = View the activity
activities-family-child = Pupil
activities-ask = Notify supervisors
activities-notice-asked = Supervisors notified: { $count }.
activities-reply-not-asked = Not notified yet
activities-reply-record-accept = Record as confirmed
activities-reply-record-decline = Record as declined
activities-duty-title = Supervision: { $name }
activities-duty-section = Activities to supervise
activities-duty-accept = I will supervise
activities-duty-decline = I cannot
activities-duty-accepted = You confirmed
activities-duty-declined = You declined
activities-duty-waiting = Waiting for your reply
activities-duty-replied = Your reply is saved.
activities-register-mark = On an activity
activities-duty-after = The pupil list appears once you confirm.
activities-cancel = Cancel activity
activities-cancel-effect = Everyone invited or asked to supervise is told. This cannot be undone.
activities-cancel-reason = Reason for cancelling
activities-cancelled-banner = Activity cancelled: { $reason }
activities-error-reason = Give the reason for cancelling (280 characters at most).
activities-save-changes = Save changes
activities-edit-published-help = A new day or time asks families and supervisors to reply again.
activities-notice-changed = Changes saved.
activities-notice-reasked = Changes saved and invitation sent again. Pupils: { $count }.
activities-notice-cancelled = Activity cancelled.

## Navigation: places, tabs and administration rows (051)
place-today = Today
place-absent = Absent
place-cover = Absences and cover
place-cover-decide = To decide
place-cover-absences = Absences
place-release = Release to families
place-versions = Versions and drafts
place-settings = Identity and settings
place-people = People and invitations
place-inbox-settings = Message settings
place-group-year = School year
place-group-accounts = Accounts and permissions
place-group-rules = Working rules
place-settings-hint = Name, logo and colours
place-campuses-hint = Buildings and addresses
place-inventory-hint = Furniture, devices and books
place-people-hint = Who can sign in, and with which role
place-grants-hint = Phone numbers, fees and salaries
place-attendance-hint = Deadlines, reminders and extra session types
place-group-roster = Students
place-group-progress = Memorisation
place-waiting = waiting
spotlight-alias-page-absent = absent pupils
spotlight-alias-page-cover = cover desk teacher absences
spotlight-alias-page-release = release attendance
spotlight-alias-page-activities = trip activity
spotlight-alias-page-closures = calendar and structure holidays
spotlight-alias-page-changes = drafts publications versions
spotlight-alias-page-guardians = parents guardians
spotlight-alias-page-presence = presence requests
spotlight-alias-page-tuition-reconciliation = cash reconciliation
spotlight-alias-page-tuition-schedules = monthly fees
spotlight-alias-page-campuses = sites
spotlight-alias-page-years = calendar and structure year term
spotlight-alias-page-programmes = calendar and structure programme
spotlight-alias-page-rooms = calendar and structure room
spotlight-alias-page-grants = permissions
spotlight-alias-page-support = support
spotlight-alias-page-audit = audit
spotlight-alias-page-attendance-settings = attendance settings
spotlight-alias-page-progress-settings = absence deduction
spotlight-alias-page-tuition-settings = fee settings
spotlight-alias-page-inbox-settings = message settings
spotlight-alias-page-registers = my registers
spotlight-alias-page-my-absences = my absences
spotlight-alias-page-attendance = attendance
sessions-filter-from = From
sessions-filter-to = To
sessions-empty = No sessions on these days.
## 050: notification lines (specs/050-email-notifications/contracts/content.md)
notify-urgent-request = Urgent request: please come to school for { $child }
notify-urgent-request-reminded = Urgent reminder: we are still waiting for you for { $child }
notify-urgent-cancelled = The request about { $child } is cancelled, no need to come
notify-urgent-notice = Important notice: { $name }. Please confirm you have read it
notify-urgent-notice-corrected = Correction to an important notice: { $name }. Please confirm again
notify-urgent-notice-reminded = Reminder: you have not yet confirmed reading “{ $name }”
notify-urgent-notice-untitled = Important notice from the office. Please confirm you have read it
notify-urgent-notice-corrected-untitled = Correction to an important notice from the office. Please confirm again
notify-urgent-notice-reminded-untitled = Reminder: you have not yet confirmed reading an important notice from the office
notify-activity-change-changed = “{ $name }” has moved to { $date }
notify-activity-change-cancelled = The activity “{ $name }” planned for { $date } is cancelled
notify-notice = New notice: { $name }
notify-notice-corrected = Correction to a notice: { $name }
notify-notice-reminded = Notice reminder: { $name }
notify-notice-untitled = New notice from the office
notify-notice-corrected-untitled = Correction to a notice from the office
notify-notice-reminded-untitled = Reminder of a notice from the office
notify-request = The school asks you to come this week about { $child }
notify-request-reminded = Reminder: the school needs you about { $child } before { $date }
notify-extra-family = Extra session for { $child }: { $date } at { $time }
notify-extra-family-changed = The extra session for { $child } has moved: { $date } at { $time }
notify-extra-family-cancelled = The extra session for { $child } on { $date } is cancelled
notify-session-family-cancelled = { $child }’s session { $date } at { $time } is cancelled
notify-session-family-restored = { $child }’s session { $date } at { $time } is back on
notify-invitation = Invitation for { $child }: “{ $name }” { $date }
notify-invitation-reminded = Reminder: we are waiting for your answer to “{ $name }”
notify-supervisor = You are asked to supervise “{ $name }”
notify-supervisor-changed = “{ $name }”, which you supervise, has moved to { $date }
notify-supervisor-cancelled = The activity “{ $name }” you were to supervise is cancelled
notify-attendance = { $child } was marked late for today’s session
notify-attendance-absent = { $child } was marked absent from today’s session
notify-arrival = { $child } arrived at school at { $time }
notify-progress = New in { $child }’s progress: memorisation and review
notify-note = New note from { $teacher } about { $child }
notify-note-corrected = Correction to { $teacher }’s note about { $child }. Please confirm you have read it
notify-note-reminded = Reminder: you have not yet confirmed reading a note about { $child }
notify-note-answer = { $teacher } replied to your message about { $child }
notify-thread-office = New reply from the office on “{ $name }”
notify-thread-guardian = New reply from a guardian on “{ $name }”
notify-thread-office-untitled = New private reply from the office
notify-thread-guardian-untitled = New private reply from a guardian
notify-conversation = New message in the conversation “{ $name }”
notify-decision-adopted = Decision on your suggestion: adopted
notify-decision-deferred = Decision on your suggestion: deferred
notify-cover = Cover: { $name } session { $date } { $time }
notify-cover-changed = Cover changed: { $name } session { $date } { $time }
notify-cover-cancelled = Cover cancelled: { $name } session { $date } { $time }
notify-absence = Your absence on { $date } is confirmed
notify-absence-withdrawn = Your absence on { $date } was withdrawn
notify-office-session-cancelled = The office cancelled your session with { $name } { $date } { $time }
notify-office-session-changed = The office changed your session with { $name } { $date } { $time }
notify-office-session-restored = The office restored your session with { $name } { $date } { $time }
notify-register = Reminder: the register for { $name } is not filled in yet
notify-extra-teacher = The office added an extra session for you: { $date } { $time }
notify-extra-teacher-changed = The office changed your extra session: { $date } { $time }
notify-extra-teacher-cancelled = The office cancelled your extra session on { $date }
notify-note-reply = { $child }’s guardian replied to your note
notify-note-reply-direction = The office replied to your note about { $child }
notify-urgent-staff-notice = Important staff notice: { $name }
notify-urgent-staff-notice-untitled = Important staff notice from the office
notify-staff-notice = New staff notice: { $name }
notify-staff-notice-untitled = New staff notice from the office
notify-absence-reported =
    { $teacher } is absent on { $date }: { $count ->
        [one] { $count } session needs cover
       *[other] { $count } sessions need cover
    }
notify-teacher-cancel = { $teacher } cancelled the { $name } session { $date } { $time }
notify-escalation = No answer to the urgent request for { $child }: a call is needed
notify-escalation-call = { $child }’s guardian asks for a call about the urgent request
notify-extra-direction = { $teacher } added an extra session: { $date } { $time }
notify-extra-direction-changed = { $teacher } changed the extra session: { $date } { $time }
notify-extra-direction-cancelled = { $teacher } cancelled the extra session on { $date }
notify-note-direction = { $teacher } sent the office a note about { $child }
notify-note-direction-family = A guardian replied to a note about { $child }
notify-new-suggestion =
    { $count ->
        [one] { $count } new suggestion to review
       *[other] { $count } new suggestions to review
    }
notify-enquiry = New enquiry from a guardian: “{ $name }”
notify-enquiry-assigned = An enquiry is assigned to you: “{ $name }”
notify-enquiry-untitled = New enquiry from a guardian waiting to be assigned
notify-enquiry-assigned-untitled = A guardian’s enquiry is assigned to you
notify-teacher = { $name }
notify-today = today
notify-tomorrow = tomorrow
notify-comma = ,{" "}
notify-before = before { $date }
notify-sent-at = sent at { $time }
notify-session-at = { $time } session
notify-sessions =
    { $count ->
        [one] { $count } session
       *[other] { $count } sessions
    }
notify-office = The office
notify-guardian = The guardian
notify-a-guardian = A guardian
notify-please-acknowledge = Please confirm you have read it
notify-status-late = Late
notify-status-absent = Absent
notify-status-confirmed = Confirmed
notify-status-withdrawn = Withdrawn
notify-label-child = Pupil
notify-label-time = Time
notify-label-place = Place
notify-label-title = Title
notify-label-from = From
notify-label-activity = Activity
notify-label-was = Was
notify-label-now = Now
notify-label-group = Group
notify-label-date = Date
notify-label-room = Room
notify-label-status = Status
notify-label-news = New
notify-label-teacher = Teacher
notify-label-required = To do
notify-label-conversation = Conversation
notify-label-decision = Decision
notify-label-substitute = Cover
notify-label-absent = Absent
notify-label-sessions = Sessions
notify-label-count = Count
notify-decision-adopted-word = Adopted
notify-decision-deferred-word = Deferred

# 049 insurance status
insurance-col = Insurance
insurance-yes = Insured
insurance-no = Not insured
insurance-mark = Mark insured
insurance-unmark = Mark not insured
insurance-changed = { $count ->
    [one] { $count } person changed
   *[other] { $count } people changed
}
audit-action-insurance-set = Insurance status changed
school-line-week = Week, activities and closures
school-line-students = Guardians, behaviour, presence requests
school-line-students-admin = Guardians, presence requests
school-line-groups = Rosters and each group's timetable
school-line-staff = Groups, free time and contracts
school-line-paper = Print and enter teachers' sheets
school-line-employees = Office and services
school-line-tuition = Fees and payments
school-line-admin = Year, rooms, permissions and inventory

# 050 email channel
notification-category-col = Category
notification-channel-push = Push
notification-channel-email = Email
notification-email-address = Emails go to { $email }
notification-email-unavailable = Add a verified email address to your account to receive emails.
notify-email-open = Open in Manbitna
notify-email-reason = You received this email because you turned on email for “{ $category }”.
notify-email-preferences = Alert preferences
notify-email-powered = Powered by Manbitna

# 052 · Voice lessons
voice-title = Voice lessons
voice-start = Turn on audio
voice-open = Live audio
voice-open-lesson = Open lesson
voice-ended = Lesson ended
voice-ended-hint = The room is closed to everyone.
voice-empty-group = This group has no pupils right now.
voice-pupils = Pupils
voice-no-pupils = No pupils have joined yet.
voice-audience = Who will attend?
voice-whole = Whole class
voice-selected = Selected pupils
voice-search = Search for a pupil
voice-no-match = No pupils match this search.
voice-invited-count = Pupils invited
voice-audience-hint = The alert goes to invited pupils and their guardians.
voice-policy-title = Voice lesson settings
voice-policy-hint = When enabled, teachers can start voice lessons for their groups. Turning it off ends lessons in progress.
voice-policy-enabled = Enable voice lessons
voice-demo = Demo simulation
voice-demo-hint = Simulation only. Your microphone stays off and no audio is sent.
voice-teacher = Teacher
voice-child = Pupil
voice-deadline = Ends at
voice-join-hint = You join muted. Others hear you after the teacher offers you a turn and you turn on your microphone.
voice-join = Join to listen
voice-live-now = Live audio
voice-takeover-hint = You’re connected on another device. Switching here ends that connection.
voice-takeover = Switch to this device
voice-speaking = Speaking
voice-granted = Your turn to speak
voice-hand-pending = Hand raised
voice-muted = Microphone off
voice-raise = Raise hand
voice-lower = Lower hand
voice-accept = Start speaking
voice-stop-speaking = Stop speaking
voice-offer = Offer a turn
voice-end-turn = End turn
voice-leave = Leave
voice-end = Stop session
voice-end-question = Stop session?
voice-end-hint = Audio stops for everyone. The class stays on the timetable and the register does not change.
voice-refresh = Refresh lesson
voice-error-roster = The roster changed. Review your selection and try again.
voice-error-selection = Choose at least one pupil from this group.
voice-error-limit = You reached the demo start limit. Try again shortly.
voice-error-conflict = The lesson changed while this page was open. Refresh and try again.
voice-error-unavailable = This lesson is unavailable.
notification-category-voice-lessons = Voice lessons
notification-category-tuition = Tuition and payments
notification-channel-cover = Cover and schedule
notification-channel-messages = Messages and notes
notification-channel-updates = School updates
notify-presence-answered = { $child }’s guardian responded to the urgent presence request
notify-activity-reply =
    { $count ->
        [one] New reply to “{ $name }”
       *[other] { $count } new replies to “{ $name }”
    }
notify-tuition-payment = A payment was recorded on your account. View your statement and receipt.
voice-alert-started = { $child }’s voice lesson with { $teacher } in { $group } has started.
voice-alert-open = Open invitation
voice-mute = Mute microphone
voice-unmute = Unmute microphone
voice-preparing = Getting the room ready
voice-web-needs-script = Turn on JavaScript in your browser to join the voice lesson.
voice-reconnect = Rejoin lesson
voice-connecting = Connecting to the lesson…
voice-connected = Connected to the lesson
voice-interrupted = The connection ended. Rejoin to continue.
voice-away-warning = Return to the lesson within two minutes or you will leave it.
voice-away-expired = You left the lesson after a long absence. Join again to continue.
voice-mic-denied = The microphone is unavailable. You can still listen.
voice-play-audio = Enable sound
voice-pupil-actions = Pupil actions
voice-remove-pupil = Remove from lesson
voice-restart = Restart audio
voice-participants = Participants · { $count }
voice-requests = Requests to speak · { $count }
voice-you = (you)
voice-other-pupil = Another pupil
voice-hand-order = Hand raised · { $order }
voice-waiting-mic = Waiting for the microphone
voice-mic-on = Microphone on
voice-absent = Not joined
voice-cancel-offer = Cancel the offer
voice-decline = Decline

## 053 operator access
support-level-read = Read only
support-level-act = Can act
support-bar-label = Manbitna support access
support-bar-as = You are acting as { $name } · { $level } · since { $since }
support-bar-support = You are in as Manbitna support · { $level } · since { $since }
support-bar-switch = Switch person
support-bar-end = End access
ops-access-title = Access to the school
ops-access-intro = Open an access to go into this school as Manbitna support or as one of its members.
ops-access-open = Open access
ops-access-is-open = Your access is open
ops-access-warning = The school's director and the people who manage the school are told. Every page you open is recorded under your name. The access stays open until you or the school end it.
ops-access-level = What you can do
ops-access-read-hint = See pages. Nothing can be changed.
ops-access-act-hint = Do what the person you choose can do.
ops-access-reason = Reason
ops-access-reason-invalid = Write a reason of 3 to 500 characters.
ops-access-code = Code from your email
ops-access-code-help = Ask for a new code, then type it here.
ops-access-send-code = Email me a code
ops-access-code-sent = A code was sent to { $email }.
ops-access-code-limit = Too many codes were sent. Use the newest one, or try again in 15 minutes.
ops-access-code-wrong = That code is not right or has expired. Ask for a new one.
ops-access-past = Past accesses
ops-access-summary = Access open · { $level }
ops-access-as-support = Enter as Manbitna support
ops-access-members = Or be one of the members
ops-access-search = Search by name
ops-access-role = Role
ops-access-all-roles = All roles
ops-access-none = No member matches.
ops-access-enter-go = Enter
ops-access-entering = Opening the school…
ops-access-member-no-account = no account
ops-access-member-invited = invited, not joined
notification-center-operator-access = Manbitna support access
email-operator-opened = Manbitna support opened an access to { $school }
email-operator-ended = Manbitna support access to { $school } has ended
email-operator-who = Operator
email-operator-level = What they can do
email-operator-reason = Reason
email-operator-when = When
email-operator-see = See accesses and end them
demo-mailbox-kind-operator-access = Support access
support-end = End access
support-end-body = The operator is cut off at once.
support-access-ended = The access has ended.
support-status-ended = Ended
support-open-line = { $name } from Manbitna support has your school open. Reason: { $reason }
email-operator-address = Manbitna support changed a sign-in address at { $school }
email-operator-permissions = Manbitna support changed a manager’s permissions at { $school }
email-operator-person = Person
problem-support-grants-removed = Schools no longer grant support access
support-col-impersonated = Acted as
ops-access-app-empty = No access is open. Open one from the console on the web.

## 061 paper teachers
paper-title = Paper follow-up
paper-none-on-paper = No teacher works on paper.
paper-print-week = Print the week's sheets
paper-week-of = Week of
paper-print = Print
paper-sheets = Printed sheets
paper-sheets-empty = No sheet printed yet.
paper-number = Number
paper-teacher = Teacher
paper-group = Class
paper-dates = Dates
paper-state = State
paper-state-unprinted = Not printed
paper-state-with-teacher = With the teacher
paper-state-not-returned = Not returned
paper-state-returned = Returned
paper-state-entered = Entered
paper-way-of-working = Way of working
paper-on-paper = On paper
paper-on-app = On the app
paper-use-app = Uses the app
paper-use-paper = Works on paper
paper-sheet = Sheet
paper-sheet-recitation = Memorisation and repetition sheet
paper-sheet-start = Start sheet
paper-how-recitation = Cross the circle. Leave empty whoever did not recite.
paper-how-start = Choose how much each pupil learns at a time, then write where they start.
paper-col-owed = Last time’s repetitions
paper-col-asked = Asked
paper-col-all = All
paper-col-half = Half
paper-col-passage = Passage
paper-col-review = Revision
paper-col-next = Repeat for next time
paper-col-other = Another passage
paper-col-how-much = How much at a time?
paper-col-start = Starts at
paper-col-verse = Verse
paper-word-mastered = Mastered
paper-word-memorized = Memorised
paper-word-revision = Needs revision
paper-print-memorise = Memorisation sheets for these classes
paper-exact-mark = Or a mark out of 20
paper-keep-open = Keep the sheet open: some rows are not back yet
paper-save = Save
paper-notice-saved = The sheet is saved.
paper-error-absent = Absent that day, so nothing was recited.
paper-error-passage = That passage does not exist.
paper-error-done = More repetitions than were asked.
paper-error-repeat = Repeating next time needs a passage and a number from 1 to 999.
paper-error-mark = The mark is from 0 to 20.
paper-error-unit = Choose the unit, and the number of verses when it counts them.
paper-next-pupil = Next pupil
paper-previous-pupil = Previous
paper-pupil-of = Pupil {$position} of {$total}
paper-done-count = Repetitions done
paper-print-slips = Behaviour note slips
paper-print-requests = Request to the office
paper-enter-form = Enter a form without a number
paper-form-slip = Behaviour note
paper-form-request = Request to the office
paper-form-teacher = Teacher:
paper-form-date = Date
paper-form-class = Class
paper-form-what = What happened?
paper-form-to = To whom?
paper-form-slip-care = No health details and no other pupils’ names. One pupil on each slip.
paper-form-away = I will be away
paper-form-day = Day
paper-form-hours = Time
paper-form-reason = Reason (no health details)
paper-form-extra = Extra session
paper-form-cancel = Cancel a session
paper-form-message = Message to the class’s families
paper-form-other = Suggestion or other request
paper-form-continue = Continue
paper-sheet-attendance = Attendance sheet
paper-how-attendance = Cross the circle. Leave a present pupil empty. After each session, cross the last line.
paper-pupil = Pupil
paper-taken = I took the attendance of this session
paper-return = Return to the office at the end of each day.
paper-signature = Teacher’s signature
paper-mark-present = Present
paper-mark-absent = Absent
paper-mark-late = Late
paper-mark-excused = Excused
paper-review = Review
paper-confirm = Confirm and send
paper-review-counts = Present: { $present } · others: { $others }
paper-review-alerts = Families will be alerted to the absences.
paper-review-quiet = Entered late: families will not be alerted.
paper-day-sent = This session’s attendance is sent.
paper-notice-sent = Attendance recorded in the teacher’s name.
paper-error-nothing = Nothing was typed.
paper-error-not-allowed = This session cannot be entered from this sheet.
paper-error-cancelled = This session was cancelled.
paper-error-upcoming = This session has not happened yet.
paper-error-sent = This session’s attendance is already recorded.
paper-error-not-taken = Tick “I took the attendance” as on the sheet.
paper-error-roster = A pupil was not in the class that day.
paper-error-register = The attendance could not be recorded.
audit-action-paper-mode-set = Teacher’s way of working
audit-action-paper-sheets-printed = Sheet printed
audit-action-paper-returned = Sheet returned
audit-action-paper-entered = Sheet entered
audit-action-paper-choices-changed = Choices from a sheet
audit-field-on-paper = On paper
audit-field-from-photo = From photo
audit-field-labels = Term report choices
spotlight-alias-page-sheets = paper sheets print
paper-receive = Received
paper-receive-selected = Receive selected
paper-received-many = { $count } sheets received
paper-views-to-enter = To enter
paper-slip-open = Slip or request
paper-slip-title = Handwritten slip or request
paper-slip-what = What is asked
paper-slip-opens-away = Opens an absence in the teacher’s name
paper-slip-opens-extra = Opens extra sessions
paper-slip-opens-cancel = Opens the schedule
paper-slip-opens-message = Opens messages
paper-check-in = Check sheets in
paper-check-in-field = Sheet number or link
paper-check-in-add = Check in
paper-check-in-undo = Undo
paper-check-in-expected = Still expected
paper-check-in-count = { $returned } of { $expected } returned
paper-warning-entered = This sheet is already entered.
paper-warning-next-week = This sheet is for a week to come.
paper-warning-page-missing = A page of this sheet is missing.
paper-error-unknown = Unknown sheet.
paper-check-in-scan = Scan a sheet
paper-kind-attendance = Attendance
paper-this-week = This week
paper-next-week = Next week
paper-chip-left = { $day } left
paper-chip-to-enter = Waiting for entry
paper-chip-back = Returned
paper-views-waiting = Not entered
paper-views-unprinted = Not printed
paper-search = Sheet number or teacher
paper-scan-hint = Point the camera at a student card or a sheet code
paper-enter-day = Enter { $day } attendance
paper-enter = Enter
paper-scanned-back = { $name }: returned
paper-returned-count = { $returned } of { $expected } returned
paper-undo-last = Undo the last one
paper-done = Done
paper-review-send = Review and send
paper-print-title = Print the week’s sheets
paper-week = Week
paper-teachers = Teachers
paper-all-teachers = All ({ $count })
paper-part-attendance-hint = One sheet per class
paper-print-pages =
    { $count ->
        [one] Print { $count } page
   *[other] Print { $count } pages
    }

# 171: notices reach people, private threads read as conversations (005 FR-037 to FR-044, 054 FR-017).
inbox-audience-nobody = Nobody would receive this notice.
inbox-excluded-unverified =
    { $count ->
        [one] One guardian is left out because their link to the pupil is not verified yet.
       *[other] { $count } guardians are left out because their link to the pupil is not verified yet.
    }
inbox-verify-guardians = Verify guardians
inbox-choose-audience = Choose who receives the notice.
inbox-choose-one-class = Choose at least one class.
inbox-current-assignee = In charge now: { $name }
inbox-thread-reassigned = The conversation is now assigned to { $name }.
inbox-open-thread = Open the conversation
inbox-thread-kind-enquiry = Enquiry
inbox-thread-kind-reply = Private reply
inbox-thread-kind-contact = Private message
inbox-thread-guardian-of = Guardian of { $child }
inbox-thread-sent-office = Sent to the school office
inbox-thread-sent-person = Sent to { $name }
inbox-thread-about = About { $child }
inbox-thread-from-notice = Notice: { $subject }
inbox-thread-col-about = Subject
inbox-thread-older = Older messages
inbox-sent-to =
    { $count ->
        [one] The notice was sent to one person.
       *[other] The notice was sent to { $count } people.
    }
inbox-draft-kept = The notice was saved in the drafts.
inbox-remind-unopened = Remind those who have not opened it
inbox-reminder-sent =
    { $count ->
        [one] The reminder was sent to one person.
       *[other] The reminder was sent to { $count } people.
    }
inbox-correct-short = Correct
inbox-archive-short = Archive
inbox-written-by = Written by { $name }
inbox-notice-to-class = Notice to this class
inbox-student-ages-error = Write the ages like 12-14, 16-18.
inbox-col-pupil = Pupil

# 059 announced absence
absence-notice-action = Report an absence
absence-notice-title = Reported absences
absence-notice-days = Days of absence
absence-notice-today = Today
absence-notice-tomorrow = Tomorrow
absence-notice-other-days = Other days
absence-notice-from = From
absence-notice-until = To
absence-notice-range = { $from } to { $to }
absence-notice-reason = Reason
absence-notice-category-illness = Illness
absence-notice-category-appointment = Appointment
absence-notice-category-family = Family matter
absence-notice-category-travel = Travel
absence-notice-category-other = Other reason
absence-notice-hint = The school is told. It decides whether the absence is excused.
absence-notice-send = Send
absence-notice-sent = The school has received your report.
absence-notice-recorded = Report recorded.
absence-notice-change = Change
absence-notice-change-title = Change the report
absence-notice-save = Save the change
absence-notice-changed = The report was changed.
absence-notice-cancel = Cancel the report
absence-notice-cancel-body = Teachers and the office will no longer see this absence.
absence-notice-cancel-started = This absence has started. It will end yesterday and the past days stay.
absence-notice-cancelled = The report was cancelled.
absence-notice-first-fixed = The absence started on { $date }; its first day no longer changes.
absence-notice-not-sent = Nothing was sent. Check the connection.
absence-notice-empty = No reported absences.
absence-notice-history = History
absence-notice-state-active = Active
absence-notice-state-over = Over
absence-notice-state-cancelled = Cancelled
absence-notice-event-reported = Reported
absence-notice-event-changed = Changed
absence-notice-event-cancelled = Cancelled
absence-notice-by-you = You
absence-notice-by-guardian = Another guardian
absence-notice-by-office = The office
absence-notice-office-record = Record a report from the family
absence-notice-office-reason = Reason for the change or cancellation
absence-notice-channel = How did the family tell you?
absence-notice-channel-app = App
absence-notice-channel-web = Website
absence-notice-channel-phone = Phone
absence-notice-channel-desk = At the desk
absence-notice-channel-assistant = Assistant
absence-notice-register-mark = Family reported the absence
absence-notice-problem-overlap = These days are already reported. Change that report instead of adding another.
absence-notice-problem-past = Choose today or a later day.
absence-notice-problem-order = The last day is before the first.
absence-notice-problem-too-long = This is longer than 14 days.
absence-notice-problem-too-far = Choose a day within the next 60 days.
absence-notice-problem-stale = This report changed before you saved. This is how it is now.
absence-notice-problem-category = Choose the reason.
absence-notice-problem-channel = Choose how the family told you.
absence-notice-problem-reason = Write the reason for the change or cancellation.
contact-view-announced = Reported
contact-announced = Family reported it
contact-not-marked = Not marked yet
home-info-announced = Absences reported for today: { $count }
home-info-announced-action = See the list
notification-center-pupil-absence = A family reported an absence
audit-action-pupil-absence-reported = Pupil absence reported
audit-action-pupil-absence-changed = Reported absence changed
audit-action-pupil-absence-cancelled = Reported absence cancelled
audit-field-first-day = First day
audit-field-last-day = Last day
audit-field-channel = Channel

## 002 and 003: groups where the office works, one record per parent (issue 170)

problem-no-payer-left = Nobody would pay for this student. Choose the new payer or “No payer for now”.
problem-merge-flags-differ = Both guardians are linked to the same student with different permissions. Say whether to combine them.
problem-guardian-merged = This record was merged into another guardian.
links-field-new-payer = Who pays next?
links-new-payer-help = From the same date. The new payer sees charges; earlier charges stay with the former payer.
links-payer-none = No payer for now
students-filter-no-group = No group
students-filter-import = Import
groups-places = { $count }/{ $capacity }
groups-error-nobody-chosen = No student chosen.
groups-override-help = The group is full. The reason is kept with the membership.
groups-add-from-help = Today or later.
groups-add-search-hint = Search for a name or school ID, then tick the students to add.
groups-already-member = Already in the group
groups-notice-added-count =
    { $count ->
        [one] { $count } student added to the group.
       *[other] { $count } students added to the group.
    }
groups-notice-already =
    { $count ->
        [one] { $count } was already in it.
       *[other] { $count } were already in it.
    }
students-grouped-count =
    { $count ->
        [one] { $count } student added to { $group }.
       *[other] { $count } students added to { $group }.
    }
students-grouped = Added to the group.
students-selected-count =
    { $count ->
        [one] { $count } student selected
       *[other] { $count } students selected
    }
students-add-to-group = Add to a group
students-field-group = Group (optional)
students-group-help = Without a group, the student is on no attendance register.
students-accept = Accept
students-decline = Decline
students-photo-again = Choose the photo again: it is not kept with a form that was refused.
students-link-same-person =
    { $gender ->
        [female] Same person, link her
       *[male] Same person, link him
    }
status-reason-optional = Reason (optional)
guardians-in-school = Already at the school
guardians-pick = Choose
guardians-children-names = Children: { $names }
guardians-children-more = and { $count } more
link-verified = Relationship verified
link-unverified = Relationship not verified
number-verified = Number verified
number-unverified = Number not verified
guardians-verify-now = Verify now
presence-guardians-unverified = { $name } has a guardian whose relationship is not verified yet. Requests go to verified relationships only.
import-field-student-group = Group
import-issue-group-unknown = No active group has this name. The student is created without a group.
import-issue-group-ambiguous = Several groups have this name. The student is created without a group.
import-issue-group-full = The group is full. The student was created without a group.
import-issue-group-archived = The group was archived before the import was applied. The student was created without a group.
import-left-out-download = Download the rows that will not be created
import-left-out-note = Names are erased when the import ends. Download the list now if you want to correct it.
import-left-out-why = Why it is not created
import-left-out-skipped = You chose to skip this row.
import-left-out-undecided = No decision was made for this row.
import-view-created = View the imported students
import-guardians-note = Imported guardians get no notices until they are verified and cannot enter the app until they are invited.
import-guardians-verify = Verify them
audit-action-import-left-out-exported = Rows left out downloaded
audit-action-guardian-merged = Duplicate guardian merged
students-first-guardian = Guardian
guardians-none = No guardian
guardians-view-identity = Identity not verified
guardians-verify-next = Verify and next
guardians-verified-next = Verified. This is the next one.
guardians-merge-section = Duplicate record
guardians-merge-hint = Is this person registered twice? Merge this copy into the record you keep.
guardians-merge-action = Merge into another guardian
guardians-merge-title = Merge the copy: { $name }
guardians-merge-intro = Nothing is deleted. Current links pass today to the record you keep; earlier charges, payments and history stay on this copy.
guardians-merge-search = Search for the record to keep
guardians-merge-keep = Record kept
guardians-merge-other = Choose another record
guardians-merge-children = Links that move
guardians-merge-no-children = This copy has no current link. It only leaves the searches.
guardians-merge-shared = Linked to both records: only the copy’s link ends
guardians-merge-unite = The copy has permissions the kept record lacks. What should happen?
guardians-merge-unite-yes = Add them to the kept record (attendance, charges, payer)
guardians-merge-unite-no = Leave the kept record’s permissions as they are; a student may be left without a payer
guardians-merge-verify = I checked the guardian’s document just now
guardians-merge-verify-help = Without this check the new links are unverified: notices and messages about the children wait until they are verified.
guardians-merge-account = This copy has an account: it loses access to the children, and the kept guardian must be invited.
guardians-merge-invitation = This copy’s pending invitation is cancelled.
guardians-merge-balance = The amount due stays on this copy: { $amount }.
guardians-merge-confirm = Merge the records
guardians-merged = Records merged. This is the one kept.
guardians-merge-final = A merge cannot be undone from the app.
guardians-merge-sure = Merge { $from } into { $to }?
invite-guardians-action = Invite guardians
invite-missing-action = Invite those without an account
invite-guardians-of = Guardians of { $name }
invite-guardians-all = Invite them all
invite-bulk-title = Review the invitations
invite-bulk-intro = No invitation has been sent yet.
invite-bulk-now = Invited today
invite-bulk-later = Invited tomorrow, because today’s email limit is reached
invite-bulk-no-email = Not invited: no email address
invite-bulk-already = Not invited: an invitation is already waiting
invite-bulk-account = Not invited: they have an account
invite-bulk-unverified =
    { $count ->
        [one] { $count } invited person’s link to the student is not verified: they get no notices before that.
       *[other] { $count } invited people’s links to the students are not verified: they get no notices before that.
    }
invite-bulk-confirm =
    { $count ->
        [one] Send { $count } invitation
       *[other] Send { $count } invitations
    }
invite-bulk-none = Nobody in this selection can be invited now.
invite-bulk-sending = Sending the invitations
invite-bulk-left = Left to invite
invite-bulk-done = Invitations sent
invite-bulk-sent = Invited

## 001 FR-020a: the audit log in words
audit-action-other = Another action
audit-action-school-created = School created
audit-action-school-activated = School activated
audit-action-activity-created = Activity created
audit-action-activity-updated = Activity changed
audit-action-activity-published = Activity published
audit-action-activity-discarded = Activity draft discarded
audit-action-activity-invited = Families invited to an activity
audit-action-activity-reminded = Families reminded of an activity
audit-action-activity-answer-recorded = Family answer to an activity recorded
audit-action-activity-supervisors-asked = Supervisors asked for an activity
audit-action-activity-supervisor-replied = Supervisor replied for an activity
audit-action-activity-printed = Activity participants printed
audit-action-activity-cancelled = Activity cancelled
audit-action-extra-session-added = Extra session added
audit-action-extra-session-edited = Extra session changed
audit-action-extra-session-cancelled = Extra session cancelled
audit-action-extra-session-seen = Extra session seen
audit-action-extra-session-type-added = Extra session type added
audit-action-extra-session-type-changed = Extra session type changed
audit-action-behaviour-note-sent = Teacher note sent
audit-action-behaviour-note-corrected = Teacher note corrected
audit-action-behaviour-note-exported = Teacher notes exported
audit-action-conversation-reviewed = Direct conversation reviewed
audit-action-thread-assigned = Private thread assigned
audit-action-thread-resolved = Private thread closed
audit-action-notification-center-read = Notification marked read by an assistant
audit-action-notification-center-read-all = All notifications marked read by an assistant
audit-action-tuition-receipt-issued = Receipt issued
audit-action-tuition-receipt-printed = Receipt printed
audit-action-tuition-receipt-downloaded = Receipt downloaded
audit-action-voice-policy-changed = Voice lessons switched on or off
audit-action-voice-lesson-prepared = Voice lesson prepared
audit-action-voice-lesson-started = Voice lesson started
audit-action-voice-lesson-action = Action in a voice lesson
audit-action-voice-lesson-ended = Voice lesson ended
audit-action-mcp-token-created = Assistant access token created
audit-action-mcp-token-revoked = Assistant access token revoked
audit-action-support-entered = Operator entered the school
audit-action-support-impersonation-started = Operator started acting as a member
audit-action-support-members-listed = Operator viewed the list of members
audit-field-student = Pupil
audit-field-other-student = Other pupil
audit-field-archived-student = Archived record
audit-field-guardian = Guardian
audit-field-payer = Payer
audit-field-staff-member = Staff member
audit-field-teacher = Teacher
audit-field-substitute = Substitute
audit-field-moderator = Moderator
audit-field-assignee = Assigned to
audit-field-supervisor = Supervisor
audit-field-group = Group
audit-field-programme = Programme
audit-field-term = Term
audit-field-academic-year = Academic year
audit-field-campus = Campus
audit-field-session = Session
audit-field-name = Name
audit-field-title = Job title
audit-field-name-ar = Arabic name
audit-field-name-latin = Latin name
audit-field-start-time = Start time
audit-field-end-time = End time
audit-field-month = Month
audit-field-archived = Archived
audit-field-active = Available
audit-field-enabled = Enabled
audit-field-level = Access level
audit-field-page = Page
audit-field-relationship = Relationship
audit-field-priority = Calling order
audit-field-receives-attendance = Receives attendance
audit-field-can-see-charges = Sees the fees
audit-field-is-payer = Pays the fees
audit-field-left-without-guardian = Pupil left without a guardian
audit-field-contact-language = Contact language
audit-field-has-email = Has an email
audit-field-email = Email
audit-field-number-verified = Number verified
audit-field-document = Document checked
audit-field-links = Links verified
audit-field-self = Adult pupil, own guardian
audit-field-school-number = School number
audit-field-sex = Sex
audit-field-date-of-birth = Date of birth
audit-field-insured = Insured
audit-field-purpose = Purpose
audit-field-source-format = File type
audit-field-rows = Rows
audit-field-rows-to-create = Rows to create
audit-field-rows-skipped = Rows skipped
audit-field-rows-failed = Rows with errors
audit-field-students-created = Pupils created
audit-field-guardians-created = Guardians created
audit-field-guardians-linked = Guardians linked
audit-field-teaching = Teaches
audit-field-assignments-ended = Assignments ended
audit-field-windows = Availability
audit-field-capacity = Capacity
audit-field-teaching-days = Teaching days
audit-field-slots = Timetable slots
audit-field-sessions-created = Sessions created
audit-field-sessions-updated = Sessions changed
audit-field-sessions-withdrawn = Sessions withdrawn
audit-field-sessions-cancelled = Sessions cancelled
audit-field-sessions-returned = Sessions restored
audit-field-cancel-reason = Reason for cancelling
audit-field-mark = Mark
audit-field-on-behalf = Reported by the office
audit-field-entered-after-start = Reported after it began
audit-field-mark-labels = Wording of the marks
audit-field-duties = People in charge of messages
audit-field-student-question-ages = Ages of pupils who may ask questions
audit-field-sender-corrections = Corrections by the sender
audit-field-recipient-count = Recipients
audit-field-group-chat-enabled = Group conversations
audit-field-notice-discussions-enabled = Discussion under notices
audit-field-staff = Staff
audit-field-guardians = Guardians
audit-field-answer = Answer
audit-field-accepted = Accepted
audit-field-supervisors = Supervisors
audit-field-new-target = New memorisation goal
audit-field-revision-target = Revision goal
audit-field-amount = Amount
audit-field-approval-limit = Limit without approval
audit-field-method = Payment method
audit-field-posted = Charges created
audit-field-legal-identifiers = Legal details on the receipt
audit-field-directory = List
audit-status-pending = Pending
audit-status-accepted = Accepted
audit-status-expired = Expired
audit-status-revoked = Revoked
audit-status-invited = Invited
audit-status-active = Active
audit-status-ended = Ended
audit-status-provisioning = Being set up
audit-status-draft = Draft
audit-status-published = Published
audit-status-withdrawn = Withdrawn
audit-status-discarded = Discarded
audit-status-reported = Reported
audit-status-confirmed = Confirmed
audit-status-in-progress = In progress
audit-status-submitted = Submitted
audit-status-scheduled = Scheduled
audit-status-changed = Changed
audit-status-taught = Taught
audit-status-cancelled = Cancelled
audit-status-uploading = Uploading
audit-status-analysed = To review
audit-status-applying = Being applied
audit-status-applicant = Applicant
audit-status-enrolled = Enrolled
audit-status-student-withdrawn = Withdrawn
audit-status-graduated = Graduated
audit-status-distinct = Different people
audit-status-duplicate-archived = Duplicate archived
audit-kind-staff-regular = Regular
audit-kind-staff-occasional = Occasional
audit-kind-staff-external = External
audit-kind-holiday = Holiday
audit-kind-closure = Closure
audit-kind-timetable-regular = Regular
audit-kind-timetable-special = Special period
audit-kind-cover-assigned = Substitute assigned
audit-kind-cover-cancelled = Session cancelled
audit-kind-cover-uncovered = No substitute
audit-kind-session-change-room = Room changed
audit-kind-session-change-time = Time changed
audit-kind-session-change-teacher = Teacher changed
audit-kind-session-change-cancel = Session cancelled
audit-kind-session-change-restore = Session restored
audit-kind-session-change-add = Extra session
audit-kind-tuition-tuition = Tuition
audit-kind-tuition-opening-balance = Opening balance
audit-kind-tuition-other = Other fee
audit-kind-tuition-discount = Discount
audit-kind-tuition-waiver = Waiver
audit-kind-tuition-cancellation = Cancellation
audit-kind-tuition-correction = Correction
audit-kind-tuition-original = Original
audit-kind-tuition-copy = Copy
audit-level-read = Read only
audit-level-act = Read and act
audit-relationship-self = The pupil
audit-purpose-absence-follow-up = Following up an absence
audit-purpose-other = Something else
audit-cancel-holiday = Holiday
audit-cancel-closure = School closed
audit-cancel-office = Office decision
audit-cancel-teacher-absence = Teacher away
audit-cancel-school-circumstance = School circumstances
audit-cancel-too-few-pupils = Too few pupils
audit-cancel-other = Another reason
audit-answer-agree = Takes part
audit-answer-decline = Does not take part
audit-reason-kept = The reason is kept with the attendance or absence record
audit-reason-added = New link added
audit-reason-reorder = Calling order changed
audit-reason-enrolment = At enrolment
audit-reason-confirmed-distinct-at-enrolment = Confirmed as different people at enrolment
audit-reason-confirmed-distinct-at-import = Confirmed as different people during the import
audit-reason-duplicate = Duplicate record
audit-reason-role-default = Comes with the role
audit-reason-operator-access = Operator access
audit-reason-sign-out-all = Signed out everywhere
audit-reason-assigned-by-office = Assigned by the office
audit-reason-resolved-by-assignee = Closed by the person in charge
audit-reason-enabled = Switched on
audit-reason-disabled = Switched off
audit-reason-teacher-prepared = Prepared by the teacher
audit-reason-teacher-started = Started by the teacher
audit-reason-teacher-ended = Ended by the teacher
audit-reason-opted-out = The school switched voice lessons off
audit-reason-deadline = Time limit reached
audit-reason-host-absent = The teacher was no longer there
audit-reason-authority-lost = The teacher was no longer allowed
audit-reason-withdrawn = Lesson withdrawn
audit-reason-provider-inactive = The voice service stopped
audit-reason-joined = A pupil joined
audit-reason-left = A pupil left
audit-reason-host-rejoined = The teacher came back
audit-reason-host-left = The teacher left
audit-reason-offered-turn = A turn was offered
audit-reason-ended-turn = A turn ended
audit-reason-removed = A pupil was removed
audit-directory-students = Pupils
audit-directory-guardians = Guardians
audit-directory-staff = Staff
audit-directory-student-cards = Student cards
audit-directory-class-roster = Group roster
audit-directory-groups = Groups
audit-directory-payers = Payers
audit-directory-payer-account = Payer account
audit-directory-audit = Audit log
audit-directory-grants = Permissions
audit-directory-inventory = Inventory
audit-directory-timetables = Timetables
audit-directory-campuses = Campuses
audit-directory-people = People
audit-directory-class-progress = Group progress
audit-directory-fee-schedules = Fee schedules
audit-directory-reconciliation = Takings
audit-directory-statement = Statement
audit-directory-charge = Charge
audit-directory-notice-recipients = Notice recipients
audit-directory-support-grants = Operator access
audit-directory-extra-session-types = Extra session types
audit-directory-my-groups = A teacher’s groups
audit-directory-my-details = A staff member’s details

## 008 FR-011, FR-012: the setup checklist and what a form still needs
setup-title = School setup
setup-progress = { $done } of { $total }
setup-done = done
setup-step-details = School details and weekend
setup-step-year = Academic year
setup-step-programme = Programme
setup-step-rooms = Rooms (optional)
setup-step-teacher = Teachers
setup-step-group = Groups
setup-step-students = Pupils
setup-step-timetable = Weekly timetable
setup-step-fees = Tuition fees (optional)
setup-import = Import from a file
setup-web-only = On the web only
missing-year = There is no academic year yet.
missing-year-add = Add an academic year
missing-programme = There is no programme yet.
missing-programme-add = Add a programme
missing-group = There is no group yet.
missing-group-add = Add a group
missing-fee-schedule = There is no fee schedule yet.
missing-fee-schedule-add = Add a fee schedule
audit-field-merged-from = Duplicate merged
audit-field-merged-into = Record kept
audit-field-flags-united = Permissions combined
audit-field-on = Date


links-order-current = Current order
links-order-proposed = Your proposed order
links-order-no-longer-linked = No longer linked
links-order-review-current = Review current order

paper-source-label = Source
paper-source-manual = Sheet { $number } · entered by { $name }
paper-source-photo = Sheet { $number } · read from photo and confirmed by { $name }
paper-photo-method-label = Method
paper-photo-method-read = Photo reading, then confirmed
paper-photo-method-manual = Manual entry

paper-photo-idle-hint = Point the camera at a student card or a sheet
paper-photo-move-back = Move back so the whole sheet is in view
paper-photo-reading-progress = Read { $done } of { $total }, hold still
paper-photo-read-complete = Whole sheet read
paper-photo-too-dark = Too dark: move closer to a light
paper-photo-blurry = Blurry image: hold the phone still
paper-photo-two-sheets = Two sheets in view: show one sheet at a time
paper-photo-private-note = The photo is read on this phone and never saved.
paper-photo-manual-entry = Enter manually

paper-photo-page-title = Page { $page }
paper-photo-page-range = Pupils { $from } to { $to }
paper-photo-page-duplicate = That is page { $shown } again. Show page { $next }
paper-photo-page-manual = Enter page { $page } manually

paper-photo-count-absent = Absent { $count }
paper-photo-count-late = Late { $count }
paper-photo-count-excused = Excused { $count }
paper-photo-count-present = Present { $count }
paper-photo-count-confirm = To confirm { $count }
paper-photo-another-sheet = Another sheet
paper-photo-review = Review

paper-photo-to-confirm-count = To confirm: { $count }
paper-photo-clear-count = Read clearly: { $count }
paper-photo-unread-count = Unread: { $count }
paper-photo-fold-note = The sheet is folded here. Flatten it and show it again, or answer manually.
paper-photo-reason-double = Two marks
paper-photo-reason-double-underlined = Two marks, one underlined
paper-photo-reason-faint = Faint mark
paper-photo-reason-unread = Unread
paper-photo-zoom-underline-hint = If the teacher underlined a circle, that one is proposed.
paper-photo-confirm-choice = Confirm: { $choice }
paper-photo-remaining-pupils =
    { $count ->
        [zero] Ready to send
        [one] 1 pupil left
       *[other] { $count } pupils left
    }
paper-photo-rescan = Read again
paper-photo-joined-pupils = Pupils who joined after printing

paper-photo-mostly-doubtful-title = Most marks are unclear
paper-photo-mostly-doubtful-body = The pen may be faint or the sheet too far away. A closer shot often helps, or entering by hand is faster than confirming every box.
paper-photo-clear-of-total = { $clear } clear answers out of { $total }
paper-photo-replaced-title = Replaced by another sheet
paper-photo-replaced-body = Sheet { $number } replaced it on { $date }. Nothing was read from this sheet.
paper-photo-open-sheet = Open sheet { $number }
paper-photo-layout-new-title = This sheet is newer than the app
paper-photo-layout-new-body = The sheet layout changed since this phone was last updated. Update the app to read it. Manual entry works now.
paper-photo-update-app = Update app
paper-photo-slip-title = This slip is handwritten and not read
paper-photo-slip-body = Written by hand by { $teacher }. Open its form to enter it; the teacher is already selected.
paper-photo-request-title = This request is handwritten and not read
paper-photo-request-body = Written by hand by { $teacher }. Open its form to enter it; the teacher is already selected.
paper-photo-open-form = Open form
paper-photo-nocam-title = Camera access denied
paper-photo-nocam-ios = Allow it in Settings, then Manbitna, then Camera. Without it, use Sessions and Paper sheets.
paper-photo-nocam-android = Allow it in Settings, then Apps, then Manbitna, then Permissions. Without it, use Sessions and Paper sheets.
paper-photo-open-settings = Open settings

paper-photo-pile-next = Read. Show the next sheet
paper-photo-pile-confirm-count =
    { $count ->
        [zero] Confirm sheets
        [one] Confirm 1 sheet
       *[other] Confirm { $count } sheets
    }
paper-photo-queue-title = Confirm sheets
paper-photo-queue-ready = Ready
paper-photo-queue-confirm =
    { $count ->
        [zero] Ready
        [one] 1 box to confirm
       *[other] { $count } boxes to confirm
    }
paper-photo-queue-handwriting =
    { $count ->
        [zero] No handwriting
        [one] 1 handwritten item
       *[other] { $count } handwritten items
    }
paper-photo-queue-privacy = Nothing is saved until you confirm. Closing the app clears unconfirmed readings.
paper-photo-queue-start = Start confirming
paper-photo-sent-next = Next
paper-photo-next-sheet = Next sheet
paper-photo-handwriting-count = Handwritten: { $count }
paper-photo-handwriting-other = Other handwritten passage
paper-photo-handwriting-type = Enter it

# 063: web sheet photo reading
paper-photo-choose-image = Take a photo or choose a file
paper-photo-read-from-image = Read from photo or file
paper-photo-private-note-web = The image is read in this browser only and is never uploaded or saved.
paper-photo-queue-private-web = Nothing is saved before you confirm. Closing or reloading this tab discards unconfirmed readings while keeping check-in recorded.
paper-photo-file-unsupported = This file is not a supported image. Choose a JPG, PNG, or WebP image, or enter the sheet by hand.
paper-photo-file-too-dark = The image is too dark. Pick a brighter photo, try the camera, or enter by hand.
paper-photo-file-blurry = The image is blurry. Pick a sharper photo, try the camera, or enter by hand.
paper-photo-file-missing-corners = Not all four corner marks are visible. Move back, choose a full photo, or enter by hand.
paper-photo-file-unreadable = Could not read this image. Choose another photo, try the camera, or enter by hand.
paper-photo-nocam-web = Camera permission is blocked. Allow it in your browser settings next to the site address, or take a photo or choose a file.
paper-photo-nocam-none = No camera was found. You can take a photo, choose a file, or enter by hand.
paper-photo-layout-new-web = This sheet layout is newer than this page. Refresh or wait for an update; manual entry works now.
paper-photo-layout-old-web = This sheet layout is older and cannot be read automatically. Manual entry works now.
paper-photo-sheet-progress = Reading sheet…
paper-photo-taken-unconfirmed = The bottom row is not crossed. Confirm the session was taken before sending.
paper-photo-day-sent-locked = This day was already sent and is ignored by reading.
paper-photo-back-to-form = Back to form
paper-photo-zoom-row = Enlarge row with neighbouring rows
paper-photo-rescan-missing = Read again for missing rows
paper-photo-pages-progress = Pages read: { $done } of { $total }
paper-photo-missing-pages = Missing pages: { $pages }
paper-photo-reading-error = Reading failed right now. Try again or enter by hand.
paper-photo-conflict-sent = This register was already submitted elsewhere. The earlier submission stands.
paper-photo-clear-rows = Clear rows ({ $count })
paper-photo-change-answer = Change answer
paper-photo-save-confirm = Confirm and save
paper-photo-apply-to-form = Fill form for review
paper-photo-skip-sheet = Remove from queue
paper-photo-check-in-camera = Start check-in camera
paper-photo-check-in-only-code = Checked in without reading because not all corner marks were visible.
paper-photo-choose-option = Choose the right answer
paper-photo-handwriting-empty = Type what is in the image
paper-photo-clear-empty = Blank
paper-photo-drop-reading = Discard reading
paper-photo-next-missing-page = Add page { $page }
paper-photo-sheet-named = Sheet { $number } · { $title } · { $teacher }
paper-photo-network-kept = Connection lost. The reading stays in this tab until the connection returns or the tab closes.
paper-photo-load-failed = Could not load the sheet reader. Check your connection or enter by hand.
paper-photo-other-pages = Choose another image
paper-photo-try-camera = Try camera
paper-photo-send-day = Confirm and send day
paper-photo-review-day = Review before sending
paper-photo-open-register = Open register
paper-photo-unknown-sheet = No sheet was found for that code.

# 061 phase 5: exercises, end of term, availability and choices
paper-sheet-exercises = Exercises sheet
paper-sheet-term = End-of-term sheet
paper-sheet-availability = Availability sheet
paper-kind-recitation = Memorisation
paper-kind-start = Start
paper-kind-exercises = Exercises
paper-kind-term = End of term
paper-kind-availability = Availability
paper-how-exercises = Cross the circle for pupils who handed the exercise in. Write new exercises below.
paper-how-term = Cross the phrases that fit each pupil, or write an extra note on the back.
paper-how-availability = Cross the hours when you can teach each week.
paper-print-exercises = Exercises sheets
paper-print-term = End-of-term sheets
paper-print-availability = Availability sheet
paper-choices-title = End-of-term phrases
paper-choices-hint = Nine phrases in three groups, up to 30 characters each.
paper-choices-saved = End-of-term phrases saved.
paper-choices-error = Enter 9 phrases, each between 1 and 30 characters.
paper-term-group-well = Did well in
paper-term-group-improve = Needs work on
paper-term-group-home = At home
paper-term-preview = What the guardian will read
paper-term-feedback = Extra note
paper-term-home-activity = Home activity
paper-term-goal-new = New goal
paper-term-goal-review = Review goal
paper-term-back-note = Note
paper-exercises-new = New exercises
paper-exercises-title = Title
paper-exercises-subject = Subject
paper-exercises-due = Due date
paper-exercises-done = Handed in
paper-availability-day = Day
paper-availability-hint = Select the hours available for each weekday.
paper-error-note-long = The note exceeds 280 characters.
paper-error-exercise = Check the exercise details.
paper-error-availability = Could not save availability windows.

# 066: changing a lesson from the week
change-time = Move to another time
change-teacher = Change the teacher
change-room = Change the room
change-cancel = Cancel it
change-now = Now: { $value }
change-open-lesson = Lesson page and register
change-times-title = Times that fit
change-times-empty = No time fits this week.
change-swaps-title = Swap with another lesson
change-swap-with = Swap with { $group }
change-other-time = Another time
change-field-date = Day
change-field-start = From
change-field-end = To
change-continue = Continue
change-when = When?
change-once = This time only
change-once-date = Only on { $date }
change-weekly = Every week
change-weekly-from = From { $date }
change-weekly-until = From { $date } to { $until }
change-before = Before
change-after = After
change-notify-families = Tell the families of { $groups } ({ $count } pupils)
change-teachers-told = Will be told: { $names }
change-notice-delay = The notice leaves in five minutes.
change-notice-now = The notice leaves at once because the lesson is soon.
change-single-title = Single changes already made to later lessons
change-single-keep = Keep them
change-single-replace = Replace them
change-teacher-joins = The group becomes one of theirs from { $date }.
change-prepared-also = Also changes in the timetable being prepared.
change-prepared-kept = The timetable being prepared keeps its own.
change-confirm-once = Confirm: this time only
change-confirm-weekly = Confirm: every week
change-done = Changed.
change-undo = Undo
change-undone = Undone.
change-recent-title = Recent changes
change-recent-empty = No changes to coming lessons.
change-not-saved = The change was not saved. Try again.
change-preparing = A timetable is being prepared.
change-section-free = Free
change-section-outside = Outside their recorded hours
change-section-busy = Busy
change-section-other = Other staff
change-room-free = Empty rooms
change-room-busy = Taken
change-busy-until = { $who } until { $time }
change-moved-room = Proposed room: { $room }
change-fits = Fits
change-group-busy = The group has another lesson then
change-teacher-busy = The teacher is busy: { $who }
change-room-taken = The room is taken: { $who }
change-day-off = A day off
change-outside-period = Outside the group's activity period
change-outside-hours = Outside lesson hours
change-outside-availability = Outside the teacher's recorded hours
change-rest-day = A weekly rest day
change-programme-day-off = The programme does not teach that day
change-pupil-overlap = Some pupils have another lesson
change-error-lesson-changed = The lesson changed since you opened it. This is how it is now.
change-error-place-taken = The place is no longer free.
change-error-lesson-started = The lesson has started and cannot be changed here.
change-error-register-marked = The register of this lesson has a mark.
change-error-already-undone = This change was already undone.
change-mark = Changed
change-error-nothing = Nothing changed.
change-undo-reason = Timetable change undone
change-sentence-move = { $group }: moved from { $before } to { $after }
change-sentence-teacher = { $group }, { $when }: { $after } instead of { $before }
change-sentence-room = { $group }, { $when }: room { $after } instead of { $before }
change-sentence-swap = { $group } and { $other } exchanged their times
change-sentence-cancel = { $group }, { $when }: cancelled
change-sentence-add = { $group }, { $when }: lesson added
change-sentence-weekly = Every week from { $date }: { $text }
change-nobody = nobody
change-no-room = no room
change-show = Timetable shown
change-add-title = Add a lesson
change-add-once-hint = Once only. The weekly timetable does not change, and families are told.
change-add-confirm-once = Add: this time only
change-add-confirm-weekly = Add: every week
change-add-done = Lesson added.
change-card-title = { $child }’s timetable changed
change-card-moved = { $group }: { $when } instead of { $slot }
change-card-new = { $group }: { $when }
change-card-cancelled = { $when }: cancelled
change-card-room = Room: { $room }
change-card-once = This time only
change-card-weekly = Every week, from { $date }
change-card-more = Other changes: { $count }
change-card-open = { $child }’s timetable
change-card-seen = Got it
change-channel-urgent = Urgent lesson changes
change-lesson-of = { $group } lesson
change-who-teaches = Who will teach this lesson?
change-which-room = Which room?
change-find-teacher = Search a teacher or a subject
change-find-room = Search a room
change-find-none = No results. Try another word.
change-report-absence = Teacher absent? Report the absence and find cover
change-move-ask = Where do you move the { $group } lesson? Press the new time.
change-type-time = Type the time
change-move-stop = Do not move it
change-regular-link = Usual timetables
change-moved-to = Moved to { $when }
change-clash-week = Clash in the week of { $date }.
change-show-school = Whole school
change-show-button = Show

# 066: push and email of a changed lesson (FR-031).
lesson-alert-changed = The lesson of “{ $group }” is now on { $date }, { $start } to { $to }
lesson-alert-added = New lesson for “{ $group }” on { $date }, { $start } to { $to }
lesson-alert-cancelled = The lesson of “{ $group }” on { $date }, { $start } to { $to }, is cancelled
lesson-alert-room = , in { $room }
lesson-alert-teacher = , with { $teacher }
lesson-alert-was = , instead of { $before }
lesson-alert-weekly = Every week from { $from }: { $text }
lesson-alert-undone = The earlier change was undone. { $text }
lesson-alert-child = { $child }: { $text }
change-taken = Busy
# 064: Public website (manbitna.com)
vitrine-meta-title = Manbitna · Free software for independent Islamic schools, in Arabic
vitrine-meta-description = Free charitable school software in Arabic for independent Islamic schools: attendance, cover, Qur’an memorisation, family messages, and iPhone and Android apps.
vitrine-ld-description = Arabic-first school operations and family communication platform for independent, full-time Islamic schools.
vitrine-brand = Manbitna
vitrine-skip = Skip to main content
vitrine-theme-label = Switch light and dark theme
vitrine-lang-group = Language
vitrine-menu = Menu
vitrine-enlarge = Enlarge image
vitrine-dismiss = Close
vitrine-nav-day = School day
vitrine-nav-progress = Qur'an progress
vitrine-nav-comms = Messages
vitrine-nav-mobile = Phone app
vitrine-nav-start = Getting started
vitrine-nav-faq = Questions
vitrine-cta-demo = Try Manbitna
vitrine-cta-connect = Sign in to school
vitrine-cta-connect-short = My school
vitrine-cta-contact = Email us to get started
vitrine-hero-line1 = Your Islamic school,
vitrine-hero-line2 = from attendance to
vitrine-hero-em = Qur’an memorisation.
vitrine-hero-lead = Manbitna is free school software. Staff, teachers and families can follow the school day and see how each pupil is doing.
vitrine-hero-note = Explore a school with fictional records. No account needed.
vitrine-hero-phone-alt = On iPhone · The 30-Juz map in the parent's hand
vitrine-day-h2 = A day in Manbitna
vitrine-day-lead = The director starts the day by checking who’s absent and which classes need cover.
vitrine-day-tab-home = Director Home
vitrine-day-cap-home = The director opens the day on what needs attention: absences, parent pickup replies, and behaviour notes.
vitrine-day-tab-today = Today's lessons & cover
vitrine-day-cap-today = Today's classes, late registers, absent pupils, cover, and paper sheets in one place.
vitrine-day-tab-register = Classroom attendance
vitrine-day-cap-register = Teachers mark pupils, scan student cards, or tap Mark remaining present in seconds.
vitrine-day-tab-finance = Tuition & fees
vitrine-day-cap-finance = Track family charges, payments, and receipts in a book kept separate from teacher pay.
vitrine-progress-h2 = Qur'an progress shared between teacher and parents
vitrine-progress-lead = Teachers record recitation and repetitions in class; parents see their child's progress and what to practise at home on web or phone, without ranking pupils.
vitrine-progress-tab-mem = 30-Juz memorisation map
vitrine-progress-cap-mem = Parents see mastered, active, and revision passages across all thirty Juz.
vitrine-progress-tab-sum = Monthly report & home note
vitrine-progress-cap-sum = Shows memorisation mark, completed repetitions, absences, goals, and suggested home practice.
vitrine-progress-tab-rep = Repetition map
vitrine-progress-cap-rep = A dedicated map tracking how well learnt passages are being consolidated.
vitrine-progress-tab-rec = Teacher's recitation sheet
vitrine-progress-cap-rec = Teachers record one pupil after another without leaving the group sheet.
vitrine-comms-h2 = Messages with parents and across the school
vitrine-comms-lead = Group chats, private messages, official notices, and urgent pickup requests live in one place, while family phone numbers stay with the office and never show to other parents.
vitrine-comms-tab-group = Groups & polls
vitrine-comms-cap-group = Class and staff groups with simple polls and school supervision.
vitrine-comms-tab-dm = Private messages
vitrine-comms-cap-dm = One-to-one messages with colleagues or parents without exposing phone numbers.
vitrine-comms-tab-disc = Questions on a notice
vitrine-comms-cap-disc = Practical questions on a trip notice are answered once for everyone, while personal replies stay private.
vitrine-comms-tab-pres = Parent pickup requests
vitrine-comms-cap-pres = When a lesson is cancelled or an emergency arises, staff track parent replies until gate handover.
vitrine-mobile-h2 = Manbitna on your phone
vitrine-mobile-lead = Pick a role and switch between iPhone and Android to see what the app looks like.
vitrine-mobile-platforms-label = Phone platform
vitrine-platform-iphone = iPhone
vitrine-platform-android = Android
vitrine-role-director = Director
vitrine-role-director-ios = iPhone · Director Home and items needing attention
vitrine-role-director-android = Android · Quick search and instant actions from the bottom bar
vitrine-role-guardian = Parent
vitrine-role-guardian-ios = iPhone · Child switcher, weekly attendance, and urgent requests
vitrine-role-guardian-android = Android · Child's 30-Juz Qur'an memorisation map
vitrine-role-teacher = Teacher
vitrine-role-teacher-ios = iPhone · One-handed attendance register (works offline)
vitrine-role-teacher-android = Android · Group recitation sheet in class
vitrine-role-admin = Office staff
vitrine-role-admin-ios = iPhone · Scan student cards at the door or in class
vitrine-role-admin-android = Android · Student directory and guardian contacts
vitrine-role-finance = Finance
vitrine-role-finance-ios = iPhone · Collection summary and recent payments
vitrine-role-finance-android = Android · Tuition follow-up and payment entry
vitrine-start-h2 = Start with what your school uses today
vitrine-start-step1 = Import pupil and family lists from Excel and check for duplicate names.
vitrine-start-step2 = Print weekly attendance sheets for teachers who prefer paper.
vitrine-start-step3 = Photograph the completed sheet. Check the entries before confirming attendance.
vitrine-start-sheet-alt = Weekly attendance sheet
vitrine-start-scan-alt = Reading attendance with a phone camera
vitrine-identity-h2 = Your school’s name and colours
vitrine-identity-lead = Each school picks its own colour palette, calendar, and currency at its own web address. Click any of the eight palettes to see the real school screen change:
vitrine-palettes-label = School colour palettes
vitrine-pal-sidr = Sidr
vitrine-pal-nour = Nour
vitrine-pal-zaytoun = Zaytoun
vitrine-pal-rumman = Rumman
vitrine-pal-bahr = Bahr
vitrine-pal-layl = Layl
vitrine-pal-teen = Teen
vitrine-pal-khuzama = Khuzama
vitrine-about-h2 = Why Manbitna?
vitrine-about-story = Manbitna is a charitable project for independent Islamic schools. The people who run it cover the costs. To ask how your school can get started, email
vitrine-commit-1-h3 = Completely free
vitrine-commit-1-p = A charity project with no monthly subscription, no setup fee, and no paid tiers.
vitrine-commit-2-h3 = Each school's records stay separate
vitrine-commit-2-p = One school never sees another school's data. If technical support is ever opened, the director is notified at once and can close it anytime.
vitrine-commit-3-h3 = Past records are never erased
vitrine-commit-3-p = Submitted registers and issued receipts stay intact. When a mistake happens, a dated correction is added with the reason.
vitrine-commit-4-h3 = Works on weak connections
vitrine-commit-4-p = Pages open quickly on ordinary phones, and teachers can mark attendance without internet and send it once connected.
vitrine-faq-h2 = Common questions
vitrine-faq-lead = Plain answers before you look around the demo school or write to us.
vitrine-faq-1-q = Why is it free, and will you charge later?
vitrine-faq-1-a = Manbitna is a charity project built to serve independent Islamic schools, with low running costs covered by the project. There is no subscription now or later.
vitrine-faq-2-q = Is the phone app only for parents, or for school staff too?
vitrine-faq-2-a = It is for everyone in the school on both iPhone and Android: director, office staff, teachers, finance officer, parents, and students. Each person sees the screens for their own work.
vitrine-faq-3-q = Where do teachers and parents sign in?
vitrine-faq-3-a = There is no login box on manbitna.com. Each school gets its own web address (such as nour.manbitna.com) and members sign in with a one-time code sent by email, or through the phone app.
vitrine-closing-h2 = Explore the demo school
vitrine-closing-sub = The demo school opens these exact screens pre-filled with fictional records so you can explore as a director, teacher, or parent without creating an account.
vitrine-footer-member-note = Already belong to a school using Manbitna?
vitrine-footer-tagline = Manbitna · منبتنا ("our place to grow")
vitrine-footer-demo = Demo school
vitrine-footer-privacy = Privacy policy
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
connect-title = Sign in to your school
connect-back-home = Back to home
connect-intro = Enter your email address to receive a sign-in code and open your school directly.
connect-code-title = Enter the code
connect-code-intro = If your address is registered, we have sent a six-digit code. It expires in { $count } minutes.
connect-choose-title = Choose your school
connect-choose-intro = Your account belongs to more than one school. Pick which one to open.
connect-handoff-title = Opening your school
connect-handoff-body = Opening { $school }…
connect-handoff-go = Open school now
connect-handoff-note = No cookie is stored on manbitna.com; your session stays on your school address only.
connect-empty-title = No active role
connect-expired-title = Selection expired
connect-expired-body = This school selection expired or was already used. Please start again.
connect-start-again = Start again
connect-tagline = Manbitna · منبتنا ("our place to grow")

# 067 · Unified weekly timetable and overview
wg-view-week = Week
wg-view-focus = Day focus
wg-view-label = View mode
wg-zoom-day = Focus { $day }
wg-back-to-week = Back to week
wg-cluster-count =
    { $count ->
        [one] { $count } lesson
       *[other] { $count } lessons
    }
wg-cluster-title =
    { $count ->
        [one] { $count } concurrent lesson
       *[other] { $count } concurrent lessons
    }
wg-cluster-more = +{ $count } more
wg-cluster-zoom = Zoom { $day }
subject-week-version-label = Timetable version
wg-recurring-summary = { $sessions } recurring · { $groups }
wg-legend-lesson = Lesson
wg-legend-cluster = 3+ concurrent
wg-legend-closed = Outside lesson hours
wg-legend-unavail = Unavailable
wg-hint-overview = Click a lesson to edit it, or a stacked card to view all lessons and zoom the day
wg-hint-focus = Focused on { $day } · Click another day strip to switch or click "Week" to return
wg-hint-readonly = Click any day to zoom into its details
wg-regular-scope-note = Changes here apply every week to the regular timetable.
schedule-week-prev-short = Prev
schedule-week-next-short = Next
wg-month-tag-span = { $from } / { $to } { $year }
change-past-weekly-only = This lesson has already started or its register is marked; changes will apply to upcoming weeks only.

# 068 paper sheets page
paper-tab-sheets = Sheets
paper-tab-teachers = Teachers on paper
paper-print-week-action = Print the week
paper-enter-sheet = Enter a sheet
paper-kind = Kind
paper-print-what = What to print
paper-print-attendance-included = Attendance — always printed
paper-print-none = Nothing to print. Choose a teacher or a sheet.
paper-print-too-many = More than { $max } pages. Print in batches.
paper-print-left-out = No numbered sheet this week: { $names }
paper-teacher-groups = Groups
paper-check-in-type = Type the number
paper-choose-teachers = Choose teachers
paper-photo-image = Choose an image
paper-print-every-week = Every week
paper-print-per-class = Per class
paper-print-for-teacher = For the teacher
paper-print-memorisation = Memorisation sheets
paper-pick-count = { $chosen } of { $total }
paper-pick-search = Search by name
