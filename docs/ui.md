# Interface

**Decided:** everything here, unless a part has another label. When something is missing, choose what fits these ideas and add it to this file.

## Idea

The app is one window that works like a good desktop program. The bar on top has tabs, and the open tab shows its content in one panel below. There is no title bar of the system and no sidebar. The bar, the colors, the font, the sizes and the settings are those of Ganbaru, the other app of the same maintainer, so a person who knows one knows the other.

The content comes first. On the page is what belongs to the person: their facts, their CV, the text of the job. Beside it is what the app thinks: which requirement a line answers, what is missing, what it proposes. The app never writes on the page. It writes a note, and the person moves it to the page.

One color, the pencil, is only for the notes of the app and for the words that they point to. Everything else is gray. So a person always knows, without reading, what is theirs and what is a suggestion.

People who look for work are often tired and worried. The app is calm and exact. It does not cheer, does not hurry, and never counts what they did not do.

## What a screen never has

- A dashboard of cards with one big number, an icon and a percentage in each.
- A board with columns of cards as the main view. A table shows more and works with the keyboard.
- A card around every section, or cards inside cards. Use space.
- A match score, a ring, a gauge, a bar for the strength of a CV, or stars and levels for skills.
- Gradients, glows, glass and colored shadows.
- An icon beside every heading. Tabs and the parts of the settings have one, because they are places that the eye looks for. Other icons are for actions without room for a word.
- Badges and pills for plain text, or capital letters with wide spacing as labels.
- Underlined words as buttons. Only a link that opens the browser looks like a link.
- Centered hero text, welcome messages, slogans, and empty states with an illustration.
- Sparkle icons for AI, or a special color for it.
- Text that repeats what is visible, motivation, streaks and congratulations.
- A short message that floats over the page for something that the screen already shows.
- Animation when a page or a list appears.
- A wizard with many steps.

## Color

There is a light and a dark theme, and the app can follow the system. The values are in `apps/client/src/lib/styles/tokens.css`. Components use the names and never a value of their own.

| Token                   | Use                                                                              |
| ----------------------- | -------------------------------------------------------------------------------- |
| `frame`, `frame-hover`  | The bar with the tabs and the edge around the panel, and a tab under the pointer |
| `surface`, `edge`       | The panel with the content, and the hairline around it                           |
| `card`                  | The open tab, and dialogs                                                        |
| `panel`                 | The side of the settings, and the parts of a dialog that hold rows               |
| `raised`                | Menus and everything else that floats                                            |
| `hover`                 | What has the pointer or the keyboard, and a button that is on                    |
| `scrim`                 | Over the page, behind a dialog                                                   |
| `rule`, `rule-strong`   | Thin lines, and the outline of the focus and of a checkbox                       |
| `text`, `text-2`        | Main text, and labels, notes and dates                                           |
| `primary`, `on-primary` | The one action that goes on, and a switch that is on                             |
| `danger`, `on-danger`   | The button that takes something away for good, and nothing else                  |
| `pencil`, `pencil-soft` | Notes of the app, and the words that they point to                               |
| `tip`, `on-tip`         | A tooltip, with the colors of the other theme                                    |
| `thumb`, `selection`    | The scrollbar, and selected text                                                 |

Each text color has a contrast of at least 4.5 on every background that it stands on, and `rule-strong` has at least 3. `pencil-soft` has a low contrast with the page, so marked words also have an underline of 2 px in `pencil`.

There is no green for good and no red for bad. A state has a shape and a word: a filled dot for shown, a half dot for unclear, an empty dot for missing. The person makes the final judgment.

## Type

The app uses one family, Inter, which comes with it. The text of the app begins at 15 px for one `rem`.

| Role                               | Size and line in px | Weight |
| ---------------------------------- | ------------------- | ------ |
| Name of a job or a person          | 20 / 26             | 600    |
| Title of a page or a part          | 14 / 21             | 600    |
| Body, table, field                 | 14 / 21             | 400    |
| Button, tab, menu, name of a group | 13 / 19             | 500    |
| Note, date                         | 12.5 / 18           | 400    |

Prose is at most 68 characters wide. Sizes are in `rem`, so that the text size of the system works. The designs of a CV have their own fonts.

## Space and shape

