# Implementing the answers of applications

The plan that `design/atoms.md` is built by: the phases it is split into, what each has done or is to
do, and the decisions taken on the way that the design doesn't hold. Each phase can be merged on its
own, comes with its tests, and leaves the app working.

## Where it stands

| Phase | What                                   | State |
|-------|----------------------------------------|-------|
| 0     | Schema groundwork                      | done  |
| 1     | Storage and projection                 | done  |
| 2a    | Writing the draft                      | done  |
| 2b    | The form                               | done  |
| 3     | Submission as the first merge          | next  |
| 4a    | Merging and conflicts                  |       |
| 4b    | The kinds of changesets and their life |       |
| 5     | Fills                                  |       |
| 6     | History                                |       |
| 7     | Filtering                              |       |
| 8     | Items and files                        |       |

The order is 3, then 4a, 4b, 5 and 6. Phase 7 needs only main, so it can be done at any point after
3. Phase 8 comes last.

## Done

### 0: Schema groundwork

- A number keeps `first_unit`, the unit it was first published with, whatever it becomes.
- `nth_id` is shared, and `RowId` and `ItemId` stand next to `NodeId` and `OptionId`.

### 1: Storage and projection

- `applications.next_id`, `application_changesets` and `application_atoms`, every column and index
  of the design at once, `filled` and `filled_from` included.
- `src/models/answers/`: the atoms and their typed data (`atom.rs`), the changesets (`changeset.rs`),
  and the projection of an atom on a node (`projection.rs`), which casts along `can_become`,
  converts units and reads a number with no unit in its node's `first_unit`. A number cast to text
  is written with its unit, a date as a date.
- `Answers`: main now, main as of a sequence, and main with buffers laid over it, the draft being
  one. `Answers::on(&schema)` gives the `Form` a revision shows: values, rows in their order with
  their positions, and what the conditions hide, told in one pass in the order of the schema, row
  by row.

### 2a: Writing the draft

- The draft is opened with the application.
- `PUT /applications/{application}/answers/{key}` writes one field, whose key is `node` or
  `node:row`, the row being an id or the lid of a row the same buffer made.
- `POST /applications/{application}/rows` adds a row by its lid, which makes a retry harmless, and
  `PUT /applications/{application}/rows/{row}` moves, deletes or restores one.
- Every write sends the sequence of the view it was made from: 0 for the draft. It sets the atom's
  `base`, and its `replaces_id` to the atom main had at that sequence, as the design has it. A
  sequence main was never at is refused (422), and a write to a changeset that was merged or
  discarded too (409).
- A write that leaves an atom saying what main says deletes it, which is how a field is reverted.
  What it compares is what the two answers say on the field as it is now, whatever type, unit or
  labels they were written with: a switch left blank says it is off, and a list says its options
  in no order. `filled` is left out of it until phase 5.
- A repetition holds 100 rows at most (`NodeKind::MAX_ROWS`), the deleted ones aside: adding one
  more, or restoring one, is refused, and the form stops offering to add one. The writes are
  throttled, 120 a minute and 10,000 a day for each user, which the client meets by sending again
  later.
- A boolean is false until it is switched on: never blank, unless it is hidden, and `blank?` and
  `present?` don't apply to it.

### 2b: The form

- The show page sends the nodes for everyone, the answers of the draft keyed as the writes key them,
  the sequence, and the options of the choices that have at most 7 (`FEW_OPTIONS`).
  `GET /applications/{application}/fields/{field}/options` searches those of the others.
- `resources/js/components/application/`:
  - `visibility.ts` tells what is hidden as the server does, and is held to it by the vectors of
    `tests/fixtures/conditions.json`, which both run.
  - `autosave.ts` sends the writes one at a time. What is typed waits 500 ms, or until the field is
    left. Writes to the same target are folded into one, a failure is retried with a growing delay,
    a refusal is kept by its field, and a 401, 403, 404, 409 or 419 stops it.
  - `rows.ts` places the rows with `fractional-indexing`. The server takes only the keys it
    writes, which it can place another row against.
  - `formState.ts` keeps the answers and the queue of an application for as long as the tab is
    open, apart from the page. Going back to a page that was left finds the answers as they were
    left, which Inertia's history would otherwise replace with older ones.
- A choice with few options is radios or checkboxes, and one with more is a select that searches. A
  boolean is a switch. A long text shows how many characters it has.
- A submitted application, or one its viewer can't write to, is shown as a summary
  (`AnswerSummary.tsx`) rather than as a form.
