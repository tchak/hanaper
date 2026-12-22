# Rich text in notices

A notice of a form explains or warns, in a plain text today. It becomes a rich text, which can show
answers given earlier in the form: "You asked for **12 000 €** over 3 years." It is written in the
schema editor, stored in the schema as a tree, and shown in the form with the answers as they are
typed.

## Scope

- Only notices are rich. The descriptions of the other nodes stay plain.
- A rich text has paragraphs, bulleted and numbered lists, bold, italic, links, line breaks and tags.
  It has no headings: the label of the notice is its title.
- It has no conditions and no loops. A notice is shown under a condition of its own, and one in a
  repetition is shown in each row.
- It is shown in the browser only. The PDF of an application leaves the notices out, so nothing
  renders a rich text in Rust.

## The tree

The text is a JSON tree in the shape ProseMirror gives its documents, which is what the editor reads
and writes. HTML is never stored.

```
doc          = block+
block        = paragraph | bullet_list | ordered_list
bullet_list  = list_item+
ordered_list = list_item+
list_item    = paragraph block*
paragraph    = inline*
inline       = text | hard_break | tag
marks        = bold | italic | link      on text and tags; link has an href
tag          = a leaf                    source: "node:<id>", as a condition names a field
```

```json
{
  "type": "doc",
  "content": [
    {
      "type": "paragraph",
      "content": [
        { "type": "text", "text": "You asked for " },
        { "type": "tag", "attrs": { "source": "node:jqbms" }, "marks": [{ "type": "bold" }] },
        { "type": "text", "text": "." }
      ]
    }
  ]
}
```

In Rust it is a set of typed enums in `src/models/rich_text.rs`, which refuse any node, mark or
attribute they don't know. They also hold it to these limits:

- 2000 characters, as a description has today. A tag counts as one.
- Lists nested three deep at most.
- Links to `https:` and `mailto:` addresses only.

A text with nothing to see in it is no text, as a blank description is none.

It is stored on the kind of the node, `NodeKind::Notice { level, body }`, and the `description` of a
notice is always empty. The app was never deployed, so the notices there are, those of the seeders
included, are converted outright: a paragraph for each block of lines, a line break for each line.

## Tags

A tag stands for the answer to a field. What it can name is what the condition of the notice could
look at, told by the same `Scope`:

- the fields ahead of the notice in the form;
- those outside any repetition, and those of the repetition the notice is in, read in the same row;
- for a notice for everyone, only fields for everyone.

In the form, a tag shows the answer as `writtenAnswer` writes it in the summary: a number in its unit,
a date in full, the label of an option. It follows the answer as it is typed.

A field that is hidden or has no answer yet has nothing to show. The tag then shows the label of the
field, muted, so the sentence still reads. This is common while a form is filled in. An author who
would rather not show the notice until then gives it a `present?` condition.

## When the form changes

A field that is removed, moved below the notice, moved into a repetition or restricted to the
reviewers leaves the tags that name it broken.

- **The tag stays where it is.** It isn't taken out of the text nor emptied, unlike the source of a
  rule, so putting the field back in reach mends it. Whether it is broken is worked out from the
  schema and never stored.
- **A change can't bring a broken tag.** Saving a notice is refused when it has a broken tag it didn't
  have before. One that was already broken doesn't keep the rest of the text from being edited.
- **The schema can't be published with one.** `Schema::issues` tells it as a new
  `SchemaIssue::BrokenTags`, with the notice and the sources at fault.

The author is told where the author of a condition is:

- in the notice shown after the change, along with the conditions it left to complete;
- by a mark on the notice in the schema editor, and on the tag in its text;
- on the publication page, with a link to the notice;
- before a field is removed, in the dialog that confirms it, through `dependentsOf`.

## The editor

[Tiptap](https://tiptap.dev) 3, which is ProseMirror underneath. Its core and the extensions used here
are under the MIT licence. ProseMirror holds a document to a schema, so whatever is typed, pasted or
dragged comes out as a tree of the shape above.

- The extensions are listed one by one rather than taken from `StarterKit`, which brings nodes the
  tree doesn't have.
- It comes without styles or controls. The toolbar, the link popover and the list of fields are
  components of ours, on React Aria.
- A tag is drawn with plain DOM rather than a React node view, the part of Tiptap that gets on least
  well with React 19.
- It is loaded in the browser only and on demand, when the drawer of a notice opens. Applicants never
  download it: the form shows the tree with a small React component of its own.

The code is in `resources/js/components/rich-text/`.

## Phases

Each can be merged on its own, comes with its tests, and leaves the app working.

### 1: The tree

- `RichText` in Rust: reading, writing and limits.
- `NodeKind::Notice` takes a `body`, and the notices there are get converted.
- The diff of two revisions tells that the text of a notice was added, removed or changed.
- A React component shows the tree, in the form and in the schema editor.
- Until phase 2, the drawer still edits a plain text, turned into paragraphs as it is saved.

### 2: The editor

- Tiptap in the drawer of a notice, with a toolbar: bold, italic, lists and links.
- The form sends the tree, and what the server refuses of it is shown under the editor.

### 3: Tags

- `RichText::check` holds the tags to a `Scope`, and a change that brings a broken one is refused.
- A list of the fields in reach, from the toolbar or by typing `{{`, grouped by what holds them.
- The form shows the answers, in the row of the notice for one in a repetition.
- `Schema::issues` tells the broken tags, so that none is ever published.

### 4: Telling the author

- The marks in the schema editor, the link from the publication page, the notice after a change, and
  the warning before a field is removed.
