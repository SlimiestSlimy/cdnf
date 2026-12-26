//! The parser ([`parse`]): a text's tokens ([`crate::tokens`]) made into
//! its sections and their elements.

use crate::tokens::{tokens, Located, Token, FIRST_SECTION_COLONS};
use crate::{CdnfError, Document, Element, Section};

/// How deep elements may nest: past it, the stack would run out, reading
/// them or letting them go, on a text anyone can write.
const DEEPEST_NESTING: usize = 1000;

/// `text` read as a document: or the first thing wrong in it.
pub fn parse(text: &str) -> Result<Document, CdnfError> {
    let mut parser = Parser { tokens: tokens(text)?, next: 0, depth: 0, height: 1, open_lists: 0 };
    let elements = parser.elements()?;
    let sections = parser.sections(FIRST_SECTION_COLONS)?;
    debug_assert!(parser.peek().is_none(), "every section read, every token read");
    Ok(Document { elements, sections })
}

/// A text's tokens being parsed.
struct Parser {
    /// The tokens.
    tokens: Vec<Located>,
    /// The token read next.
    next: usize,
    /// How deep the element being read is.
    depth: usize,
    /// How many levels the element last read has, itself the first.
    height: usize,
    /// The lists being read, each inside the one before.
    open_lists: usize,
}

