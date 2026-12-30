# Storing application data

How the answers given to a repository's form are stored: the format of the data, how several
editors work on it in parallel, how its history is kept, how it follows the revisions of the
schema, and how applications are filtered by what they answer.

## Summary

- An answer is stored as **atoms**, one row each in a single table: the value of a field, the
  marker of a repetition's row, or one item of a multi-valued field.
- Atoms are written in **changesets**. An open changeset is an editor's buffer. Merging it puts its
  atoms on **main** and retires the ones they replace, which stay as history.
- A buffer is a sparse overlay: it holds only what its editor changed. What they see is main with
  the overlay on top.
- Each atom says what type its value was written as, so it can be shown on any revision of the
  schema without ever being rewritten: a value is cast when it is read.
- Filters run on a table derived from main, which is written at merge and can be rebuilt.

## Tables

```
applications
  + next_id bigint            how many row and item ids were handed out
  + routed                    automatically | manually: whether its answers tell its team, or a reviewer

application_changesets
  id                          uuid
  application_id
  author_id                   whose it is, and who merged it: null for the draft until submitted
  kind                        draft | owner_correction | reviewer_correction | review
  sequence                    1, 2, 3… per application, set at merge: null while it is open
  repository_revision_id      the revision the application answered when merged
  merged_at
  user_agent                  where it was merged from, as `application_transitions` keeps it
  created_at, updated_at

  unique (application_id, sequence)
  unique (application_id, author_id, kind) nulls not distinct where sequence is null
  unique (application_id, author_id) where sequence is null
    and kind in (owner_correction, reviewer_correction)

application_handovers         the log of the teams it was with, added to and never changed
  id                          uuid
  application_id
  from_team_id, to_team_id    null for a team deleted since; it comes from none as it is submitted
  cause                       submission | correction | move | automatic_routing | undo
  routed                      what the application was left with
  changeset_id                the changeset whose merge sent it there, for the first two causes
  user_id, user_agent, created_at

application_atoms
  id                          uuid
  application_id
  changeset_id                the buffer it is written in, then the merge that brought it to main
  written_by_id               who last wrote it, if a user did
  node_id
  row_id                      null outside a repetition
  item_id                     null except for an item
  kind                        value | row | item
  data                        jsonb, see "Atoms"
  filled, filled_from         jsonb, see "Fills"
  lid                         uuid, see "Ids": null once merged
  replaces_id                 the main atom it was written over, if any: the one at `base`
  base                        the sequence of main its editor was shown when they last wrote it
  since, until                sequences: on main from `since`, off it from `until`
  created_at, updated_at

  unique (changeset_id, node_id, row_id, item_id) nulls not distinct
  unique (application_id, node_id, row_id, item_id) nulls not distinct
    where since is not null and until is null
  unique (changeset_id, lid) where lid is not null

application_values           derived from main, see "Filtering"
```

- `nulls not distinct` makes a key whose `row_id` or `item_id` is null unique like any other,
  where two nulls would otherwise never be the same. It takes PostgreSQL 15 or later. CI runs
  19, the version of Laravel Cloud.
- The unique indexes that have a `where` are indexes, not constraints, so they are checked at
  each statement and can't be put off to the end of the transaction. The merge writes in an
  order that never breaks them: see "Merging".

## Atoms

The key of an atom is `(node_id, row_id, item_id)`. A node is either a field or a repetition, so
one key space serves all three kinds.

| Kind    | `node_id`              | `row_id`                             | `item_id` |
|---------|------------------------|--------------------------------------|-----------|
| `value` | the field              | the row, for a field in a repetition | null      |
| `row`   | the repetition         | the row                              | null      |
| `item`  | the multi-valued field | the row, for a field in a repetition | the item  |

The schema already forbids nested repetitions (`NestedRepetition`) and moving a node into or out
of a repetition (`CrossesRepetition`), so a key is stable for as long as its node exists.

### Values

```json
{ "type": "integer", "unit": "km", "value": 12 }
```

- `type` and `unit` are those of the node when the value was written. A number written before
  its node had a unit has none, and is read as counted in the node's first: see "Revisions".
- A cleared field is an atom whose `value` is null. A buffer needs it to override main, and main
  keeps it as the record of the clearing.
- A choice keeps the option's id together with its label and value as they were:
  `{ "id": "cbms", "label": "Acme", "value": "acme" }`. Casting a choice to text, and options that
  come from an external API, both need the label when no catalogue is at hand.
- A choice list is one atom whose value is an array of such options.

### Rows

```json
{ "position": "a0V", "deleted": false }
```

- The atom marks that the row exists, holds its place, and is its tombstone once deleted.
- `position` is a string that sorts between those of its neighbours (a fractional index), so
  adding or moving a row writes one atom, and two buffers can add rows without conflict.
- Two buffers that add a row at the same place give it the same position. Rows of the same
  position go by their ids.
- The values of a deleted row are left as they are. They are not reachable without the marker, and
  restoring the row restores them.
- A row and what it holds have different keys, so deleting a row and writing in it are held
  against each other when they are merged: see "Merging".

