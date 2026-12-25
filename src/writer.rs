//! The writer ([`CdnfWriter`]): a document written as it is built, by a
//! typestate builder -- each state offers only what may come next there,
//! so whatever it writes parses back as it was built. No list without
//! an item, no pair without its two sides, no element after a section's
//! subsections.
//!
//! A text is written plain where it reads back as it is, quoted where
//! not; a list's items a dash a line, its last two
//! dashes; everything on a pair's right but a text a step deeper.
//!
//! [`pair`](CdnfWriter::pair) takes the next two elements as its sides, any
//! elements, and is done. A left that is no text has its colon start the
//! next line.
//!
//! What takes a text can fail ([`CdnfError`]): a text that needs quotes
//! and ends in a backslash can't be written, nor a section's name that is
//! empty or of more than a line. And what ends a list, where the colon
//! after it would read as another's. So each returns a [`Result`], for
//! `?` before the next call.

use crate::tokens::{COMMENT_MARK, FIRST_SECTION_COLONS};
use crate::CdnfError;
use std::fmt::Display;

/// A step of indentation: for the eye alone -- the parser lets spaces at
/// a line's start be.
const INDENTATION: &str = "    ";

/// Whether `text` must be quoted to read back as it is: a quote first --
/// one later is text -- a comment's mark in it, or a line of it empty,
/// with spaces at an end, starting with a colon or an item's dashes, or
/// with a colon that makes a pair -- `on_a_right`, on the line of its
/// pair's colon, only one at the first line's end does.
fn needs_quotes(text: &str, on_a_right: bool) -> bool {
    let starts_an_item = |line: &str| {
        let after_dashes = line.trim_start_matches('-');
        (1..=2).contains(&(line.len() - after_dashes.len())) && (after_dashes.is_empty() || after_dashes.starts_with(char::is_whitespace))
    };
    let makes_a_pair = |line: &str| line.ends_with(':') || line.split(':').skip(1).any(|after_colon| after_colon.starts_with(char::is_whitespace));
    text.starts_with('"') || text.contains(COMMENT_MARK) || text.split('\n').enumerate().any(|(at, line)| {
        let pairs = if on_a_right && at == 0 { line.ends_with(':') } else { makes_a_pair(line) };
        line.is_empty() || line.trim() != line || line.starts_with("::") || starts_an_item(line) || pairs
    })
}

/// What parts the next line from the last.
#[derive(Clone, Copy)]
enum Gap {
    /// A line's end.
    LineEnd,
    /// A blank line.
    BlankLine,
}

/// The writer's own: public for its methods' bounds alone, no name to
/// reach them by past this module.
mod own {
    use super::Gap;

    /// The text written so far, and what the next line needs.
    pub struct Written {
        /// The text.
        pub(super) text: String,
        /// Whether the next text is the left of a pair in an item or on a right:
        /// over several lines, its last would read as a pair of its own.
        pub(super) left_in_another: bool,
        /// Whether the next text is a pair's right, on its colon's line.
        pub(super) after_a_colon: bool,
        /// What parts the next line from the last.
        pub(super) gap: Gap,
        /// The colons of the section open: one short of the first's before any.
        pub(super) colons: usize,
        /// The steps the line written last is in: a plain text's later
        /// lines follow it.
        pub(super) line_depth: usize,
        /// Where the text was when a list last ended by its last item.
        pub(super) list_ended_at: usize,
        /// Where the colon after the last left that was a pair is.
        pub(super) left_pair_colon: usize,
    }

    /// What kind of element opens.
    #[derive(Clone, Copy)]
    pub enum ElementKind {
        /// A text.
        Text,
        /// A pair.
        Pair,
        /// A list.
        List,
    }

    /// A place an element is written in: a section's level, an item of a
    /// list, or a side of a pair. The last says what comes before a list
    /// there; an item, holding none, is never asked.
    pub trait ElementPlace {
        /// The state once the element is written.
        type After;
        /// What comes before an element of `kind` here, written: the steps
        /// in a pair's line is, or a list's items are.
        fn open(&mut self, written: &mut Written, kind: ElementKind) -> usize;
        /// The state once the element is written.
        fn after(self) -> Self::After;
        /// Whether a list here ends without its last two dashes, the colon
        /// after it having to end it.
        fn list_awaits_a_colon(&self) -> bool {
            false
        }
    }

