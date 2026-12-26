//! The format's tests: `cdnf.cdnf` holds all that is allowed, and reads;
//! each file of `smokefail/` holds something that isn't, and is refused. Then
//! what a few texts read as exactly, and what the writer writes.

use cdnf::writer::CdnfWriter;
use cdnf::{CdnfError, Document, Element, Section};

/// A text.
fn text(text: &str) -> Element {
    Element::Text(text.to_string())
}

/// A pair.
fn pair(left: Element, right: Element) -> Element {
    Element::Pair(Box::new(left), Box::new(right))
}

/// A list.
fn list(items: Vec<Element>) -> Element {
    Element::List(items)
}

/// A section.
fn section(name: &str, elements: Vec<Element>, sections: Vec<Section>) -> Section {
    Section { name: name.to_string(), elements, sections }
}

/// The elements `text` reads as.
fn elements(text: &str) -> Vec<Element> {
    cdnf::parse(text).expect("parsed").elements
}

/// `element` the way the rules file says what an example parses to.
fn shown(element: &Element) -> String {
    match element {
        Element::Text(text) => format!("{text:?}"),
        Element::Pair(left, right) => format!("({}, {})", shown(left), shown(right)),
        Element::List(items) => format!("[{}]", items.iter().map(shown).collect::<Vec<_>>().join(", ")),
    }
}

/// The elements of `sections`, in the order they are written in.
fn all_shown(sections: &[Section]) -> Vec<String> {
    sections.iter().flat_map(|section| section.elements.iter().map(shown).chain(all_shown(&section.sections))).collect()
}

/// `cdnf.cdnf`, the specification: each of its examples reads as the comment
/// after it says.
#[test]
fn the_rules_file_reads_as_it_says() {
    let rules = include_str!("../cdnf.cdnf");
    let read = all_shown(&cdnf::parse(rules).expect("the rules read").sections);
    let mut next = 0;
    for (_, says) in rules.lines().filter_map(|line| line.split_once("<:-> parses to ")) {
        let reads_so = |&(from, to): &(usize, usize)| read[from..to].join(" and ") == says;
        let found = (next..read.len()).flat_map(|from| (from + 1..=read.len().min(from + 2)).map(move |to| (from, to))).find(reads_so);
        next = found.unwrap_or_else(|| panic!("nothing reads as {says}, from {:#?}", &read[next..read.len().min(next + 4)])).1;
    }
}

/// `README.md` is the rules file in a code block, nothing else.
#[test]
fn the_readme_is_the_rules_file() {
    assert_eq!(include_str!("../README.md"), format!("```text\n{}```\n", include_str!("../cdnf.cdnf")));
}

/// Every file of `smokepass/` reads: prose, and others' formats, which
/// read as text and pairs.
#[test]
fn every_smokepass_file_reads() {
    let smokepass_folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/smokepass");
    let files: Vec<_> = std::fs::read_dir(smokepass_folder).expect("the smokepass folder").map(|file| file.expect("a file").path()).collect();
    assert!(!files.is_empty(), "no smokepass file");
    for file in files {
        let smoke = std::fs::read_to_string(&file).expect("a smokepass file");
        cdnf::parse(&smoke).unwrap_or_else(|refusal| panic!("{}: {refusal:?}", file.display()));
    }
}

/// Every file of `smokefail/` is refused.
#[test]
fn every_smokefail_file_is_refused() {
    let smokefail_folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/smokefail");
    let files: Vec<_> = std::fs::read_dir(smokefail_folder).expect("the smokefail folder").map(|file| file.expect("a file").path()).collect();
    assert!(!files.is_empty(), "no smokefail file");
    for file in files {
        let smoke = std::fs::read_to_string(&file).expect("a smokefail file");
        assert!(cdnf::parse(&smoke).is_err(), "{} read", file.display());
    }
}

/// A colon or a dash with no space after it is text; a comment is
/// nothing, wherever it is, a colon before it still making a pair; any
/// blank a reader sees as one is a space.
#[test]
fn text_needs_no_quotes() {
    assert_eq!(elements("a time : 12:54\n"), [pair(text("a time"), text("12:54"))]);
    assert_eq!(elements("-5\n--x\n---\n"), [text("-5\n--x\n---")]);
    assert_eq!(elements("a color : #ff8800\n"), [pair(text("a color"), text("#ff8800"))]);
    assert_eq!(elements("sample :<:->comment\nright\n"), [pair(text("sample"), text("right"))]);
    assert_eq!(elements("this<:->that\n"), [text("this")]);
    assert_eq!(elements("\u{feff}a\u{a0}:\u{a0}b\r\n"), [pair(text("a"), text("b"))]);
}