### Items

```json
{ "position": "a1", "deleted": false, "type": "file", "value": { "file_id": "…", "filename": "plan.pdf", "size": 48211, "content_type": "application/pdf" } }
```

- For nodes that hold several entries with an identity of their own, edited one at a time: files,
  GeoJSON features, and similar nodes to come.
- An item has a position and a tombstone like a row, and a typed payload like a value. Items of
  the same position go by their ids, as rows do.
- A multi-valued field has no atom of its own: it is answered when it has live items.
- A file item points at an upload and keeps a copy of its name, size and type. See "Uploads".
- A set of scalars picked from a catalogue, such as a choice list, stays a single value.

## Ids

- Row and item ids are generated by the server, in the format of the schema's ids (`cbms`,
  `r574`…). `nth_id` moves out of `src/models/schema.rs` to be shared.
- One counter per application, `applications.next_id`, serves rows and items and every buffer.
  It is read and bumped under the lock that every write takes on the application
  (`SELECT … FOR UPDATE`), so two buffers never get the same id, and an id is never handed out
  twice, even when its buffer is discarded.
- `RowId` and `ItemId` are newtypes of their own, next to `NodeId` and `OptionId`.
- A client that creates a row or an item sends a **lid**, a UUID it makes itself
  (`crypto.randomUUID()`). The server stores it on the atom while it is in the buffer, and answers
  with the id it gave. A create whose lid the buffer already has returns the existing id, which
  makes a retry harmless.
- A lid lasts as long as its buffer. The merge wipes it from the atoms it brings to main: it is
  for the retries of a request, not for the record. A create that is retried after its buffer
  was merged or discarded makes another row or item.
- A request can create a row and write its first values by keying them with the lid
  (`r574:<lid>`, the id of the field and the lid of the row). A lid has dashes and an id has
  none, so the server tells them apart by shape.

## Changesets

A changeset has a kind, which is the flow it is part of. It is set when the changeset is opened
and tells what its merge validates, and what it is in the history.

| Kind                  | Whose                | What is written to it                               |
|-----------------------|----------------------|-----------------------------------------------------|
| `draft`               | the owners, together | the form, until it is submitted                     |
| `owner_correction`    | an owner             | the fields for everyone, once the form is submitted |
| `reviewer_correction` | a reviewer           | the fields for everyone, once the form is submitted |
| `review`              | a reviewer           | the fields for reviewers only                       |

The kind also tells whether an owner or a reviewer merged, as they were then. Who is an owner or
a reviewer changes, and someone can be both, so it can't be worked out afterwards from who
merged. Someone who is both opens a changeset as the one or the other. For now they have one
correction open at a time, as an owner or as a reviewer, so no two of their buffers hold the same
field. The table holds them to it, by an index of its own: opening the second is refused.

The state of the application tells which kinds can be written to and merged. A `review` can at
any time once the application is submitted. A correction of either kind can only while it is
submitted: once it is under review, and after it is decided, only a `review` can. The corrections
that are still open when the review starts are discarded with the transition.

- **Draft**: the application has one open changeset, with no author, that every owner writes to.
- **Submission**: the draft is merged as sequence 1, in the transaction that takes the application
  from draft to submitted. The owner who submits becomes its author: the one who answers for it,
  if not the only one who wrote in it.
- A changeset is merged by its author, so who merged is not kept apart.
- **Afterwards**: each editor has at most one open changeset of each kind of their own. A
  reviewer's corrections to the form and their changes to the fields for reviewers only are made
  in two places, each with a buffer of its own, merged apart. A write names the one it goes to,
  which refuses a field of the other audience. They merge each themselves, or discard it. A fill
  that crosses audiences is the exception: the merge of its choice makes it, in the changeset of
  the choice (see "Fills").
- A changeset is open until it is merged, which gives it its sequence. Discarding one deletes it
  with its atoms: nothing is kept of a buffer that was never merged.
- A buffer doesn't outlast what its author opened it as. An owner who stops being one loses
  their `owner_correction`, and a reviewer who leaves the team the application was submitted to
  loses their `reviewer_correction` and their `review`. They are discarded with the change that
  takes the role away, so none is left that no one can merge. Someone who is both keeps the
  buffers of the role they keep. The draft is the owners' together, and stays. See "Locks" for
  how a buffer opened meanwhile, or written to, is not missed.
- A buffer is not meant to last. One that is discarded from under its author, at the start of a
  review or with their role, goes without a warning to whoever causes it and without a notice
  to its author. Only a reviewer who starts the review with a correction of their own open is
  asked to confirm.
