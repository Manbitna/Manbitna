# Feature Specification: School subdomains

**Feature Branch**: `dogganidhal-school-subdomains`

**Created**: 2026-12-04

**Status**: Approved for planning (2026-12-04)

**Amended**: 2026-12-06. School subdomains use paths without the redundant school slug.

**Input**: “We want to make schools be reachable using slug.manbitna.com URLS.” The school address
stays in the browser for sign-in and school pages. Each school has its own browser session.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Open the school by name (Priority: P1)

A guardian types `https://sidr.manbitna.com`, signs in with their usual email code and bookmarks
their child's page. The school name stays in the address bar as they work.

**Why this priority**: The office needs one address it can give to every family and staff member.

**Independent Test**: From a fresh browser, open a fictional school's address, sign in, follow a
school link and reopen the bookmark. Repeat for a second school without changing the deployment.

**Acceptance Scenarios**:

1. **Given** a signed-out member, **when** they visit the school's address, **then** sign-in and
   the resulting role home both use that address. With several roles there, they choose a role.
2. **Given** a member already signed in at this address, **when** they reopen the school root,
   **then** they reach their home or local role chooser without requesting another code.
3. **Given** a school invitation or inbox alert, **when** the recipient follows a new web link,
   **then** it opens on the sending school's address and the existing access rules still apply.
4. **Given** a bookmark with the matching school slug in its path, **when** it opens on the
   school address, **then** the browser reaches the short address with the same page and query.
   Forms already open at the former address can still be submitted.

### User Story 2 - Keep two school visits separate (Priority: P1)

A teacher at Sidr who is a guardian at Nour can keep both schools open in separate tabs.

**Why this priority**: A familiar address is useful only if it cannot show or change the wrong
school's records.

**Independent Test**: Use two fictional schools, an account that belongs to both, and one that
belongs only to Sidr. Exercise the same pages and forms on both addresses.

**Acceptance Scenarios**:

1. **Given** a session only at Sidr, **when** the member visits Nour, **then** Nour asks for its own
   sign-in. Signing out of Sidr alone does not end an existing Nour session.
2. **Given** a member of both schools, **when** a Sidr address contains a Nour page path, invitation
   or notice link, **then** it shows no Nour data and changes neither school's records. In
   particular, it does not consume the invitation or acknowledge the notice.
3. **Given** a person with no active role at Sidr, **when** they sign in there, **then** no other
   school's home is used as a fallback. An ended role grants no access on the next request.

### Edge Cases

- An unassigned address or closed school shows a not-found page, not another school's sign-in.
  Suspension does not override the access restrictions defined by feature 008.
- A name already used for the demo, staging or mail service cannot become a school's address.
  An existing conflicting slug must be reported before rollout, never silently renamed.
- Bookmarks and invitations issued on `manbitna.com` before this change still work.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Each production school MUST be reachable at `https://{slug}.manbitna.com`, using
  its unique school slug. A new school with an available name MUST NOT require a separate deployment.
- **FR-002**: Sign-in, role choice, school navigation, forms and new school invitation and alert
  links MUST use the intended school's address. On a school subdomain, role paths MUST start
  with the role, for example `https://sidr.manbitna.com/teacher/`. The school root MUST lead
  to sign-in, role choice or the appropriate role home.
- **FR-003**: A school address MUST NOT grant access. Every protected read and write MUST
  require the existing active membership, role and relationship checks for that school. The
  operator console and other schools' records MUST NOT be served on a school address.
- **FR-004**: A school sign-in MUST stay within that browser host. Changing school MUST be
  explicit and require a session at the destination. Changing roles within a school MUST NOT
  require signing in again.
- **FR-005**: The existing main-site links, Android API routes and schema, staging and separate
  demo MUST keep their current behavior. The API's web home link uses the canonical browser
  address. No school address is assigned to a visitor's demo copy.
- **FR-006**: School addresses MUST use a single valid hostname label, not a reserved platform
  name. An unknown or closed school MUST NOT open a workspace.
- **FR-007**: On a school subdomain, old bookmarks with the same school's slug MUST redirect
  to the short path, preserving the query. Existing same-school form and register submissions
  MUST still work. Old paths naming another school MUST be refused before accessing its records.

### Key Entities

- **School slug**: The existing unique name in a school link, e.g. `sidr`; no new identifier.
- **Membership**: A person's role at one school. A school address selects a destination, not a
  membership or a permission.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: At two fictional schools, a member can start at the school root, sign in, open a
  role page and reopen a bookmark without leaving that school's hostname or seeing the school
  slug repeated in the page path. A former bookmark reaches that same address.
- **SC-002**: For a single-school account and a dual-school account, none of the wrong-school
  page, form, invitation or notice cases in Story 2 discloses a school record or changes one.
- **SC-003**: A pre-existing main-site bookmark, a pre-existing invitation, the demo entrance and
  a staging sign-in still open on their original hosts after school addresses are enabled.

## Assumptions

- This extends [001's web routing decision](../001-school-workspace-access/research.md#r6-urls-and-context-switching).
  Existing school slugs, email sign-in, permissions and [the separate demo](../010-demo-school/spec.md)
  are reused. School-owned domains, slug renaming, shared sign-in across hosts and a redesign of
  the sign-in page are out of scope.
