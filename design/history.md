# Making the history of an application verifiable

How whoever has access to an application can check that its history was not changed after the
fact: what is committed to, in what format, who is given what to check it with, and what becomes
of it when the application is deleted. The history itself, its transitions, merges and handovers,
is that of `design/atoms.md`.

## Summary

- Each thing that happens to an application once it is submitted adds an **entry** to a **chain**:
  a digest of what happened, of the entry before it, and of its place in the chain. Changing
  anything in the past changes every digest after it.
- The last digest, the **head**, leaves the platform each time it can: in the emails to the owners,
  in the PDF, on the page. A history that no longer leads to a head someone holds was changed.
- An application has **two chains**. The one for everyone holds what its owners are told. The one
  for the reviewers holds everything. An owner learns nothing of the second from the first, not
  even how many entries it has.
- The first entry of a chain, its **opening**, says what it is the chain of: the version of the
  format, which of the two chains, and the application and its repository, by their UUIDs and
  their short ids. A history shown under another name leads to another head.
- Digests are keyed, with keys of the application. A head says nothing of the answers to who
  doesn't have the key, and destroying the key is what erases.
- What is hashed is bytes that are kept, in an encoding written for it. A verifier decodes them:
  it needs a decoder and HMAC-SHA256, and no rule of its own to agree with the server's.
- This is the first of two steps. The second publishes the digests in a transparency log that
  witnesses countersign: see "The log". The format here is made for it.

## What it is for

The history is to be held against the platform itself: whoever runs it, or gets to its database.

| What is done to the history                      | Caught |
|--------------------------------------------------|--------|
| An answer, a reason or a date is changed         | by who holds a head from after it |
| An entry is taken out, or one is put in between  | the same |
| Two readers are shown two histories              | when they compare their heads: by the log, without them having to |
| An entry is dated earlier than it was made       | by who holds a head from before it: by the log, within the time between two checkpoints |
| The application is said never to have existed    | not here: by the log |
| Something false is recorded as it happens        | not at all: see "What it doesn't do" |

Until the log, the platform knows the keys and can write another chain. The only evidence is the
heads it has handed out, which is why they go in emails and not only on a page.

## Tables

```
applications
  + history_key               32 random bytes, from its submission: null for a draft
  + answers_key               32 others, apart so that the answers can be purged alone

application_history_entries   added to and never changed
  id                          uuid
  application_id              no foreign key: the entries outlive the application
  chain                       everyone | reviewers
  sequence                    1, 2, 3… per chain
  digest                      32 bytes
  event                       the bytes that were hashed: see "Events"
  transition_id               what it stands for, one of the three, and none for an opening or
                              a deletion: null once it is deleted
  changeset_id
  handover_id
  created_at

  unique (application_id, chain, sequence)

application_handovers
  from_team_id, to_team_id    no longer foreign keys: kept when the team is deleted
  + from_team_name, to_team_name   as they were

repository_revisions
  + published_as              its schema as its publication serialized it, to the byte
  + digest                    SHA-256 of `published_as`: null for the draft
```

- The head of a chain is its entry of the highest sequence, read with the application locked.
  It isn't kept on `applications`: what records an entry is called by what holds the row and
  saves it afterwards.
- An application submitted before this has no chain, and never gets one: a chain started late
  would vouch for a past it didn't see. Its history is told as it is today, without a head.
- A draft has none either. Nothing is kept of a buffer, and a draft that is deleted leaves
  nothing.

## Chains

| Chain       | Whose                                  | Entries |
|-------------|----------------------------------------|---------|
| `everyone`  | the owners, and the reviewers          | the opening, the merges of a `draft` and of a correction of either kind, the transitions, the deletion |
| `reviewers` | the team the application is with       | the opening, every merge, every transition, the handovers, the deletion |

- The chain for everyone never says which reviewer did something, as its owners are never told.
  It names who acted as an owner: the one who submits, the author of an `owner_correction`, who
  wrote in the draft.
- An entry of the reviewers' chain that has one for everyone holds its digest, its **twin**. The
  reviewers' chain is then the order of all that happened, and the other is what is told of it.
  Every entry for everyone is the twin of one for the reviewers, in the same order.
