//! The tokenizer ([`tokens`]): a text into its tokens, each with its
//! line -- the marks of the format, and the text between them. Comments
//! and the spaces at a line's start mean nothing, and are let go. A colon
//! or a dash is a mark only with a space or a line's end after it.
//! Every mark is ASCII, so what lies between two is whole UTF-8.

use crate::CdnfError;

/// What opens a comment, anywhere outside a quoted text.
pub(crate) const COMMENT_MARK: &str = "<:->";

/// The colons around a section's name at the first level.
pub(crate) const FIRST_SECTION_COLONS: usize = 2;

/// Whether a word ends where `after` starts: a space, the line's end or a
/// comment there.
fn ends_a_word(after: &str) -> bool {
    after.is_empty() || after.starts_with(char::is_whitespace) || after.starts_with(COMMENT_MARK)
}

/// Whether `rest` of a line starts with a colon that makes a pair: a word
/// ending past it, and the line's first, or its last with nothing after it.
fn starts_with_pair_colon(rest: &str, paired: bool) -> bool {
    rest.strip_prefix(':').is_some_and(|after| ends_a_word(after) && (!paired || at_line_end(after)))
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
    /// Two dashes at a line's start: a list's last item opens.
    LastDash,
    /// A colon that makes a pair.
    Colon,
    /// Text on one line between two marks, its ends' spaces let go.
    Text(String),
    /// A quoted text, its escapes read: `\"` a quote.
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
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut tokenizer = Tokenizer { text, at: 0, line: 1, paired: false, tokens: Vec::new() };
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
        if at > 0 && is_a_pair && matches!(tokens[at].token, Token::Text(_) | Token::Quoted(_)) {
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
    /// Whether the line read has its pair's colon already.
    paired: bool,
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

    /// Whether a colon here makes a pair.
    fn at_pair_colon(&self) -> bool {
        self.peek() == Some(b':') && starts_with_pair_colon(&self.text[self.at..], self.paired)
    }

    /// Whether colons here end a word, which closes a section's name.
    fn at_closing_colons(&self) -> bool {
        let colons = self.run_of(b':');
        colons > 0 && ends_a_word(&self.text[self.at + colons..])
    }

    /// What comes after the closing quote of the quote here, spaces let
    /// go: nothing if it never closes.
    fn after_closing_quote(&self) -> Option<&str> {
        let bytes = self.text.as_bytes();
        let mut closing = self.at + 1;
        while bytes.get(closing)? != &b'"' {
            closing += if bytes[closing] == b'\\' && bytes.get(closing + 1) == Some(&b'"') { 2 } else { 1 };
        }
        Some(past_spaces(&self.text[closing + 1..]))
    }

    /// Whether the quote here opens a quoted text: it closes, and a word
    /// ends after it, or a pair's colon follows. Else it is text.
    fn at_quoted_element(&self) -> bool {
        self.after_closing_quote().is_some_and(|after| ends_a_word(after) || starts_with_pair_colon(after, false))
    }

    /// Whether the quote here opens a quoted name: it closes, and the
    /// section's closing colons follow.
    fn at_quoted_name(&self) -> bool {
        self.after_closing_quote().is_some_and(|after| after.starts_with(':') && ends_a_word(after.trim_start_matches(':')))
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
        let quoted = Self { text: rest, at: 0, line: 1, paired: false, tokens: Vec::new() };
        colons >= FIRST_SECTION_COLONS && (closes || rest.starts_with('"') && quoted.at_quoted_name())
    }

    /// How many dashes open an item here: 1 or 2, a word ending there;
    /// else 0, and they are text.
    fn item_dashes(&self) -> usize {
        let dashes = self.run_of(b'-');
        let after = &self.text[self.at + dashes..];
        if (1..=2).contains(&dashes) && ends_a_word(after) { dashes } else { 0 }
    }

    /// Whether an element may start here: a quote opens a quoted text
    /// only there -- at the text's start, or after a blank line, a
    /// section's line, a dash or a colon, line ends between let be, on the
    /// line after a quoted text, or as the left of a line that is a pair.
    fn element_may_start(&self) -> bool {
        let mut before = self.tokens.iter().rev().map(|located| &located.token);
        if before.next() == Some(&Token::LineEnd) {
            let on_one_line = |after: &str| !self.text[self.at..self.text.len() - after.len()].contains('\n');
            let pairs = || self.after_closing_quote().is_some_and(|after| starts_with_pair_colon(after, false) && on_one_line(after));
            if matches!(before.next(), Some(Token::Quoted(_))) || pairs() {
                return true;
            }
        }
        let last_mark = self.tokens.iter().rev().map(|located| &located.token).find(|&token| *token != Token::LineEnd);
        matches!(last_mark, None | Some(Token::BlankLine | Token::SectionHeader { .. } | Token::Dash | Token::LastDash | Token::Colon))
    }

    /// Every line, one after another: each line with something on it
    /// after the first parted from the one before by a line end, or a
    /// blank line if any line between was empty -- one of a comment alone
    /// not counted.
    fn read_all(&mut self) -> Result<(), CdnfError> {
        let (mut anything_yet, mut empty_between) = (false, 0);
        while self.peek().is_some() {
            let line_began = self.at;
            self.skip_spaces();
            let indented = self.at != line_began;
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
                self.push(if empty_between == 0 { Token::LineEnd } else { Token::BlankLine });
            }
            (anything_yet, empty_between) = (true, 0);
            self.read_line(indented)?;
        }
        Ok(())
    }

    /// One line with something on it, from its first mark to past its
    /// line's end: a section's line, two colons or more opening it -- at
    /// the line's very start, none `indented` -- or its tokens, a dash
    /// first, or two, if it starts with them.
    fn read_line(&mut self, indented: bool) -> Result<(), CdnfError> {
        self.paired = false;
        let opens_a_section = self.opens_a_section();
        match self.item_dashes() {
            _ if opens_a_section && indented => return Self::refused(self.line, "a section's line starts at the line's very start: no space before its colons"),
            _ if opens_a_section => self.section_header()?,
            1 => {
                self.push(Token::Dash);
                self.at += 1;
            }
            2 => {
                self.push(Token::LastDash);
                self.at += 2;
            }
            _ => {
                let colons = self.run_of(b':');
                if colons >= FIRST_SECTION_COLONS {
                    self.at += colons;
                    let run = self.text_run();
                    self.push(Token::Text(format!("{}{run}", ":".repeat(colons))));
                }
            }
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
                    self.paired = true;
                    self.at += 1;
                }
                Some(b'"') if self.element_may_start() && self.at_quoted_element() => {
                    let opened_on = self.line;
                    let quoted = self.quoted();
                    self.paired = false;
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
        let name = if self.peek() == Some(b'"') && self.at_quoted_name() { self.quoted() } else { self.text_up_to(Self::at_closing_colons) };
        self.skip_spaces();
        let closing = self.run_of(b':');
        if closing != colons {
            return Self::refused(self.line, format!("a section opened with {colons} colons and closed with {closing}"));
        }
        if name.is_empty() || name.contains('\n') {
            return Self::refused(self.line, "a section's name is one line, and not empty");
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
    /// and marks with it, but its escapes.
    fn quoted(&mut self) -> String {
        self.at += 1;
        let mut quoted = Vec::new();
        loop {
            match self.peek() {
                None | Some(b'"') => break,
                Some(b'\\') if self.text.as_bytes().get(self.at + 1) == Some(&b'"') => {
                    quoted.push(b'"');
                    self.at += 2;
                    continue;
                }
                Some(byte) => {
                    self.line += usize::from(byte == b'\n');
                    quoted.push(byte);
                }
            }
            self.at += 1;
        }
        self.at += 1;
        String::from_utf8_lossy(&quoted).into_owned()
    }
}
