//! The writer ([`CdnfWriter`]): a document written as it is built, by a
//! typestate builder -- each state offers only what may come next there,
//! so whatever it writes parses back as it was built. No pair without its
//! two sides, no element after a section's subsections.
//!
//! A text is written plain where it reads back as it is, quoted where
//! not; a list's items a dash a line, two dashes on a line of their own at
//! its end; everything on a pair's right but a text a step deeper.
//!
//! [`pair`](CdnfWriter::pair) takes the next two elements as its sides, any
//! elements, and is done. A left that is no text has its colon start the
//! next line.
//!
//! Any text can be written, but not every section's name ([`CdnfError`]):
//! none that is empty or of more than a line. And what ends a list, where the colon
//! after it would read as another's, or where an empty one can't be. So each
//! returns a [`Result`], for `?` before the next call.

use crate::tokens::{BYTE_ORDER_MARK, COMMENT_MARK, FIRST_SECTION_COLONS};
use crate::CdnfError;
use std::fmt::Display;

/// A step of indentation: for the eye alone -- the parser lets spaces at
/// a line's start be.
const INDENTATION: &str = "    ";

/// Whether `text` must be quoted to read back as it is: a quote first --
/// one later is text -- or a byte order mark, a comment's mark in it, or a
/// line of it empty, with spaces at an end, starting with two colons or an
/// item's dash, two dashes alone, or with a colon that makes a pair, alone
/// between spaces or the last on the line.
fn needs_quotes(text: &str) -> bool {
    let is_a_lists_mark = |line: &str| line == "--" || line.strip_prefix('-').is_some_and(|after| after.is_empty() || after.starts_with(char::is_whitespace));
    let makes_a_pair = |line: &str| line.split(char::is_whitespace).any(|word| word == ":") || line.ends_with(':') && !line.ends_with("::");
    text.starts_with(['"', BYTE_ORDER_MARK]) || text.contains(COMMENT_MARK) || text.split('\n').any(|line| line.is_empty() || line.trim() != line || line.starts_with("::") || is_a_lists_mark(line) || makes_a_pair(line))
}

