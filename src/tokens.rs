//! The tokenizer ([`tokens`]): a text into its tokens, each with its
//! line -- the marks of the format, and the text between them. Comments
//! and the spaces at a line's start mean nothing, and are let go. A dash
//! is a mark only with a space or a line's end after it, a colon with one on
//! both its sides.
//! Every mark is ASCII, so what lies between two is whole UTF-8.

use crate::CdnfError;

/// What opens a comment, anywhere outside a quoted text.
pub(crate) const COMMENT_MARK: &str = "<:->";

/// What some editors put at a file's start, and which is let go there.
pub(crate) const BYTE_ORDER_MARK: char = '\u{feff}';

/// The colons around a section's name at the first level.
pub(crate) const FIRST_SECTION_COLONS: usize = 2;

/// Whether a word ends where `after` starts: a space, the line's end or a
/// comment there.
fn ends_a_word(after: &str) -> bool {
    after.is_empty() || after.starts_with(char::is_whitespace) || after.starts_with(COMMENT_MARK)
}

/// Whether `after` a quoted text comes a pair's colon: a space, the colon,
/// and a word ending past it.
fn a_pair_colon_follows(after: &str) -> bool {
    past_spaces(after).strip_prefix(':').is_some_and(|past| at_line_end(past) || after.starts_with(char::is_whitespace) && ends_a_word(past))
}

/// `text` past the spaces it starts with, a line's end being none.
fn past_spaces(text: &str) -> &str {
    text.trim_start_matches(|character: char| character.is_whitespace() && character != '\n')
}

/// Whether a line ends where `after` starts, spaces and a comment let go.
fn at_line_end(after: &str) -> bool {
    let after = past_spaces(after);
    after.is_empty() || after.starts_with('\n') || after.starts_with(COMMENT_MARK)
}

/// One token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Token {
    /// A line of a section's name between colons, as many on each side,
    /// two at the least: how deep the section is, and its name.
    SectionHeader {
        /// The colons on each side.
        colons: usize,
        /// The name.
        name: String,
    },
    /// A dash at a line's start: an item opens.
    Dash,
    /// Two dashes alone on a line: a list ends, or is empty after a colon
    /// still waiting for its right. With neither there, they are text.
    ListEnd,
    /// A colon that makes a pair.
    Colon,
    /// Text on one line between two marks, its ends' spaces let go.
    Text(String),
    /// A quoted text, its escapes read: right before a quote, two
    /// backslashes are one, and one left over makes that quote text.
    Quoted(String),
    /// One line's end between two lines with something on them.
    LineEnd,
    /// Empty lines, one or more, between two lines with something on
    /// them: a line of a comment alone is no line at all.
    BlankLine,
}

/// A token, and the line it starts on, counted from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Located {
    /// The token.
    pub(crate) token: Token,
    /// Its line.
    pub(crate) line: usize,
}

/// The tokens of `text`, in order, a byte order mark at its start let
/// go: or the first thing wrong in it, a section's line not right.
pub(crate) fn tokens(text: &str) -> Result<Vec<Located>, CdnfError> {
    let text = text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text);
    let mut tokenizer = Tokenizer { text, at: 0, line: 1, tokens: Vec::new() };
    tokenizer.read_all()?;
    part_pairs(&mut tokenizer.tokens);
    Ok(tokenizer.tokens)
}

/// A line that is a pair starts a new element, so the line end before it is
/// made a blank line. Any other line goes on with the text above.
fn part_pairs(tokens: &mut [Located]) {
    let mut at = 0;
    while at < tokens.len() {
        let end = at + tokens[at..].iter().take_while(|located| !matches!(located.token, Token::LineEnd | Token::BlankLine)).count();
        let is_a_pair = tokens[at..end].iter().any(|located| located.token == Token::Colon);
        if at > 0 && is_a_pair && matches!(tokens[at].token, Token::Text(_)) {
            tokens[at - 1].token = Token::BlankLine;
        }
        at = end + 1;
    }
}

/// A text being tokenized.
struct Tokenizer<'text> {
    /// The text.
    text: &'text str,
    /// The byte read next.
    at: usize,
    /// Its line, counted from 1.
    line: usize,
    /// The tokens made so far.
    tokens: Vec<Located>,
}

