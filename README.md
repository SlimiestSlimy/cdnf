```text
The rules of CDNF, written in CDNF: This file parses as valid cdnf.


::cdnf::

The Colon Dash and Newline Format is a parseable plain text format for writing by hand and for files
that programs read and write. Its few marks are close to the ones people write by hand anyway, colons,
dashes and new lines. It is made for notes and other prose written in it, for manifests and for config files.

It lets you type text as freely as it can: whatever isn't clearly one of its marks is plain text.

It is not a drop in replacement for any other format, and prose is not guaranteed to parse, or to parse
the way it was meant.

This file is the specification, and a parser that reads it correctly is a valid one. So every rule is not
only explained but also used here, and a comment after an example says what it parses to: texts in quotes,
\n a new line in them, pairs in ( ) and lists in [ ]. The few rules a file can't show about itself, such as parse
errors, are only explained, and need tests of their own.

Everything after the comment mark is ignored, up to the line's end. A # is plain text.

the comment mark : "<:->" <:-> parses to ("the comment mark", "<:->")


:::elements:::

There are 3 types of elements, and no data types other than text:
- a text body
- a pair : what comes before a colon standing alone or ending a line, and the element after it
- a list : items, each started by a dash at the beginning of a line

A blank line is the explicit end of an element. Without one, an element also ends where another one
clearly starts.

Only colons and dashes reach over blank lines:
- a pair with nothing after its colon waits for its right, so an empty right is typed as ""
- a list goes on with its next item, or ends at its two dashes
- a pair's colon starting a line pairs the element above it

Elements can nest 1000 levels deep at the most, anything deeper is a parse error. An element not in any
other is on the first level, both sides of a pair and the items of a list are one level below it.


::::text bodies::::

A text body runs on until a blank line, a list item, a line that is a pair, a line starting with
a pair's colon, or a section header. After a colon, on its line, it ends with that line.

this text body
is two lines <:-> parses to "this text body\nis two lines"

These are all plain text:
- a time : 12:54
- a link : https://example.com
- a path : C:\Windows\System32\
- a color : #ff8800
- a negative number : -5
- a heading : # Title

Prose keeps its lines, but not their indentation, so code that needs it goes in quotes.


::::quoted text bodies::::

Where an element starts, a quote opens a quoted text body if only a pair's colon, a comment or the line's end
comes after the very next quote. Everything between the two is kept as written, and text on the line below
is a new element.

a quoted text body : "colons : and - dashes <:-> stay
as they are,

blank lines too. A backslash right before a \"quote\" makes that quote text.
Any other backslash is just a backslash, like in C:\Windows or \\server."

To keep a backslash right before a quote, write two. That's how a quoted text ends in one.

"C:\my : games\\" <:-> parses to "C:\\my : games\\"

"a \\\" b" <:-> parses to "a \\\" b"

"one"
"two" <:-> parses to "one" and "two"

a line above
"its : left" : its right <:-> parses to "a line above" and ("its : left", "its right")

- an item
--
"a text" <:-> parses to ["an item"] and "a text"

Any other quote is plain text, and what follows it is read by the usual rules.

"my : key": value <:-> parses to ("\"my", "key\": value")

he wrote
"hello" <:-> parses to "he wrote\n\"hello\""

no element starts below
"so this
is text" : it is <:-> parses to "no element starts below\n\"so this" and ("is text\"", "it is")

he said "hi" : its right <:-> parses to ("he said \"hi\"", "its right")

"Listen: we go now," he said. <:-> parses to "\"Listen: we go now,\" he said."

Watch out for a closing quote left out, the text runs on to the next quote if that one could close it.

note : "fine
screen : 27" <:-> parses to ("note", "fine\nscreen : 27")

Only a text that would otherwise read as something else needs quotes, one that:
- is empty
- holds a comment mark, or a colon that stands alone or ends a line
- starts with a quote that would open a quoted text
- has a line starting like a list item or a section header, or of two dashes alone
- has an empty line inside, or a line with spaces at its start or end


::::pairs::::

A colon makes a pair when it stands alone, with a space or a line's start before it and a space after it,
or when it is the last thing on its line, whatever is before it.
Every other colon is plain text, like the ones in 12:54, name:value, :) or after a word: like here.
Several in a row are plain text too.

likes:
- trains <:-> parses to ("likes", ["trains"])

"my : likes":
- trains <:-> parses to ("my : likes", ["trains"])

std::
is a prefix <:-> parses to "std::\nis a prefix"

Watch out for a sentence whose last line ends in a colon, that line alone is the left.

these are the
colors:
- red <:-> parses to "these are the" and ("colors", ["red"])

name: Bob
age : 12 <:-> parses to "name: Bob" and ("age", "12")

title : Star Wars: A New Hope <:-> parses to ("title", "Star Wars: A New Hope")

A text after the colon, on its line, ends with that line. One of several lines starts below the colon.

port : 80
host: here <:-> parses to ("port", "80") and "host: here"

story :
it runs over
two lines <:-> parses to ("story", "it runs over\ntwo lines")

error : "foo.txt": no such file <:-> parses to ("error", "\"foo.txt\": no such file")

Some prose has colons standing alone too, like a ratio of 3 to 1 written with one, or anything in French.
It needs quotes, or it is a pair.

A line can have several, each pairs the element before it with everything after it.

server : ports :
- 80
- 443 <:-> parses to ("server", ("ports", ["80", "443"]))

With nothing between two of them, the right of the first is empty, and the second pairs that pair.

a : : b <:-> parses to (("a", ""), "b")

The right is the next element, whatever it is and however far below. It is only empty by itself at the
end of a document, before a section header, or before another pair's colon.

a key :
: another right <:-> parses to (("a key", ""), "another right")

shopping :

- milk
- bread <:-> parses to ("shopping", ["milk", "bread"])

phone : ""
mail : none <:-> parses to ("phone", "") and ("mail", "none")

A pair has one right, so several pairs under one are a list.

server :
- host : here
- port : 80 <:-> parses to ("server", [("host", "here"), ("port", "80")])

A line that is a pair always starts a new element, whatever is above it.

my ship is old
name : Rusty <:-> parses to "my ship is old" and ("name", "Rusty")


:::::a colon starting a line:::::

: this right has nothing above it to pair, so its left is an empty text

It pairs the element above it, whatever that is. That's also how a left takes several lines without quotes.

a left over
two lines
: its right <:-> parses to ("a left over\ntwo lines", "its right")

left : right
: another right <:-> parses to (("left", "right"), "another right")

On one line it would be the other way around.

left : right : another right <:-> parses to ("left", ("right", "another right"))

- red
- green
: both: colors <:-> parses to (["red", "green"], "both: colors")

a left

: its right
: a third <:-> parses to (("a left", "its right"), "a third")

This right is empty, a section header comes next :
<:-> parses to ("This right is empty, a section header comes next", "")


::::lists::::

A list item is a line of any spaces, a dash, at least one space, and a text body or a pair.
With no element on that line the item is an empty text, a dash never takes what is below it.

- one
-
- three
- : an empty left
-<:-> empty as well
not an item <:-> parses to ["one", "", "three", ("", "an empty left"), ""] and "not an item"

Any other dash is plain text, like the ones in -5, --flag, ---, -- Oscar Wilde or after a colon.

-5 to 10
--flag
---
-- Oscar Wilde <:-> parses to "-5 to 10\n--flag\n---\n-- Oscar Wilde"

left : - right <:-> parses to ("left", "- right")

Blank lines between items are fine. A list ends at the first element that is not an item, but a line of
plain text right below an item's unquoted text is still that text.

likes :
- trains

- maps
  of any size
age : 12 <:-> parses to ("likes", ["trains", "maps\nof any size"]) and ("age", "12")

Indentation means nothing, so lists nest only through a pair's colon, which takes all the items after it.
Two dashes alone on a line end the innermost list and hold nothing, what follows then belongs to
whatever holds that list.

- Bob :
    - age : 12
    - job : cook
    -- <:-> Bob's list ends
- Ann :
    - age : 9 <:-> parses to [("Bob", [("age", "12"), ("job", "cook")]), ("Ann", [("age", "9")])]

Without the two dashes, Ann would be an item of Bob's list. And a pair with no dash is only part
of the item above it if that one still waits for its right.

- name : Ann
  age : 3 <:-> parses to [("name", "Ann")] and ("age", "3")

Right below a colon still waiting for its right, two dashes are an empty list, and end no other.

- friends :
--
- foes : none <:-> parses to [("friends", []), ("foes", "none")]

nobody :
--
and more text <:-> parses to ("nobody", []) and "and more text"

Right above a line starting with a colon, they are an empty list as well, if there is no list to end.

--
:
- a
- b <:-> parses to ([], ["a", "b"])

Otherwise they are plain text.

--
Bob <:-> parses to "--\nBob"

A list whose last item holds a list needs its own two dashes, or the colon pairs only that item.

- one
- two :
    - inner
    --
--
: its right <:-> parses to (["one", ("two", ["inner"])], "its right")

A colon starting a line follows the two dashes too, and then pairs the pair that holds the list.

a key :
- inner one
- inner two
: the list's right <:-> parses to ("a key", (["inner one", "inner two"], "the list's right"))

a key :
- inner one
- inner two
--
: the pair's right <:-> parses to (("a key", ["inner one", "inner two"]), "the pair's right")

- a key :
    - inner
    --
  : the pair's right
- next <:-> parses to [(("a key", ["inner"]), "the pair's right"), "next"]

It pairs a pair with an empty list the same way.

- a key :
  --
  : the pair's right
- next <:-> parses to [(("a key", []), "the pair's right"), "next"]

With no list around it, an item after the two dashes starts a new list. With nothing holding it, a colon
pairs the list itself.

- one
--
- two
--
: its right <:-> parses to ["one"] and (["two"], "its right")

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
<:-> parses to ("everything at once", ["one", ("two", "paired"), "three\non two lines", ("spaced out", "xd"), ("two deep", [("one deep", ["c1", "c2"])]), "back after two lists ended at once"])


:::sections:::

A section header is a line of two or more colons, a text body of one line, and the same number of colons
again. The text can be quoted but not empty, and only a comment comes after the header.
One colon in it is plain text, spaces around it or not.

A line starting with two or more colons is just text when no two or more colons end a word after them.
When they do and it is not a section header, it is a parse error.

::1 localhost <:-> still text, colons:: in a comment don't count
::std::vec <:-> parses to "::1 localhost\n::std::vec"


    ::::"a quoted header :: with colons"::::  <:-> spaces before it, and a comment after it
"right below : a quoted text" <:-> parses to "right below : a quoted text"

The first section is always level 1, of two colons, and each level deeper has one colon more.
Skipping a level is a parse error.

A section holds everything up to the next header of its own level or one above it.
The elements before any section are the document's own.


:::spacing and comments:::

        Spaces at a line's start and end mean nothing, so a text body may be
        indented however it reads best.

Tabs and any other blank characters are spaces, and any run of empty lines is one blank line.
Around a colon or after a dash, many spaces are the same as one.

tabs	:	work too <:-> parses to ("tabs", "work too")

no-break spaces : too <:-> parses to ("no-break spaces", "too")

A carriage return before a newline is part of it, also in quotes, and a byte order mark at a file's start
is nothing.

A comment can start anywhere outside quotes. It is treated as non existent, and so is a line holding only
a comment.

no space is needed before it<:-> parses to "no space is needed before it"

items :<:-> this colon is still the last thing on its line
- an item <:-> parses to ("items", ["an item"])

items: <:-> and so is this one
- an item <:-> parses to ("items", ["an item"])

this text body
<:-> does not stop here
goes on <:-> parses to "this text body\ngoes on"


::the end : a last section, its elements a list::
- the last item

This right is empty, the document ends here : <:-> parses to ("This right is empty, the document ends here", "")
```