- The form and the summary are shown a page at a time (`FormPages.tsx`, on RAC's `Wizard`), the page
  being named in the URL, `?page=<node>`, and gone to without a request.
  - The pages hidden by the answers are left out of the steps.
  - A page is complete, and ticked, once every required field it shows is answered, in every row
    (`pages.ts`). The summary ticks none.
  - On a small screen, the steps give way to "Page 2 of 5" and the buttons. A menu to go to any page
    is left for later.

## To do

### 3: Submission as the first merge

The merge, as far as the draft needs it, in the transaction of `Application::submit`, with the
application locked.

- **Validation** of the fields for everyone, on the current revision, in a module of its own that
  every merge will use:
  - a required field is answered, a required boolean is on, and a text keeps to its `max_length`;
  - what the answers hide asks for nothing;
  - the refusals are keyed as the writes are, `node` or `node:row`, for the form to show each by its
    field, and its page as not complete.
- The client's idea of a complete page (`pages.ts`) is to agree with it. It should be held to it by
  vectors both run, as the conditions are, in `tests/fixtures/validation.json`.
- **The clearing pass**: what the draft wrote to a field that is hidden in the result is deleted.
  The draft has no main under it, so nothing else is cleared.
- **The merge**: take sequence 1, set `since`, wipe the lids, and give the changeset its author (the
  owner who submits), its revision, `merged_at` and `user_agent`. A draft is merged even when empty.
- **Reading after submission**: the summary shows main as of sequence 1 on
  `submitted_repository_revision`, to the owners and to the reviewers. The open draft is read only
  before submission.
- **The form**:
  - Submit waits for the queue to be sent, then submits, and doesn't while a write was refused or
    the queue was stopped.
  - The refusals of the submission are put on their fields, and the steps of their pages show them.
  - Submit could move to the last page, as "Review and submit", going to the summary of the draft
    first. This is to decide.
- The 2 submitted applications of the development database have no merged draft and show nothing.
  Nothing is deployed, so they are reset rather than migrated.

### 4a: Merging and conflicts

Built on `owner_correction` alone, the next kind having nothing to add to the merge.

- An owner opens a correction once the application is submitted, writes to it as to the draft, and
  merges or discards it. The handlers are a sub-resource of the application, one for the correction
  and one for its merge, rather than verbs on `applications`.
- The writes already set `base` and `replaces_id`, so a write from a view older than main is taken,
  and is in conflict from the start. What is new is reading the conflicts and the merge.
- A refused sequence comes back as a 422 on `sequence`, which `autosave.ts` shows by the field that
  was written, as if its answer were wrong. It is to stop the queue instead, and ask for the page
  to be loaded again.
- The whole merge of "Merging", in order: the atoms that say what main says, the conflicts by key and
  by row, the validation, the clearing pass comparing main before with the result, the write order
  that keeps one live atom per key, and the discarding of a changeset left empty.
- **The view of an editor** is main with their buffer over it, each field they changed marked so,
  and each field in conflict showing what main has now beside what they wrote.
- **Resolving a conflict**:
  - for a field, keep what was written, which writes it again from a view that is up to date, or
    drop it, which reverts it;
  - for a row main deleted, restore the row or drop what was written in it;
  - for a deletion over a row main changed, delete it again or keep the row.
- The view comes with its sequence, so a page left open across a merge shows its conflicts once
  loaded again. Telling an open page of a merge as it happens is left for later.

### 4b: The kinds of changesets and their life

- `reviewer_correction` and `review`. A write goes to the buffer that the audience of its field
  calls for, so a reviewer has up to two open, merged apart.
- One open changeset per editor and kind. Someone who is both an owner and a reviewer is refused a
  second correction.
- What each state of the application lets be written and merged: corrections while submitted, a
  `review` from submission on. The corrections still open are discarded when the review starts.
- A buffer goes with the role it was opened in: an owner removed, or a reviewer leaving the team,
  loses theirs, without a warning or a notice.
- The page sends a reviewer the fields for reviewers only as well, which the form shows in their own
  pages or sections.
- **Deciding** is refused while a required field for reviewers only is unanswered on main. The other
  problems are shown as warnings.

### 5: Fills

- `filled` and `filled_from`, set by the write of a choice for the fields its option fills in the
  same audience. Another source overwrites a field, and the same one keeps a customised value,
  changing only `filled`.
- What an editor writes to a filled field carries main's `filled` and `filled_from`, as they are at
  each write rather than at the first, so a field customised in a buffer is still known as filled.
  Nothing writes them before then.
- The write answers with what it filled, for the form to show it at once. The client could work the
  fills out itself, from the data the options carry, which an offline layer would need. That is
  left until there is one.
- An action that brings back the filled value of a customised field.
- The query parameters that fill fields when an application is started.
- The fills that cross audiences, made by the merge (step 4), the draft's included, and shown in a
  reviewer's correction as what the merge will fill in.
- The API and external sources are left for later.

### 6: History

- The history of a field: its atoms that have a `since`, with their writer and changeset.
- The history of the merges, by kind.
- An owner's leaves out the fields for reviewers only, and the atoms a fill across audiences added
  to their changesets.
- Small enough to be folded into 4b.

### 7: Filtering

- `application_values` and its indexes. A function turns an atom into its rows, its value held in
  every form its type can be read as, a number counted in the smallest unit of its dimension.
- Brought up to date by every merge (step 7), under a shared lock of the repository taken before the
  application's. A `laravel` command rebuilds it.
- The publication that gives a number its first unit rescales that node's rows in one statement.
- Filters and sorting on the applications of a repository. The columns of a `RepositoryView` are
  read from projected atoms, as the page of an application reads them, not from this table.

### 8: Items and files

- A file node in the schema, and the rule on the number of its files, checked by the merge.
- Uploads, file items, and the flag on the extra items of a node that went from several to one.
- A scheduled cleanup of the uploads nothing points at.
- GeoJSON comes later.

## Working offline

Filling in a form may one day have to survive a lost connection. Nothing done so far stands in its
way, and what comes next is to keep it so:

- A write is replayable: a row is made by the client's lid, which makes a retry harmless, an answer
  is written whole, and the sequence it was made from goes with it.
- The writes are kept in a queue, sent one at a time, which an offline layer would save, in
  IndexedDB, and send again when the page is next opened.
- The answers are kept apart from the page (`formState.ts`), where they would be loaded from what was
  saved rather than from what the server last sent.
- Visibility is worked out on the client by the same rules as the server, which completion is to be
  as well (phase 3). Fills would have to be (phase 5).
- A write is not to depend on an answer of the server to a write before it, beyond the ids of rows,
  for which the lid stands in.