- What is recorded in one transaction is in the order it was recorded: at a submission, the
  opening, the handover, the merge of the draft, then each transition. `Application::history`
  leaves the opening out, which is nothing that happened, and goes by the chain of its reader,
  rather than by dates that are the same.
- One chain with the reviewers' entries left opaque was not taken: it tells the owners that
  something happened, and when.

## Keys

Each chain has a key for its entries and another for its answers, derived from the two of the
application:

```
chain key    = HMAC(history_key, str("hanaper/history/v1") ‖ str(chain) ‖ uuid(application))
answers key  = HMAC(answers_key, str("hanaper/history/v1") ‖ str(chain) ‖ uuid(application))
```

- HMAC is HMAC-SHA256 throughout. The encodings are those of "Encoding".
- An owner is given the two keys of the chain for everyone. A reviewer is given all four. Neither
  is given `history_key` or `answers_key`, which the keys of the other chain come from.
- A reader can't work their keys out again, not having what they come from. What tells them the
  application, the chain and the version that a key is of is the opening: see "Events".
- The keys are drawn when the application is submitted, in its transaction.
- The version is in what derives the keys. Another format is another chain: an entry is never
  read as of a version it wasn't written in. The opening says it again, for a reader.
- The keys don't keep the platform from anything: it has them. They keep a head, and later a
  leaf of the log, from telling anything to who reads it without them, answers being easy to
  guess. They are also what is destroyed to erase.

## Entries

```
digest = HMAC(chain key, str("entry") ‖ u64(sequence) ‖ previous ‖ event)
```

- `previous` is the digest of the entry before it, and 32 zero bytes for the first, the opening.
- `event` is the bytes of what happened, kept on the entry as they were hashed.
- An entry is added in the transaction of what it records, with the application locked. If it
  can't be, nothing happened.

## Encoding

Version 1. Everything is big-endian, and nothing is padded or aligned.

| Name      | Bytes |
|-----------|-------|
| `u8`, `u32`, `u64`, `i64` | the integer |
| `bool`    | `u8`: 0 or 1 |
| `str`     | `u32` length in bytes, then the text in UTF-8, as it is stored |
| `opt(x)`  | `u8` 0, or `u8` 1 then `x` |
| `list(x)` | `u32` count, then each |
| `uuid`    | its 16 bytes |
| `digest`  | its 32 bytes |
| `moment`  | `i64`: microseconds since the Unix epoch |
| `f64`     | the 8 bytes of the IEEE 754 double. Negative zero is written as zero |
| an enum   | `str` of its name as it is stored: `under_review`, `owner_correction`… |
| `user`    | `uuid` id, `str` email as it was |
| `team`    | `uuid` id, `str` name as it was |
| `revision`| `uuid` id, `opt(digest)`: none for a draft revision |

- **What is hashed is what is stored.** A moment is cut to the microsecond before it is written
  to either, and a value is encoded as its column reads it back.
- Text is not normalized. It is compared by its bytes.
- The encoding can be decoded without knowing more than its version: every length is given and
  every alternative is tagged.
- JSON was not taken. `jsonb` doesn't keep the bytes it was given, and a canonical form has
  rules for numbers that Rust and JavaScript don't write the same.

## Events

An event starts with its type, a `str`. The fields follow, in this order.

### For everyone

| Type         | Fields |
|--------------|--------|
| `opening`    | `str` version, `chain`, `uuid` application, `str` its short id, `uuid` repository, `str` its short id |
| `transition` | `from_state`, `to_state`, `opt(str)` reason, `bool` automatic, `revision`, `moment`, `opt(user)` by |
| `merge`      | `kind`, `u32` sequence, `revision`, `moment` merged at, `opt(user)` by, `list(user)` writers, `digest` answers |
| `deletion`   | `cause`, `moment` |

### For the reviewers

| Type         | Fields |
|--------------|--------|
| `opening`    | `digest` twin, `str` version, `chain`, `uuid` application, `str` its short id, `uuid` repository, `str` its short id |
| `transition` | `digest` twin, `opt(user)` by |
| `merge`      | `opt(digest)` twin, `kind`, `u32` sequence, `revision`, `moment` merged at, `user` by, `list(user)` writers, `digest` answers |
| `handover`   | `opt(team)` from, `team` to, `cause`, `routed`, `opt(u32)` sequence of the merge that sent it, `user` by, `moment` |
| `deletion`   | `digest` twin |