    /// A place a list may open in: any but a list's item, lists nesting
    /// through a pair's colon alone.
    pub trait HoldsLists: ElementPlace {}

    /// A place a text or a pair may open in: any but the right of a left
    /// that is a pair, which only a list ending there can make one.
    pub trait HoldsTexts: ElementPlace {
        /// The state once a pair's left here is written.
        type PairRightHere;
        /// The state once a pair's left, of kind `left` and `depth` steps
        /// in, is written here.
        fn pair_right_here(self, depth: usize, left: ElementKind) -> Self::PairRightHere;
    }

    /// A state sections may open in, and the state it is in once one has.
    pub trait HoldsSections {
        /// The state once a section has opened: sections alone after.
        type Subsections;
        /// The state once a section has opened.
        fn subsections(self) -> Self::Subsections;
    }
}

use own::{ElementKind, ElementPlace, HoldsLists, HoldsSections, HoldsTexts, Written};

impl Written {
    /// A line started, `depth` steps in, after the gap due: a line's end
    /// the next one's, unless said otherwise.
    fn start_line(&mut self, depth: usize) {
        if !self.text.is_empty() {
            self.text.push_str(match self.gap {
                Gap::LineEnd => "\n",
                Gap::BlankLine => "\n\n",
            });
        }
        self.text.push_str(&INDENTATION.repeat(depth));
        (self.gap, self.line_depth) = (Gap::LineEnd, depth);
    }

    /// `what` is wrong on the line being written.
    fn refusal(&self, what: String) -> CdnfError {
        CdnfError { line: self.text.lines().count().max(1), what }
    }

    /// The colon after a pair's `left`, on its line if a text, else
    /// starting the next, `depth` steps in.
    fn push_pair_colon(&mut self, left: ElementKind, depth: usize) {
        if matches!(left, ElementKind::Text) {
            self.text.push_str(" :");
            return;
        }
        self.start_line(depth);
        self.text.push(':');
        if matches!(left, ElementKind::Pair) {
            self.left_pair_colon = self.text.len();
        }
    }

    /// `text`, plain -- its later lines as deep as its first -- or quoted:
    /// or refused, needing quotes and ending in a backslash, which would
    /// escape the closing one.
    fn push_text(&mut self, text: &str) -> Result<(), CdnfError> {
        let over_lines = std::mem::take(&mut self.left_in_another) && text.contains('\n');
        let on_a_right = std::mem::take(&mut self.after_a_colon);
        if !needs_quotes(text, on_a_right) && !over_lines {
            self.text.push_str(&text.replace('\n', &format!("\n{}", INDENTATION.repeat(self.line_depth))));
            return Ok(());
        }
        if text.ends_with('\\') {
            return Err(self.refusal(format!("`{text}`: a text that needs quotes can't end in a backslash")));
        }
        self.text.push_str(&format!("\"{}\"", text.replace('"', "\\\"")));
        Ok(())
    }
}

/// A document being written: what is written so far, and the state it
/// is in.
pub struct CdnfWriter<State> {
    /// What is written so far.
    written: Written,
    /// The state.
    state: State,
}

/// The document's own level: its elements, before any section.
pub struct Document;

/// The document's sections: no element of its own after them.
pub struct DocumentSections;

/// A section's elements, its parent's state `Parent` once it ends.
pub struct SectionElements<Parent> {
    /// The state once it ends.
    parent: Parent,
}

/// A section's subsections: no element of its own after them.
pub struct SectionSubsections<Parent> {
    /// The state once it ends.
    parent: Parent,
}

/// A list of no item yet: one there must be.
pub struct EmptyList<Then> {
    /// The steps its items are in.
    depth: usize,
    /// Where its first item's dash is, once written.
    last_dash: usize,
    /// Whether it ends with one dash, for a colon.
    awaits_a_colon: bool,
    /// The state once it ends.
    then: Then,
}