/// A colon starting the line after a list: it ends a list still going on
/// and pairs it, or the pair that holds it after its two dashes.
#[test]
fn a_colon_after_a_list_pairs_it() {
    let inner = || list(vec![text("x"), text("y")]);
    assert_eq!(elements("- x\n- y\n: z\n"), [pair(inner(), text("z"))]);
    assert_eq!(elements("- x\n- y\n:\n\nz\n"), [pair(inner(), text("z"))]);
    assert_eq!(elements("- x\n- y\n\n\n: z\n"), [pair(inner(), text("z"))]);
    assert_eq!(elements("a :\n- x\n- y\n--\n\n: z\n"), [pair(pair(text("a"), inner()), text("z"))]);
    assert_eq!(elements("- x\n      : z\n"), [pair(list(vec![text("x")]), text("z"))]);
    assert_eq!(elements("a :\n- x\n- y\n: z\n"), [pair(text("a"), pair(inner(), text("z")))]);
    assert_eq!(elements("a :\n- x\n- y\n--\n: z\n"), [pair(pair(text("a"), inner()), text("z"))]);
    assert_eq!(elements("- a :\n    - b :\n        - c\n        --\n    --\n: z\n- d\n"), [list(vec![pair(pair(text("a"), list(vec![pair(text("b"), list(vec![text("c")]))])), text("z")), text("d")])]);
    assert_eq!(elements("- a : b\n: z\n"), [pair(list(vec![pair(text("a"), text("b"))]), text("z"))]);
    assert_eq!(elements("- x\n- y\n<:-> a comment is no line\n: z\n"), [pair(inner(), text("z"))]);
    assert_eq!(elements("- x\n- y\n:<:-> a comment\nz\n"), [pair(inner(), text("z"))]);
    assert_eq!(elements("- x\n  on two lines\n- y\n: z\n"), [pair(list(vec![text("x\non two lines"), text("y")]), text("z"))]);
    assert_eq!(elements("- \"x\"\n- \"y\"\n: \"z\"\n"), [pair(inner(), text("z"))]);
    assert_eq!(elements("a : b :\n- x\n--\n: z\n"), [pair(text("a"), pair(pair(text("b"), list(vec![text("x")])), text("z")))]);
    assert_eq!(elements("- x\n: - y\n"), [pair(list(vec![text("x")]), text("- y"))]);
    assert_eq!(elements("- x\n:\n- y\n- z\n--\n\nafter\n"), [pair(list(vec![text("x")]), list(vec![text("y"), text("z")])), text("after")]);
    assert_eq!(elements("- x\n: a : b\n"), [pair(list(vec![text("x")]), pair(text("a"), text("b")))]);
}

/// A colon starting a line pairs the element before it, whatever it is.
#[test]
fn a_colon_starting_a_line_pairs_what_came_before() {
    assert_eq!(elements("a term\n: its definition\n"), [pair(text("a term"), text("its definition"))]);
    assert_eq!(elements("a term\n\n:   its definition\n"), [pair(text("a term"), text("its definition"))]);
    assert_eq!(elements("on two\nlines\n: right\n"), [pair(text("on two\nlines"), text("right"))]);
    assert_eq!(elements("a : b\n: c\n"), [pair(pair(text("a"), text("b")), text("c"))]);
    assert_eq!(elements("\"a\"\n: b\n"), [pair(text("a"), text("b"))]);
    assert_eq!(elements("- x\n- y\n--\n: z\n"), [pair(list(vec![text("x"), text("y")]), text("z"))]);
    assert_eq!(elements("a\n: b\n: c\n\nd\n: e\n"), [pair(pair(text("a"), text("b")), text("c")), pair(text("d"), text("e"))]);
}

/// After a pair or a list item, a line that is a pair is one of its own; any
/// other line goes on with the text above.
#[test]
fn lines_of_pairs_are_a_pair_each() {
    let two = || [pair(text("name"), text("Bob")), pair(text("age"), text("12"))];
    assert_eq!(elements("name : Bob\nage : 12\n"), two());
    assert_eq!(elements("name : Bob <:-> a comment\n<:-> another\nage : 12\n\nafter\n"), [two().as_slice(), &[text("after")]].concat());
    assert_eq!(cdnf::parse("::a::\nname : Bob\nage : 12\n").expect("parsed").sections[0].elements, two());
    assert_eq!(elements("a : b : c\nd : e\n"), [pair(text("a"), pair(text("b"), text("c"))), pair(text("d"), text("e"))]);
    assert_eq!(elements("a :\nb : c\n"), [pair(text("a"), pair(text("b"), text("c")))]);
    assert_eq!(elements("a : b\nc\nd : e\n"), [pair(text("a"), text("b")), text("c"), pair(text("d"), text("e"))]);
    assert_eq!(elements("a :\nb\nc : d\n"), [pair(text("a"), text("b")), pair(text("c"), text("d"))]);
    assert_eq!(elements("a\nb : c\nd\n"), [text("a"), pair(text("b"), text("c")), text("d")]);
    assert_eq!(elements("a\nb\nc :\n- d\n"), [text("a\nb"), pair(text("c"), list(vec![text("d")]))]);
    assert_eq!(elements("a\nb\n: c\n"), [pair(text("a\nb"), text("c"))]);
    assert_eq!(elements("\"a\nb\" : c\n"), [pair(text("a\nb"), text("c"))]);
    assert_eq!(elements("a :\n- b\n- c\nd\ne : f\n"), [pair(text("a"), list(vec![text("b"), text("c\nd")])), pair(text("e"), text("f"))]);
    assert_eq!(elements("a : b\n: c\n"), [pair(pair(text("a"), text("b")), text("c"))]);
    assert_eq!(elements("- a : b\n- c : d\n"), [list(vec![pair(text("a"), text("b")), pair(text("c"), text("d"))])]);
}