- The opening is the first entry of a chain, added as the application is submitted. It is what
  says which chain this is, to a reader who is given keys and can't tell what they were derived
  from: its version is that of the keys, `hanaper/history/v1`, and its chain, an enum, the one
  it opens, `everyone` or `reviewers`. A proof passed for one of another version, or a chain for
  the other, is told by it.
- It names the application and its repository by their UUIDs, which are their primary keys, and
  by the short ids people quote (`ShortId`). That of the application is in its emails, its PDF
  and the exports. That of the repository is on the pages of those who run it: an owner is
  shown the repository by its name, and has the short id of their application, and its UUID in
  its address, to hold an opening to. The ids of the repository are there so that it can't be
  said later to have been another.
- The ids are as they were then. Nothing changes them, but a chain doesn't depend on it: it
  would still hold, and tell what they were, as it does of an email.
- The opening of the reviewers' chain repeats what its twin says, so that each chain says by
  itself what it is the chain of.
- `by`, for everyone, is who did it when they did it as an owner: the submission, and the merge
  of a `draft` or an `owner_correction`. For the reviewers it is whoever did it, and none for a
  transition nobody made.
- `writers` are the users who wrote the atoms that the `answers` of the entry hold, each once,
  in the order of their ids. For everyone they are none for a `reviewer_correction`.
- The sequence of a merge is that of main, which is the same for everyone: see "Changesets" in
  `design/atoms.md`. A `review` has no twin, and the owners see its sequence go by as they
  already do.
- The merge of a reviewers' entry repeats what its twin says of it. A `review` has no twin to
  say it, and one layout serves both.
- An email is the address of the user when the entry is made. It is nowhere else: a user who
  changes theirs is still named as they were. A team's name is kept on the handover too, for the
  history to show it.
- The user agent is not committed to. It is kept for support, and told to no reader.
- `revision` names the revision the application answered then, and the digest of its form: see
  "Revisions".

## Answers

A merge commits to the atoms it brought to main through one digest per chain, under the key for
the answers of that chain:

```
answers = HMAC(answers key, list(atom))
```

- The atoms are those of the changeset that the chain is told of, in the order of their keys:
  `node_id`, then `row_id`, then `item_id`, by their bytes, none before any.
- An atom is for everyone when its node is, on the revision of its changeset, what a node for the
  reviewers holds being for them too. It is then in the digest for everyone, and otherwise in the
  one for the reviewers. Should one be merged whose node that revision doesn't have, it is for
  the reviewers. A draft or a correction holds atoms for the reviewers only, which it fills or
  clears: its two entries each have a part of it.
- A digest is made of no atom when the chain is told of none. It is still there.

```
atom        = uuid id, str node_id, opt(str) row_id, opt(str) item_id, kind, data,
              opt(answer) filled, opt(filled_from), opt(uuid) written_by, opt(uuid) replaces
data        = answer                           for a value
            | str position, bool deleted       for a row
answer      = type, then:
              text, text_long        opt(str)
              integer                opt(unit), opt(i64)
              float                  opt(unit), opt(f64)
              date, datetime         opt(str), as the atom has it
              boolean                opt(bool)
              choice                 opt(option)
              choice_list            opt(list(option)), in the order the atom has them
option      = str id, str label, opt(str) value
filled_from = by, then for `option`: str node, str option
```

- `kind`, `type`, `unit` and `by` are enums: the kind of an atom is `value`, `row` or `item`.
- The id of an atom is that of its row, and a UUID of version 7 holds when it was made, to the
  millisecond. A row is made when its field is first written to in its buffer, and again once
  it was cleared or taken back, which leaves none. The merge makes those it fills in or clears
  itself, and a duplicate those it copies. A merge so commits to when each atom it brings was
  made, and to who last wrote it. It is all a chain says of a draft before it was merged:
  nothing is recorded of what it held, nor of what was done to it.
- `until` is not committed to, being set later: `replaces` of the atom that retired it says it.
  Nor are `base` and `lid`, which are for the merge and the retries and not for the record.
- `written_by` is an id. The emails are those of the `writers` of the entry.
- For everyone, `written_by` is none on the atoms of a `reviewer_correction`, as the `writers` of
  its entry are: an id without a name would still tell its owners one reviewer from another.
  Nothing is lost by it. A correction is its author's alone, and the `by` of the reviewers'
  entry names them.