/// A list of an item or more, that may end.
pub struct List<Then> {
    /// The steps its items are in.
    depth: usize,
    /// Where its last item's dash is: the last made two.
    last_dash: usize,
    /// Whether it ends with one dash, for a colon.
    awaits_a_colon: bool,
    /// The state once it ends.
    then: Then,
}

/// A pair's left, in `Place`: one element.
pub struct PairLeft<Place> {
    /// The place the pair is in.
    place: Place,
    /// The steps the pair's first line is in, once written.
    depth: usize,
    /// What its left is, once written.
    left: ElementKind,
}

/// A pair's right: one element, its colon written as it opens.
pub struct PairRight<Then> {
    /// The steps the pair's first line is in.
    depth: usize,
    /// What its left is.
    left: ElementKind,
    /// The state once the pair is written.
    then: Then,
}

/// The right of a pair that is another's left: a list, whose end alone
/// lets the colon after it reach the pair.
pub struct LeftPairRight<Then> {
    /// The steps the pair's first line is in.
    depth: usize,
    /// What its left is.
    left: ElementKind,
    /// The state once the pair is written.
    then: Then,
}

impl CdnfWriter<Document> {
    /// A document, nothing written yet.
    pub fn new() -> Self {
        Self { written: Written { text: String::new(), left_in_another: false, after_a_colon: false, gap: Gap::LineEnd, colons: FIRST_SECTION_COLONS - 1, line_depth: 0, list_ended_at: 0, left_pair_colon: 0 }, state: Document }
    }
}

impl Default for CdnfWriter<Document> {
    fn default() -> Self {
        Self::new()
    }
}

/// An element at a section's level, or the document's: a blank line
/// before it.
fn open_at_section_level(written: &mut Written, kind: ElementKind) -> usize {
    written.gap = Gap::BlankLine;
    if !matches!(kind, ElementKind::List) {
        written.start_line(0);
    }
    0
}

impl ElementPlace for Document {
    type After = Self;
    fn open(&mut self, written: &mut Written, kind: ElementKind) -> usize {
        open_at_section_level(written, kind)
    }
    fn after(self) -> Self {
        self
    }
}

impl<Parent> ElementPlace for SectionElements<Parent> {
    type After = Self;
    fn open(&mut self, written: &mut Written, kind: ElementKind) -> usize {
        open_at_section_level(written, kind)
    }
    fn after(self) -> Self {
        self
    }
}

/// An item's dash, on a line of its own, `depth` steps in: where it is.
fn open_item(written: &mut Written, depth: usize) -> usize {
    written.start_line(depth);
    let dash = written.text.len();
    written.text.push_str("- ");
    dash
}

impl<Then> ElementPlace for EmptyList<Then> {
    type After = List<Then>;
    fn open(&mut self, written: &mut Written, kind: ElementKind) -> usize {
        self.last_dash = open_item(written, self.depth);
        written.left_in_another = matches!(kind, ElementKind::Pair);
        self.depth
    }
    fn after(self) -> List<Then> {
        List { depth: self.depth, last_dash: self.last_dash, awaits_a_colon: self.awaits_a_colon, then: self.then }
    }
}

impl<Then> ElementPlace for List<Then> {
    type After = Self;
    fn open(&mut self, written: &mut Written, kind: ElementKind) -> usize {
        self.last_dash = open_item(written, self.depth);
        written.left_in_another = matches!(kind, ElementKind::Pair);
        self.depth
    }
    fn after(self) -> Self {
        self
    }
}

impl<Place: HoldsTexts> ElementPlace for PairLeft<Place> {
    type After = Place::PairRightHere;
    fn open(&mut self, written: &mut Written, kind: ElementKind) -> usize {
        self.left = kind;
        self.depth = self.place.open(written, if matches!(kind, ElementKind::Text) { ElementKind::Pair } else { kind });
        self.depth
    }
    fn after(self) -> Place::PairRightHere {
        self.place.pair_right_here(self.depth, self.left)
    }
    fn list_awaits_a_colon(&self) -> bool {
        true
    }
}

