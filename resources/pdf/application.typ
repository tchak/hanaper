// The PDF of an application, from what `ApplicationDocument` gives it in `data.json`. Every text
// that comes from the data is laid out as text, never read as markup. So is the wording, which is in
// the language of the reader.

#let data = json("/data.json")

#let fg = rgb("#18181b")
#let muted = rgb("#52525b")
#let subtle = rgb("#a1a1aa")
#let line = rgb("#e4e4e7")
#let info = rgb("#075985")
#let info-soft = rgb("#e0f2fe")
#let info-line = rgb("#bae6fd")

#let wording = data.wording
#let states = wording.states

// A text of the wording with its placeholders filled in, such as `:page`.
#let fill-in(sentence, ..values) = {
  for (name, value) in values.named() {
    sentence = sentence.replace(":" + name, str(value))
  }
  sentence
}

#set document(title: data.repository + " — " + data.organization)
// Noto Sans writes what the font of the theme can't: Cyrillic and Greek.
#set text(font: (data.font, "Noto Sans"), size: 10pt, fill: fg, lang: data.language.code, region: data.language.region)
#set par(leading: 0.6em)
// A long word without spaces may break anywhere, rather than run off the page and be cut. Copied
// from the PDF, it holds the zero-width spaces it may break at. An id is shorter, and kept whole.
#show regex("\S{40,}"): it => it.text.clusters().join(sym.zws)
#set page(
  paper: "a4",
  margin: (x: 2cm, top: 2cm, bottom: 2.4cm),
  footer: context {
    set text(size: 8pt, fill: muted)
    data.made
    h(1fr)
    counter(page).display((page, total) => fill-in(wording.page, page: page, total: total), both: true)
  },
)
#show heading: set text(weight: "semibold")
#show heading.where(level: 1): set text(size: 18pt)
#show heading.where(level: 2): set text(size: 13pt)
#show heading.where(level: 3): set text(size: 11pt)
#show heading.where(level: 4): set text(size: 10pt)
#show heading: set block(above: 1.4em, below: 0.8em)

// A text with its line breaks kept, as a text that runs over many lines was typed.
#let written(value) = value.split("\n").map(part => [#part]).join(linebreak())

// A label in the left column and what it says in the right one, as the page's summary has them.
// What doesn't fit on a page has to go on to the next one: Typst drops the rest of a block that can't.
#let pair(label, value) = block(
  breakable: true,
  below: 0.75em,
  grid(
    columns: (1fr, 2fr),
    column-gutter: 1.5em,
    text(fill: muted, label), value,
  ),
)

#let answer(field) = pair(
  field.label,
  if field.answer == none { text(fill: subtle, wording.not_answered) } else { written(field.answer) },
)

#let blocks(items, depth) = for item in items {
  if item.type == "field" {
    answer(item)
  } else if item.type == "section" {
    block(
      breakable: true,
      stroke: (left: 1.5pt + line),
      inset: (left: 10pt),
      above: 1.2em,
      below: 1.2em,
      {
        heading(level: calc.min(depth, 4), outlined: false, {
          if item.number != none {
            text(fill: muted, item.number + " ")
          }
          item.label
        })
        blocks(item.blocks, depth + 1)
      },
    )
  } else if item.type == "repetition" {
    heading(level: calc.min(depth, 4), outlined: false, item.label)
    let count = item.entries.len()
    if count == 0 {
      text(fill: muted, wording.no_entries)
    }
    for (index, entry) in item.entries.enumerate() {
      block(
        breakable: true,
        width: 100%,
        stroke: 0.75pt + line,
        radius: 4pt,
        inset: 10pt,
        below: 0.8em,
        {
          text(size: 9pt, weight: "medium", fill: muted, fill-in(wording.entry, number: index + 1, total: count))
          v(0.4em)
          blocks(entry, depth + 1)
        },
      )
    }
  } else if item.type == "field_set" {
    block(
      breakable: true,
      width: 100%,
      stroke: 0.75pt + line,
      radius: 4pt,
      inset: 10pt,
      above: 1.2em,
      below: 1.2em,
      {
        block(sticky: true, text(weight: "medium", item.label))
        blocks(item.blocks, depth)
      },
    )
  } else if item.type == "reviewers" {
    // The fields that the applicant never sees, set apart from what they were asked.
    block(
      breakable: true,
      width: 100%,
      stroke: 0.75pt + info-line,
      radius: 4pt,
      inset: 10pt,
      above: 1.2em,
      below: 1.2em,
      {
        block(sticky: true, below: 1.3em, {
          box(
            fill: info-soft,
            radius: 3pt,
            inset: (x: 5pt),
            outset: (y: 3pt),
            text(size: 8pt, weight: "medium", fill: info, wording.reviewers_only),
          )
          h(0.6em)
          text(size: 9pt, fill: muted, wording.hidden_from_applicant)
        })
        blocks(item.blocks, depth)
      },
    )
  }
}

// The heading.

#text(fill: muted, data.organization)
#v(-0.6em)
#heading(level: 1, outlined: false, data.repository)

#{
  let details = (
    (wording.id, data.id),
    (wording.state, states.at(data.state)),
    (wording.submitted_on, data.submitted_at),
    (wording.submitted_by, data.submitted_by),
    (wording.team, data.team),
    (wording.labels, if data.labels.len() > 0 { data.labels.join(", ") }),
  )

  for (label, value) in details {
    if value != none {
      pair(label, written(value))
    }
  }
}

#if data.decision != none {
  let decision = data.decision

  block(
    width: 100%,
    fill: rgb("#f4f4f5"),
    radius: 4pt,
    inset: 12pt,
    above: 1.2em,
    {
      text(weight: "semibold", decision.headline)
      if decision.reason != none {
        parbreak()
        written(decision.reason)
      }
    },
  )
}

// The answers, every page of the form one after the other.

#for page in data.pages {
  heading(level: 2, page.label)
  blocks(page.blocks, 3)
}

#if data.pages.len() == 0 {
  text(fill: muted, wording.nothing_to_answer)
}

// Each change of its state and each correction sent, the first first.

#heading(level: 2, wording.history)

#for entry in data.history {
  block(breakable: true, below: 0.9em, {
    text(weight: "medium", if entry.type == "correction" {
      if entry.role == "reviewer" { wording.corrected_by_reviewer } else { wording.corrected }
    } else if entry.type == "review" { wording.reviewed } else if entry.type == "handover" {
      if entry.cause == "move" { wording.moved } else if entry.cause == "undo" { wording.move_undone } else {
        wording.automatic_routing
      }
    } else {
      states.at(entry.from_state) + " → " + states.at(entry.to_state)
    })
    linebreak()
    text(size: 9pt, fill: muted, {
      if entry.by != none [#entry.by, ]
      if entry.at("automatic", default: false) [#wording.automatically, ]
      entry.at
    })
    if entry.type == "handover" and entry.from_team != entry.to_team {
      let named(team) = if team == none { wording.deleted_team } else { team }
      linebreak()
      text(size: 9pt, named(entry.from_team) + " → " + named(entry.to_team))
    }
    if entry.at("team", default: none) != none {
      linebreak()
      text(size: 9pt, fill-in(wording.sent_to_team, team: entry.team))
    }
    if entry.at("reason", default: none) != none {
      linebreak()
      written(entry.reason)
    }
  })
}