impl Parser {
    /// The token read next, if any is left.
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.next).map(|located| &located.token)
    }

    /// The token read next, taken.
    fn take(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.next).map(|located| located.token.clone());
        self.next += 1;
        token
    }

    /// `what` is wrong at the token read next -- or at the last, past them all.
    fn refused<T>(&self, what: impl Into<String>) -> Result<T, CdnfError> {
        let line = self.tokens.get(self.next).or(self.tokens.last()).map_or(1, |located| located.line);
        Err(CdnfError { line, what: what.into() })
    }

    /// Past the line ends and blank lines up to what comes next.
    fn skip_line_ends(&mut self) {
        while matches!(self.peek(), Some(Token::LineEnd | Token::BlankLine)) {
            self.next += 1;
        }
    }

    /// The element read holds others, the highest of them of `highest` levels:
    /// or is refused, if they go past the deepest. What a colon makes a left
    /// goes deeper only then.
    fn hold(&mut self, highest: usize) -> Result<(), CdnfError> {
        self.height = highest + 1;
        self.nested_to(self.depth.max(1) + highest)
    }

    /// Refused, if `level` is past the deepest.
    fn nested_to(&self, level: usize) -> Result<(), CdnfError> {
        if level > DEEPEST_NESTING {
            return self.refused(format!("elements nested more than {DEEPEST_NESTING} deep"));
        }
        Ok(())
    }

    /// The elements up to the next section, or the end: a colon after
    /// one, starting a line, pairs it.
    fn elements(&mut self) -> Result<Vec<Element>, CdnfError> {
        let mut elements = Vec::new();
        loop {
            self.skip_line_ends();
            if matches!(self.peek(), None | Some(Token::SectionHeader { .. })) {
                return Ok(elements);
            }
            let mut element = self.element()?;
            while self.colon_next() {
                self.next += 1;
                element = self.pair_of(element)?;
            }
            elements.push(element);
        }
    }

    /// Whether a colon comes after the token next, line ends between let be.
    fn a_colon_follows(&self) -> bool {
        let mut after = self.tokens[self.next + 1..].iter().map(|located| &located.token);
        after.find(|token| !matches!(token, Token::LineEnd | Token::BlankLine)) == Some(&Token::Colon)
    }

    /// Whether a colon comes next, past the line ends before it.
    fn colon_next(&mut self) -> bool {
        self.skip_line_ends();
        self.peek() == Some(&Token::Colon)
    }

    /// The next element, line ends before it let be: a list, a quoted
    /// text, a text body, an empty list if two dashes and then a colon come, or an
    /// empty text if a colon comes first -- paired
    /// with the element after it if a colon follows.
    fn element(&mut self) -> Result<Element, CdnfError> {
        self.depth += 1;
        self.nested_to(self.depth)?;
        let element = self.element_here();
        self.depth -= 1;
        element
    }

    /// The next element, a level in.
    fn element_here(&mut self) -> Result<Element, CdnfError> {
        self.skip_line_ends();
        self.height = 1;
        let first = match self.peek() {
            None | Some(Token::SectionHeader { .. }) => unreachable!("elements stop at them, pairs and items check"),
            Some(Token::Colon) => Element::Text(String::new()),
            Some(Token::Dash) => return self.list(),
            Some(Token::ListEnd) if self.a_colon_follows() => {
                self.next += 1;
                self.skip_line_ends();
                Element::List(Vec::new())
            }
            Some(Token::Quoted(_)) => {
                let Some(Token::Quoted(quoted)) = self.take() else { unreachable!("peeked") };
                Element::Text(quoted)
            }
            Some(Token::Text(_) | Token::ListEnd) => self.text_body(),
            Some(Token::LineEnd | Token::BlankLine) => unreachable!("line ends skipped"),
        };
        if self.peek() != Some(&Token::Colon) {
            return Ok(first);
        }
        self.next += 1;
        self.pair_of(first)
    }

    /// `left` paired with the next element: an empty list if two dashes
    /// come, an empty text if nothing does. The pair is the left of another
    /// if its right is a list that two dashes ended, and a colon comes next.
    fn pair_of(&mut self, mut left: Element) -> Result<Element, CdnfError> {
        loop {
            let left_height = self.height;
            self.skip_line_ends();
            self.height = 1;
            let right = match self.peek() {
                None | Some(Token::SectionHeader { .. } | Token::Colon) => Element::Text(String::new()),
                Some(Token::ListEnd) => {
                    self.next += 1;
                    Element::List(Vec::new())
                }
                Some(_) => self.element()?,
            };
            let right_is_list = matches!(right, Element::List(_));
            left = Element::Pair(Box::new(left), Box::new(right));
            self.hold(left_height.max(self.height))?;
            if !right_is_list || !self.colon_next() {
                return Ok(left);
            }
            self.next += 1;
        }
    }

    /// A list: a dash and the element after it on its line, an empty text
    /// if none is, an item each, blank lines between let be. Two dashes end
    /// it, so the list around it goes on; so does whatever is no item, and a
    /// colon next pairs it.
    fn list(&mut self) -> Result<Element, CdnfError> {
        let (mut items, mut highest) = (Vec::new(), 1);
        self.open_lists += 1;
        while self.peek() == Some(&Token::Dash) {
            self.next += 1;
            self.height = 1;
            let empty = matches!(self.peek(), None | Some(Token::LineEnd | Token::BlankLine));
            items.push(if empty { Element::Text(String::new()) } else { self.element()? });
            highest = highest.max(self.height);
            self.skip_line_ends();
        }
        self.open_lists -= 1;
        self.hold(highest)?;
        let list = Element::List(items);
        match self.peek() {
            Some(Token::ListEnd) => self.next += 1,
            Some(Token::Colon) => {
                self.next += 1;
                return self.pair_of(list);
            }
            _ => {}
        }
        Ok(list)
    }

    /// The line of text at token `at`, if it is one: a text, or two dashes with no list to end.
    fn text_line(&self, at: usize) -> Option<&str> {
        match self.tokens.get(at).map(|located| &located.token) {
            Some(Token::Text(text)) => Some(text),
            Some(Token::ListEnd) if self.open_lists == 0 => Some("--"),
            _ => None,
        }
    }

    /// A text body: the texts of its lines, joined by line ends -- until
    /// a blank line, a list's mark, a section, a colon or the end.
    fn text_body(&mut self) -> Element {
        let mut body = String::new();
        while let Some(line) = self.text_line(self.next) {
            body.push_str(line);
            self.next += 1;
            if self.peek() != Some(&Token::LineEnd) || self.text_line(self.next + 1).is_none() {
                break;
            }
            body.push('\n');
            self.next += 1;
        }
        Element::Text(body)
    }

    /// The sections of `depth` colons from here, each with its elements
    /// and its sections of one colon more, until one of fewer colons or
    /// the end.
    fn sections(&mut self, depth: usize) -> Result<Vec<Section>, CdnfError> {
        let mut sections = Vec::new();
        loop {
            self.skip_line_ends();
            let Some(&Token::SectionHeader { colons, .. }) = self.peek() else {
                return Ok(sections);
            };
            if colons < depth {
                return Ok(sections);
            }
            if colons > depth {
                return self.refused(format!("a section of {colons} colons, and no section of {} open", colons - 1));
            }
            let Some(Token::SectionHeader { name, .. }) = self.take() else { unreachable!("peeked") };
            let elements = self.elements()?;
            let subsections = self.sections(depth + 1)?;
            sections.push(Section { name, elements, sections: subsections });
        }
    }
}