/// A right on its colon's line ends with that line, one below the colon goes
/// on: so a line meant as a pair, its colon mistyped, is no part of the pair above.
#[test]
fn a_right_on_its_colons_line_is_of_one_line() {
    let port = || pair(text("port"), text("80"));
    assert_eq!(elements("port : 80\nhost: here\n"), [port(), text("host: here")]);
    assert_eq!(elements("port : 80\nhost: here\nand there\n"), [port(), text("host: here\nand there")]);
    assert_eq!(elements("port : 80 <:-> a comment\n<:-> another\nhost: here\n"), [port(), text("host: here")]);
    assert_eq!(elements("port :\n80\nhost: here\n"), [pair(text("port"), text("80\nhost: here"))]);
    assert_eq!(elements("port :<:-> a comment\n80\nhost: here\n"), [pair(text("port"), text("80\nhost: here"))]);
    assert_eq!(elements("a : port : 80\nhost: here\n"), [pair(text("a"), port()), text("host: here")]);
    assert_eq!(elements("port\n: 80\nhost: here\n"), [port(), text("host: here")]);
    assert_eq!(elements("port\n:\n80\nhost: here\n"), [pair(text("port"), text("80\nhost: here"))]);
    assert_eq!(elements("- port : 80\n- host: here\n"), [list(vec![port(), text("host: here")])]);
    assert_eq!(elements("- port : 80\nhost: here\n"), [list(vec![port()]), text("host: here")]);
    assert_eq!(elements("port : 80\n: here\n"), [pair(port(), text("here"))]);
    assert_eq!(CdnfWriter::new().pair().text("a").expect("written").text("b\nc").expect("written").finish(), "a :\n    b\n    c\n");
}

/// Texts of several lines on either side of a pair, written, read back.
#[test]
fn pairs_of_several_lines_are_written_back() -> Result<(), CdnfError> {
    let lines = "b\nc";
    let written = CdnfWriter::new()
        .pair().text("a")?.pair().text(lines)?.text("d")?
        .pair().text(lines)?.pair().text("a")?.text(lines)?
        .pair().text("a")?.pair().text("d")?.pair().text(lines)?.text(lines)?
        .finish();
    let expected = [
        pair(text("a"), pair(text(lines), text("d"))),
        pair(text(lines), pair(text("a"), text(lines))),
        pair(text("a"), pair(text("d"), pair(text(lines), text(lines)))),
    ];
    assert_eq!(elements(&written), expected, "{written}");
    Ok(())
}

/// Each colon between spaces pairs what comes before it with all after it.
#[test]
fn every_colon_alone_on_a_line_pairs() {
    let ports = || list(vec![text("80"), text("443")]);
    assert_eq!(elements("title : Star Wars: A New Hope\n"), [pair(text("title"), text("Star Wars: A New Hope"))]);
    assert_eq!(elements("- a : b : c\n"), [list(vec![pair(text("a"), pair(text("b"), text("c")))])]);
    for end in ["", "  ", " <:-> a comment", "\r"] {
        assert_eq!(elements(&format!("server : ports :{end}\n- 80\n- 443\n")), [pair(text("server"), pair(text("ports"), ports()))]);
    }
    assert_eq!(elements("a : b : c :\nd\n"), [pair(text("a"), pair(text("b"), pair(text("c"), text("d"))))]);
    assert_eq!(elements("- x\n: left : right\n"), [pair(list(vec![text("x")]), pair(text("left"), text("right")))]);
    assert_eq!(elements("\"a : b\" : c : d\n"), [pair(text("a : b"), pair(text("c"), text("d")))]);
    assert_eq!(elements("a : \"b\" : c\n"), [pair(text("a"), pair(text("b"), text("c")))]);
    assert_eq!(elements("a : \"b\" :\nc\n"), [pair(text("a"), pair(text("b"), text("c")))]);
}

/// A colon with something right before it or after it is text, so a sentence
/// goes on in its next line whatever it holds.
#[test]
fn a_colon_not_alone_is_text() {
    for each in ["name: Bob", "name :Bob", ":)", "a: b: c", "\"name\": \"Bob\"", "a::", "a ::", "a::\nb", "4. Then: again", "a\nb: c", "a: b\nc: d", "one: two\n\"three\": four"] {
        assert_eq!(elements(each), [text(each)], "{each}");
        assert_eq!(elements(&format!("- {each}\n- x\n")), [list(vec![text(each), text("x")])], "{each}");
        assert_eq!(elements(&format!("k :\n{each}\n")), [pair(text("k"), text(each))], "{each}");
        assert_eq!(elements(&CdnfWriter::new().text(each).expect("written").finish()), [text(each)], "{each}");
    }
    assert_eq!(elements("- the second planet joins,\n  but routes across: 0\n- next\n"), [list(vec![text("the second planet joins,\nbut routes across: 0"), text("next")])]);
}

/// A colon ending a line pairs, a space before it or none.
#[test]
fn a_colon_ending_a_line_pairs() {
    let likes = || pair(text("likes"), list(vec![text("maps")]));
    for left in ["likes:", "likes :", "\"likes\":", "\"likes\" :", "likes\n:"] {
        for end in ["", "  ", "\r", "<:-> a comment", " <:-> a comment"] {
            assert_eq!(elements(&format!("{left}{end}\n- maps\n")), [likes()], "{left}{end}");
            assert_eq!(elements(&format!("{left}{end}\n\n- maps\n")), [likes()], "{left}{end}");
        }
    }
    assert_eq!(elements("a: b: c:\nd\n"), [pair(text("a: b: c"), text("d"))]);
    assert_eq!(elements("a : b:\nc\n"), [pair(text("a"), pair(text("b"), text("c")))]);
    assert_eq!(elements("a : \"b\":\nc\n"), [pair(text("a"), pair(text("b"), text("c")))]);
    assert_eq!(elements("- likes:\n  - maps\n"), [list(vec![pair(text("likes"), list(vec![text("maps")]))])]);
    assert_eq!(elements("these are the\ncolors:\n- red\n"), [text("these are the"), pair(text("colors"), list(vec![text("red")]))]);
    assert_eq!(elements("name:"), [pair(text("name"), text(""))]);
    for each in ["likes:", "a\nb:", "a:\nb", "a: b:"] {
        assert_eq!(elements(&CdnfWriter::new().text(each).expect("written").finish()), [text(each)], "{each}");
    }
}

