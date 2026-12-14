# Feature Specification: Interactive search

**Feature Branch**: Current working branch
**Created**: 2026-12-14
**Status**: Draft
**Input**: Search automatically while typing when finding people, courses or other records for an action.

## User Scenarios & Testing

### User Story 1 - Find a record while working (Priority: P1)

An authorised school user types part of a name in a search used to find or select a record. Matching results update without pressing Search, and the user can choose the desired record and continue the action.

**Independent Test**: Search for a fictional student while creating a charge, refine the query, and select the student without submitting the search.

**Acceptance Scenarios**:

1. **Given** a search field in a school workflow, **When** the user enters two characters and pauses briefly, **Then** matching results appear automatically.
2. **Given** displayed results, **When** the user changes the query, **Then** results update to match the latest query without another action.
3. **Given** an action form with entered data, **When** the user searches, **Then** unrelated form values remain intact.

### User Story 2 - Search safely and accessibly (Priority: P1)

The user receives relevant, permitted results in Arabic or another supported language and can operate the search using keyboard or assistive technology.

**Independent Test**: Search using Arabic letter variants and a keyboard in two fixture schools, including a user lacking access to the matching record.

**Acceptance Scenarios**:

1. **Given** an authorised user, **When** searching, **Then** only records visible in the current school and under current permissions appear.
2. **Given** a slow connection and rapidly changing input, **When** responses arrive out of order, **Then** older results do not replace results for the latest input.
3. **Given** a cleared query, **When** no text remains, **Then** stale results are removed or the field's unfiltered initial state is restored. Searches with an existing minimum also clear results below that minimum.

### Edge Cases

- Empty results and search failures are distinguishable; retry remains possible.
- Input composition, deletion, pasted text, and Arabic diacritics and variants work correctly.
- A manual search remains available where JavaScript is unavailable on the web.
- A pending search must not submit or mutate the action being prepared.

## Requirements

### Functional Requirements

- **FR-001**: Search fields for finding records in school workflows, including action pickers and directories, MUST update results automatically no later than two entered characters and after subsequent edits; existing local filters may update immediately.
- **FR-002**: Searches MUST wait briefly for typing to settle, and only the latest query may determine displayed results.
- **FR-003**: Clearing input MUST remove stale query results or restore the initial unfiltered state; searches with a minimum MUST also clear results below that minimum.
- **FR-004**: Search MUST preserve other action form fields and never perform the action itself.
- **FR-005**: Results MUST obey the existing current-school, role, relationship and contact-visibility checks at every read, and Arabic matching rules remain unchanged.
- **FR-006**: Web, Android and iPhone school workflows MUST provide equivalent behavior wherever the underlying search exists. Web search MUST retain its manual fallback.
- **FR-007**: Search results, empty and error states MUST be usable in RTL and accessible using keyboard and assistive technologies; all new user-facing copy is translated.

## Success Criteria

### Measurable Outcomes

- **SC-001**: In every covered search, a user can find and select a matching record without pressing Search.
- **SC-002**: In tests with responses delivered out of order, 100% of displayed results correspond to the latest query.
- **SC-003**: In both fixture schools, searches expose no records outside the user's current permissions.

## Assumptions

- Two characters and a short pause are reasonable defaults; existing search endpoints with stricter thresholds retain them.
- Scope covers existing school searches and selection workflows, not adding new searchable datasets or changing access rights.