impl<Then> ElementPlace for PairRight<Then> {
    type After = Then;
    fn open(&mut self, written: &mut Written, kind: ElementKind) -> usize {
        written.push_pair_colon(self.left, self.depth);
        match kind {
            ElementKind::Text => {
                written.text.push(' ');
                written.after_a_colon = true;
                self.depth
            }
            ElementKind::Pair => {
                written.left_in_another = true;
                written.start_line(self.depth + 1);
                self.depth + 1
            }
            ElementKind::List => self.depth + 1,
        }
    }
    fn after(self) -> Then {
        self.then
    }
}

impl<Then> ElementPlace for LeftPairRight<Then> {
    type After = Then;
    fn open(&mut self, written: &mut Written, _kind: ElementKind) -> usize {
        written.push_pair_colon(self.left, self.depth);
        self.depth + 1
    }
    fn after(self) -> Then {
        self.then
    }
}

impl<Place: HoldsTexts> CdnfWriter<Place> {
    /// A text, written plain or quoted as it needs: or refused, needing
    /// quotes and ending in a backslash.
    pub fn text(mut self, text: impl Display) -> Result<CdnfWriter<Place::After>, CdnfError> {
        self.state.open(&mut self.written, ElementKind::Text);
        self.written.push_text(&text.to_string())?;
        Ok(CdnfWriter { written: self.written, state: self.state.after() })
    }

    /// A pair: the next two elements its left and its right.
    pub fn pair(self) -> CdnfWriter<PairLeft<Place>> {
        CdnfWriter { written: self.written, state: PairLeft { place: self.state, depth: 0, left: ElementKind::Text } }
    }
}

/// The right of a pair whose left, of kind `left` and `depth` steps in, is
/// written in `place`.
fn pair_right_after<Place: ElementPlace>(place: Place, depth: usize, left: ElementKind) -> PairRight<Place::After> {
    PairRight { depth, left, then: place.after() }
}

impl HoldsTexts for Document {
    type PairRightHere = PairRight<Self>;
    fn pair_right_here(self, depth: usize, left: ElementKind) -> PairRight<Self> {
        pair_right_after(self, depth, left)
    }
}

impl<Parent> HoldsTexts for SectionElements<Parent> {
    type PairRightHere = PairRight<Self>;
    fn pair_right_here(self, depth: usize, left: ElementKind) -> PairRight<Self> {
        pair_right_after(self, depth, left)
    }
}

impl<Then> HoldsTexts for EmptyList<Then> {
    type PairRightHere = PairRight<List<Then>>;
    fn pair_right_here(self, depth: usize, left: ElementKind) -> PairRight<List<Then>> {
        pair_right_after(self, depth, left)
    }
}

impl<Then> HoldsTexts for List<Then> {
    type PairRightHere = PairRight<Self>;
    fn pair_right_here(self, depth: usize, left: ElementKind) -> PairRight<Self> {
        pair_right_after(self, depth, left)
    }
}

impl<Then> HoldsTexts for PairRight<Then> {
    type PairRightHere = PairRight<Then>;
    fn pair_right_here(self, depth: usize, left: ElementKind) -> PairRight<Then> {
        pair_right_after(self, depth, left)
    }
}

impl<Place: HoldsTexts> HoldsTexts for PairLeft<Place> {
    type PairRightHere = LeftPairRight<Place::PairRightHere>;
    fn pair_right_here(mut self, depth: usize, left: ElementKind) -> LeftPairRight<Place::PairRightHere> {
        self.left = ElementKind::Pair;
        LeftPairRight { depth, left, then: self.after() }
    }
}

impl HoldsLists for Document {}

impl<Parent> HoldsLists for SectionElements<Parent> {}

impl<Place: HoldsLists + HoldsTexts> HoldsLists for PairLeft<Place> {}

impl<Then> HoldsLists for PairRight<Then> {}

impl<Then> HoldsLists for LeftPairRight<Then> {}