- Distances are steps of a quarter of a `rem`, which is almost 4 px.
- The bar of the window is 34 px high, the tools of a page 40 px, a row of a table 36 px and a control 28 px. For a finger, a control is 44 px.
- The panel has 6 px of the frame around it, and its corners are 8 px. Corners are 4 px on small marks, 6 px on controls and 11 px on floating surfaces.
- The tools of a page have no line and no fill of their own. Lists and tables go to both sides of the panel, and text that is read stands in the middle.
- A floating surface has one thin border and one very soft shadow. The preview of a document has the same shadow, because it is a real sheet. Nothing else has one.
- Colors change in 120 ms. Nothing moves when the system asks for less motion.

## Window

The smallest window is 800 by 560. Layouts still work down to a width of 480 px, because the text of the system can be larger. A change of layout keeps the selection, the position and the text that was typed.

The app draws its own bar, with the tabs at the left, then undo, redo, the theme and the settings, and the three buttons of the window at the right. An empty place of the bar moves the window, and two presses there make it large. The edges change its size.

- The app starts with four tabs: Today, Jobs, Find and Profile. They are not kept between starts.
- A tab has the name of what it shows. When a job opens, its tab has the name of the job. Each tab keeps its place and how far it was scrolled.
- The button after the last tab opens a field that finds a page or a saved job by its words. `Ctrl+L` opens the same field in the open tab, to go to another place there.
- The person can move a tab, close it with its button or the middle button of the mouse, and open the last closed one again. The last tab does not close. The menu of a tab has the same actions.
- When there is little room, all the tabs become narrower, down to their icon, and then the strip scrolls to the tab that is open.
- The name of an action without words is in its tooltip, with its keys.

## Shared pieces

They are in `apps/client/src/lib/ui/`, and `Page` is in `apps/client/src/lib/shell/`. A page uses them and does not draw its own. `pnpm run dev` shows them all at `/#pieces`.