/// What the reviewers of the rules found: a pair after a line starting with
/// a colon, quoted lefts on neighboring lines, a comment right after a dash.
#[test]
fn what_the_reviews_found() {
    let age = || pair(text("age"), text("12"));
    assert_eq!(elements("a term\n: its definition\nage : 12\n"), [pair(text("a term"), text("its definition")), age()]);
    assert_eq!(elements("- x\n: y\nage : 12\n"), [pair(list(vec![text("x")]), text("y")), age()]);
    for before in ["\"name\" : \"Bob\"", "name : Bob", "name : \"Bob\""] {
        assert_eq!(elements(&format!("{before}\n\"age\" : 12\n")), [pair(text("name"), text("Bob")), age()]);
    }
    assert_eq!(elements("- x\n\"age\" : 12\n"), [list(vec![text("x")]), age()]);
    assert_eq!(elements("\"x\"\n\"y\"\n"), [text("x"), text("y")]);
    assert_eq!(elements("on\n\"two\" : lines\n"), [text("on"), pair(text("two"), text("lines"))]);
    assert_eq!(elements("a : b\n\"c\" d\n"), [pair(text("a"), text("b")), text("\"c\" d")]);
    assert_eq!(elements("a : b\n\"c\nd\" : e\n"), [pair(text("a"), text("b")), pair(text("c\nd"), text("e"))]);
    assert_eq!(elements("- a\n-<:-> a comment\n--<:->\n- b\n"), [list(vec![text("a"), text("")]), list(vec![text("b")])]);
}

/// Every short name is written so that it reads back, or refused.
#[test]
fn any_section_name_is_written_back() {
    let marks = [" :", ")", " ", "\"", "a", "-", "\\", "<:->", "\u{a0}"];
    let mut names = vec![String::new()];
    for length in 0..4 {
        let longer: Vec<_> = names.iter().filter(|name| name.chars().count() >= length).flat_map(|name| marks.map(|mark| format!("{name}{mark}"))).collect();
        names.extend(longer);
    }
    for name in names {
        let Ok(section) = CdnfWriter::new().section(&name) else { continue };
        let written = section.end_section().finish();
        assert_eq!(cdnf::parse(&written).expect(&written).sections[0].name, name);
    }
}

/// Two colons or more starting a line that nothing closes are text.
#[test]
fn colons_that_open_nothing_are_text() {
    for each in ["::1 localhost", "::", ":::::", "::a", ":: a", "::std::vec", "::a <:-> b::", "::\"a\"", "  ::a"] {
        let read = each.trim().split(" <:->").next().expect("a text");
        assert_eq!(elements(each), [text(read)], "{each}");
        assert_eq!(elements(&format!("x\n{each}\ny\n")), [text(&format!("x\n{read}\ny"))], "{each}");
    }
    assert!(cdnf::parse("::\u{a0}\"a <:-> b\"::\n").expect("parsed").sections[0].name == "a <:-> b");
    assert_eq!(elements("::a b : c\n"), [pair(text("::a b"), text("c"))]);
    assert_eq!(elements("::a :\nb\n"), [pair(text("::a"), text("b"))]);
}

/// A left over several lines is quoted, or its last line would be a pair of
/// its own.
#[test]
fn a_left_over_lines_is_written_back() -> Result<(), CdnfError> {
    assert_eq!(elements(&CdnfWriter::new().pair().text("on two\nlines")?.text("right")?.finish()), [pair(text("on two\nlines"), text("right"))]);
    let written = CdnfWriter::new().pair().pair().text("on two\nlines")?.list().text("a")?.end_list()?.text("b")?.finish();
    assert_eq!(elements(&written), [pair(pair(text("on two\nlines"), list(vec![text("a")])), text("b"))]);
    let written = CdnfWriter::new().list().pair().text("on two\nlines")?.text("right")?.text("last")?.end_list()?.finish();
    assert_eq!(elements(&written), [list(vec![pair(text("on two\nlines"), text("right")), text("last")])]);
    Ok(())
}

/// A pair's right is an empty text if no text or list comes.
#[test]
fn a_right_with_nothing_after_the_colon_is_an_empty_text() {
    assert_eq!(elements("a pull request. :smile :\n"), [pair(text("a pull request. :smile"), text(""))]);
    assert_eq!(elements("the end :"), [pair(text("the end"), text(""))]);
    assert_eq!(elements("the end :  \n\n<:-> a comment\n"), [pair(text("the end"), text(""))]);
    assert_eq!(elements("\"a\" :\n"), [pair(text("a"), text(""))]);
    assert_eq!(elements("- x\n:\n"), [pair(list(vec![text("x")]), text(""))]);
    assert_eq!(elements("a : : b\n"), [pair(pair(text("a"), text("")), text("b"))]);
    assert_eq!(elements("- a :\n- b\n"), [list(vec![pair(text("a"), list(vec![text("b")]))])]);
    let document = cdnf::parse("the items are :\n\n::items::\n").expect("parsed");
    assert_eq!(document.elements, [pair(text("the items are"), text(""))]);
    assert_eq!(document.sections[0].name, "items");
}

