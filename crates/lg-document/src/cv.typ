// The page of a CV. Every text comes from `data.json` as a value, so no text of a person can be Typst code.
#let data = json("data.json")
#let ink = rgb("#1f2328")
#let quiet = rgb("#4a5058")

#set document(title: data.title, author: data.name, date: none)
#set page(
  paper: if data.paper == "a4" { "a4" } else { "us-letter" },
  margin: (x: 0.8in, y: 0.7in),
)
#set text(font: "Source Sans 3", size: 10.5pt, fill: ink, lang: data.language, hyphenate: false)
#set par(leading: 0.55em, spacing: 0.7em, justify: false)
#set list(marker: [•], indent: 0pt, body-indent: 0.6em, spacing: 0.55em)

#show title: set text(size: 22pt, weight: 600)
#show title: set block(below: 0.45em)
#show heading.where(level: 1): set text(size: 12pt, weight: 600)
#show heading.where(level: 1): it => block(above: 1.3em, below: 0.7em, width: 100%, sticky: true, {
  it.body
  v(0.35em, weak: true)
  line(length: 100%, stroke: 0.5pt + quiet)
})
#show heading.where(level: 2): set text(size: 10.5pt, weight: 600)
#show heading.where(level: 2): set block(above: 1em, below: 0.5em)

// A text in another language than the document keeps its language, for screen readers.
#let words(line) = if line.language == data.language { line.text } else {
  text(lang: line.language, line.text)
}

#let points(lines) = if lines.len() > 0 { list(..lines.map(words)) }

#let entry(block-data) = {
  heading(level: 2, {
    words((language: block-data.language, text: block-data.title))
    if block-data.dates != "" {
      h(1fr)
      sym.wj
      text(weight: 400, fill: quiet, box(block-data.dates))
    }
  })
  if block-data.under != "" {
    block(sticky: block-data.points.len() > 0, below: 0.6em, text(fill: quiet, block-data.under))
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
  heading(level: 1, section.heading)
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
