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

## To do

### 3: Submission as the first merge

The merge, as far as the draft needs it, in the transaction of `Application::submit`, with the
application locked.

- The revision is that of the application as it is once locked (`current`), not as the request
  read it: a publication may have moved it meanwhile. Validation, the clearing pass and the
  changeset's revision all go by it.
- **Validation** of the fields for everyone, on that revision, in a module of its own that every
  merge will use:
  - a required field is answered, a required boolean is on, and a text keeps to its `max_length`;
  - a number keeps to its `min` and `max`, and is zero or more when it is `positive`; a date and a
    datetime keep to their `min` and `max`, and are not after today, or now, when they are `past`.
    The writes check none of these, leaving them to the merge (`Answer::sent`);
  - each is checked on the answer as the revision shows it, cast to the node's type and counted in
    its unit, which its bounds are counted in too;
  - `past` has no time zone to go by, the dates being civil. Today is the date in UTC+14, the
    furthest ahead, so no applicant is refused the date of their own today. The clock is given to
    the validation, so the vectors can fix it;
  - what the answers hide asks for nothing;
  - a refusal is given once per field, keyed by the field's `node`, however many of its rows it
    applies to: a required field left blank in 100 rows is one refusal, not 100. What is refused
    is flashed with the session, so its size goes by the fields of the form and never by the rows.
    The form tells which rows each refusal applies to by the same rules, which it runs itself.
- The client's rules (`pages.ts`) are to agree with the server's, both for a page being complete
  and for the rows a refusal applies to. They are held to it by vectors both run, as the
  conditions are, in `tests/fixtures/validation.json`.
- **The clearing pass**: what the draft wrote to a field that is hidden in the result is deleted.
  The draft has no main under it, so nothing else is cleared.
  - It goes through the atoms, not through what `Schema::hidden` tells: that only covers the live
    rows.
  - A row the draft deleted is not merged, nor anything written in it. Every row of the draft was
    added by it, so a deleted one never was on main, and restoring it later would bring back what
    the applicant threw away.
- **The merge**: take sequence 1, set `since`, wipe the lids, and give the changeset its author (the
  owner who submits), its revision, `merged_at` and `user_agent`. A draft is merged even when empty.
- **Reading after submission**: the summary shows main now on `repository_revision_id`, to the
  owners and to the reviewers, as it is read in every phase after this one. The application as it
  was submitted, main as of sequence 1 on `submitted_repository_revision_id`, is a page of its own,
  linked from the summary when it can differ from it: when the two revisions differ, and, once
  corrections are merged (4a), when main is past sequence 1. The open draft is read only before
  submission.
- **The form**:
  - Submit waits for the queue to be sent, then submits, and doesn't while a write was refused or
    the queue was stopped.
  - The refusals of the submission are put on their fields, in the rows the client's rules tell,
    and the steps of their pages show them.
  - A write refused with a 409 because the application was submitted meanwhile, from another tab
    or by another owner, stops the queue and loads the page again. It lands on the summary, with a
    notice that the application was submitted and that the last changes weren't saved (see "The
    confirmation").
- **Review and submit**: a step of its own after the pages of the form, which is where a draft is
  submitted from. It takes the place of the Submit button at the top of the page and of its dialog.
  - It lists the pages that are not complete, each with what it lacks and a link to it, by the
    client's rules. It shows nothing of the kind once every page is complete.
  - Below, the answers of the draft as a summary (`AnswerSummary`), read once whole before what
    can't be undone.
  - Then the team to submit to, the Submit button, and the sentence saying that a submitted
    application can't go back to being a draft. The step is the confirmation: there is no dialog.
  - Going to the step takes the focus from the field being typed in, which sends its write, so
    Submit only has to wait for the queue.
  - Submit with pages that are not complete shows them without sending anything. The server still
    decides: a submission it refuses comes back to this step, which lists the refusals by their
    pages, as the steps of those pages show them.
  - It is named in the URL as the pages are, by a key no node can have: `?page=review-and-submit`,
    ids having no dashes.
  - It is never ticked, and "Page 2 of 5" on a small screen leaves it out: it is no page of the
    form.
  - The top of the page keeps a "Review and submit" link to the step, from whichever page.
  - When the draft can't be submitted, the step says why, rather than showing a button that does
    nothing: the repository is closed, or it has no team to submit to.
  - Once the application is submitted, the step is gone, and the page shows the summary.
- **The confirmation**: a submission that goes through lands on a page of its own, which thanks the
  applicant for their application, rather than on the summary with a notice.
  - It is the `show` of the submission, `GET /applications/{application}/submission`, next to the
    `store` that submits, rather than a verb on `applications`. Its trail ends with it, after the
    application's.
  - It links back to the application, where the summary is.
  - It is for the owners, and only once the application is submitted: a draft goes to its form.
    It can be loaded again, and says the same, without anything being flashed.
  - Its message is the same for every repository for now. A repository is to be able to word its
    own later, which takes the place of it.
  - A tab that finds the application submitted by someone else (a 409 on a write) still lands on
    the summary with its notice: it didn't submit. The notice no longer serves a submission that
    goes through, so it is reworded for this case, and renamed to tell it: `ApplicationSubmitted`
    becomes `SubmittedMeanwhile`, "This application was submitted meanwhile, so your last changes
    weren't saved." The write that is refused flashes it before its 409, which the page loaded
    again then shows, as every notice is flashed by the server.
- **The tests**: those that submit to a form with a required field, the `Name` of the factory's
  `with_form()`, are refused once submission validates (in `tests/application_answers.rs`,
  `tests/repositories.rs` and `tests/repository_publication.rs`). Those that test something other
  than validation answer it first, through a helper shared by the tests that writes the draft as
  the app does (`write_answer`), rather than going round it. The forms of `published()` alone have
  no field, and are submitted as they are.
- **The development database**: its 2 submitted applications were submitted before this phase, so
  their drafts are still open, with their answers, and they have no sequence 1 to show. Nothing is
  deployed, so they are put back to draft rather than migrated: their state, `submitted_at`,
  `submitted_by_id`, `submitted_repository_revision_id` and `team_id` are reset, and the transition
  of their submission deleted, by hand and with nothing in the code. Their drafts are kept, and
  submitting them again goes through the merge.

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
  waiting for the application anyway, but phase 7 needs it, and taking it from the first merge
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

### 7: Filtering

- `application_values` and its indexes. A function turns an atom into its rows, its value held in
  every form its type can be read as, a number counted in the smallest unit of its dimension.
- Brought up to date by every merge (step 7), under the shared lock of the repository that merges
  take from 4a on. A `laravel` command rebuilds it.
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
