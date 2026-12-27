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
| 4a    | Merging and conflicts                  | done  |
| 4b    | The corrections of reviewers           | done  |
| 4c    | The fields for reviewers only          | done  |
| 5a    | Fills within an audience               | done  |
| 5b    | Fills across audiences                 | done  |
| 5c    | Query parameters, and fills in history | done  |
| 6     | History                                | done  |
| 7a    | Answers in the reviewers' table        | done  |
| 7b    | Filtering                              | next  |
| 8     | Items and files                        |       |
| 9     | Read-only fields                       | done  |

Phase 7b is next. Phase 8 comes last: 9 was done ahead of them.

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
  in no order. `filled` was left out of it until phase 5a, and the main atoms the field can't show
  whole until 4a. `design/atoms.md` was written to compare atoms as they are stored, and now holds
  this rule.
- A repetition holds 100 rows at most (`NodeKind::MAX_ROWS`), the deleted ones aside: adding one
  more, or restoring one, is refused, and the form stops offering to add one. What is open adds
  1,000 to it at most, the deleted ones included (`NodeKind::MAX_ADDED_ROWS`). The writes are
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
  - A write to a field, a repetition or a row the form no longer has, as after a publication, is a
    410. It is given up, the others go on, and the page is loaded again, which flashes
    `FormChangedMeanwhile`.
  - Once the session ended (401 or 419), coming back to the tab asks the server whether it shows the
    page to whoever is signed in by now, and only then loads it again, which sends what waited.
  - `rows.ts` places the rows with `fractional-indexing`. The server takes only the keys it
    writes, which it can place another row against.
  - `formState.ts` keeps the answers and the queue of an application for as long as the tab is
    open, apart from the page. Going back to a page that was left finds the answers as they were
    left, which Inertia's history would otherwise replace with older ones.
  - The server says when it read the answers it sends (`read_at`), and when it saved a write
    (`x-saved-at`, from `mark_saved_at`), both on its clock. The sequence of a draft is always 0, so
    this is what tells answers that another owner changed, or a publication, from those of the
    history. Only answers read later than those kept, and than the last write saved, are taken.
    Those the server refused are kept over them, to be corrected.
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
- The page shows main once the application is submitted: its owners always see its latest version.
  The members of the team an application was submitted to read main on
  `GET /repositories/{repository}/applications/{application}`, linked from the table by its id
  (`ApplicationPolicy::review`). `GET
  /repositories/{repository}/applications/{application}/as-submitted` shows them, and not the
  owners, main as of sequence 1 on `submitted_repository_revision_id`. It is linked from the page
  once main is past sequence 1 or the two revisions differ.
- `?page=review-and-submit` is the step after the pages (`ReviewStep.tsx`): what each page lacks,
  with a link to it, the answers whole (`WholeSummary`), then the team and Submit, or why the draft
  can't be submitted. An owner who hasn't confirmed their email address fills in the draft, and is
  asked to confirm it there (`ConfirmAddress.tsx`): only the submission requires it. Submit waits for the queue (`FormState::settled`) and sends nothing while a
  page lacks something or a write was refused. The links to the pages are visits, unlike the steps.
- A draft nobody writes to is deleted (`src/models/retention.rs`): two months after its last change,
  a week after its owners were written to, or a week after it when no owner has confirmed their
  address. `updated_at` of its changeset tells the last change, which every write moves, one that
  takes an answer back included.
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

### 4a: Merging and conflicts

Built on `owner_correction` alone, the next kind having nothing to add to the merge.

- An owner opens a correction once the application is submitted, writes to it as to the draft, and
  merges or discards it: `/applications/{application}/correction` (`GET`, `POST`, `DELETE`) and
  `POST /applications/{application}/correction/merge`. The page of the application starts it, with
  "Make corrections", and goes on showing main.
- **Opening a correction** locks the application (`FOR UPDATE`), then checks its state and that the
  user owns it, so it can't cross `start_review`, which discards the corrections under the same
  lock. Opening one that is open already gives it back, so a second press is harmless.