- Writing to a buffer upserts its atom in place, so a buffer keeps no history of its own.
- An atom says what main says when it says the same on its field as it is now as the live main
  atom of its key, whatever type, unit or labels each was written with: its value, its `filled`,
  and its `filled_from`. A cleared value says what no atom says, a switch left blank that it is
  off, and a list its options in no order. A fill that only changes the `filled` of a customised
  field says something else. A buffer keeps no atom that says what main says: a write that leaves
  one so deletes it, which is how a field is reverted.
  - What main has is compared as the field shows it, which is what its editor saw, so a value
    written in another unit or before its labels changed is not taken for a change to it.
  - The exception is a main atom that the field can't show whole: a list cut to its first option,
    a moment cut to its day, a number rounded to fewer decimals or to a whole one, anything shown
    as text. An editor who writes what is shown then confirms it, and it is a change: merged, it
    takes the place of what the field could only show in part, which filters still match.
- Within a buffer, the last write wins. Two owners in the draft, or two tabs of one editor,
  overwrite each other a field at a time. Conflicts are between a buffer and main only.
- A view comes with the sequence main was at, and a write sends it back. The buffer atom keeps
  it in `base`, and in `replaces_id` the main atom its key had at that sequence: the one its
  editor was shown, not the one main has by the time the write arrives. Both are set each time
  the atom is written. A page left open across a merge then writes over what it shows, and its
  atom is in conflict from the start.
- The sequence is the same for everyone, so the page of an application gives its owners one that the
  `review`s merged have raised, though its history tells them of none. All it gives away is that the
  reviewers wrote something. That is accepted: a sequence for each audience isn't worth it.
  - The sequence of a view is read before its atoms, so a view is never older than it says.
  - A sequence above the one main is at is refused. One below what the editor was shown only
    brings them conflicts over changes they had seen.
  - What a write brings with it, such as a fill, takes its base. What a merge adds is written
    over main as it is, the application being locked.
  - The draft has no main under it: its base is 0.
- An atom never leaves the changeset it was written in. Merging turns that changeset into the
  record of the merge, rather than moving its atoms to another. The only other changeset an atom
  has to do with is the one that retired it, which `until` names by its sequence.
- The changeset doesn't always tell who wrote an atom: the draft is its submitter's, and every
  owner writes to it. `written_by_id` does. It is set each time the atom is written in its
  buffer. The atoms a merge adds, to fill across audiences and to clear what it hides, are
  written by whoever merges.

### Merging

A merge is the same whoever makes it, an owner or a reviewer. In one transaction, with the
repository locked in share and then the application, the revision being read once they are (see
"Locks"):

1. Delete the buffer's atoms that say what main already says.
2. Check for conflicts. The merge is refused until each one is resolved: the last writer never
   wins silently.
   - **By key**: the live main atom for each buffer atom's key must be its `replaces_id`, or
     absent when it has none.
   - **By row**, which the keys don't tell, a row's marker and what the row holds each having
     their own:
     - a value or an item doesn't go into a row that main has deleted, unless the buffer restores
       the row, which a `review` can't do to a row of a repetition for everyone;
     - the deletion of a row doesn't go over what main changed in it since: none of the row's
       atoms has a `since` above the `base` of the deletion, which is the row as its editor was
       shown it. A correction leaves out the atoms of the fields for reviewers only, which its
       author isn't shown: the deletion goes over them.
3. Validate the result as the current revision reads it. What is validated goes by the kind of
   the changeset: a `draft` and a correction of either kind answer for the fields for everyone,
   and a `review` for the fields for reviewers only that it changes. None is refused for a field
   it doesn't answer for. Rules that span atoms, such as the number of rows or of files, can only
   be checked here: two buffers can each add a file without any atom conflicting.
   - A correction answers for every field for everyone, not only those it changes. After a
     publication that asks for more, a reviewer's correction is refused like an owner's until the
     form is valid again.
   - A field for reviewers only that is required is not required of a merge. It is what the
     application can't be decided without, see "Deciding": a `review` is merged without it.
4. Make the fills that cross audiences: where the changeset picks an option of a choice for
   everyone other than the one main has, the fields for reviewers only that the choice fills are
   filled against main as it is, by the rules of "Fills". The atoms that change anything are added
   to the changeset. A field that is hidden in the result isn't filled.
5. Clear what the merge hides, and only that. What is hidden is told on the current revision,
   in the result and on main as it was before the merge:
   - What the changeset wrote to a field that is hidden in the result is not merged. Its atoms
     are deleted.
   - What main has in a field that was shown before and is hidden in the result is cleared: its
     values are cleared, and its rows and items are deleted, whatever the audience of the field.
     The atoms that do it are added to the changeset. What they clear stays in the history.
   - What main has in a field that was hidden already is left as it is. A publication hid it,
     not the merge: see "Revisions".
6. Take the next sequence. Set `until` on the main atoms that are replaced, then `since` on the
   buffer's atoms, whose lids are wiped and which take the `filled` and `filled_from` of the main
   atom they replace when they have none of their own (see "Fills"), and give the changeset its
   sequence, with the revision the application answers and when and from where it was merged.
   The draft gets its author, the owner who submits. The order matters: the index that keeps one live atom per key on main
   is checked at each statement, and would refuse the new atoms while those they replace are
   still live.
7. Bring `application_values` up to date (see "Filtering").

