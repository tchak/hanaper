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
| 3     | Submission as the first merge          | done  |
| 4a    | Merging and conflicts                  | next  |
| 4b    | The kinds of changesets and their life |       |
| 5     | Fills                                  |       |
| 6     | History                                |       |
| 7a    | Answers in the reviewers' table        |       |
| 7b    | Filtering                              |       |
| 8     | Items and files                        |       |

The order is 3, then 4a, 4b, 5 and 6. Phase 7a needs only main, so it can be done at any point after
3, and 7b after it. Phase 8 comes last.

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
  in no order. `filled` is left out of it until phase 5, and the main atoms the field can't show
  whole until 4a. `design/atoms.md` was written to compare atoms as they are stored, and now holds
  this rule.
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

### 3: Submission as the first merge

- `Application::submit` merges the draft (`ApplicationChangeset::merge_draft`) in its transaction,
  on the application as it is once locked, and on the revision it answers by then.
- `src/models/answers/validation.rs` tells what the fields for everyone that the answers show don't
  meet (`unmet`), each named by the attribute that asks it: `required`, `max_length`, `positive`,
  `min`, `max` and `past`. It goes field by field in the order of the schema, each in the rows of
  its repetition in their order, and gives the first a field doesn't meet. `check` refuses a form
  once per field, by its `node`, with the message of the first. The clock is
  `Schema::latest_now`, the time in UTC+14, which the issues of a schema already went by.
- The client runs the same rules (`unmetIn`, `latestNow` in `pages.ts`), and both are held to the
  vectors of `tests/fixtures/validation.json`. A page is complete once it lacks nothing
  (`lacksOf`), an answer the server refused to save included.
- The clearing pass deletes what the draft wrote that the result hides, by its atoms, and the rows
  the draft deleted with what was written in them. Then the atoms take sequence 1 and lose their
  lids, and the changeset its author, revision, `merged_at` and `user_agent`.
- The writes authorize by `ApplicationPolicy::view`, and are refused with a 409 by the state of
  the application, which flashes `SubmittedMeanwhile` when it was submitted meanwhile. The policy
  `write` still tells the page whether to show the form.
- The page shows main once the application is submitted. `GET
  /applications/{application}/as-submitted` shows main as of sequence 1 on
  `submitted_repository_revision_id`, linked from the summary while the two revisions differ.
  The members of the team an application was submitted to read main on
  `GET /repositories/{repository}/applications/{application}`, linked from the table by its id
  (`ApplicationPolicy::review`).
- `?page=review-and-submit` is the step after the pages (`ReviewStep.tsx`): what each page lacks,
  with a link to it, the answers whole (`WholeSummary`), then the team and Submit, or why the draft
  can't be submitted. Submit waits for the queue (`FormState::settled`) and sends nothing while a
  page lacks something or a write was refused. The links to the pages are visits, unlike the steps.
- The refusals of a submission come back as the page's errors, by field, and are put on their
  fields in the rows the client's rules tell (`refusalsByKey`). One the client no longer finds is
  left out: the field was answered since. Their pages are marked in the steps.
- A 409 on a write stops the queue as out of date, and the page is loaded again.
- `GET /applications/{application}/submission` thanks the applicant once the application is
  submitted. A draft is sent to its form.
- The development database had 3 submitted applications rather than 2. The one submitted with an
  open draft was put back to draft by hand, its transition deleted and its draft kept. The two with
  no changeset at all, from before the atoms, have nothing to merge and stay submitted, with an
  empty main.

## To do

### 4a: Merging and conflicts

Built on `owner_correction` alone, the next kind having nothing to add to the merge.

- An owner opens a correction once the application is submitted, writes to it as to the draft, and
  merges or discards it. The handlers are a sub-resource of the application, one for the correction
  and one for its merge, rather than verbs on `applications`.
- **Opening a correction** locks the application (`FOR UPDATE`), then checks its state and that the
  user owns it, so it can't cross `start_review`, which discards the corrections under the same
  lock. Opening one that is open already gives it back, so a second press is harmless.