- `Application::remove_owner` discards the correction of the owner it removes, in its transaction.
- The unique index `application_changesets_one_correction` holds the rule of one correction per
  editor, on `(application_id, author_id)` where `sequence is null` and `kind` is a correction,
  whichever kind.
- The writes are those of the draft, told apart by their sequence, which is 0 for a draft only. One
  that finds no changeset to go to is a 409, and flashes `SubmittedMeanwhile` for a draft and
  `CorrectionClosedMeanwhile` for a correction.
- A refused sequence, a 422 on `sequence`, stops the queue and asks for the page to be loaded again.
- **What says what main says** excepts a main atom that its field can't show whole
  (`Answer::is_shown_whole_by`): a list cut to its first option, a moment cut to its day, a number
  rounded, anything shown as text. A write that says what such an atom shows is kept as a change,
  so an editor who confirms what they see replaces what the field only showed in part. The write
  and the first step of the merge go by the same function.
- **The merge** (`src/models/answers/merge.rs`) goes by the steps of "Merging" in
  `design/atoms.md`. It answers `Merged`, `Unchanged` when nothing was left and the changeset was
  discarded, or `InConflict`, which sends the user back to the step they sent it from.
- **The view of an editor** (`Overlay`) is main with their buffer over it, and the conflicts between
  the two. The page receives main beside the answers, and tells what the correction changes by
  comparing them (`changesOf` in `changes.ts`): under each field, and as a list on the last step
  (`CorrectionStep.tsx`), which sends it once something is changed, nothing is lacking and no
  conflict is left.
- **Resolving a conflict** is an ordinary write from the sequence of the page, or a revert (`DELETE`
  on the answer or the row):
  - for a field, keeping mine writes it again, and using the latest reverts it;
  - for a row main deleted, putting it back writes the row, and leaving it removed reverts it with
    what was written in it;
  - for a deletion over a row main changed, removing it anyway deletes it again, and keeping it
    reverts the deletion;
  - for a row moved on both sides, either order is written as a position.
- `Application::history` puts the corrections sent among the changes of state, by time, for both pages
  and the PDF. Everyone is told which owner sent one.
- An open page takes newer answers only once its own writes are saved (`FormState::receive`), and
  asks for the page again if some weren't. Telling an open page of a merge as it happens is left for
  later.
- The form isn't checked to be on the latest published revision before it is shown: a publication and
  a reopening both move the pending applications already, so the guard would never act.

### 4b: The corrections of reviewers

`reviewer_correction`: a reviewer corrects the fields for everyone as an owner does, on the same form,
which leaves out the fields for reviewers only. What 4a built is reused whole: the form, the queue of
writes, the conflicts, the last step and the merge.

- "Make corrections" on the reviewer's page of the application, while it is submitted, opens a page of
  its own (`Repositories/ApplicationCorrection`). Both pages are made of `CorrectionForm.tsx`.
- `Role`, an owner or a reviewer, tells as whom a correction is opened, written to, merged and
  discarded.
- The routes are under `/repositories/{repository}/applications/{application}/correction`, the writes
  to the answers and the rows and the options of the choices included, and go by
  `ApplicationPolicy::review`. The route tells which buffer a write goes to. `ApplicationForm` is given
  the address its answers are saved under (`path`) and the one it is sent to (`action`).
- The inputs of the writes are shared, and authorize by `ApplicationPolicy::edit`, which lets both roles
  through. Each handler then authorizes its own.
- Someone who is both an owner and a reviewer has one correction open at a time, by the index of 4a.
  They are told so when they open the second (`CorrectionOpenAsOwner`, `CorrectionOpenAsReviewer`).
- **Opening a reviewer's buffer** locks the team the application was submitted to (`FOR SHARE`),
  then the application (`FOR UPDATE`), then checks that the user is still in the team. The team,
  not the repository: a team goes on reviewing what was submitted to it from a repository it was
  since unassigned from, which removing one of its members doesn't lock.
- The corrections of both roles still open are discarded when the review starts. A reviewer who starts
  it with a correction of their own open is asked to confirm. Those of the others go without a
  warning.