Filling across audiences and clearing what is hidden are one pass over the schema, in its order.
A condition only looks at fields that come before its node, and a choice only fills fields that
come after it, so what a node depends on is settled when the pass comes to it. A choice that is
hidden is cleared rather than filling anything, and a field that is filled can hide what follows.

A changeset that has no atom left once the pass is done is not merged. It takes no sequence
and leaves nothing in the history: it is discarded, having changed nothing. The draft is the
exception, unlikely as an empty one is. It is merged all the same, sequence 1 being the
application as it was submitted.

These two are all a merge writes that its editors didn't. Whoever is recorded as clearing a
field is the one whose change hid it. A `review` then only holds atoms of fields for reviewers
only: a field for everyone never depends on one of theirs. A draft or a correction holds those
of the fields for reviewers only that it fills or hides. A value that a merge hides doesn't come
back when its field is shown again, and filters don't match it.

Other open buffers need nothing done to them. They see the new main wherever they made no change,
and an atom whose `replaces_id` is no longer live is shown as changed on main since. The editor
keeps theirs, which points `replaces_id` at the new atom, or drops it. Keeping it is writing it
again from a view that is up to date.

The conflicts of a row are resolved the same two ways. Of what they wrote in a row that main
deleted, the editor restores the row, or drops it. In a `review`, what was written in a row of a
repetition for everyone can only be dropped: restoring the row would change the form. Of a row
they deleted that changed on main, they are shown what changed and delete it again, which brings
its `base` up to date, or drop the deletion.

### Locks

What changes the answers, or who can, takes its locks in one order: the repository, the team, the
application, and several applications in the order of their ids. None takes them in another, and
a write takes only the application, so none waits on another in a circle.

| What                          | Locks, in order                                                         |
|-------------------------------|-------------------------------------------------------------------------|
| Removing a member of a team   | its repositories, the team, the applications in the order of their ids  |
| Opening a reviewer's buffer   | the team the application was submitted to, in share, then the application |
| Opening an owner's correction | the application                                                         |
| Submitting                    | the repository, then the application                                    |
| Merging                       | the repository, in share, then the application                          |
| Writing an answer or a row, reverting either | the application                                          |
| Moving it to another team, undoing it, or going back to automatic routing | the repository, in share, then the application |
| Discarding a buffer, removing an owner, changing the state | the application                            |

- The application is what a merge and the writes meet on: a merge waits for the write under way,
  and a write that comes after finds the buffer merged or discarded. The writes of an application
  go one at a time, as many go by what the buffer has: a row counts against the others, and a
  field is filled in over its answer.
- The team is what removing a member and opening a buffer meet on. A team reviews what was
  submitted to it from a repository it was since unassigned from, so its repositories don't cover
  every application a member of it can open a buffer on.
- The repository is what a merge and a publication meet on: see "Filtering". It is also what moving
  an application meets removing a member and unassigning a team on: the team it goes to stays
  assigned, and keeps a member.

### Deciding

A decision is taken against main. What a reviewer has in a buffer doesn't count until it is
merged.

- It is refused while a required field for reviewers only is not answered on main. This is the
  only check.
- Nothing else holds it back: not what the current revision refuses of the fields for everyone,
  which no one can correct once the review has started, nor of the other fields for reviewers
  only. The reviewer is shown these problems when deciding, as a warning, and told of their own
  `review` if they have one open.
- The rule holds when the decision is taken, and not afterwards: a `review` merged later can
  clear a field the decision asked for.

### Reading

| What                  | Atoms                                                                           |
|-----------------------|---------------------------------------------------------------------------------|
| Main now              | `since is not null and until is null`                                           |
| Main as of sequence N | `since <= N and (until is null or until > N)`                                   |
| An editor's view      | main now, with the atoms of the changeset they write to in place of those with the same key |
| History of a field    | the atoms of its key with a `since`, in that order, each with its writer and its changeset |
| History of the merges | the changesets with a sequence, in that order: those of a kind for the history of a flow |

Merged atoms are never rewritten: the only change one sees is `until`, set once.

## Fills

A field can be filled in by something other than its editor: an option of a choice, the query
parameters at the start of the form, the API, or an option from an external API.

- `filled` holds the last value a mechanism gave the field, next to `data`, in the same shape.
  `filled_from` says which: `{ "by": "option", "node": "…", "option": "…" }`, `{ "by": "query" }`,
  `{ "by": "api" }`, `{ "by": "external", … }`.
- Filling a field sets both the value and `filled`. Typing over it changes only the value, so the
  filled value can be brought back without any catalogue or request.
- A field is customised when its value differs from `filled`.
- A buffer holds only the fills it made. An atom that its editor typed and that its buffer didn't
  fill has no `filled` and `filled_from` of its own, and stands for those of the main atom it
  replaces, the one its editor was shown: they are read from there, and written into it when it is
  merged. Copied when it is written, they would go stale, or overwrite what the buffer filled
  itself, such as the draft's, which has no main under it.
- When a field is filled again:
  - from a **different source** (another option is picked), it is overwritten, customised or
    not, unless the fill crosses audiences (see below);
  - from the **same source** (the option its `filled_from` names, picked again after the choice
    was cleared), a customised value is kept and only `filled` changes.