/// `text`, the backslashes it ends with doubled: a quote comes next.
fn doubled_at_the_end(text: &str) -> String {
    let backslashes = text.len() - text.trim_end_matches('\\').len();
    text.to_string() + &"\\".repeat(backslashes)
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
        /// Whether the next text is a pair's left: over several lines, its last
        /// would read as a pair of its own.
        pub(super) on_a_left: bool,
        /// Whether the text written next is a pair's right, on its colon's line.
        pub(super) on_a_right: bool,
        /// What parts the next line from the last.
        pub(super) gap: Gap,
        /// The colons of the section open: one short of the first's before any.
        pub(super) colons: usize,
        /// The steps the line written last is in: a plain text's later
        /// lines follow it.
        pub(super) line_depth: usize,
        /// Where the text was when a list last ended by its two dashes.
        pub(super) list_ended_at: usize,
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

    /// What a list ends with.
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum ListEnd {
        /// Its two dashes.
        Dashes,
        /// Its two dashes, which can come right after the colon before it: it
        /// may be empty.
        DashesOrEmpty,
        /// The colon of the pair it is the left of, after its two dashes if
        /// it is empty or its last item ends in a list.
        Colon,
        /// The colon alone, its pair another's right: after two dashes, the
        /// colon would pair that other.
        ColonAlone,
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
        /// What a list here ends with.
        fn list_end(&self) -> ListEnd {
            ListEnd::Dashes
        }
        /// What a list on the left of a pair here ends with.
        fn left_list_end(&self) -> ListEnd {
            ListEnd::Colon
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

use own::{ElementKind, ElementPlace, HoldsLists, HoldsSections, HoldsTexts, ListEnd, Written};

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
    }

    /// The two dashes that end a list, `depth` steps in.
    fn push_list_end(&mut self, depth: usize) {
        self.start_line(depth);
        self.text.push_str("--");
        self.list_ended_at = self.text.len();
    }

    /// `text`, plain -- its later lines as deep as its first, all of them
    /// below the colon if a pair's right -- or quoted.
    fn push_text(&mut self, text: &str) -> Result<(), CdnfError> {
        let many_lines = text.contains('\n');
        let (on_a_left, on_a_right) = (std::mem::take(&mut self.on_a_left), std::mem::take(&mut self.on_a_right));
        if !needs_quotes(text) && !(on_a_left && many_lines) {
            if on_a_right && many_lines {
                self.text.pop();
                self.start_line(self.line_depth + 1);
            }
            self.text.push_str(&text.replace('\n', &format!("\n{}", INDENTATION.repeat(self.line_depth))));
            return Ok(());
        }
        self.push_quoted(text)
    }

    /// `text` in quotes, a backslash before each quote of it, and one more
    /// for each backslash right before a quote or the end.
    fn push_quoted(&mut self, text: &str) -> Result<(), CdnfError> {
        self.text.push_str(&format!("\"{}\"", text.split('"').map(doubled_at_the_end).collect::<Vec<_>>().join("\\\"")));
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

/// A list of no item yet: only a pair's right may stay one.
pub struct EmptyList<Then> {
    /// The steps its items are in.
    depth: usize,
    /// What it ends with.
    end: ListEnd,
    /// The state once it ends.
    then: Then,
}

/// A list of an item or more, that may end.
pub struct List<Then> {
    /// The steps its items are in.
    depth: usize,
    /// What it ends with.
    end: ListEnd,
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
        Self { written: Written { text: String::new(), on_a_left: false, on_a_right: false, gap: Gap::LineEnd, colons: FIRST_SECTION_COLONS - 1, line_depth: 0, list_ended_at: 0 }, state: Document }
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

/// An item's dash, on a line of its own, `depth` steps in.
fn open_item(written: &mut Written, depth: usize) -> usize {
    written.start_line(depth);
    written.text.push_str("- ");
    depth
}

impl<Then> ElementPlace for EmptyList<Then> {
    type After = List<Then>;
    fn open(&mut self, written: &mut Written, _kind: ElementKind) -> usize {
        open_item(written, self.depth)
    }
    fn after(self) -> List<Then> {
        List { depth: self.depth, end: self.end, then: self.then }
    }
}

impl<Then> ElementPlace for List<Then> {
    type After = Self;
    fn open(&mut self, written: &mut Written, _kind: ElementKind) -> usize {
        open_item(written, self.depth)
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
        written.on_a_left = matches!(kind, ElementKind::Text);
        self.depth
    }
    fn after(self) -> Place::PairRightHere {
        self.place.pair_right_here(self.depth, self.left)
    }
    fn list_end(&self) -> ListEnd {
        self.place.left_list_end()
    }
    fn left_list_end(&self) -> ListEnd {
        self.place.left_list_end()
    }
}

impl<Then> ElementPlace for PairRight<Then> {
    type After = Then;
    fn open(&mut self, written: &mut Written, kind: ElementKind) -> usize {
        written.push_pair_colon(self.left, self.depth);
        match kind {
            ElementKind::Text => {
                written.text.push(' ');
                written.on_a_right = true;
                self.depth
            }
            ElementKind::Pair => {
                written.start_line(self.depth + 1);
                self.depth + 1
            }
            ElementKind::List => self.depth + 1,
        }
    }
    fn after(self) -> Then {
        self.then
    }
    fn list_end(&self) -> ListEnd {
        ListEnd::DashesOrEmpty
    }
    fn left_list_end(&self) -> ListEnd {
        ListEnd::ColonAlone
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
    fn list_end(&self) -> ListEnd {
        ListEnd::DashesOrEmpty
    }
}

impl<Place: HoldsTexts> CdnfWriter<Place> {
    /// A text, written plain or quoted as it needs.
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
        let end = self.state.list_end();
        CdnfWriter { written: self.written, state: EmptyList { depth, end, then: self.state.after() } }
    }
}

impl<Then> CdnfWriter<EmptyList<Then>> {
    /// The list ended, empty. Or refused, the format having no way to write
    /// it: outside of a pair, or on the left of one that is another's right.
    pub fn end_list(mut self) -> Result<CdnfWriter<Then>, CdnfError> {
        match self.state.end {
            ListEnd::DashesOrEmpty | ListEnd::Colon => {}
            ListEnd::Dashes => return Err(self.written.refusal("an empty list outside of a pair can't be written".to_string())),
            ListEnd::ColonAlone => return Err(self.written.refusal("an empty list on the left of a pair that is another's right can't be written".to_string())),
        }
        self.written.push_list_end(self.state.depth);
        Ok(CdnfWriter { written: self.written, state: self.state.then })
    }
}

impl<Then> CdnfWriter<List<Then>> {
    /// The list ended, by its two dashes, or on a pair's left by the colon
    /// after it. Or refused, the format having no way to write it: a list
    /// ending in a list, on the left of a pair that is another's right.
    pub fn end_list(mut self) -> Result<CdnfWriter<Then>, CdnfError> {
        let ends_in_a_list = self.written.list_ended_at == self.written.text.len();
        match self.state.end {
            ListEnd::Colon | ListEnd::ColonAlone if !ends_in_a_list => {}
            ListEnd::ColonAlone => return Err(self.written.refusal("a list ending in a list, on the left of a pair that is another's right, can't be written".to_string())),
            _ => self.written.push_list_end(self.state.depth),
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
    /// line can hold.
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
        // A colon at the name's start would count as one of the header's.
        if name.starts_with(':') {
            self.written.text.push(' ');
        }
        // Colons that end a word in the name would close it.
        if name.split(char::is_whitespace).any(|word| word.ends_with("::")) || name.ends_with(':') {
            self.written.push_quoted(&name)?;
        } else {
            self.written.push_text(&name)?;
        }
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