- A buffer goes with the role it was opened in, and only that one: removing an owner discards their
  `owner_correction`, and a reviewer leaving the team loses their `reviewer_correction`, without a
  warning or a notice.
  - `Team::remove_member` locks the repositories of the team, then the team (`FOR UPDATE`), as it did.
    It then locks, in the order of their ids, the applications submitted to the team on which the
    member has a buffer open as a reviewer, and deletes these buffers, their atoms going with them,
    then the membership. An opening either is done before, and its buffer is found, or comes after,
    and finds the user out of the team.
  - A write under way holds the application, so the discard waits for it. One that comes
    after is refused, its author being no reviewer any longer.
  - Every way of taking a role away goes through this. `remove_member` is the only one so far:
    leaving the organisation leaves the teams as they are, which is a product decision: see
    `TeamMembership`.
- `Application::history` tells of them too. Applicants are told that a reviewer corrected their
  answers, but not which one, as for the changes of state. Reviewers are told who.

### 4c: The fields for reviewers only

`review`: the reviewers answer the fields for them only, in the cards the page of the application
shows them in. The PDF shows them too.

- **The review mode** is the page of the application with the fields of these cards as a form, and the
  rest read-only as before (`AssessmentForm`, on the same `Repositories/Application`). The button of
  each card enters it, at that card: the address names it (`?page=…&card=…`).
  - A reviewer has one `review` open on an application, which all the cards write to. One bar holds
    Submit and Discard for all of them, the cards being spread over the pages of the form.
  - There is no last step. What changed and what is in conflict is shown under each field. The bar
    counts the changes, and links to the pages that hold a conflict or a refused answer. A conflict
    keeps the `review` from being submitted.
  - It is "Discard" and not "Dismiss", which is a decision.
  - It shows main under the `review`, and not the correction its reviewer may have open.
  - Outside the mode, the page shows main, and tells a reviewer with a `review` open that it isn't
    submitted.
- `useApplicationForm` holds the state of a form, and `FormNodes` shows its fields. `ApplicationForm`
  and `AssessmentForm` are both made of them.
- The routes are under `/repositories/{repository}/applications/{application}/assessment`, laid out as
  those of the corrections: `/review` starts the review of an application and cancels it.
- It can be written to and merged in any state from submission on. A decided application keeps the
  revision it was decided on.
- `ChangesetKind` tells what is opened, written to, merged and discarded, in place of the `Role` of
  4b, which only the history keeps. `ChangesetKind::audience` is whom the fields it is written to are
  for: the writes, the conflicts and what the merge keeps go by it. The form is sent all the answers,
  as the conditions of these fields can read those for everyone.
- The merge validates the fields the `review` changes, and doesn't ask for the required ones
  (`validation::check_review`).
- **Rows.** In a repetition for everyone, a `review` writes to the fields of the rows, but doesn't add,
  move, delete or restore any. It does in a repetition for reviewers only.
  - A row that main deleted while a `review` wrote in it can only be left removed. Putting it back
    would be a change to the form.
  - A row that a correction deletes goes even if a `review` changed its fields for reviewers only since:
    the author of the correction isn't shown them.
- Removing a member of the team discards their `review` with their `reviewer_correction` (4b). The
  start of the review leaves it.
- **Deciding** is refused while a required field for reviewers only is unanswered on main
  (`Application::lacks_review`). The dialog lists these fields in place of the decisions. It shows the
  other problems as warnings, and a `review` that the reviewer who decides hasn't submitted.
- `changed_since_submitted` goes by the corrections merged and the revision, and not by the sequence
  of main, which a `review` raises.
- The history tells the reviewers of the `review`s merged, and the applicants nothing of them.

### 5a: Fills within an audience

- Picking an option of a choice fills in the fields of the same audience that it does, in the row of
  the choice, in the transaction of the write (`src/models/answers/fill.rs`). `Filling` is what a
  field was filled in with and from what (`FilledFrom`), whatever was made of it since.
- A buffer holds only the fills it made, as the design has it. `ApplicationChangeset::written` gives
  its atoms, those it didn't fill in with the `filled` and `filled_from` of the main atom each
  replaces: the views and the conflicts are made from it. The merge writes them into the atoms before
  adding what clears the fields it hides, which has none.