| Piece                                  | What it does                                                                                                                                                                                                         |
| -------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Page`                                 | The tools of a page on top, and its content below, which scrolls                                                                                                                                                     |
| `Button`                               | Main, normal or quiet. A page has at most one main button. A pending button keeps its label and its width.                                                                                                           |
| `TextField`, `TextArea`, `SearchField` | One line, a text that grows with its content or keeps its rows and scrolls, and the words that filter a list. Each has a label that a screen reader can read.                                                        |
| `Ink`                                  | A text of the page that the person writes in place. It stores each letter, and can have a line in pencil under some words.                                                                                           |
| `Select`                               | One choice of a list, with typing to find it. An option can have a shorter text for the closed field.                                                                                                                |
| `Parts`                                | One choice of a few that all show, such as the parts of a page                                                                                                                                                       |
| `Switch`, `Checkbox`, `DayField`       | A setting that is on or off, a row or a fact that is chosen, and a day of a month that the arrows move through                                                                                                       |
| `Menu`                                 | Actions of one thing. With an icon it is the small button of a line, with a shape it is a state that can change, and the pointer can move the line with it. While its action runs, it keeps its label and its width. |
| `Popover`, `MenuList`                  | The surface that floats beside something, and the list of actions in it                                                                                                                                              |
| `IconButton`, `tooltip`                | A button that has only an icon, and its name and keys beside it                                                                                                                                                      |
| `Notice`                               | One row that tells something: a quiet icon, plain words and their actions. It has no box and no color.                                                                                                               |
| `Note`, `Dot`                          | A note of the app beside the page, with its actions, and the shape of a state                                                                                                                                        |
| `Table`                                | Rows that the arrows move through, and that can be selected. A long table draws more rows when they come near.                                                                                                       |
| `Dialog`                               | A question that blocks the page. It is rare.                                                                                                                                                                         |

## First use

The first page has one field, "Drop your CV here, or paste its text", with "Choose a file", "Read the text" and a quiet "Start without a CV". There is no account, no tour and no choice of language: the language follows the system. The page does not come back after the person started, also not after undo.

A file can be dropped on every page of the app, and more than one at a time. While a file is over the window, one short text over the page says that it can be dropped. Then the profile opens. Another CV comes in from the tools of the profile, with the same field.

What a file brings is a draft. The app names each file that it could not read, says why, and keeps the pasted text until it read it.

## Today

The page has what needs the person, in one order, and nothing else. It opens first when there is a job. The number beside its name in the tab says how many things wait.

- "Questions" has each question once for all the applications that ask it, with their names. One answer is enough. Questions that ask for a different country or in another language stay apart.
- A question that was on the page stays there with its answer until the person leaves the page, so the page does not jump and the answer can be corrected.
- "Letters to finish" leads to the letter. The app never asks for the words of a letter here.
- "Files not made" says why the files of an application could not be made, and prepares it again.
- "Ready to send" has the main button of the page, "Review". A review goes through the applications that were ready when it began, and its place stands over the page, such as "2 of 5".
- "Follow up" has each application whose day to follow up came, with the day when it was sent. The first day is some days after the sending. "I followed up today" moves it on, and the menu of the state can end the application or its reminder. The app writes to nobody.
- An empty part is not there. When all are empty, one sentence says so.
- A job that opens here goes back here.

## Jobs

The page has one field on top, "Paste the text or the link of a job here", and below it the table of the saved jobs, the last one first. A text that is pasted in the empty field, or on the page outside a field, is saved at once, and the person stays in the list to paste the next one.

- The text of a job that is saved already opens that job.
- A text that cannot be saved stays in the field, with the reason under it.
- A text with only links, one in each line, leaves the field at once. The links stand under it until their jobs are in the table. The app asks each site once, and the person can go on.
- A link that gives no job stays there with the reason and what to do. The app does not ask a site that forbids programs. "Try again" is there only when the reason can pass.
- One link of a job that is saved already opens that job when the address is enough to know it. In any other case the link says that the job is in the list, and offers to open it.
- A job without a title shows its first words in another style, so nobody takes them for a title.
- "Remove" is in the menu of a row. It does not ask, because undo brings the job back.
- A row shows the state of the application, as a shape and a word. The state is a menu with only what can happen next: "Prepare", "I sent it", "They replied", how it ended, and one step back.
- "Follow up" is the day on which an application comes back to "Today". A wide window also shows the day when the job was saved.
- Each row has a checkbox. While jobs are selected, a bar at the bottom has "Prepare" with the number of those that can be prepared now. The app prepares them one after another, and the state of each row follows.
- "Find in your jobs" keeps the rows that have all the typed words in the title, the company, the place or the state. Accents and capital letters do not matter. A selected job that is hidden is not in the number of the bar, and no button changes it.
- "Save the list (CSV)" saves all jobs for a spreadsheet, also those that the filter hides, with the days, the contacts and the notes. An apostrophe stands before a text that a spreadsheet could take for a formula.
- When the table is too narrow for its columns, the company and then the state stand under the title. The menu of the state is then only on the page of the job.
- In a narrow window the company stands under the title, and the place and the days are hidden.
- When the app cannot make the files of a job, the reason is in its row, and the other jobs go on.
- The list is read each time that it shows, because an answer in one job can change others.
- A job that opens takes the keyboard to its name, and the way back returns it to the row of the job.
- The profile, the answers for forms and the jobs have one history. Undo opens the page where something changed, and stays where it is when several applications changed.

## Find

The page has two parts, "Your companies" and "Remote jobs". One sentence on top says that most local jobs are not here, and leads to the field where the person pastes them.

- The field for a company takes a name or a link to its jobs. The names come from a list on the device, so writing there asks no site.
- While the field is empty, one press shows the companies that had jobs in the country of the person, by name. The day of that list is under it, because the jobs can have changed. A search puts those companies first, and says it beside their name.
- A company that the person follows is read at once, and later on its own. The field is then free for the next one.
- "Not read yet", "No open jobs" and a site that did not answer are different texts. After a failure the jobs of the last list stay, with the day of that list.
- A press on a company shows only its jobs. Its menu can check it now, open its page and stop following it.
- The filter starts with the country of the profile. It has words, a country, a language and "Remote". Jobs that name no country are not hidden in silence: the page says how many there are and can show them.
- The order is by day, the newest first. There is no score, and nothing says that a job fits the person.
- A job without a day of publication says when the app first saw it.
- The remote search asks its site only when the person presses "Search". The text under the field says what it sends and to which site.
- Each remote job says from where a person can do it, such as "Remote, open to Mexico".
- A press on a row opens the page of the job in the browser. "Save" reads the job from its site and puts it in "Jobs". The same button then opens it. A job that cannot be saved says why in its row.
- A job that opens here goes back here. Undo stays here when the job was saved here.
- Each job shows its source with a link, and each part shows the credit that its source asks for.

## Answers for forms

The last section of the profile has the answers that go to more than one form. Each one is there once, and a correction reaches every application that uses it.

- A question shows its answer as a text. A press opens the field in its place, and the text comes back when the answer is complete. An answer that is not stored or not complete stays in its field.
- A salary needs its amount, currency, period and whether it is before or after taxes. The app never chooses the last one.
- An answer about a permission belongs to one country, and the country stands beside the question.
- Questions that most forms ask are there before a form asks them.

## One job

The job stands at the left. At the right stands the CV, the letter or the answers for the form, with a switch over them. Below 1200 px all of them share one place, with the switch on top, and each one keeps where it was.

- The state of the application stands above the job. It is the same menu as in the list.
- The text of the job is as it was pasted. The words of a requirement have a thin underline, and a press on them selects the requirement.
- Beside the text stands one note for each requirement, at the height of its words. When the page is narrow, the note stands under its line.
- A note says "On the CV", "Only in your profile", "Unclear" or "Missing". The app never says "Missing" by itself. It says "Unclear" until the person decides, and proposes what is close.
- "On the CV" needs the same thing, and not one like it: Docker is only close to Kubernetes. What only the person can say, such as a schedule, a permit or how well they know something, is also only close.
- A selected note shows its facts and lets the person correct them, add a new fact, or say that the requirement does not matter. Everything has a way back.
- "Check first" lists on top what can exclude a person: schedule, place, permit, license, studies, years, age and gender.
- "Signs of a scam" stands above it when the text asks for money, for private data or to move money of others, or promises easy money. Each line leads to the words. The page never says that a job has no signs, because the app does not find all of them.
- A limit on who can apply, such as age or gender, has its own note with the reason, or with the law where the app knows it. [Warnings](warnings.md) has the rules and the sources. A warning never blocks anything, and does not depend on the CV or on what the person says about a requirement.
- "This company" says when the same job is saved twice, when the person applied to the company before, and when several applications to it are open now. Each name opens its job. Nothing is blocked, and a job without a company says nothing.
- The title, the company and the other fields are written in place. An empty one offers the first lines of the text, and the parts of a line that signs separate.
- Selected words of the text can become a requirement. A press on a requirement that the app marked by mistake can say that it does not matter.
- The CV is the page that the other person gets, white in both themes. A press on a line selects it, marks the requirements that it has to do with, and shows its note under the page. A press on a requirement marks its lines. Each side brings the first mark into view.
- The note of a line says why it is there. The person can always keep it, leave it out, move it inside its job or section, or let the app choose again.
- "Not on this CV" lists the rest of the profile, so nothing seems lost, and puts something on the page.
- The language, the length and the letters stand over the page. The language follows the job until the person chooses one. The letters are the same for all documents.
- When what the person keeps needs more pages than they allow, a line says so. The app never takes it away.
- When a CV cannot be made, the last one stays, and a line on top says so.
- "Save the CV" or "Save the letter" stands at the bottom and offers PDF and Word. The dialog of the system asks for the place, and proposes the name of the person. After that, the bar says the name of the file until the CV changes. To close the dialog says nothing.
- The app reads each file that it makes with the same reader that brings in files, and compares it with the CV. When they differ, the file is still saved, and the bar shows both texts at the first difference.
- "What a program reads in this file" shows the text that comes out of the file in the place of the page. The page keeps where it was.
- A PDF refuses a sign that its letters do not have, so that nobody gets an empty box. A line over the page names each sign and leads to its text. A file for Word can have any sign.

### The letter

A letter is optional. A line on top says whether the form asks for one, or that the app does not know yet.

- The letter is written on its own page. Each part is a field: the greeting, the purpose, the opening, the facts, why this company, the closing and the farewell.
- The app proposes the usual words, the paragraphs that the person keeps and at most three facts that clearly answer a requirement. It proposes no fact when it is not sure. "More of your experience" lists the others, and those that are closest to the job are first.
- "Why this company" starts empty, and a note says that only the person can write it. The letter is not ready before that.
- The menu of a part keeps a paragraph for other letters, puts the standard text back or takes the part out. "Start the letter over" leaves the letter as the app proposes it, and undo brings the words of the person back.
- A part in another language stays visible with a note, and the letter is not ready until it is written in the language of the letter or taken out.
- The bar at the bottom saves the file or copies the text. When the letter is not ready, it says the one thing that comes next.

### The answers

The answers serve every site and every browser, because the person takes each one to the form by hand. They are also the place to look at what the app would fill in.

- The first line is the address where the person applies: a page or an email. The app offers the addresses in the text of the job and never chooses one. It opens the address only after a press.
- Below it are the names of the files that are ready. "Show in the folder" opens their folder, and from there the person drags them into the browser. Before that, the app makes a file again when it is old.
- Before the app knows the form, it shows the questions that most forms ask, and says so. After that, the questions stand under the headings of the form, in its order.
- A press on the button beside a sure answer copies it in the form that the field takes. The icon and the bar say that it is copied, until the answer changes.
- What the app only proposes is in the color `pencil` and has no button to copy it. "Use" makes it an answer of the person.
- An answer to a question with other words stands under the question. The person can use its text again only where any text fits.
- A question that only the person can answer, and one that the app does not recognize, have no field. A short text says to answer them on the page.
- An answer goes to all applications. The menu can keep it only for this one. It can also take back an answer that is only for this one, or one to other words that the person accepted here.
- The country of the job is a choice only when an answer depends on it and the app does not know it, or when the person chose it.
- The bar at the bottom says how many questions need the person. Its main button is "Prepare" for a saved job, and after that it opens the form or the email. "I sent it" stands beside it, and is the main button when nothing waits and the job has no address. In a review, the main button after that is "Next application".

### The notes

The notes belong to one application, and the app puts nothing from them in a document or a form.

- An application that waits for an answer has the day to follow up on top. The person can choose another day, or none.
- The notes are one text with as many lines as the person wants.
- Below them are the contacts, up to 20. Each one has a name, a role, an email and a phone, and all of them can be empty.
- Enter goes to the next field of a contact, and from the last field to the next contact.
- A contact goes away without a question, because undo brings it back.

### What was sent

"Sent" keeps a copy of the files, the letter and the ready answers. After that, the page of the job shows this copy, and never what the app would make now.

- The CV, the letter and the answers are texts that nobody can change. The text of the CV comes from the file that was sent. The names of the files stand above it. When they are older than the last change, a sentence says so.
- When something did not go through the app, its page says so in one sentence. A copy that the app cannot read is a problem with "Try again", and never an empty page.
- The bar at the bottom has the day of sending, which the person can correct until the application ends. A day that did not come cannot be chosen.
- "Show in the folder" opens a folder with only the files that were sent.
- One step back in the menu of the state opens the application again, with the documents as they were before.
- The notes stay as they are, and the person can always write in them.

## Original beside the draft

After a file comes in, its text stands beside the profile. From a window of 992 px it is at the right, and below that at the bottom. It is the text that the app read, and not a picture of the file, so the person sees exactly what the app worked with.

- The lines that a selected thing comes from are marked. A press on a line goes to what the profile has from it.
- "Not placed" is a list of the texts that have no place yet. The person puts each one in the profile or leaves it out.
- A contact detail, and what a later file says in another way, are notes beside the page with "Use" and "Leave out". "Confirm all" never answers them.
- When nothing proves which name of a job is the position, a note offers to swap the two names, in one place or everywhere.
- The person can hide the original with "Hide" on top of it, and a button in the tools of the page brings it back. It ends only when they press "Done", and undo brings it back.

## Paragraphs for letters

The profile has the openings and closings that the person keeps, after the answers for forms. Each one can have a text in both languages. A correction reaches every letter that uses it and was not sent. A new text waits when the person looks at another page, and the window asks before it closes without it.

## Settings

The settings are a dialog over the page, so the person never loses their place. Its parts stand at the left, and one shows at a time: general, with the theme, the language and the days until a reminder, then the documents, the browser extension, the help from an AI, what the app connects to, the data of the person, the shortcuts, and the version with the source code and the licenses. In a narrow window the parts stand on top as icons, and the open one has its name. A choice is stored at once. `Escape`, the close button or a press outside close the dialog.

- The page size follows the country of the person until they choose one. It counts for each new file, and a file that was sent stays as it is.
- "Connections" lists every address, and what each one is for. The server of an AI is there only while one is connected.
- "Restore a backup" reads the whole file first. Then a question names the person and counts the jobs in it, and says that what the app has now goes away.
- "Delete everything" says what goes away and what stays in other places. When something could not be deleted, the next window says what it is and what to do.
- A backup is not encrypted, and the page says so. The key of an AI is never in it.
- "Licenses and credits" shows one part of the app at a time, with its whole license.
- While the app keeps nothing, the page offers no backup.

## Browser extension

- It is a part of the settings. One line for each browser that the person used says what is left to do there. A browser is connected only after its extension spoke with the app, with the last day, because the app cannot see more.
- The steps use the exact words of the browser. Each address and the folder have their own button to copy, because a page cannot open them.
- A browser that the system keeps apart from other programs says so, and has no steps.
- While the app keeps nothing, the part is not there. The message about the data is on every page.
- The popup of the extension is 340 px wide, with the same tokens and font. It shows one thing and one main action.
- "Save this job" shows what the page says about its job before it saves. The person can correct the name and the company there, and the rest in the app. What the page does not say is not there.
- A job can wait for a closed app, and the popup says so before and after. A job that was already there is not saved twice, and the popup says that too.
- A page can show another job at the address of a saved one. "Save as another job" is then beside the main action, because the popup only knows the address.
- On a site that forbids programs, and on a page that the extension cannot read, the popup says how to bring the text by hand. It reads nothing from the first kind.
- "Fill in this form" is the main action on the page of a job that the app has. On another page the person chooses the application first, and nothing is chosen before. The popup says beside the button what an undo cannot take back.
- A form can be in a frame of another site. The popup then names the site, and the browser asks the person before the extension works there. Only the known sites of forms can be asked for, one at a time, and only when the person fills.
- After a fill, the popup shows up to four groups: filled, to confirm, open and yours. The first one is closed, because it asks for nothing. A group without fields is not there, and an open field says why it is open. A field without a name has its place in the form as a name.
- An undo also takes the questions of that page out of the application. The answers of the person stay in the app.
- A press on a field moves the page to it. "Use" writes one proposal over what the page has, and never without that press. When the answer changed in the app after the popup showed it, nothing is written and the popup says so.
- An answer that the person wrote on the page stays there, unless they press "Keep the answer". Then it helps in other forms. The popup offers it only for a question that comes back in other forms, never for those that only the person answers, and not for a salary or a date, which need more than the field says.
- On the page, a filled field has only a thin line. It goes away when the person changes the field or closes the popup. The popup never says that the page refused an answer that the person changed. A popup that opens again shows the last fill of the page.

## Two languages

A profile has one or two languages. "Languages" in the tools of the page adds the second one, chooses which one the page shows first, and stops writing in one. A text of a language that the person stops using is not lost.

- The two texts of a line stand side by side, and one below the other when the page is narrow. The second language has the color `text-2`.
- An empty place says that there is no text. A skill, a spoken language, a certificate or a license says that it is the same as in the other language, because a document uses that text as it is.
- The page can show only what has no text in a language. A line stays there while the person writes it, and lines cannot move until the page shows everything.
- When two lines say the same in two languages, the person can make them one: in the empty place of a line, or in the menu of a job. The app never joins them alone.
- Side by side, an empty text goes away alone. The line goes with its last text.

## AI help

A switch in the settings turns the help on, and it is off at the start. While it is off, no page mentions it, and every page is complete.

- Each place has one quiet button or menu entry for its task: "Reword with an AI" over the CV and in the note of a line, "Draft with an AI" over the letter and in the menu of an open question, "Find requirements with an AI" over the posting, "Translate with an AI" over a language that lacks texts, and "Read it again with an AI" over a file.
- A window shows the whole text that leaves, with a button that copies it, and a field for the answer. A pasted answer is read at once. When it cannot be read, the field says what to do, and the window stays.
- With an own key, the settings have a section under the switch: the type of service, its address, the key, and then the model from the list of the service. Nothing is asked from the network when the settings open. The key never comes back to the page, and the section says where it is kept. An empty key field keeps the stored key while the service and the address stay the same.
- With a model chosen, the main button of the window is "Send to" and the name of the server. The same text stands above it, and copy and paste stays as the other way. While the model writes, "Stop" takes the place of "Close".
- A problem of the service is one sentence in the window, with a button that opens the settings.
- Each proposal is a note beside the thing that it changes. It shows the words of now with what goes away crossed out, and the proposed words, which the person can change there.
- "Use" puts the words on the page. "Discard" forgets the proposal. Nothing else happens by itself, and one undo takes back what was used. A proposal never replaces words that the person wrote after asking: its note says that they changed.
- Words that no confirmed fact supports have a line in pencil under them, and the note names them. Then "Use" is not there. The person takes the words out, or presses "It is true, add it" to add the fact.
- Words of a consent, or about the private life of the person, never become a fact from here. The note says that only the person can say them, and it has no "It is true, add it".
- The questions that only the person answers never offer help.
- Proposals live in the open window of the app only. Closing the app forgets them.

## Behavior

- What is selected among facts or rows has a line or a check mark. The open tab, and the chosen one of a few parts, have a background and the main text color, and a screen reader hears it.
- A text field has no outline, ring or fill when it has the focus. Everything else has an outline of 2 px, only for the keyboard.
- A line shows its controls beside it when it has the pointer or the focus. For a finger they are always there.
- Saving is automatic. There is no save button for text, and undo works for each change of a session. A text that cannot be saved stays on the page and is tried again with the next change. A window that closes stores the last text first, and asks when it cannot.
- While something loads, show nothing for 200 ms, then the shape of the content with thin bars.
- An error has a quiet icon, one plain sentence and an action. It says what happened and what still works. It has no red box, no code on the first level and no blame.
- A failure never looks like an empty list, and never like loading.
- A draft has a line in `pencil` at its left until the person confirms it.
- Something that was deleted can come back with undo. The app asks first only when undo cannot help: "Delete everything", a restore, and closing the window with something that is not saved.
- Selects, tooltips and confirmations are our own, never the native ones.
- A proposal of an AI is a note like any other.

## Keyboard

| Key                                | Action                                                                             |
| ---------------------------------- | ---------------------------------------------------------------------------------- |
| `Ctrl+,`, `F1`                     | Settings, and its part with the shortcuts                                          |
| `Ctrl+Shift+L`                     | Change between the light and the dark theme                                        |
| `Ctrl+T`, `Ctrl+W`, `Ctrl+Shift+T` | Open a tab, close it, and open the last closed one again                           |
| `Ctrl+L`, `F6`                     | Go to another place in the open tab                                                |
| `Ctrl+Tab`, `Ctrl+Page Down`       | Next tab, and with Shift or Page Up the tab before                                 |
| `Alt+1` to `Alt+8`, `Alt+9`        | The tab at that place, and the last one                                            |
| Left, Right, Delete on a tab       | Go to the tab beside it, or close it                                               |
| `Ctrl+N`                           | Go to the field for a new job                                                      |
| `Ctrl+F`                           | Go to the search of the page                                                       |
| `Ctrl+Shift+W`                     | Close the window                                                                   |
| Arrows, Home, End                  | Move in a table, a menu, between notes or between the lines of a CV                |
| Enter                              | Open                                                                               |
| Space                              | Select a row                                                                       |
| `Ctrl+V` in Jobs                   | Save the copied text as a job, outside a field                                     |
| `Ctrl+Z`, `Ctrl+Shift+Z`           | Undo, and do it again                                                              |
| `Ctrl+Y`                           | Do it again                                                                        |
| `Alt+Up`, `Alt+Down`               | Move a line of the profile, also to the next job, or a line of the CV in its place |
| `Alt+Right`, `Alt+Left`            | Next or previous application of a review                                           |
| Page Up, Page Down in a month      | Go to the month before or after                                                    |
| Enter in a line                    | Write a new line below it, or go to the next field                                 |
| Backspace in an empty line         | Remove it and go to the line before                                                |
| Up, Down at the end of a text      | Go to the field before or after it, in the same language                           |
| Escape                             | Close the top layer, then select nothing                                           |

A new key goes in this table in the same change that adds it.

## Words

- Sentence case, short verbs, and the same word for the same thing. "Job" is the offer, and "application" is what the person sends.
- No words of the system, such as "sync", "parse" or "entity", on the first level.
- A heading has no description below it. When one is needed, it is one sentence.
- Never say that a CV is good, bad, strong or weak, and never predict a result.
- Spanish is written as Spanish, for a reader in Mexico, and not translated word by word: "vacante", "postulación", "carta de presentación", "pretensión salarial", "escolaridad", "licenciatura trunca", "pasante".
- In both languages, avoid words that assume the gender of the person.

## Looking at the result

Nobody can judge a screen from its code. For each change of a screen:

1. Run `pnpm run shots`. It makes screenshots at 1440, 1024 and 640 px, in both themes and languages, with invented people.
2. Look at each one, and compare it with this file. Look for clipped words, wrong alignment, weak hierarchy and unused space.
3. Test the hard cases: a person without experience, 20 years in 12 jobs, a very long title, 400 saved jobs, and text at 200%.