- A fill is as the option was when it was picked, like the label a choice keeps. Nothing fills
  a field again when the data of its option changes. It takes the new data the next time the
  option is picked.
- Only picking an option fills anything in. A choice written again with the option its editor is
  shown already, as to keep it over what main has by now, doesn't: each field has a conflict of its
  own to settle.
- An option can have nothing for a field: a blank cell, one that can't be read as the type of the
  field, or a text longer than it takes. It then clears what another option of the same choice
  filled the field in with, customised or not, which would otherwise pass for its own, and leaves
  alone what the choice didn't fill in. `filled` is then an answer with no value.
- Reverting a choice in a correction or a `review` reverts the fields its buffer filled in from it
  and that are still as filled. Those customised since stay, each with a revert of its own.
- What clears a field that a merge hides has no `filled` and `filled_from`: picking the option again
  fills it in, rather than taking the blank for something customised.
- When its source goes away (the choice is cleared), the field is left as it is, with its
  `filled` and `filled_from`. Nothing is cleared after a choice. `filled_from` tells where the
  value came from, not what the choice is now.
- A choice that is filled in with another option than its editor is shown fills in its own fields in
  turn, in the same write, as if that option had been picked: each field is filled in from the choice
  that names it, by the rules above. One that keeps its option, having been customised, fills in
  nothing, and neither does one that is left without an option. It ends, as a choice only fills in
  fields after it, and a field is filled in by one choice.
- The write of a choice is answered with all the fields it filled in this way. Reverting it reverts
  the choices it filled in that are still as filled, and what each of those filled in.

### What an option fills in

A choice names the fields that its options fill in (`fills`), and each option has a cell for each of
them. Only a choice of a single option does, and only for fields that come after it, in the same
repetition if it is in one: a text, a number, a date, a boolean, or another choice of a single option.

- The cells are kept with the options, wherever these are: in the schema while the choice lists them
  itself, which it does up to 100 of them, and in an option set beyond. A choice that was given a set
  keeps it, however few options are left. What they fill in has no part in it.
- They are typed in the form of a choice that lists its options, or come from the columns of an import.
  Those of a set come from an import, or from the choice that listed its options before. A fill that was imported names its column, and one that was
  typed has none.
- A cell is kept as a text, and read by the type its field has by the time the option is picked
  (`NodeKind::read`): the field may have become of another type since the cell was written.
- The form of a choice is refused the cells its fields can't take. An import leaves them out, and tells
  how many there are. What it brings to a choice that lists its options is written the way the form
  sends it, `1850-03-01` for `01/03/1850`. A set keeps cells as the file has them.
- The cell for a choice names one of its options: the one whose value it is, or else whose label, as it
  is written (`OptionSet::named_by`). It is looked up when the option is picked, wherever the options of
  that choice are kept. One that names none is as good as blank.
- The form of a choice has the option picked, and writes its value, or else its label, as the cell. It
  refuses a cell that names no option of the choice it fills in. An import counts such cells with those
  a field can't read, and keeps them out of the options that a choice goes on to list. A column of any
  kind can be picked for a choice, whose options the file knows nothing of.
- A cell stops naming an option when that option is given another value or label, or is removed. Saving
  the choice that lost the match says so once, without being refused, and names the choice whose options
  are to be changed (`Repository::unnamed_for`).
- Publishing a field with another type says nothing of the cells it can no longer take. The options have
  nothing for it from then on, and the form of the choice is refused them the next time it is saved.
- An answer keeps the id, the label and the value of its option, and never the cells: the applicant sees
  it, and a field that is filled in may be for the reviewers only.

### Read-only fields

A field for everyone can be read-only (`NodeAttributes::read_only`). Nobody writes to it: it is answered
what the option picked of its choice has for it, and nothing else. A text, a number, a date or a boolean
can be, as an option fills these in. Nothing is asked of its answer, neither that there is one nor what it
can be, as nobody could correct it. A form with one that no choice fills in isn't published.

The rules above leave its editor to put right what a fill left behind, which no one can here. So none of
its atoms is ever written to a buffer: its answer is worked out, over main and the buffer
(`Overlay::fill_in_read_only`).

- It is what the option has for it. It is blank when the option has nothing, when none is picked, and for
  as long as the choice is hidden.
- What main has from that same option is left as it is, whatever the option has by now, like any fill.
- The answer is worked out for the editor's view, for what is validated and for where the application is
  routed. The merge writes it with what it adds, in the changeset of whoever merges, unless the result
  hides the field.
- It is in no conflict of its own. The one over its choice settles it.
- It is filled in when a publication adds it under a choice that is answered already, or makes a field
  read-only that wasn't: at once in a draft, and with the next correction once the application is
  submitted. Until then, main keeps what was typed.
- A field that the merge cleared, having hidden it, is filled in once it is shown again, without its
  option being picked again.
- A write to it is refused like one to a field the form doesn't have, and a start link's answer to it is
  left out.