impl Tokenizer<'_> {
    /// The byte read next, if the text has not ended.
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    /// `token`, starting on the line read.
    fn push(&mut self, token: Token) {
        self.tokens.push(Located { token, line: self.line });
    }

    /// `what` is wrong on `line`.
    fn refused<T>(line: usize, what: impl Into<String>) -> Result<T, CdnfError> {
        Err(CdnfError { line, what: what.into() })
    }

    /// How many of `byte` come here, one after another.
    fn run_of(&self, byte: u8) -> usize {
        self.text.as_bytes()[self.at..].iter().take_while(|&&next| next == byte).count()
    }

    /// Past the spaces up to the next mark or the line's end.
    fn skip_spaces(&mut self) {
        let rest = &self.text[self.at..];
        self.at += rest.len() - past_spaces(rest).len();
    }

    /// Whether a comment starts here.
    fn at_comment(&self) -> bool {
        self.text.as_bytes()[self.at..].starts_with(COMMENT_MARK.as_bytes())
    }

    /// Past a comment, if one starts here, up to its line's end.
    fn skip_comment(&mut self) {
        if self.at_comment() {
            while !matches!(self.peek(), None | Some(b'\n')) {
                self.at += 1;
            }
        }
    }

    /// Whether a colon here makes a pair: the last thing on its line, or a
    /// space on both its sides. One of several in a row never does.
    fn at_pair_colon(&self) -> bool {
        if self.peek() != Some(b':') {
            return false;
        }
        let (before, after) = (&self.text[..self.at], &self.text[self.at + 1..]);
        let after_a_space = !before.ends_with(|last: char| !last.is_whitespace());
        !before.ends_with(':') && (at_line_end(after) || after_a_space && ends_a_word(after))
    }

    /// Whether colons here, two or more, end a word, which closes a section's
    /// name.
    fn at_closing_colons(&self) -> bool {
        let colons = self.run_of(b':');
        colons >= FIRST_SECTION_COLONS && ends_a_word(&self.text[self.at + colons..])
    }

    /// What comes after the closing quote of the quote here: nothing if it
    /// never closes.
    fn after_closing_quote(&self) -> Option<&str> {
        let bytes = self.text.as_bytes();
        let mut closing = self.at + 1;
        while bytes.get(closing)? != &b'"' {
            let backslashes = bytes[closing..].iter().take_while(|&&byte| byte == b'\\').count();
            let escapes_a_quote = backslashes % 2 == 1 && bytes.get(closing + backslashes) == Some(&b'"');
            closing += backslashes.max(1) + usize::from(escapes_a_quote);
        }
        Some(&self.text[closing + 1..])
    }

    /// Whether the quote here opens a quoted text: it closes, and its line
    /// ends after it, or a pair's colon follows. Else it is text.
    fn at_quoted_element(&self) -> bool {
        self.after_closing_quote().is_some_and(|after| at_line_end(after) || a_pair_colon_follows(after))
    }

    /// Whether the quote here opens a quoted name: it closes, and the
    /// section's closing colons follow.
    fn at_quoted_name(&self) -> bool {
        self.after_closing_quote().is_some_and(|after| past_spaces(after).starts_with(':') && ends_a_word(past_spaces(after).trim_start_matches(':')))
    }

    /// Whether the colons here, the first of their line, open a section's
    /// name: two or more, and as many or not, two or more close one on the
    /// line. Else they are text.
    fn opens_a_section(&self) -> bool {
        let colons = self.run_of(b':');
        let rest = past_spaces(&self.text[self.at + colons..]);
        let line = rest.split('\n').next().unwrap_or(rest);
        let line = &line[..line.find(COMMENT_MARK).unwrap_or(line.len())];
        let closes = line.split(char::is_whitespace).any(|word| word.trim_end_matches(':').len() + FIRST_SECTION_COLONS <= word.len());
        let quoted = Self { text: rest, at: 0, line: 1, tokens: Vec::new() };
        colons >= FIRST_SECTION_COLONS && (closes || rest.starts_with('"') && quoted.at_quoted_name())
    }

    /// The mark that the dashes here, the first of their line, are: one
    /// opens an item, two with nothing after them end a list. Any others are
    /// text.
    fn dash_mark(&self) -> Option<Token> {
        let dashes = self.run_of(b'-');
        let after = &self.text[self.at + dashes..];
        match dashes {
            1 if ends_a_word(after) => Some(Token::Dash),
            2 if at_line_end(after) => Some(Token::ListEnd),
            _ => None,
        }
    }

    /// Whether an element may start here: a quote opens a quoted text
    /// only there -- at the text's start, or after a blank line, a
    /// section's line, a dash or a colon, line ends between let be, on the
    /// line after a quoted text, or as the left of a line that is a pair.
    fn element_may_start(&self) -> bool {
        let mut before = self.tokens.iter().rev().map(|located| &located.token);
        if before.next() == Some(&Token::LineEnd) {
            let on_one_line = |after: &str| !self.text[self.at..self.text.len() - after.len()].contains('\n');
            let pairs = || self.after_closing_quote().is_some_and(|after| a_pair_colon_follows(after) && on_one_line(after));
            if matches!(before.next(), Some(Token::Quoted(_))) || pairs() {
                return true;
            }
        }
        let last_mark = self.tokens.iter().rev().map(|located| &located.token).find(|&token| *token != Token::LineEnd);
        matches!(last_mark, None | Some(Token::BlankLine | Token::SectionHeader { .. } | Token::Dash | Token::ListEnd | Token::Colon))
    }

    /// Whether the last line ended with a pair's right on its colon's line: a
    /// text there is of one line, and what follows is a new element.
    fn a_right_ended(&self) -> bool {
        matches!(self.tokens.as_slice(), [.., Located { token: Token::Colon, .. }, Located { token: Token::Text(_), .. }])
    }

    /// Every line, one after another: each line with something on it
    /// after the first parted from the one before by a line end, or a
    /// blank line if any line between was empty -- one of a comment alone
    /// not counted -- or if the one before ended a pair's right.
    fn read_all(&mut self) -> Result<(), CdnfError> {
        let (mut anything_yet, mut empty_between) = (false, 0);
        while self.peek().is_some() {
            self.skip_spaces();
            let comment_began = self.at;
            self.skip_comment();
            let only_a_comment = self.at != comment_began;
            match self.peek() {
                None => break,
                Some(b'\n') => {
                    empty_between += usize::from(anything_yet && !only_a_comment);
                    self.at += 1;
                    self.line += 1;
                    continue;
                }
                Some(_) => {}
            }
            if anything_yet {
                let goes_on = empty_between == 0 && !self.a_right_ended();
                self.push(if goes_on { Token::LineEnd } else { Token::BlankLine });
            }
            (anything_yet, empty_between) = (true, 0);
            self.read_line()?;
        }
        Ok(())
    }

    /// One line with something on it, from its first mark to past its
    /// line's end: a section's line, two colons or more opening it -- or its tokens, its dashes
    /// first, if it starts with a mark of them.
    fn read_line(&mut self) -> Result<(), CdnfError> {
        let colons = self.run_of(b':');
        if self.opens_a_section() {
            self.section_header()?;
        } else if let Some(mark) = self.dash_mark() {
            self.at += self.run_of(b'-');
            self.push(mark);
        } else if colons >= FIRST_SECTION_COLONS {
            self.at += colons;
            let run = self.text_run();
            self.push(Token::Text(format!("{}{run}", ":".repeat(colons))));
        }
        loop {
            self.skip_spaces();
            self.skip_comment();
            match self.peek() {
                None => return Ok(()),
                Some(b'\n') => {
                    self.at += 1;
                    self.line += 1;
                    return Ok(());
                }
                Some(b':') if self.at_pair_colon() => {
                    self.push(Token::Colon);
                    self.at += 1;
                }
                Some(b'"') if self.element_may_start() && self.at_quoted_element() => {
                    let opened_on = self.line;
                    let quoted = self.quoted();
                    self.tokens.push(Located { token: Token::Quoted(quoted), line: opened_on });
                }
                Some(_) => {
                    let run = self.text_run();
                    self.push(Token::Text(run));
                }
            }
        }
    }

    /// A section's line: its name a text like any other, quoted or
    /// plain, as many colons closing it as open it, then the line's end.
    fn section_header(&mut self) -> Result<(), CdnfError> {
        let colons = self.run_of(b':');
        self.at += colons;
        self.skip_spaces();
        let line = self.line;
        let name = if self.peek() == Some(b'"') && self.at_quoted_name() { self.quoted() } else { self.text_up_to(Self::at_closing_colons) };
        self.skip_spaces();
        let closing = self.run_of(b':');
        if closing != colons {
            return Self::refused(self.line, format!("a section opened with {colons} colons and closed with {closing}"));
        }
        if name.is_empty() || name.contains('\n') {
            return Self::refused(line, "a section's name is one line, and not empty");
        }
        self.at += closing;
        self.skip_spaces();
        self.skip_comment();
        if !matches!(self.peek(), None | Some(b'\n')) {
            return Self::refused(self.line, "nothing comes after a section's closing colons");
        }
        self.push(Token::SectionHeader { colons, name });
        Ok(())
    }

    /// Text up to the next mark or the line's end, its ends' spaces let
    /// go: a quote within it is text.
    fn text_run(&mut self) -> String {
        self.text_up_to(Self::at_pair_colon)
    }

    /// Text up to where `stops` says, a comment or the line's end, its
    /// ends' spaces let go.
    fn text_up_to(&mut self, stops: fn(&Self) -> bool) -> String {
        let run_began = self.at;
        while !matches!(self.peek(), None | Some(b'\n')) && !stops(self) && !self.at_comment() {
            self.at += 1;
        }
        self.text[run_began..self.at].trim_end().to_string()
    }

    /// A quoted text: what lies between its quotes as written, line ends
    /// and marks with it, but its escapes, and carriage returns before a
    /// line's end.
    fn quoted(&mut self) -> String {
        self.at += 1;
        let mut quoted = Vec::new();
        loop {
            match self.peek() {
                None | Some(b'"') => break,
                Some(b'\\') => {
                    let backslashes = self.run_of(b'\\');
                    self.at += backslashes;
                    let before_a_quote = self.peek() == Some(b'"');
                    quoted.extend(std::iter::repeat_n(b'\\', if before_a_quote { backslashes / 2 } else { backslashes }));
                    if before_a_quote && backslashes % 2 == 1 {
                        quoted.push(b'"');
                        self.at += 1;
                    }
                    continue;
                }
                Some(b'\n') => {
                    self.line += 1;
                    while quoted.pop_if(|byte| *byte == b'\r').is_some() {}
                    quoted.push(b'\n');
                }
                Some(byte) => quoted.push(byte),
            }
            self.at += 1;
        }
        self.at += 1;
        String::from_utf8_lossy(&quoted).into_owned()
    }
}