- Items come with phase 8 of `design/answers.md`, and their encoding with them. A file is to be
  committed to by the SHA-256 of its content, which its item doesn't keep yet.
- The answers have a key of their own so that they can be purged and the rest kept. Once the
  atoms and `answers_key` are gone, the digest is a value nobody can open, and the chain still
  says when the application was submitted, corrected and decided. Nothing purges them for now.

## Revisions

An answer means what its form asked. A published revision is never rewritten, and an entry holds
it to that:

- A publication serializes the schema of its revision once, keeps those bytes in `published_as`,
  and their SHA-256 in `digest`. The digest is not keyed: a published form is public.
- The migration that adds the columns gives both to the revisions already published.
- The draft revision has neither. An application made to a draft repository, a test, answers it,
  and its entries name it without a digest. No application can be passed for a test afterwards:
  its entries say which it is.

## Recording

Four functions write the history, each in the transaction of what it records and with the
application locked. Each adds its entries:

| Where                                 | Entries |
|---------------------------------------|---------|
| `Application::submit`                 | once it has drawn the keys, an `opening` for everyone, and its twin |
| `Application::record_transition`      | a `transition` for everyone, and its twin |
| `ApplicationChangeset::merge_atoms`   | a `merge` for the reviewers, and for everyone unless it is a `review` |
| `Application::record_handover`        | a `handover` for the reviewers |

A changeset that is discarded for having nothing to merge adds none, as it takes no sequence.

## Verifying

- **The server** checks an application in two passes (`Application::verify_history`): each chain
  over its bytes, and the bytes against the rows they stand for, the answers being encoded again
  from the atoms. An opening is held to the ids of the application and of its repository as
  they are. A command runs it over every application, which also tells of code that rewrites
  what it shouldn't.
- **A reader** downloads a **proof**: `/applications/{application}/proof`, and the same under
  `/repositories/{repository}` for the reviewers. It is a JSON document with the version,
  `hanaper/history/v1`, and for each chain the reader has its name, its two keys, its entries
  (sequence, digest, event) and the atoms of each merge as it has them, all bytes in base64. It
  states no id: those of the application and of its repository are read from the openings. It is
  saved as the PDF is, under the name of the repository and the short id of the application.
- With a proof, a verifier checks each digest, decodes the events and the atoms, and shows what
  they say, the four ids among it. It refuses a chain whose first entry is no opening, or that
  has another, and one whose opening says another version or another chain than the proof does,
  or other ids than the opening of the other chain. It then compares the head with the
  fingerprints the reader holds, and the short id of the application with theirs. A reviewer's
  also checks the twins.
- A verifier served by the platform proves little. This document is what another is written
  from, and "Test vectors" what it is checked against.

## Handing out the head

A head is written as the short id of its application, the sequence of its entry and its 64
hexadecimal digits: `td41 · 3 · 6bfa28f5…`. It is called the fingerprint of the history
(« empreinte »).

- The short id is what a reader finds the application by, and what the opening holds the chain
  to. Once the application is deleted it finds nothing: its entries are found by their digests.
- A fingerprint is of the chain for everyone. One of the reviewers' chain, as on their PDF and
  their page, has an `r` before its sequence, `td41 · r5 · …`, and is not compared with the
  others.

Where it is given:

- **Email**: `ApplicationTransitioned` gives the digest of the entry for everyone of its
  transition. Not the head when it is sent: the email is queued, and the chain may have grown.
- **PDF**: `ApplicationDocument` gives the head of the chain of its reader, under the history.
- **Page**: next to the history, with the link to the proof.

## Deletion

Nothing deletes a submitted application yet. When something does, the deletion is the last entry
of both chains, and the digests outlive the data:

1. Add a `deletion` to each chain: its cause and when, and nobody's name. The causes are to be
   settled with it: an owner withdrawing it, retention, a request for erasure, its repository
   going.
2. Delete the application with its answers, its three logs and its two keys.
3. Keep the entries: their digests, and the bytes of the `deletion` alone. The `event` of every
   other entry is emptied: they name users, and the opening names the repository.