- The page is told which choice fills it in, unlike of any other field, and what a choice that is hidden
  would. It leaves the field blank by the same rule (`withReadOnly`), so it doesn't wait for the server.

A read-only field that goes to the reviewers only, with the section it is in, is no longer read-only.

### From a start link

A start link can have answers to fill in the draft with, by the ids of their fields:
`/start/research-grant?answers[r574]=Paris`, or `answers[r574][]=…` for each option of a list.

- An option is named by its id, else by its value, else by its label. Anything else is read as the cell
  of a spreadsheet is.
- An option fills in the fields it does, but for those the link has an answer to.
- What can't be read is left out, and never keeps the application from being started: a field or an
  option the form doesn't have, a value of another type, a text that is too long. So are a field in a
  repetition, which has no row to go in, and one for reviewers only, and a read-only one.
- The link is a source of its own: an option picked later overwrites what it filled in.

### Duplicates

An application can be duplicated in any state into a draft, on the form as it is published by then, with
a copy of the answers of the original (`ApplicationChangeset::copy_from`).

- What is copied is what the owners are shown of the original: its draft until it is submitted, and main
  from then on. The corrections that are still open aren't.
- An atom is copied as it was written, with its `filled` and `filled_from`, and is cast when it is read,
  as one is once another revision is published.
- Left out are the answers to the fields for reviewers only, on either form, and those of a `review`, as the
  form of a draft repository can open their field to everyone since; those that the
  form of the original hides; those that the form of the duplicate has no field for, or can't show; and the
  rows that were deleted. The read-only fields are worked out again.
- The rows keep their ids. The `next_id` of the duplicate starts from that of the original, so that no row
  added to it takes the id of one that was copied.

### Across audiences

A fill goes from a wider audience to a narrower one, never the other way. The schema already
holds this (`settle_fills`):

| Choice for     | Field for      | Filled |
|----------------|----------------|--------|
| everyone       | everyone       | yes    |
| reviewers only | reviewers only | yes    |
| everyone       | reviewers only | yes    |
| reviewers only | everyone       | no     |

A choice for reviewers only doesn't fill a field for everyone: the applicant's answers would
change for a reason they can't see, and the merge of a `review` wouldn't validate them.

A choice for everyone that fills a field for reviewers only, such as the regional office that
goes with the municipality the applicant picked, is filled in this way:

- The fill is made by the merge of its choice, and not when the choice is written. A buffer
  then never holds an atom its author can't see. One written when an owner picked the option
  would go stale as soon as a reviewer changed the field on main, and the owner's merge would be
  refused over a conflict they can neither see nor resolve.
- The merge makes it against main as it is, the application being locked, so it conflicts with
  nothing. A reviewer's open `review` that holds the field sees it as changed on main since,
  like any other.
- The atom is added to the changeset of the choice, whatever the audience of the field. Once
  merged, an owner's `draft` or `owner_correction` holds an atom of a field for reviewers only.
  Their view and their history leave it out, and what the option fills the field with is never
  sent to the applicant.
- A reviewer's correction goes by the same rule, though its author sees the field. It is one
  rule, and their `reviewer_correction` never holds an atom of a field that their `review` holds
  too. Their view can show what the merge will fill in, worked out and not stored.
- A customised value is kept even when a different option is picked: only `filled` changes. The
  applicant doesn't see the field, and would otherwise overwrite what a reviewer wrote there
  without knowing. What a reviewer typed in a field that nothing had filled in is customised too,
  and so is a field they cleared after it was. One that a merge cleared, having hidden it, isn't.
- The option fills the field with what it has when it is merged, and not when it was picked.
- A choice for reviewers only that the merge gives another option fills in its own fields then, which
  are all for reviewers only, by the same rule: nobody wrote to it for them to be filled in sooner.
  One that a reviewer picked another option of is kept, and fills in nothing.

## Revisions

A pending application follows the revisions that are published, and its data is not rewritten when
one is.

- **Projection**: showing an atom on a revision is a function of the atom and of the node as that
  revision has it. It casts the value from the type it was written as, along what
  `NodeType::can_become` allows, and converts its unit. It never writes. An atom whose node the
  revision doesn't have is left out, and kept.
- The type is recorded per atom rather than per changeset, because a buffer can be written to
  before and after a publication.
- **No atom is ever cast in place, or written again to be.** An atom keeps the type it was
  written as, and is cast from it each time it is read. What a type can become never grows from
  one revision to the next, so an atom is cast from the type it was written as to the latest at
  once, however many revisions went by.
- **Units**: a number goes from the unit it was written in to the latest the same way, the units
  of a dimension all converting to each other. One case needs more than the atom. A number
  published without a unit can be given one later, which is then the unit its answers were
  counted in all along (`check_unit`). Those answers were written with none, and the node may
  have been given another unit since, so neither the atom nor the latest node tells what they
  count. The node therefore keeps the unit it was first published with, `first_unit`, whatever
  unit or type it is given afterwards, and an atom with no unit is read as counted in it. This is
  to add to the schema.
- A value that a revision no longer takes is its editor's to correct. Writing it again is an edit
  like any other, in the type its node has by then.