/// A pair's left is an empty text if nothing comes before its colon.
#[test]
fn a_left_with_nothing_before_the_colon_is_an_empty_text() {
    assert_eq!(elements(" : hello\n"), [pair(text(""), text("hello"))]);
    assert_eq!(elements(" :\nits right\n"), [pair(text(""), text("its right"))]);
    assert_eq!(elements(" :\n"), [pair(text(""), text(""))]);
    assert_eq!(elements("- : x\n"), [list(vec![pair(text(""), text("x"))])]);
    assert_eq!(cdnf::parse("::a::\n: b\n").expect("parsed").sections[0].elements, [pair(text(""), text("b"))]);
}

/// A dash with no element on its line holds an empty text: the next line
/// never its item.
#[test]
fn an_item_with_no_element_is_an_empty_text() {
    assert_eq!(elements("- a\n-\n- b\n"), [list(vec![text("a"), text(""), text("b")])]);
    assert_eq!(elements("-\nnot its item\n"), [list(vec![text("")]), text("not its item")]);
    assert_eq!(elements("- <:-> a comment\n"), [list(vec![text("")])]);
    assert_eq!(elements("-"), [list(vec![text("")])]);
    assert_eq!(elements("-\n: z\n"), [pair(list(vec![text("")]), text("z"))]);
}

/// How many levels `element` has, itself the first.
fn levels(element: &Element) -> usize {
    1 + match element {
        Element::Text(_) => 0,
        Element::Pair(left, right) => levels(left).max(levels(right)),
        Element::List(items) => items.iter().map(levels).max().unwrap_or(0),
    }
}

/// Exactly 1000 levels read, one more is refused, whichever way they nest.
#[test]
fn elements_nest_1000_levels() {
    let ways: [(&str, &str, &str, usize); 7] = [
        ("", "a :\n", "x", 1),
        ("", "a :\n", "", 1),
        ("a", "\n: x", "", 1),
        ("a :\n--", "\n: x", "", 1),
        ("a :\n- x\n--", "\n:\n- x\n--", "", 1),
        ("- x", "\n: x", "", 1),
        ("", "- a :\n", "- x", 2),
    ];
    for (first, nesting, last, levels_each) in ways {
        let nested = |times: usize| format!("{first}{}{last}", nesting.repeat(times));
        let base = levels(&elements(&nested(10))[0]) - 10 * levels_each;
        let deepest = (1000 - base) / levels_each;
        let read = elements(&nested(deepest));
        assert_eq!((read.len(), levels(&read[0])), (1, base + deepest * levels_each), "{nesting:?}");
        assert!(cdnf::parse(&nested(deepest + 1)).is_err(), "{nesting:?}");
    }
}

/// Lefts that nest on each level count as well, a long text never runs the
/// stack out.
#[test]
fn lefts_on_every_level_count() {
    let nested = |lefts: usize| (0..400).fold("- x\n--\n".to_string(), |inner, _| format!("- a :\n{inner}--\n{}", " :\n- w\n--\n".repeat(lefts)));
    assert!(cdnf::parse(&nested(0)).is_ok());
    assert!(cdnf::parse(&nested(1)).is_err());
    assert!(cdnf::parse(&nested(500)).is_err());
}

/// A text anyone can write never runs the stack out: nesting past the
/// deepest is refused, each way of nesting, and just under it reads.
#[test]
fn nesting_has_a_limit() {
    for (nesting, inside_the_limit) in [("a :\n", 400), ("a\n: ", 400), ("- a :\n", 200), (" : \n", 400)] {
        assert!(cdnf::parse(&nesting.repeat(inside_the_limit)).is_ok(), "{nesting:?} {inside_the_limit}");
        assert!(cdnf::parse(&nesting.repeat(100_000)).is_err(), "{nesting:?}");
    }
}

/// One colon never opens a section: it makes a pair, a space after it, or
/// it is text.
#[test]
fn one_colon_never_opens_a_section() {
    assert_eq!(elements("- x\n: a :\nb\n"), [pair(list(vec![text("x")]), pair(text("a"), text("b")))]);
    assert_eq!(elements(":)\n:x\n"), [text(":)\n:x")]);
    assert_eq!(elements(":a : b\n"), [pair(text(":a"), text("b"))]);
    let document = cdnf::parse("- x\n:: a section ::\n").expect("parsed");
    assert_eq!(document.elements, [list(vec![text("x")])]);
    assert_eq!(document.sections[0].name, "a section");
}

/// Section names follow the rules of any text.
#[test]
fn section_names_are_text_bodies() {
    let name = |text: &str| cdnf::parse(text).expect("parsed").sections[0].name.clone();
    assert_eq!(name("::12:54::\n"), "12:54");
    assert_eq!(name("::\"a : b::\":: <:-> a comment\n"), "a : b::");
    assert_eq!(name("::  spaced  ::\n"), "spaced");
    assert_eq!(name("::a: b::\n"), "a: b");
    assert_eq!(name("::a : b::\n"), "a : b");
    assert_eq!(name("::a: ::\n"), "a:");
}

