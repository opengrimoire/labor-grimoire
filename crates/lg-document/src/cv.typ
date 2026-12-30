// The page of a CV or a letter. Every text comes from `data.json` as a value, so no text of a person can be Typst code.
#let data = json("data.json")
#let ink = rgb("#1f2328")
#let quiet = rgb("#4a5058")

// The three designs have the same order, column and space. Only the letters are different.
#let sans = "Source Sans 3"
#let serif = "Source Serif 4"
#let design = (
  sans: (text: sans, size: 10pt, heading: sans, name: (size: 22pt, weight: 600)),
  serif: (text: serif, size: 9.5pt, heading: serif, name: (size: 22pt, weight: 400)),
  mixed: (text: sans, size: 10pt, heading: serif, name: (size: 23pt, weight: 400)),
).at(data.design)

// The space between the parts. `data.room` goes from 0, for a page that is full, to 1.
#let between(narrow, wide) = narrow + (wide - narrow) * data.room
#let space = (
  margin: between(0.6in, 0.75in),
  line: between(0.5em, 0.65em),
  paragraph: between(0.6em, 0.8em),
  section: between(1.1em, 1.6em),
  heading: between(0.6em, 0.75em),
  entry: between(0.9em, 1.25em),
  // A letter is short, and its paragraphs are apart.
  letter: between(0.8em, 1.3em),
)

#set document(title: data.title, author: data.name, date: none)
#set page(
  paper: if data.paper == "a4" { "a4" } else { "us-letter" },
  margin: (x: 0.75in, y: space.margin),
)
#set text(font: design.text, size: design.size, fill: ink, lang: data.language, hyphenate: false)
#set par(leading: space.line, spacing: space.paragraph, justify: false)
#set par(spacing: space.letter) if data.kind == "letter"
#set list(marker: [•], indent: 0pt, body-indent: 0.6em, spacing: space.line)

#show title: set text(font: design.heading, ..design.name)
#show title: set block(below: 0.45em)
#show heading.where(level: 1): set text(font: design.heading, size: 11.5pt, weight: 600)
#show heading.where(level: 1): it => block(above: space.section, below: space.heading, width: 100%, sticky: true, {
  it.body
  v(0.3em, weak: true)
  line(length: 100%, stroke: 0.5pt + quiet)
})
#show heading.where(level: 2): set text(size: design.size, weight: 600)
#show heading.where(level: 2): set block(above: space.entry, below: space.line)

// A month stays with its year.
#show regex("\\p{L}{2,4} \\d{4}\\b"): box

// Spanish repeats a hyphen at the end of a line, and then a machine reads another word. So a word with a hyphen stays
// whole. Only one that can be longer than a line breaks, with the rule of a language that does not repeat it.
#show regex("\\S+-\\S+"): it => if it.text.len() <= 40 { box(it) } else { text(lang: "en", it) }

// Says which text of the profile this is, so that the screen knows where it is on the page.
#let from(source, body) = {
  metadata(source)
  body
  metadata(none)
}

// A text in another language than the document keeps its language, for screen readers.
#let spoken(line) = if line.language == data.language { line.text } else {
  text(lang: line.language, line.text)
}

#let words(line) = from(line.source, spoken(line))

#let points(lines) = if lines.len() > 0 { list(..lines.map(words)) }

#let entry(block-data) = {
  heading(level: 2, from(block-data.source, {
    spoken((language: block-data.language, text: block-data.title))
    if block-data.dates != "" {
      h(1fr)
      sym.wj
      text(weight: 400, fill: quiet, box(block-data.dates))
    }
  }))
  if block-data.under != "" {
    block(sticky: block-data.points.len() > 0, below: 0.55em, text(fill: quiet, from(block-data.source, block-data.under)))
  }
  points(block-data.points)
}

#title(data.name)
#if data.contacts.len() > 0 {
  par(data.contacts.map(contact => {
    let shown = box(contact.text)
    if contact.address == none { shown } else { link(contact.address, shown) }
  }).join(data.between-contacts))
}

#for section in data.sections {
  if section.heading != "" { heading(level: 1, section.heading) } else { v(space.section) }
  for part in section.blocks {
    if part.kind == "paragraph" {
      par(words(part))
    } else if part.kind == "entry" {
      entry(part)
    } else if part.kind == "run" {
      par(part.lines.map(words).join(part.separator))
    } else {
      points(part.lines)
    }
  }
}
