//! From text to statements.
//!
//! A statement starts with a keyword at the beginning of a line (or after a `;`) and lasts
//! until the next one. That is what limits a mistake to the statement it is in.

const PUNCTUATION: &[char] = &[':', ';', '|', '@', '(', ')', '[', ']', ','];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token<'a> {
    /// Name or number, sign included.
    Word(&'a str),
    /// Content of a quoted text, still escaped.
    Text(&'a str),
    /// One of `: ; | @ ( ) [ ] ,`.
    Punctuation(char),
    /// Quoted text without its closing quote.
    Unterminated,
}

#[derive(Debug)]
pub struct Statement<'a> {
    pub keyword: &'a str,
    pub line: usize,
    pub tokens: Vec<Token<'a>>,
}

/// Splits `text` into statements. What comes before the first one is dropped.
pub fn statements(text: &str) -> Vec<Statement<'_>> {
    let mut lexer = Lexer {
        text,
        position: 0,
        line: 1,
    };
    let mut statements: Vec<Statement<'_>> = Vec::new();
    // Whether a keyword at the current position would start a statement.
    let mut at_start = true;
    loop {
        if lexer.skip_blanks() {
            at_start = true;
        }
        let line = lexer.line;
        let keyword = statements.last().map(|s| s.keyword);
        let Some(token) = lexer.token(keyword == Some("CM_")) else {
            return statements;
        };
        match token {
            Token::Word(word)
                if at_start
                    && is_keyword(word)
                    // NS_ lists keywords, one per line.
                    && !(keyword == Some("NS_") && lexer.at_line_end()) =>
            {
                statements.push(Statement {
                    keyword: word,
                    line,
                    tokens: Vec::new(),
                });
                at_start = false;
            }
            Token::Punctuation(';') => at_start = true,
            _ => {
                at_start = false;
                if let Some(statement) = statements.last_mut() {
                    statement.tokens.push(token);
                }
            }
        }
    }
}

/// Every keyword but two looks like `BO_`. Going by the shape also stops at the ones that only
/// some tools write.
fn is_keyword(word: &str) -> bool {
    matches!(word, "VERSION" | "FILTER")
        || (word.len() >= 3
            && word.ends_with('_')
            && word.starts_with(|c: char| c.is_ascii_uppercase())
            && word.chars().all(|c| c.is_ascii_uppercase() || c == '_'))
}

struct Lexer<'a> {
    text: &'a str,
    position: usize,
    line: usize,
}

impl<'a> Lexer<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.position..]
    }

    fn advance(&mut self, bytes: usize) {
        let skipped = &self.text[self.position..self.position + bytes];
        self.line += skipped.bytes().filter(|b| *b == b'\n').count();
        self.position += bytes;
    }

    /// Skips spaces and comments; returns whether a line end was among them.
    fn skip_blanks(&mut self) -> bool {
        let line = self.line;
        loop {
            let rest = self.rest();
            let blanks = rest.len() - rest.trim_start_matches(is_blank).len();
            let comment = &rest[blanks..];
            let comment = if comment.starts_with("//") {
                comment.find('\n').unwrap_or(comment.len())
            } else if comment.starts_with("/*") {
                comment.find("*/").map_or(comment.len(), |end| end + 2)
            } else {
                0
            };
            if blanks + comment == 0 {
                return self.line > line;
            }
            self.advance(blanks + comment);
        }
    }

    fn at_line_end(&self) -> bool {
        ends_line(self.rest())
    }

    /// Next token, at a position that is not blank. `free_text` tells that the statement is a
    /// comment, where people forget to escape the quotes.
    fn token(&mut self, free_text: bool) -> Option<Token<'a>> {
        let rest = self.rest();
        let first = rest.chars().next()?;
        if first == '"' {
            self.advance(1);
            return Some(self.quoted(free_text));
        }
        if PUNCTUATION.contains(&first) {
            self.advance(1);
            return Some(Token::Punctuation(first));
        }
        let end = rest
            .char_indices()
            .find(|(i, c)| {
                is_blank(*c)
                    || *c == '"'
                    || PUNCTUATION.contains(c)
                    || (*i > 0 && (rest[*i..].starts_with("//") || rest[*i..].starts_with("/*")))
            })
            .map_or(rest.len(), |(i, _)| i);
        self.advance(end);
        Some(Token::Word(&rest[..end]))
    }

    /// Reads a text whose opening quote was just passed.
    ///
    /// The text can hold line ends, so a missing quote would swallow the statements that
    /// follow, up to the next quote. When a line inside the text looks like a statement, the
    /// quote found after it is trusted only if it ends a line or a statement.
    fn quoted(&mut self, free_text: bool) -> Token<'a> {
        let rest = self.rest();
        // Last quote seen that may be the closing one.
        let mut candidate = None;
        // Start of the first line that looks like a statement.
        let mut statement = None;
        let mut escaped = false;
        for (i, byte) in rest.bytes().enumerate() {
            let after = i + 1;
            match byte {
                // A text can end with a backslash, such as a folder name.
                b'"' if escaped && !ends_statement(&rest[after..]) => {}
                b'"' => {
                    let trusted = rest[after..]
                        .trim_start_matches([' ', '\t'])
                        .starts_with(';')
                        || ends_line(&rest[after..]);
                    if trusted || (!free_text && statement.is_none()) {
                        return self.close(i);
                    }
                    if statement.is_some() {
                        break;
                    }
                    candidate = Some(i);
                }
                b'\n' if statement.is_none() && starts_statement(&rest[after..]) => {
                    if candidate.is_some() {
                        break;
                    }
                    statement = Some(i);
                }
                _ => {}
            }
            escaped = byte == b'\\' && !escaped;
        }
        if let Some(end) = candidate {
            return self.close(end);
        }
        self.advance(statement.unwrap_or(rest.len()));
        Token::Unterminated
    }

    fn close(&mut self, length: usize) -> Token<'a> {
        let text = &self.rest()[..length];
        self.advance(length + 1);
        Token::Text(text)
    }
}

/// Spaces, line ends and the control characters that some files contain.
fn is_blank(c: char) -> bool {
    c.is_whitespace() || c.is_control() || c == '\u{FEFF}'
}

fn ends_line(rest: &str) -> bool {
    let rest = rest.trim_start_matches([' ', '\t']);
    rest.is_empty() || rest.starts_with('\n')
}

/// Whether `rest` is `;` then a line end.
fn ends_statement(rest: &str) -> bool {
    rest.trim_start_matches([' ', '\t'])
        .strip_prefix(';')
        .is_some_and(ends_line)
}

/// Whether the line at the start of `rest` begins with a keyword followed by something.
fn starts_statement(rest: &str) -> bool {
    let line = rest.lines().next().unwrap_or_default().trim();
    let end = line
        .find(|c: char| c.is_whitespace() || c == ':')
        .unwrap_or(line.len());
    end < line.len() && is_keyword(&line[..end])
}