impl<Place: HoldsLists> CdnfWriter<Place> {
    /// A list: its first item next.
    pub fn list(mut self) -> CdnfWriter<EmptyList<Place::After>> {
        let depth = self.state.open(&mut self.written, ElementKind::List);
        let awaits_a_colon = self.state.list_awaits_a_colon();
        CdnfWriter { written: self.written, state: EmptyList { depth, last_dash: 0, awaits_a_colon, then: self.state.after() } }
    }
}

impl<Then> CdnfWriter<List<Then>> {
    /// The list ended: its last item's dash made two, on a pair's left
    /// left one. Or refused, the format having no way to write it: a
    /// list on a left ending in a list, whose pair the colon would pair
    /// instead; or any other ending on a left that is a pair, whose colon
    /// the two dashes would send past it.
    pub fn end_list(mut self) -> Result<CdnfWriter<Then>, CdnfError> {
        let written = &mut self.written;
        if self.state.awaits_a_colon {
            if written.list_ended_at == written.text.len() {
                return Err(written.refusal("a list on a pair's left can't end in another list".to_string()));
            }
        } else {
            if written.left_pair_colon > self.state.last_dash {
                return Err(written.refusal("a list can't end on an item holding a pair whose left is a pair: another item must follow".to_string()));
            }
            written.text.insert(self.state.last_dash, '-');
            written.list_ended_at = written.text.len();
        }
        Ok(CdnfWriter { written: self.written, state: self.state.then })
    }
}

impl HoldsSections for Document {
    type Subsections = DocumentSections;
    fn subsections(self) -> DocumentSections {
        DocumentSections
    }
}

impl HoldsSections for DocumentSections {
    type Subsections = Self;
    fn subsections(self) -> Self {
        self
    }
}

impl<Parent> HoldsSections for SectionElements<Parent> {
    type Subsections = SectionSubsections<Parent>;
    fn subsections(self) -> SectionSubsections<Parent> {
        SectionSubsections { parent: self.parent }
    }
}

impl<Parent> HoldsSections for SectionSubsections<Parent> {
    type Subsections = Self;
    fn subsections(self) -> Self {
        self
    }
}

impl<State: HoldsSections> CdnfWriter<State> {
    /// A section named `name`, one colon deeper: its elements next. Or
    /// refused: a name empty or of more than a line, none a section's
    /// line can hold, or needing quotes and ending in a backslash.
    pub fn section(mut self, name: impl Display) -> Result<CdnfWriter<SectionElements<State::Subsections>>, CdnfError> {
        let name = name.to_string();
        self.written.colons += 1;
        let colons = ":".repeat(self.written.colons);
        self.written.gap = Gap::BlankLine;
        self.written.start_line(0);
        self.written.text.push_str(&colons);
        if name.is_empty() || name.contains('\n') {
            return Err(self.written.refusal(format!("`{name}`: a section's name is one line, and not empty")));
        }
        self.written.push_text(&name)?;
        self.written.text.push_str(&colons);
        Ok(CdnfWriter { written: self.written, state: SectionElements { parent: self.state.subsections() } })
    }
}

impl<Parent> CdnfWriter<SectionElements<Parent>> {
    /// The section ended.
    pub fn end_section(mut self) -> CdnfWriter<Parent> {
        self.written.colons -= 1;
        CdnfWriter { written: self.written, state: self.state.parent }
    }
}

impl<Parent> CdnfWriter<SectionSubsections<Parent>> {
    /// The section ended.
    pub fn end_section(mut self) -> CdnfWriter<Parent> {
        self.written.colons -= 1;
        CdnfWriter { written: self.written, state: self.state.parent }
    }
}

impl CdnfWriter<Document> {
    /// The document written.
    pub fn finish(self) -> String {
        finished(self.written)
    }
}

impl CdnfWriter<DocumentSections> {
    /// The document written.
    pub fn finish(self) -> String {
        finished(self.written)
    }
}

/// `written`'s text, its last line ended.
fn finished(written: Written) -> String {
    let mut text = written.text;
    if !text.is_empty() {
        text.push('\n');
    }
    text
}
