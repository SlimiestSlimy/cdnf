//! The parser ([`parse`]): a text's tokens ([`crate::tokens`]) made into
//! its sections and their elements.

use crate::tokens::{tokens, Located, Token, FIRST_SECTION_COLONS};
use crate::{CdnfError, Document, Element, Section};

/// How deep elements may nest: past it, the stack would run out, reading
/// them or letting them go, on a text anyone can write.
const DEEPEST_NESTING: usize = 1000;

/// `text` read as a document: or the first thing wrong in it.
pub fn parse(text: &str) -> Result<Document, CdnfError> {
    let mut parser = Parser { tokens: tokens(text)?, next: 0, depth: 0 };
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

    /// One level deeper: or refused, past the deepest.
    fn nest(&mut self) -> Result<(), CdnfError> {
        self.depth += 1;
        if self.depth > DEEPEST_NESTING {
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
            let (mut element, depth) = (self.element(false)?, self.depth);
            while self.colon_next() {
                self.next += 1;
                self.nest()?;
                element = self.pair_of(element, false)?;
            }
            self.depth = depth;
            elements.push(element);
        }
    }

    /// Whether a colon comes next, past the line ends before it.
    fn colon_next(&mut self) -> bool {
        self.skip_line_ends();
        self.peek() == Some(&Token::Colon)
    }

    /// The next element, line ends before it let be: a list, a quoted
    /// text, a text body or an empty text if a colon comes first -- paired
    /// with the element after it if a
    /// colon follows. In a list's last item, `leaves_colons`: a colon
    /// next passes the list that ends here.
    fn element(&mut self, leaves_colons: bool) -> Result<Element, CdnfError> {
        self.nest()?;
        let element = self.element_here(leaves_colons);
        self.depth -= 1;
        element
    }

    /// The next element, a level in.
    fn element_here(&mut self, leaves_colons: bool) -> Result<Element, CdnfError> {
        self.skip_line_ends();
        let first = match self.peek() {
            None | Some(Token::SectionHeader { .. }) => unreachable!("elements stop at them, pairs and items check"),
            Some(Token::Colon) => Element::Text(String::new()),
            Some(Token::Dash | Token::LastDash) => return self.list(),
            Some(Token::Quoted(_)) => {
                let Some(Token::Quoted(quoted)) = self.take() else { unreachable!("peeked") };
                Element::Text(quoted)
            }
            Some(Token::Text(_)) => self.text_body(),
            Some(Token::LineEnd | Token::BlankLine) => unreachable!("line ends skipped"),
        };
        if self.peek() != Some(&Token::Colon) {
            return Ok(first);
        }
        self.next += 1;
        self.pair_of(first, leaves_colons)
    }

    /// `left` paired with the next element, an empty text if no text or
    /// list comes -- and the pair the left of
    /// another, if that element is a list that ended by its last item, and
    /// a colon next passed it, unless `leaves_colons`.
    fn pair_of(&mut self, left: Element, leaves_colons: bool) -> Result<Element, CdnfError> {
        self.skip_line_ends();
        let nothing_right = matches!(self.peek(), None | Some(Token::SectionHeader { .. } | Token::Colon));
        let right = if nothing_right { Element::Text(String::new()) } else { self.element(leaves_colons)? };
        let right_is_list = matches!(right, Element::List(_));
        let pair = Element::Pair(Box::new(left), Box::new(right));
        if !right_is_list || leaves_colons || !self.colon_next() {
            return Ok(pair);
        }
        self.next += 1;
        self.nest()?;
        let paired = self.pair_of(pair, false);
        self.depth -= 1;
        paired
    }

    /// A list: a dash and the element after it on its line, an empty
    /// text if none is, an item each, while a dash follows the last -- blank lines between let be
    /// -- until the item of two dashes, its last: so a list nested in an
    /// item ends, and the one it is in goes on. Without one, a colon
    /// next ends the list too, and pairs it.
    fn list(&mut self) -> Result<Element, CdnfError> {
        let mut items = Vec::new();
        while let Some(dash @ (Token::Dash | Token::LastDash)) = self.peek() {
            let last_item = *dash == Token::LastDash;
            self.next += 1;
            let empty = matches!(self.peek(), None | Some(Token::LineEnd | Token::BlankLine));
            items.push(if empty { Element::Text(String::new()) } else { self.element(last_item)? });
            if last_item {
                break;
            }
            if self.colon_next() {
                self.next += 1;
                return self.pair_of(Element::List(items), false);
            }
        }
        Ok(Element::List(items))
    }

    /// A text body: the texts of its lines, joined by line ends -- until
    /// a blank line, a dash, a section, a colon or the end.
    fn text_body(&mut self) -> Element {
        let mut body = String::new();
        while let Some(Token::Text(line_text)) = self.peek() {
            body.push_str(line_text);
            self.next += 1;
            match (self.peek(), self.tokens.get(self.next + 1).map(|located| &located.token)) {
                (Some(Token::LineEnd), Some(Token::Text(_))) => {
                    body.push('\n');
                    self.next += 1;
                }
                _ => break,
            }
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
