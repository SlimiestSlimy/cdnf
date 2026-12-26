```text
The rules of CDNF, written in CDNF: This file parses as valid cdnf.


::cdnf::

The Colon Dash and Newline Format is a parseable plain text format for writing by hand and for files
that programs read and write. Its few marks are the ones people write by hand anyway, colons, dashes
and new lines.

It lets you type text as freely as it can: whatever isn't clearly one of its marks is plain text.

It is not a drop in replacement for any other format, and prose is not guaranteed to parse, or to parse
the way it was meant.

Everything after the comment mark is ignored, up to the line's end. A # is plain text.

the comment mark : "<:->"


:::elements:::

There are 3 types of elements, and no data types other than text:
- a text body
- a pair : what comes before a colon, and the element after it
- a list : items, each started by a dash at the beginning of a line

A blank line is the explicit end of an element. Without one, an element also ends where another one
clearly starts.

Only colons and dashes reach over blank lines:
- a pair with nothing after its colon waits for its right, so an empty right is typed as ""
- a list goes on with its next item, or ends at its two dashes
- a pair's colon starting a line pairs the element above it

Elements can nest 1000 levels deep at the most, anything deeper is a parse error.


::::text bodies::::

A text body runs on until a blank line, a list item, a line that is a pair, a line starting with
a pair's colon, or a section header.

this text body
is two lines <:-> parses to "this text body\nis two lines"

These are all plain text:
- a time : 12:54
- a link : https://example.com
- a path : C:\Windows\System32\
- a color : #ff8800
- a negative number : -5
- a heading : # Title


::::quoted text bodies::::

Where an element starts, a quote opens a quoted text body if only a pair's colon, a comment or the line's end
comes after the very next quote. Everything between the two is kept as written, and text on the line below
is a new element.

a quoted text body : "colons : and - dashes <:-> stay
as they are,

blank lines too, and a backslash escapes \"quotes\".
Any other backslash is just a backslash, like C:\Windows\.
To keep one right before a quote, write two, like \\" this."

A text that needs quotes can't end in a backslash, a writer refuses it.

Any other quote is plain text, and what follows it is read by the usual rules.

he said "hi" : its right <:-> parses to ("he said \"hi\"", "its right")

"Listen: we go now," he said. <:-> parses to ("\"Listen", "we go now,\" he said.")

Watch out for a closing quote left out, the text runs on to the next quote if that one could close it.

note: "fine
screen: 27" <:-> parses to ("note", "fine\nscreen: 27")

Only a text that would otherwise read as something else needs quotes, one that:
- is empty
- holds a comment mark or a colon that would make a pair
- starts with a quote that would open a quoted text
- has a line starting like a list item or a section header, or of two dashes alone
- has an empty line inside, or a line with spaces at its start or end


::::pairs::::

A colon makes a pair when spaces or a newline follow it, and it is one of these three:
- the first such colon on its line
- the last thing on its line, where the pair's right comes below
- right after a quoted text body

Every other colon is plain text, like the ones in 12:54, name:value or :) at a line's start.

title: Star Wars: A New Hope <:-> parses to ("title", "Star Wars: A New Hope")

server: ports:
- 80
- 443 <:-> parses to ("server", ("ports", ["80", "443"]))

Watch out for a right that starts with a quoted text and a colon, it is a pair too.

error: "foo.txt": no such file <:-> parses to ("error", ("foo.txt", "no such file"))

The right is the next element, whatever it is and however far below. It is only empty by itself at the
end of a document, before a section header, or before a line starting with a pair's colon.

shopping:

- milk
- bread <:-> parses to ("shopping", ["milk", "bread"])

phone: ""
mail: none <:-> parses to two pairs, ("phone", "") and ("mail", "none")

A pair has one right, so several pairs under one are a list.

server:
- host: here
- port: 80 <:-> parses to ("server", [("host", "here"), ("port", "80")])

A line that is a pair always starts a new element, whatever is above it.

my ship is old
name: Rusty <:-> parses to the text "my ship is old" and the pair ("name", "Rusty")


:::::a colon starting a line:::::

: this right has nothing above it to pair, so its left is an empty text

It pairs the element above it, whatever that is. That's also how a left takes several lines without quotes.

a left over
two lines
: its right <:-> parses to ("a left over\ntwo lines", "its right")

left : right
: another right <:-> parses to (("left", "right"), "another right")

- red
- green
: both: colors <:-> parses to (["red", "green"], "both: colors")


::::lists::::

A list item is a line of any spaces, a dash, at least one space, and a text body or a pair.
With no element on that line the item is an empty text, a dash never takes what is below it.

- one
-
- three <:-> parses to ["one", "", "three"]

Any other dash is plain text, like the ones in -5, --flag, ---, -- Oscar Wilde or after a colon.

left: - right <:-> parses to ("left", "- right")

Blank lines between items are fine. A list ends at the first element that is not an item, but a line of
plain text right below an item's unquoted text is still that text.

likes:
- trains

- maps
  of any size
age: 12 <:-> parses to two pairs, ("likes", ["trains", "maps\nof any size"]) and ("age", "12")

Indentation means nothing, so lists nest only through a pair's colon, which takes all the items after it.
Two dashes alone on a line end the innermost list and hold nothing, what follows then belongs to
whatever holds that list.

- Bob:
    - age: 12
    - job: cook
    --
- Ann:
    - age: 9 <:-> parses to [("Bob", [("age", "12"), ("job", "cook")]), ("Ann", [("age", "9")])]

Without the two dashes, Ann would be an item of Bob's list. And a pair with no dash is only part
of the item above it if that one still waits for its right.

- name: Ann
  age: 3 <:-> parses to the list [("name", "Ann")] and the pair ("age", "3")

Right below a colon still waiting for its right, two dashes are an empty list, and end no other.

- friends:
--
- foes: none <:-> parses to [("friends", []), ("foes", "none")]

With no list to end and no colon waiting, they are plain text.

A colon starting a line follows the two dashes too.

a key :
- inner one
- inner two
: the list's right <:-> parses to ("a key", (["inner one", "inner two"], "the list's right"))

a key :
- inner one
- inner two
--
: the pair's right <:-> parses to (("a key", ["inner one", "inner two"]), "the pair's right")

With no list around it, an item after the two dashes starts a new list. With nothing holding it, a colon
pairs the list itself.

everything at once :
- one
- two : paired
- three
  on two lines
-       spaced out       :       xd
- two deep :
    - one deep :
        - c1
        - c2
        --
    --
- back after two lists ended at once


:::sections:::

A section header is a line of two or more colons, a text body of one line, and the same number of colons
again. The text can be quoted but not empty, no spaces come before the header, and only a comment comes after it.

A line starting with two or more colons is just text when no two or more colons end a word after them,
like ::1 localhost or ::std::vec. When they do and it is not a section header, it is a parse error.


::::"a quoted header: with a colon"::::  <:-> and a comment after it

The first section is always level 1, of two colons, and each level deeper has one colon more.
Skipping a level is a parse error.

A section holds everything up to the next header of its own level or one above it.
The elements before any section are the document's own.


:::spacing and comments:::

        Spaces at a line's start and end mean nothing, so a text body may be
        indented however it reads best.

Tabs and any other blank characters are spaces, and any run of empty lines is one blank line.
Around a colon or after a dash, many spaces are the same as one	:	so tabs work too

A carriage return before a newline is part of it, also in quotes, and a byte order mark at a file's start
is nothing.

A comment can start anywhere outside quotes. It is treated as non existent, and so is a line holding only
a comment.

items:<:-> this colon is still the last thing on its line
- an item

this text body
<:-> does not stop here
goes on <:-> parses to "this text body\ngoes on"


::a last section, its elements a list::
- the last item
```