- The atoms of a node the revision no longer has stay on main. Projection leaves them out, and the
  reviewers' table still has their column.
- A node that goes from several items to one is shown with its first item and the others flagged,
  until an editor removes them.
- What a revision hides, by a condition it adds or changes, is left on main and not shown. No
  merge clears it: a merge only clears what it hides itself. It comes back if its field is shown
  again, by a later revision or by an answer, so a condition published by mistake loses nothing.
- **Views**:
  - the current one is main now, on `applications.repository_revision_id`;
  - the application as it was submitted is main as of sequence 1, the merge of the draft, on
    `applications.submitted_repository_revision_id`, which is the revision of that changeset. It
    is projected like any other view;
  - what a merge changed is main as of the sequence before it and as of its own, both on the
    revision of its changeset, compared as the form showed them.

## Uploads

A file item points at an upload, and history keeps every atom, so removing a file from an
application doesn't remove the upload. A cleanup is needed for the uploads nothing points at:

- those of a buffer that was discarded;
- those of an item that was removed from its buffer before it was merged;
- those that were sent and never became an item.

A file removed on main is still pointed at by its retired atom, and is kept as history. Nothing
purges history for now.

## Filtering

Applications are filtered and sorted by what they answer on main only. This doesn't run on the
atoms:

- Values are stored as written. An amount written as an integer in km and another as a float in m
  can't be compared in SQL without redoing the projection.
- The values of a deleted row are still live. Every filter on a repeated field would have to join
  the row's marker to leave them out.
- Node ids repeat from repository to repository, each schema counting from 0, so an index on
  `node_id` needs the repository next to it.

It runs on a table derived from main:

```
application_values        one row per value on main that a filter can match
  application_id, repository_id
  node_id, row_id, item_id
  text       always set: the value as text (the label of a choice, the name of a file)
  number     numeric: an integer or a float, counted in the smallest unit of its dimension
  datetime   a date, at midnight, or a datetime, in no time zone
  boolean
  option     the id of the option; a choice list has a row per option

  index (application_id, node_id, row_id, item_id)
  index (repository_id, node_id, number) where number is not null,
    and likewise for datetime, boolean and option
  index (repository_id, node_id, left(text, 200))
```

- A row holds its value in every form its type can come to be read as. `NodeType::can_become`
  only lets a type become the other of its pair or text, so the column of the pair and `text`
  cover every revision, and a number counted in the smallest unit of its dimension (`Unit::ratio`)
  compares across changes of unit. It is a `numeric`, not a float: the ratios are whole numbers,
  so the count is exact, and 0.07 m is 70 mm to a filter that asks for it.
- A row therefore depends on its atom and not on the revision. Nothing is rewritten when a
  revision is published, and a filter typed by the latest schema also matches the decided
  applications that stayed on an earlier one.
- The first unit of a number is the exception. A number written with no unit is counted as it
  is for as long as its node has none, and in the node's `first_unit` from then on. The
  publication that gives a number its first unit multiplies the `number` of that node's rows by
  the unit's ratio, in one statement, for the decided applications as well. It happens once in
  the life of a node and touches no atom.
- A row is derived with the first unit that the latest revision of the repository gives its
  node, not the one the application answers: a decided application stays on a revision that may
  have none. A merge reads it under a shared lock of the repository, taken before the
  application is locked, the order a submission and a publication lock them in. A publication
  then waits for the merges under way, and its statement misses none of their rows.
- **Filter**: `exists (select 1 from application_values where application_id = applications.id
  and repository_id = ? and node_id = ? and number > ?)`. For a field in a repetition, any row
  that matches does.
- **Indexes**: a filter runs one of two ways, and each has its index. From the applications that
  the rest of the query keeps, to the values of each, by `(application_id, node_id, …)`, which
  the sort and the upkeep go by too. It is not unique, a choice list having a row per option. Or
  from the values that match, to their applications, by `(repository_id, node_id, …)` and the
  typed column, which takes the repository in the filter: the table is always that of one. A
  row fills one or two of the typed columns, so the index of each leaves out the rows that don't
  fill it.
- **Text**: an answer can be 100 000 characters long (`NodeKind::MAX_TEXT_LENGTH`), and a row
  with an index entry over about 2 700 bytes is refused. `text` is indexed by its first 200
  characters, which sorts it and finds a short text that is equal to another. A filter that
  looks inside a text can't go by it: that would take a trigram index (`pg_trgm`).
- A date and a datetime share the `datetime` column. A filter on a day is a range over it,
  `datetime >= '2026-03-04' and datetime < '2026-03-05'`, which matches a date kept at midnight
  and a datetime at any time of that day.
- **Sort**: left join on `(application_id, node_id)` and order by the typed column, then by the
  id of the application, so the pages don't shift. An application that has no answer stays in
  the table, after the others whichever way it is sorted. Only a node that an application
  answers once sorts the table: a field outside any repetition that is neither a choice list
  nor multi-valued. Any other would list an application once per row, option or item.