- The table holds the rule of one correction per editor: a unique index on
  `(application_id, author_id)` where `sequence is null` and `kind` is a correction, whichever
  kind. The migration of the atoms is not deployed, so it is changed rather than followed by
  another.
- The form after submission goes through `repository_revision_id`, as the summary does. Before it
  is shown, the application is checked to be on the latest published revision, and moved to it if
  not. A publication already moves the pending applications to the revision it publishes, so this
  is a guard that should never act.
- The writes already set `base` and `replaces_id`, so a write from a view older than main is taken,
  and is in conflict from the start. What is new is reading the conflicts and the merge.
- A refused sequence comes back as a 422 on `sequence`, which `autosave.ts` shows by the field that
  was written, as if its answer were wrong. It is to stop the queue instead, and ask for the page
  to be loaded again.
- **What says what main says**, now that a buffer has a main under it, takes its exception: a
  main atom that its field can't show whole, which `projection.rs` tells as it casts it (a list
  cut to its first option, a moment cut to its day, a number rounded, anything shown as text). A
  write that says what such an atom shows is kept as a change rather than deleted, so an editor
  who confirms what they see replaces what the field only showed in part. The write and step 1 of
  the merge go by the same function, `said` as it is now with this added.
- **The merge locks** the repository (`FOR SHARE`), then the application (`FOR UPDATE`), and only
  then reads the revision it validates against. 4a could do without the repository, a publication
  waiting for the application anyway, but phase 7b needs it, and taking it from the first merge
  keeps the order of the locks from changing once merging is shipped. See "Locks" in
  `design/atoms.md`.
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
  second correction, by the index of 4a.
- **Opening a reviewer's buffer** locks the team the application was submitted to (`FOR SHARE`),
  then the application (`FOR UPDATE`), then checks that the user is still in the team. The team,
  not the repository: a team goes on reviewing what was submitted to it from a repository it was
  since unassigned from, which removing one of its members doesn't lock.
- What each state of the application lets be written and merged: corrections while submitted, a
  `review` from submission on. The corrections still open are discarded when the review starts.
- A decided application keeps the revision it was decided on: the form of a `review` written to it
  goes through that revision, and is not moved to the latest.
- A buffer goes with the role it was opened in: an owner removed, or a reviewer leaving the team,
  loses theirs, without a warning or a notice.
  - `Team::remove_member` locks the team (`FOR UPDATE`) before its repositories, as it locks them
    now, and deletes the membership. It then locks, in the order of their ids, the applications
    submitted to the team on which the member has a `reviewer_correction` or a `review` open, and
    deletes them, their atoms going with them. An opening either is done before, and its buffer is
    found, or comes after, and finds the user out of the team.
  - A write under way holds the application in share, so the discard waits for it, and a write
    that comes after finds its changeset gone: a 409, rather than a key that no longer points at
    anything.
  - Every way of taking a role away goes through this. `remove_member` is the only one so far:
    leaving the organisation leaves the teams as they are, and nothing removes an owner yet. What
    comes to remove one locks the application and discards their `owner_correction` in the same
    transaction.
- The page sends a reviewer the fields for reviewers only as well, which the form shows in their own
  pages or sections.
- **Deciding** is refused while a required field for reviewers only is unanswered on main. The other
  problems are shown as warnings.

### 5: Fills

- `filled` and `filled_from`, set by the write of a choice for the fields its option fills in the
  same audience. Another source overwrites a field, and the same one keeps a customised value,
  changing only `filled`.
- A buffer holds only the fills it made. Carrying main's `filled` and `filled_from` with each write
  would overwrite a fill the buffer made itself, such as the draft's, which has no main under it:
  what a buffer filled and what it copied from main can't be told apart once stored.
  - A fill in the buffer writes the value, `filled` and `filled_from` of the field's atom.
  - What an editor types leaves `filled` and `filled_from` as they are, as the upsert already does.
    An atom the buffer made by typing has none of its own.
  - An atom with none of its own stands for those of the main atom it replaces (`replaces_id`), the
    one its editor was shown. They are read from there by the editor's view, to tell a field
    customised, by what says what main says, and by a fill that tells the same source from another.
  - The merge writes them into the atoms that have none of their own, from the live main atom each
    replaces, which is the one at its base once the conflicts are resolved. It is done as the lids
    are wiped, while the atom is still the buffer's, so no merged atom is written again.
  - A buffer's own fill comes before main's: it is the latest choice of its editor. If main's choice
    changed meanwhile, the choice is in conflict, and is resolved there.