- What says what main says takes them in (`is_filled_as_main`).
- The writes lock the application for update, and no longer in share.
- The write of a choice that fills in fields answers with these fields as the buffer has them by
  then, the ones it didn't change included, so that a retry tells them too: `{ "filled": { "<field>":
  { value, filled, in_conflict } } }`, by the field alone, the row being that of the choice. A field
  the buffer changes nothing of is null, for the page to show as the latest version has it. So does
  its revert. Any other write is still a 204. The applicant isn't told of the fields for reviewers
  only that the choice fills in.
- `Form::filled` gives what the fields were filled in with, which the page is sent by key next to the
  answers. `FormState` takes the fields of a write once it is saved. It keeps an answer given to one
  since, which is on its way.
- Under a field that was customised, `FilledNote.tsx` tells what it was filled in with. Its button
  goes back to it by an ordinary write. It is left out where the note of a correction offers the same
  answer, and while the field is in conflict.
- What the options have for the fields is kept with them, in the schema or in an option set: see "What
  an option fills in" in `atoms.md`. `FillingOption` is an option with its cells, and `OptionsEditor.tsx`
  has a field for each of them, `CellField.tsx`, of the type of the one it fills in.
- The client doesn't work the fills out itself. An offline layer would need it to, from the data the
  options carry.

### 5b: Fills across audiences

- The merge fills in the fields for reviewers only of each choice for everyone it brings another
  option to (`Overlay::fills`), in the order of the schema: what fills one in can show or hide the
  next. What it hides is then cleared from the result. `filled_over` is the rule of both kinds of
  fills, and tells them apart by what they keep of a customised field.
- The draft is merged as the corrections are (`merge_atoms`), over an empty main. It had a pass of its
  own to clear what it hid.
- `Overlay::merged` is what main would be once a buffer is merged. The last step of a reviewer's
  correction asks for it, once its answers are saved: `GET …/correction/outcome` tells main before and
  after, with every node. `ReviewersChanges.tsx` lists what differs in the fields for reviewers only,
  what the correction hides of them included. An owner has no such address.
- `submit` merges the draft before it asks `lacks_review`, so an application is approved at once when
  what its applicant picked fills in all that its reviewers have to. The warning next to such a field in
  the editor of the schema says so (`isFilledByApplicants`).

### 5c: Query parameters, and fills in history

- `LinkAnswers` (`src/models/answers/link.rs`) reads the `answers[…]` of a start link, and
  `Application::start_from` fills in the draft with them as it opens it. They go through the sign-in,
  and from an alternative path to the canonical one. The start page tells when the form takes some.
- The answers are taken in the order of the schema. A field comes after the choice that fills it in, so
  what the link has for it is written over what the option does.
- A version of an answer has `filled_from` when it was filled in by what it came with, and not when
  someone wrote the same over it. The label of the choice is the one it had then.
- A version has neither `kind` nor `user` when a merge filled in or cleared a field its author doesn't
  write to. One that only changed `filled` under what a reviewer customised is left out.
- The answers to the fields for reviewers only have a history from the submission on, for what filled
  them in to be told. Those to the fields for everyone still have one once they are changed.
- The API and external sources are left for later.

### 6: History

Built ahead of the fills, which it only has to leave out of what an owner is told.

- **What a merge changed** has a page of its own, linked from each correction and each `review` in
  the history of the application: `/applications/{application}/changesets/{changeset}`, and the same
  under `/repositories/{repository}` for the reviewers (`Application::changes_merged_in`).
  - It is main as of the sequence before the merge and as of its own, both on the revision of the
    changeset. The page compares the two (`changesOf`), as the last step of a correction does, and
    lists them the same way (`AnswerChanges.tsx`).
  - It goes by what the form showed and not by the atoms. What the merge hid is told as taken away,
    and a merge that only confirmed what a field showed in part says that every answer still read the
    same.
  - An owner is sent the nodes and the answers for everyone only. The fields for reviewers only that
    their correction cleared are left out of it, and so will be those a fill across audiences writes.
    The reviewers are told of them.
  - A `review` is a 404 for an owner, and the draft for everyone: its merge is the submission, which
    `as-submitted` shows.
- **The history of a field** opens in a dialog from a button next to its answer in the summary, for
  the answers that came to main after sequence 1 (`Answers::changed_since`). The page is sent their
  keys, and the versions are asked for when the dialog opens: `…/answers/{key}/versions`
  (`Application::versions_of`).
  - A version is an atom that has a `since`: its answer, who wrote it, when it was merged, and in
    which kind of changeset. An applicant isn't told which reviewer wrote one.
  - Each is shown on the revision it was merged on, in the unit the field had then, and not cast to
    what the field has become: the two histories read the same.
  - The fields of the form as it is now have one. Those that were removed from it, and those of a
    row that was deleted, are only in the pages of the merges.
- The review mode, `as-submitted` and the PDF don't have either.

### 7a: Answers in the reviewers' table

- The node columns of a view show what main answers, read from the live atoms and projected on the
  aggregate of the repository's schemas, which the columns come from. One schema serves the page,
  and a column has one type and one unit. A decided application on an earlier revision is shown
  otherwise than on its page: its values cast to the latest type and unit (5 km is 5000 m), hidden
  by the latest conditions, and with the answers to removed nodes. A removed node is put back
  after the nearest node ahead of it that is still there, so a condition whose source a later
  revision moved below it can't be resolved, and hides nothing.
- `Layout` is what answers are read against, a `Schema` or an `AggregateSchema`: `Answers::on` and
  `Layout::hidden` take either.
- `AggregateSchema::needed_for` gives the nodes of the columns, those that hold them, a repetition
  holding its rows, and the sources of their conditions, then those of these, until none is
  added. `Answers::main_of_each` reads the live atoms of those nodes for a page of applications in
  one query, and the sequence of each in another. Their `Form` is right for the columns only.
- The table is paged, 50 applications at a time, still by `submitted_at` then id, both descending.
  The pages keep the view (`?view=`).
- `ApplicationTable` (`src/models/application_table.rs`) turns a page and the columns of a view
  into lines, the application's own first, which an export will flatten.
  - The application's line holds the fields outside any repetition. Under it, a line for each live
    row of each repetition a shown field column is in, the repetitions in the order of the schema
    and the rows in theirs, holding the columns of that repetition.
  - A row's line is named by its repetition and the id of the row.
  - A column a condition hides, or that has nothing to show, is left out of a line, and shown as an
    empty cell. A hidden repetition has no lines.
  - The column of a repetition shows, on the application's line, how many rows it has. It gives
    its rows no lines of their own: only a field of the repetition does.
- The page receives each application with the values of its line and the lines of its rows, and
  shows the rows folded under it, with RAC's expandable rows: `treeColumn` on the ID column, the
  chevron in the cells of `Table.tsx`, and `expandedKeys` empty at first. `views/lines.ts` turns
  the applications into the items of the tree (`tableItems`) and writes a value as the summary
  does (`cellText`).
- The browser tests give React Stately's virtualizer an empty `process.env`
  (`testing/setup.ts`), which it reads to tell Node from a browser.
- The fields for reviewers only have their columns too.

### 9: Read-only fields

- What "Read-only fields" of the design has: `Overlay::fill_in_read_only` works them out, a query for
  each choice that fills any in, whatever its rows. `Overlay::read_only` is what differs from main,
  which `merge_atoms` writes along with the fills across audiences.
- The draft is shown through `Overlay` too, as a correction is.
- The write of a choice answers with its read-only fields next to the others it fills in.

## To do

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
  is written whole, and the sequence it was made from goes with it. So is what takes a change
  back: a row or an answer that is gone already has nothing left to take back.
- The writes are kept in a queue, sent one at a time, which an offline layer would save, in
  IndexedDB, and send again when the page is next opened.
- The answers are kept apart from the page (`formState.ts`), where they would be loaded from what was
  saved rather than from what the server last sent.
- Visibility and completion are worked out on the client by the same rules as the server. Fills
  would have to be, which the server does for now (5a).
- A write is not to depend on an answer of the server to a write before it, beyond the ids of rows,
  for which the lid stands in.