- **Columns**: the node columns of a `RepositoryView` are not read from it. The live atoms of
  the columns that are shown are loaded for the page of applications, with those their
  conditions read and the markers of their rows, and projected on the aggregate of the
  repository's schemas, which the columns come from. It is one query, as large as the page is
  long and the columns are many. A column has the latest type and unit and the latest
  conditions, so a decided application on an earlier revision can show in the table otherwise
  than on its page. `application_values` is for filtering and sorting only, and needs no
  projection of its own.
- **Upkeep**: the merge deletes and inserts the rows of the keys its changeset touched. A row
  that is deleted takes its values out, and one that is restored puts them back from the atoms.
- It has no history and no buffers, and can be dropped and rebuilt from the atoms and the first
  units of their nodes. A draft is not in it, having no main before it is submitted.
- A cast that loses something is filtered on what was written: a float shown as an integer after
  its node was retyped still compares as 12.5.
- A field that a publication hides keeps its rows, and a filter goes on matching what the form
  no longer shows. Taking them out would be for the publication to do, in this table only, as
  it does for a first unit.
- A GeoJSON feature has a row for its text at most. Filtering by place would take a column for
  its geometry, and PostGIS.

## Alternatives not taken

- **A JSON document per buffer, and a copy per submission.** Simpler to read, but a merge becomes
  a three-way merge of documents in the application, the history of a field has to be worked out
  by comparing copies, and two tabs saving the same buffer overwrite each other's whole document
  rather than the fields they both changed.
- **A log of every change.** More history than is wanted.
- **Separate tables for buffers and for main.** The constraints are slightly simpler, but a merge
  copies and deletes rather than setting two columns, and every read joins two tables of the same
  shape.
- **An array of files or features in one value.** Any two changes to the same field conflict, the
  history can't tell which entry changed, and editing one feature rewrites all of them.
- **Refusing a unit to a number that was published without one.** No atom would lack its unit,
  and the node would have nothing to keep, but a form whose numbers were published bare could
  never say what they count.
- **Writing a row's marker again whenever a merge changes what the row holds.** The check by key
  would then catch a deletion over a changed row, without `base`. But it would also set a moved
  row against every edit made in it, and fill the history of the row with markers that say
  nothing new.
- **Filling a field again when the data of its option changes.** It would have to be done at a
  publication, which rewrites nothing, or at the next merge, whoever makes it and whenever.
- **Clearing what a choice filled when the choice is cleared.** A field still as it was filled
  would go with its choice, and a customised one would lose its `filled`. It is machinery for
  little: the merge would have to follow every choice it clears to the fields it filled.
- **Writing a fill that crosses audiences when its choice is picked.** The fill would be in the
  buffer like any other, but in an owner's it is an atom they can't see, which conflicts with
  what a reviewer merges meanwhile and leaves the owner unable to merge.
- **Proposing such a fill to the reviewers, for one of them to accept.** It would wait as the
  `filled` of the field, its value untouched, which the merge would still have to write. The
  field would stay empty on every application until a reviewer accepted a value no one
  disputes: no filter would match it at submission, and a required one would hold the decision
  back.
- **Reading the sequence of main when a write arrives**, rather than having the client send the
  one it was shown. Nothing would be taken from the client, but a page left open across a merge
  would write over a value, or delete a row, that its editor never saw.
- **Ids made by the client.** A row would be usable without a round trip, but the server would
  have to check ids it didn't make. The lid gives the idempotency without that.
- **Telling what says what main says by the atoms as they are stored.** Nothing would be cast to
  compare them, but a value written again in another unit, or an option picked again after its
  label changed, would be a change no one meant, and a field put back as its editor saw it would
  not be reverted but conflict with main.
- **Normalizing when an owner merges.** Writing the atoms again as the current revision reads
  them, as the record of the owner accepting what it changed. It made the merges of owners and of
  reviewers differ, put casts among the corrections in the history, and lost what was written to
  any cast that loses something. Projection gives the same views without writing.
- **Never clearing what is hidden.** Nothing would be written that an editor didn't write, but
  filters would match hidden values, and an old value would come back with its field.
- **Clearing all that is hidden at each merge.** It also clears what a publication hid, at the
  next merge of anyone: a reviewer merging a note on another field would retire the answers of
  the applicant, in a `review`, and whether a condition published by mistake lost them would go
  by who merged meanwhile. Leaving it to the merges that answer for the field keeps the kinds
  apart, not the timing.
- **Clearing what a publication hides when it is published.** Filters would be right at once,
  but the publication would write atoms, go through every pending application to tell what it
  hides, and take the answers of all of them with one wrong condition.
- **Reading the columns of the table from `application_values`.** No atom would be loaded for
  the table, but the rows hold what was written, not what a revision shows of it. The table and
  the page of an application would differ wherever a cast loses something, unless the rows were
  projected by a second function that had to agree with the first.
- **Projecting the answers again at each publication.** Filters would compare exactly what is
  shown, lossy casts included, at the cost of rewriting the answers of every pending application
  whenever a node changes its type or unit.