- What says what main says takes in `filled` and `filled_from`, by the same function as the value,
  each atom's being its own or those it stands for: `filled` compared as the field shows it, with
  the same exception, and `filled_from` as it is stored.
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

### 7a: Answers in the reviewers' table

- The node columns of a view show what main answers. They are read from projected atoms, as
  `design/atoms.md` has it, and need no `application_values`.
- **Projected on the aggregate**, the schema the columns come from, rather than on the revision
  each application answers. One schema serves the page, and a column has one type and one unit,
  which an export needs as well. A publication moves the pending applications to its revision, so
  only a decided application can be on an earlier one, and its line differs from its page in three
  ways:
  - its values are cast to the latest type and unit, what a type can become never growing: 5 km on
    its page is 5000 m in the table;
  - the conditions are the latest ones, so one a later revision added can hide what its page shows.
    What its own revision hid was cleared by its merge, and can't come back;
  - the column of a removed node shows what it was answered, which the page of an application on
    the latest revision leaves out.

  A node never moves into or out of a repetition, so the rows are the same on any revision. A
  removed node is put back after the nearest node ahead of it that is still there: a condition
  whose source a later revision moved below it can't be resolved, and hides nothing.
- **Only what the shown columns need is loaded.** `needed_for` gives the nodes of the columns,
  the nodes that hold them, a repetition's markers being its rows, and the sources of their
  conditions, then those of the sources, until none is added. A condition only looks at the fields
  ahead of its node and a hidden source has no answer, so what is left out only decides what else
  is left out. `Answers::on` and `hidden` take the aggregate as well as a schema, and the `Form`
  they give is right for the columns asked for only. The live atoms of those nodes are one query
  for a page of applications.
- **Pages**: the table is paged, still by `submitted_at` then id, both descending. 7b sorts the
  same pages.
- **Lines**: `ApplicationTable` turns a page and the columns of a view into lines, the shape a
  spreadsheet export will be flattened from.
  - An application's line holds the fixed columns and the fields outside any repetition, and leaves
    the columns of a repetition empty.
  - Under it comes a line for each live row of a repetition that a shown column is in, holding the
    columns of that repetition, the others empty. The repetitions follow each other in the order of
    the schema, each row in its order: joining them would give a line for each pair of rows. A
    repetition can't hold another, so there is one level.
  - A row's line is named by the label of its repetition and the id of the row, which stays the
    same when rows are moved or deleted, unlike its place.
  - A value its conditions hide is an empty cell. A hidden repetition has no lines.
- The rows are shown under their application, folded, with RAC's expandable rows: `treeColumn` on
  the ID column, a `chevron` button in it, and `expandedKeys` empty at first. An application with
  no row in the shown repetitions has nothing to unfold. Turning lines into the items of the tree,
  and showing a value as the summary does, are plain modules.
- The fields for reviewers only get their columns with 4b, which sends them.

### 7b: Filtering

- `application_values` and its indexes. A function turns an atom into its rows, its value held in
  every form its type can be read as, a number counted in the smallest unit of its dimension.
- Brought up to date by every merge (step 7), under the shared lock of the repository that merges
  take from 4a on. A `laravel` command rebuilds it.
- The publication that gives a number its first unit rescales that node's rows in one statement.
- Filters and sorting on the applications of a repository, on the pages of 7a.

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
- Visibility and completion are worked out on the client by the same rules as the server. Fills
  would have to be (phase 5).
- A write is not to depend on an answer of the server to a write before it, beyond the ids of rows,
  for which the lid stands in.