- What is kept is values that nobody can open, a cause and two dates.
- Someone who kept a proof has the keys in it. They can still show that the application existed
  as their copy says, and find when and why it was deleted.
- A claim made up afterwards matches no digest.
- The entries stay under the UUID of the application, which is never given again. Its short id
  can be: `ShortId::next` passes over the ids that are held, not those that were, so another
  application may get it once `SHORT_ID_KEY` has changed. Of what is kept, only that UUID and
  the digests tell the two apart. Who kept a proof has the opening, which holds both ids.
- A test is the exception: it is discarded with its entries, as it is today. Its proof says it was
  one.
- A proof, like a PDF, is a copy that no deletion reaches.

## What it doesn't do

- **It doesn't tell whether what was recorded was true.** A decision the platform recorded in a
  reviewer's name is in the chain like any other. That takes a signature of theirs, which a
  passkey could give over the digest of the entry.
- **It isn't a qualified timestamp.** It is evidence, without the presumption eIDAS gives one.
  One on a checkpoint of the log would cover everything under it.
- **It doesn't cover what isn't in the history**: who owns the application, its invitations, its
  labels, and what a buffer held before it was merged.
- **It doesn't keep anything available.** Data that is withheld is not tampered with.

## The log

To come. What is here is made for it, and changes nothing when it does:

- Each entry becomes a leaf of one Merkle tree for the whole platform: its digest, and a tag,
  `HMAC(chain key, str("tag") ‖ u64(sequence))`. Leaves are random to who has no key, and those
  of one application can't be told from the others.
- Witnesses countersign the checkpoints of the tree, seeing only hashes. There is then one
  history for everyone, and a bound on when each entry was made.
- Anyone can check that no tag is there twice, which is what keeps a chain from having two
  entries of one sequence. Who has the key checks that the tag after the head isn't there.
- An entry is sent to the log from an outbox written in its transaction, by one sequencer.
- A checkpoint tells the size of the tree, and so how much happens on the platform, which the
  short ids were made not to tell. Whether it is told, or hidden among leaves that stand for
  nothing, is to be settled with the log.

## Steps

Each can be merged alone, with its tests.

1. The encoding, the keys and the entries, against the vectors below.
2. The tables: the entries, the keys, the names of the teams on a handover, the bytes and the
   digest of a revision.
3. Recording, in the four functions.
4. `verify_history` and its command.
5. The head in the email, the PDF and the page.
6. The proof.

A verifier of its own, the deletion and the log come after.

## Alternatives not taken

- **A signature or a timestamp of a third party on each transition.** It costs at each event,
  ties every change of state to a service, and puts all the trust in one party.
- **A blockchain.** Its consensus is for having no operator, and there is one. Anchoring a digest
  in a public one dates it, and doesn't say that no other was anchored.
- **Plain hashes.** Answers are easy to guess: a hash of one tells it.
- **Working the digests out from the rows alone, with no bytes kept.** Nothing would be stored
  twice, but a column that changes its type would break every chain, and the email or the name as
  it was would need a column wherever a user or a team is named.
- **Committing to a user or a team by its id alone.** The chain would hold, and the names of a
  proof would be a table the platform could write again.
- **Soft-deleting teams.** The id would stay a foreign key, but not the name as it was, and every
  query of the teams would leave the deleted ones out.
- **Refusing to delete a team that a handover names.** It would be kept for as long as any
  application that went through it.
- **Giving the applications already submitted a chain.** It would say of their past what nobody
  checked when it happened.
- **Leaving a chain to say nothing of what it is the chain of.** Its keys are bound to the
  application, the chain and the version, but a reader can't check that: the proof would name
  them in fields nothing holds.
- **A root worked out from the ids, for the first entry to follow in place of the zero bytes.**
  It would take no sequence. But it would be hashed from rows and not from bytes that are kept:
  an id that changed would break the chain and leave nothing to tell what it was, and a verifier
  would have an encoding of its own to write.
- **Deriving the keys from the short id, or keeping the entries under it.** It only names one
  application among those there are: see "Deletion".

## Test vectors

The inputs:

```
application    018f3b2e-7c4a-7d10-9a6b-3f2e1d0c4b5a, short id td41
repository     018f3b2e-0000-7000-8000-0000000000b1, short id pjmn
history_key    000102…1f     the 32 bytes from 00 to 1f
answers_key    202122…3f     the 32 bytes from 20 to 3f
user           018f3b2e-0000-7000-8000-0000000000aa, ada@example.org
revision       018f3b2e-0000-7000-8000-000000000001, published as the 6 bytes `schema`
moment         2027-01-01T09:00:00Z

atom a         018f3b2e-0000-7000-8000-000000000a01, node cbms, a value: text, "Ada"
atom b         018f3b2e-0000-7000-8000-000000000a02, node r574, a value: float, km, 12.5
               both written by the user, with no row, item, fill or atom replaced

entry 1        for everyone: the opening
entry 2        for everyone: the merge of the draft, sequence 1, by the user, who wrote both atoms
entry 3        for everyone: the transition from draft to submitted, by the user, with no reason,
               not automatic

entry 1        for the reviewers: the opening, whose twin is entry 1 for everyone
```

What they give:

```
chain key, everyone
  2e36a820c0e52c123b3c3fc12b0c1b9f24317190d1706bf4316bbd1f256faa8c
answers key, everyone
  2ad07e74a64c066abe823b51b8e944361d4e895a66c208e360d2c1c0b0f4d537
chain key, reviewers
  0375118e53eb7d18bdcb744827362cd747df59d569b3f615ae4fcd3c8eed6a0b
digest of the revision
  df0ad6e43880f09c90ebf95f19110178aba6890df0010ebda7485029e2b543b4
moment
  000663fe5d64e400
atom a
  018f3b2e000070008000000000000a010000000463626d730000000000057661
  6c756500000004746578740100000003416461000001018f3b2e000070008000
  0000000000aa00
atom b
  018f3b2e000070008000000000000a0200000004723537340000000000057661
  6c756500000005666c6f617401000000026b6d01402900000000000000000101
  8f3b2e0000700080000000000000aa00
answers
  e3b2ca51de4b07a2daad7f247c5a0fd82fa7d43f7a7d3d0b27b59a0a22c990fc
event of entry 1
  000000076f70656e696e670000001268616e617065722f686973746f72792f76
  310000000865766572796f6e65018f3b2e7c4a7d109a6b3f2e1d0c4b5a000000
  0474643431018f3b2e0000700080000000000000b100000004706a6d6e
digest of entry 1
  e898d8ac894af590d521e075004ed3320169a9f21cd0c3825e968b2a8910a01c
event of entry 2
  000000056d6572676500000005647261667400000001018f3b2e000070008000
  00000000000101df0ad6e43880f09c90ebf95f19110178aba6890df0010ebda7
  485029e2b543b4000663fe5d64e40001018f3b2e0000700080000000000000aa
  0000000f616461406578616d706c652e6f726700000001018f3b2e0000700080
  000000000000aa0000000f616461406578616d706c652e6f7267e3b2ca51de4b
  07a2daad7f247c5a0fd82fa7d43f7a7d3d0b27b59a0a22c990fc
digest of entry 2
  378a21257eff858231c43fd135ccfc1c098e1e2a325f92dbc8ab6ae7b28f832f
event of entry 3
  0000000a7472616e736974696f6e000000056472616674000000097375626d69
  747465640000018f3b2e00007000800000000000000101df0ad6e43880f09c90
  ebf95f19110178aba6890df0010ebda7485029e2b543b4000663fe5d64e40001
  018f3b2e0000700080000000000000aa0000000f616461406578616d706c652e
  6f7267
digest of entry 3
  6bfa28f5fbedb780c7f7378401c3c667c83c4454082c8158237dbb82b3e1c75f
event of entry 1, for the reviewers
  000000076f70656e696e67e898d8ac894af590d521e075004ed3320169a9f21c
  d0c3825e968b2a8910a01c0000001268616e617065722f686973746f72792f76
  3100000009726576696577657273018f3b2e7c4a7d109a6b3f2e1d0c4b5a0000
  000474643431018f3b2e0000700080000000000000b100000004706a6d6e
digest of entry 1, for the reviewers
  099f920ef26791ec19f924b72ed4713e96125c1131af3b203538c7bff95615ee
tag of entry 1 for everyone, for the log
  d46bb493801b9fd019f28d97531be2cf3689d9ed2bb5efead9b35322dcb26815
```