/// A quote opens a quoted text if only a pair's colon, a comment or the
/// line's end follows its closing quote: else all of it is text.
#[test]
fn a_quote_only_opens_what_stands_alone() {
    assert_eq!(elements("\"a\" b\n"), [text("\"a\" b")]);
    assert_eq!(elements("\"a\":b\n"), [text("\"a\":b")]);
    assert_eq!(elements("\"I agree,\" he replied, \"we are.\"\n"), [text("\"I agree,\" he replied, \"we are.\"")]);
    assert_eq!(elements("\"never closed\n"), [text("\"never closed")]);
    assert_eq!(elements("a : \"b\" c\n"), [pair(text("a"), text("\"b\" c"))]);
    assert_eq!(elements("- \"a\" b\n"), [list(vec![text("\"a\" b")])]);
    assert_eq!(elements("\"a b\"\n"), [text("a b")]);
    assert_eq!(elements("\"a : b\" : c\n"), [pair(text("a : b"), text("c"))]);
    assert_eq!(elements("\"a\" <:-> a comment\n"), [text("a")]);
    assert_eq!(cdnf::parse("::\"a\" b::\n").expect("parsed").sections[0].name, "\"a\" b");
}

/// A quoted text: backslashes escape right before a quote alone.
#[test]
fn quotes_and_backslashes_are_escaped() {
    assert_eq!(elements(r#""a\b c""#), [text(r"a\b c")]);
    assert_eq!(elements(r#""a\\b : \\\c""#), [text(r"a\\b : \\\c")]);
    assert_eq!(elements(r#""a\\\" b""#), [text(r#"a\" b"#)]);
    assert_eq!(elements(r#""a\\" : b"#), [pair(text(r"a\"), text("b"))]);
    assert_eq!(elements(r#""a\\\\""#), [text(r"a\\")]);
    assert_eq!(elements(r#""a\""#), [text(r#""a\""#)]);
    assert_eq!(elements(r"C:\\games\"), [text(r"C:\\games\")]);
}

/// Backslashes and quotes, however many and wherever, are written back.
#[test]
fn backslashes_are_written_back() -> Result<(), CdnfError> {
    let mut texts = vec![String::new()];
    for length in 0..5 {
        let longer: Vec<_> = texts.iter().filter(|each| each.len() == length).flat_map(|each| ['\\', '"', 'a'].map(|next| format!("{each}{next}"))).collect();
        texts.extend(longer);
    }
    for each in texts.iter().flat_map(|each| [each.clone(), format!("a : b{each}"), format!("a\nb{each}")]) {
        let written = CdnfWriter::new().text(&each)?.pair().text(&each)?.text(&each)?.finish();
        assert_eq!(elements(&written), [text(&each), pair(text(&each), text(&each))], "{written}");
        if !each.is_empty() && !each.contains('\n') {
            let written = CdnfWriter::new().section(&each)?.end_section().finish();
            assert_eq!(cdnf::parse(&written).expect(&written).sections[0].name, each, "{written}");
        }
    }
    Ok(())
}

/// Spaces before a section's header are let go, as before any other line.
#[test]
fn a_header_may_be_indented() {
    let read = cdnf::parse("- an item\n    :: a ::\n\t::: b :::\nc\n  :: d ::\n").expect("parsed");
    assert_eq!(read, Document { elements: vec![list(vec![text("an item")])], sections: vec![section("a", Vec::new(), vec![section("b", vec![text("c")], Vec::new())]), section("d", Vec::new(), Vec::new())] });
}

/// A name of two lines is refused on the first of them.
#[test]
fn a_name_of_two_lines_is_refused_where_it_starts() {
    assert_eq!(cdnf::parse("a\n\n:: \"b\nc\" ::\n").expect_err("refused").line, 3);
}

/// A section's name no line can hold is refused, on the line it would
/// open.
#[test]
fn names_no_line_holds_are_refused() -> Result<(), CdnfError> {
    for name in ["", "a\nb"] {
        let refusal = CdnfWriter::new().text("before")?.section(name).err().expect("refused");
        assert_eq!(refusal.line, 3);
    }
    Ok(())
}

/// Lefts of every kind, written, read back as built.
#[test]
fn every_left_is_written_back() -> Result<(), CdnfError> {
    let inner = || list(vec![text("x"), text("y")]);
    let list_left = CdnfWriter::new().pair().list().text("x")?.text("y")?.end_list()?.text("z")?.finish();
    assert_eq!(elements(&list_left), [pair(inner(), text("z"))], "{list_left}");
    let list_left_inside = CdnfWriter::new().pair().text("a")?.pair().list().text("x")?.text("y")?.end_list()?.text("z")?.finish();
    assert_eq!(elements(&list_left_inside), [pair(text("a"), pair(inner(), text("z")))], "{list_left_inside}");
    let pair_left = CdnfWriter::new().pair().pair().text("a")?.list().text("x")?.text("y")?.end_list()?.text("z")?.finish();
    assert_eq!(elements(&pair_left), [pair(pair(text("a"), inner()), text("z"))], "{pair_left}");
    let lists_both_sides = CdnfWriter::new().pair().list().text("x")?.text("y")?.end_list()?.list().text("x")?.text("y")?.end_list()?.text("after")?.finish();
    assert_eq!(elements(&lists_both_sides), [pair(inner(), inner()), text("after")], "{lists_both_sides}");
    let climbing = CdnfWriter::new()
        .list()
            .pair()
                .pair().text("a")?.list()
                    .pair().text("b")?.list().text("c")?.end_list()?
                .end_list()?
            .text("rightside")?
            .text("d")?
        .end_list()?
        .finish();
    let held = list(vec![pair(text("b"), list(vec![text("c")]))]);
    assert_eq!(elements(&climbing), [list(vec![pair(pair(text("a"), held), text("rightside")), text("d")])], "{climbing}");
    Ok(())
}

/// Lists on a left, empty or ending in a list, are written back.
#[test]
fn lists_on_a_left_are_written_back() -> Result<(), CdnfError> {
    let empty = || list(Vec::new());
    let written = CdnfWriter::new()
        .pair().list().end_list()?.text("z")?
        .pair().list().end_list()?.list().end_list()?
        .pair().list().pair().text("a")?.list().end_list()?.end_list()?.text("z")?
        .pair().list().text("a")?.pair().text("b")?.list().text("c")?.end_list()?.end_list()?.list().text("z")?.end_list()?
        .pair().pair().list().end_list()?.list().text("y")?.end_list()?.text("z")?
        .section("s")?.pair().list().end_list()?.text("z")?.end_section()
        .finish();
    let read = cdnf::parse(&written).expect(&written);
    let expected = [
        pair(empty(), text("z")),
        pair(empty(), empty()),
        pair(list(vec![pair(text("a"), empty())]), text("z")),
        pair(list(vec![text("a"), pair(text("b"), list(vec![text("c")]))]), list(vec![text("z")])),
        pair(pair(empty(), list(vec![text("y")])), text("z")),
    ];
    assert_eq!(read.elements, expected, "{written}");
    assert_eq!(read.sections[0].elements, [pair(empty(), text("z"))], "{written}");
    Ok(())
}

/// What the format has no way to write is refused where the list ends.
#[test]
fn what_no_colon_can_reach_is_refused() -> Result<(), CdnfError> {
    assert!(CdnfWriter::new().list().end_list().is_err());
    assert!(CdnfWriter::new().pair().text("k")?.pair().list().end_list().is_err());
    assert!(CdnfWriter::new().pair().text("k")?.pair().pair().list().end_list().is_err());
    assert!(CdnfWriter::new().pair().text("k")?.pair().list().pair().text("a")?.list().end_list()?.end_list().is_err());
    assert!(CdnfWriter::new().pair().text("k")?.pair().list().pair().text("a")?.list().text("x")?.end_list()?.end_list().is_err());
    Ok(())
}

/// Two dashes alone on a line end the innermost list and hold nothing. With
/// none to end, they are an empty list below a colon that waits, or as an
/// element of their own right before one; with neither there, text.
#[test]
fn two_dashes_end_a_list() {
    let a = || pair(text("a"), list(vec![text("x")]));
    assert_eq!(elements("- a :\n    - x\n    --\n- b\n"), [list(vec![a(), text("b")])]);
    assert_eq!(elements("- a :\n- x\n\n-- <:-> a comment\n\n- b\n--\n- c\n"), [list(vec![a(), text("b")]), list(vec![text("c")])]);
    assert_eq!(elements("- c :\n- a :\n- x\n--\n--\n- b\n"), [list(vec![pair(text("c"), list(vec![a()])), text("b")])]);
    assert_eq!(elements("- x\n  y\n--\n\"z\"\n"), [list(vec![text("x\ny")]), text("z")]);
    assert_eq!(elements("- x\n--\nz\n"), [list(vec![text("x")]), text("z")]);
    let empty = || pair(text("a"), list(Vec::new()));
    assert_eq!(elements("a :\n--\n"), [empty()]);
    assert_eq!(elements("a :\n\n--\n: z\n"), [pair(empty(), text("z"))]);
    assert_eq!(elements("- a :\n--\n- b\n"), [list(vec![empty(), text("b")])]);
    assert_eq!(elements("- a :\n--\n--\n- b\n"), [list(vec![empty()]), list(vec![text("b")])]);
    let left = || pair(list(Vec::new()), list(vec![text("x")]));
    assert_eq!(elements("--\n:\n- x\n"), [left()]);
    assert_eq!(elements("b\n\n-- <:-> a comment\n\n:\n\n- x\n"), [text("b"), left()]);
    assert_eq!(elements("- b\n--\n--\n:\n- x\n"), [list(vec![text("b")]), left()]);
    assert_eq!(elements("--\n:\n--\n: z\n"), [pair(pair(list(Vec::new()), list(Vec::new())), text("z"))]);
    assert_eq!(elements("a\n--\n: z\n"), [pair(text("a\n--"), text("z"))]);
    assert_eq!(elements("- x\n:\n--\n"), [pair(list(vec![text("x")]), list(Vec::new()))]);
    assert_eq!(elements("a : --\n- --\n"), [pair(text("a"), text("--")), list(vec![text("--")])]);
    assert_eq!(elements("Regards,\n--\nBob\n"), [text("Regards,\n--\nBob")]);
    assert_eq!(elements("--\n"), [text("--")]);
    assert_eq!(elements("--\nBob\n: z\n"), [pair(text("--\nBob"), text("z"))]);
    assert_eq!(elements("Bob\n\n--\n\nAnn\n"), [text("Bob"), text("--"), text("Ann")]);
    assert_eq!(elements("- x\n\nBob\n--\n"), [list(vec![text("x")]), text("Bob\n--")]);
    assert_eq!(elements("To be.\n-- Oscar Wilde\n"), [text("To be.\n-- Oscar Wilde")]);
    assert_eq!(elements("- x\n-- a : b\n"), [list(vec![text("x")]), pair(text("-- a"), text("b"))]);
}

/// Empty lists on a pair's right, and lists ending on any item, written,
/// read back as built.
#[test]
fn every_list_end_is_written_back() -> Result<(), CdnfError> {
    let empty = |key: &str| pair(text(key), list(Vec::new()));
    let written = CdnfWriter::new()
        .list().pair().text("a")?.list().end_list()?.pair().text("b")?.list().end_list()?.end_list()?
        .list().pair().pair().text("a")?.list().end_list()?.text("z")?.end_list()?
        .list().pair().text("k")?.pair().pair().text("a")?.list().text("x")?.end_list()?.text("z")?.end_list()?
        .finish();
    let expected = [
        list(vec![empty("a"), empty("b")]),
        list(vec![pair(empty("a"), text("z"))]),
        list(vec![pair(text("k"), pair(pair(text("a"), list(vec![text("x")])), text("z")))]),
    ];
    assert_eq!(elements(&written), expected, "{written}");
    assert_eq!(CdnfWriter::new().list().pair().text("Bob")?.list().text("x")?.end_list()?.text("Ann")?.end_list()?.finish(), "- Bob :\n    - x\n    --\n- Ann\n--\n");
    Ok(())
}

/// A line's end is the same in quotes and out of them, whatever the file's
/// line ends are.
#[test]
fn carriage_returns_are_part_of_a_line_end() -> Result<(), CdnfError> {
    let file = "a : \"b : c\n\nd\"\n- e\n  f\n";
    assert_eq!(elements(file), elements(&file.replace('\n', "\r\n")));
    assert_eq!(elements("\"a\rb\"\n"), [text("a\rb")]);
    assert_eq!(elements(&CdnfWriter::new().text("a\r\nb: c")?.finish()), [text("a\nb: c")]);
    Ok(())
}

/// Texts that look like marks, written, read back as they are.
#[test]
fn awkward_texts_are_written_back() -> Result<(), CdnfError> {
    for each in ["", "- a", "-- a", "-", "--", "a : b", "a :", ":a", ":)", " : a", " :", "::", "::a", "12:54", "-5", "\"a", "a\"b", "<:->", "a<:->b", " a", "a\n\nb", "a\n- b", "a\n: b", "\\\"", "#ff8800", "\u{feff}", "\u{feff}a", "a\n--", "a\n-- b"] {
        let written = CdnfWriter::new().text(each)?.finish();
        assert_eq!(elements(&written), [text(each)], "{written}");
    }
    Ok(())
}

/// A tree of most of the format, built by the writer, reads back as
/// built: a list of two nested lists ending at once among it.
#[test]
fn a_written_tree_reads_back() -> Result<(), CdnfError> {
    let written = CdnfWriter::new()
        .text("before any section\non two lines")?
        .section("first")?
            .pair().text("name")?.text("smoke")?
            .pair().text("a")?.pair().text("b")?.text("c")?
            .pair().text("a body\ngoes on")?.text("and its pair\nindented lines\nread alike")?
            .section("lists")?
                .pair().text("items")?.list()
                    .text("one")?
                    .pair().text("two")?.text("paired")?
                    .text("three\non two lines")?
                    .pair().text("nested")?.list().text("inner one")?.text("inner two")?.end_list()?
                    .text("back in the outer list")?
                    .pair().text("spaced out")?.text("xd")?
                    .pair().text("two deep")?.list().pair().text("one deep")?.list().text("c1")?.text("c2")?.end_list()?.end_list()?
                    .text("back after two lists ended at once")?
                    .pair().text("nested again")?.list().text("inner three")?.end_list()?
                .end_list()?
                .text("after the list")?
                .section("deeper")?
                    .pair().text("key")?.text("value after a blank line")?
                .end_section()
            .end_section()
            .section("quotes")?
                .pair().text("a quoted key: with a colon")?.text("a value\non two lines, \"escaped\" and C:\\games\\ on")?
                .pair().text("he said \"hi\"")?.text("a quote mid-text is text")?
            .end_section()
        .end_section()
        .section("second")?
            .list().text("last")?.end_list()?
        .end_section()
        .finish();
    let deeper = section("deeper", vec![pair(text("key"), text("value after a blank line"))], Vec::new());
    let lists = section(
        "lists",
        vec![
            pair(text("items"), list(vec![text("one"), pair(text("two"), text("paired")), text("three\non two lines"), pair(text("nested"), list(vec![text("inner one"), text("inner two")])), text("back in the outer list"), pair(text("spaced out"), text("xd")), pair(text("two deep"), list(vec![pair(text("one deep"), list(vec![text("c1"), text("c2")]))])), text("back after two lists ended at once"), pair(text("nested again"), list(vec![text("inner three")]))])),
            text("after the list"),
        ],
        vec![deeper],
    );
    let quotes = section("quotes", vec![pair(text("a quoted key: with a colon"), text("a value\non two lines, \"escaped\" and C:\\games\\ on")), pair(text("he said \"hi\""), text("a quote mid-text is text"))], Vec::new());
    let first = section(
        "first",
        vec![
            pair(text("name"), text("smoke")),
            pair(text("a"), pair(text("b"), text("c"))),
            pair(text("a body\ngoes on"), text("and its pair\nindented lines\nread alike")),
        ],
        vec![lists, quotes],
    );
    let second = section("second", vec![list(vec![text("last")])], Vec::new());
    assert_eq!(cdnf::parse(&written).expect("written parses"), Document { elements: vec![text("before any section\non two lines")], sections: vec![first, second] }, "{written}");
    Ok(())
}
