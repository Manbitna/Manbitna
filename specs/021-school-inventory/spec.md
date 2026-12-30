# Feature Specification: School inventory

**Feature Branch**: `021-school-inventory`

**Created**: 2026-12-11

**Status**: Web and JSON API built; app screens amended 2026-12-12

**Input**: Keep an inventory of the school's equipment (tables, computers and so on). Each item has
a number and may be assigned to a room. Founder decisions of 2026-12-11: the room is optional and
every move is recorded; the number is proposed automatically and may be replaced by the one already
on the item; web first; the office only.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Register the school's equipment (Priority: P1)

An office user records what the school owns. Each item gets its own number, which is written on the
item. Identical items, such as thirty pupil tables, are added in one go with consecutive numbers.

**Independent Test**: In an empty school, add one computer with the number from its sticker, then
thirty tables at once. Find each in the list by its number.

**Acceptance Scenarios**:

1. **Given** no number is typed, **When** the office adds an item, **Then** it receives one more
   than the highest number in the school.
2. **Given** a typed number that no item holds, **When** the item is added, **Then** it keeps that
   number.
3. **Given** a number already held by another item, retired ones included, **When** the office
   tries to use it, **Then** nothing is saved and the form says the number is taken.
4. **Given** a quantity of thirty, **When** the office adds them, **Then** thirty items with
   consecutive numbers appear, or none do if any of those numbers is taken.

### User Story 2 - Know what is in each room (Priority: P1)

The office filters the list by room, type or state, and moves an item when it changes place.

**Independent Test**: Put items in two rooms and leave some without one. Filter by each room and by
"no room". Move one item and read its history.

**Acceptance Scenarios**:

1. **Given** items in several rooms, **When** the office filters by one room, **Then** only that
   room's items are listed, with their count.
2. **Given** an item in a room, **When** the office moves it to another room or to no room,
   **Then** the item shows the new place and its history shows who moved it, when, from where and
   to where.
3. **Given** an archived room, **When** the office adds or moves an item, **Then** that room is not
   offered; items already there still show its name until they are moved.

### User Story 3 - Keep the record true over time (Priority: P2)

The office marks an item as needing repair, corrects a mistake, or retires an item that is broken,
lost or given away.

**Independent Test**: Mark a computer as needing repair, retire a table with a reason, then restore
it. Read both histories.

**Acceptance Scenarios**:

1. **Given** an item in service, **When** the office marks it as needing repair, **Then** it can be
   listed with the others in that state.
2. **Given** an item, **When** the office retires it with a reason, **Then** it leaves the default
   list, stays readable under "retired" with its history, and keeps its number.
3. **Given** an item retired by mistake, **When** the office restores it with a reason, **Then** it
   returns to the list and both events stay in its history.
4. **Given** a retirement or restoration without a reason, **When** submitted, **Then** it is
   refused.

### Edge Cases

- Two office users adding items at the same moment never receive the same number; the second one is
  asked to try again.
- A retired item cannot be edited or moved until it is restored.
- A filter with no results shows a clear empty state; so does a school with no items yet.
- A school with no rooms can still keep an inventory; every item has no room.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The office MUST be able to add an item with a type (the school's own word, such as
  table or computer, with the types already in use offered while typing), an optional room from the
  school's rooms, a condition (good or needs repair) and an optional note.
- **FR-002**: Every item MUST have a whole number, unique within the school. The system proposes the
  highest number plus one; the office MAY type another free number. A retired item keeps its number.
- **FR-003**: The office MUST be able to add from 1 to 50 identical items at once, numbered
  consecutively from the proposed or typed number, all or none.
- **FR-004**: The office MUST see a list ordered by number, with type, room, condition and note,
  filterable by room (including no room), type, condition and retired, find one item by its number,
  and see how many items match.
- **FR-005**: The office MUST be able to change an item's number, type, room, condition and note.
- **FR-006**: The office MUST be able to retire an item and restore it, each with a reason. Items
  are never deleted.
- **FR-007**: Every addition, change, retirement and restoration MUST be recorded with who, when,
  what changed from and to, and the reason where required; the item's page shows this history.
- **FR-008**: Only the director and administrators of the school may see or change its inventory.
  Teachers, finance officers, students and guardians see nothing of it, and neither does any other
  school. Access is re-checked on every read.
- **FR-009**: Every screen MUST follow the school's language and direction, with the school's digit
  style, and work on a phone.
- **FR-010**: The apps' inventory screens MUST use a JSON API with the same rules as the web pages
  (`contracts/openapi.yaml`): the numbered list with its filters and count, one item with its
  history, a move or other change, retirement and restoration with a reason, and adding up to 50
  identical items all or none. Every operation needs the same access as the web (FR-008), checked on
  each request.
- **FR-011**: A refused input MUST name the field and say why in the school's language, as on the web;
  an app never sends a number that the school already holds without being told.
- **FR-012**: The Android and iPhone apps MUST offer the inventory to the director and administrators
  only, with the same list, item page and add sheet (017 FR-003).
- **FR-013** *(added 2026-12-29)*: The office MUST be able to move, set the condition of, or retire the
  selected items at once, all or none; retiring takes one reason. Each item gets its own history
  entry. Moving and setting the condition skip retired items, and retiring skips items already
  retired. At most 1,000 items change at once. Web, Android and iPhone.

### Key Entities

- **Inventory item**: one physical object of one school: number, type, optional room, condition,
  optional note, and whether it is retired.
- **Room**: the existing room of the timetable (feature 003).
- **History entry**: the existing audit record of a change to an item.

## Success Criteria *(mandatory)*

- **SC-001**: The office registers thirty identical tables in under one minute.
- **SC-002**: The office answers "what is in this room?" in one selection from the inventory list,
  and "where is item 42?" in one search.
- **SC-003**: Every item's past places are readable from its page, with who moved it and when.
- **SC-004**: A user of another role or another school sees zero items.

## Out of scope

Purchase price, value and depreciation; lending an item to a person; photos; printed labels and
scanning; consumable stock counted by quantity; import from a spreadsheet.

## Assumptions

- A number is a whole number. A school whose stickers carry letters records the sticker text in the
  note.
- Equipment needs no personal data. The note is about the object, not about people.
- No new permission: the director and administrators manage the inventory, as they manage rooms.
