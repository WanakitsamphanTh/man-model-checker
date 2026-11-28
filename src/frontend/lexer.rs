use crate::frontend::{string::StringPool, token::{LiteralIndex, LiteralPool, Location, Token, TokenKind::{self, LeftParen, P}}};

pub struct Lexer<'a> {
    tokens: Vec<Token>,
    literals: LiteralPool,
    strpool: StringPool,
    cursor: usize,
    src: &'a str,
    new_line: bool
}

pub struct LexerOutput {
    pub tokens: Vec<Token>,
    pub literals: LiteralPool,
    pub strpool: StringPool
}

#[derive(Debug, PartialEq)]
pub enum LexerError {
    Unimplemented,
    UnknownChar{index: usize, c: char},
    InvalidToken(Location)
}

const TAB_WIDTH: usize = 8;

const KEYWORDS: &[(&'static str, TokenKind)] = &[
    ("module", TokenKind::Module),
    ("init", TokenKind::Init),
    ("ctmc", TokenKind::Ctmc),
    ("dtmc", TokenKind::Dtmc),
    ("mdp", TokenKind::Mdp),
    ("label", TokenKind::Label),
    ("formula", TokenKind::Formula),
    ("const", TokenKind::Const),
    ("mod", TokenKind::Mod),
    ("let", TokenKind::Let),
    ("observe", TokenKind::Observe),
    ("where", TokenKind::Where),
    ("int", TokenKind::IntType),
    ("float", TokenKind::FloatType),
    ("with", TokenKind::With),
    ("as", TokenKind::As),
    ("spec", TokenKind::Spec),
    ("proposition", TokenKind::Proposition),
    ("rewards", TokenKind::Rewards),
    ("on", TokenKind::On),
    ("true", TokenKind::True),
    ("false", TokenKind::False),
    ("and", TokenKind::AndWord),
    ("then", TokenKind::Then),
    ("P", TokenKind::P),
    ("X", TokenKind::X),
    ("G", TokenKind::G),
    ("F", TokenKind::F),
    ("U", TokenKind::U),
    ("W", TokenKind::W),
    ("R", TokenKind::R),
    ("S", TokenKind::S),
];

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        Self {
            tokens: Vec::new(),
            literals: LiteralPool::new(),
            strpool: StringPool::new(),
            cursor: 0,
            src: src,
            new_line: true
        }
    }

    pub fn scan(&mut self) -> Result<(), LexerError> {
        loop {
            if let Some(token) = self.next()? {
                self.tokens.push(token);
            } else {
                break
            }
        }
        Ok(())
    }

    pub fn recover(&mut self) -> Result<(), LexerError> {
        Ok(())
    }

    pub fn take(mut self) -> Result<LexerOutput, IndentAnalyzerError> {
        self.tokens = {
            let mut analyzer: IndentAnalyzer = IndentAnalyzer::new(self.tokens);
            analyzer.process_indent()?;
            analyzer.take()
        };
        Ok(LexerOutput { tokens: self.tokens, literals: self.literals, strpool: self.strpool })
    }

    fn next(&mut self) -> Result<Option<Token>, LexerError> {
        // at the start of a line, measure the indentation;
        // otherwise, skip whitespace and any trailing comment
        if self.new_line {
            return self.next_line_start();
        }
        self.consume_while(|c| (c == '\t') || (c == ' '));
        self.skip_comment();
        let offset = self.cursor;
        if let Some(c) = self.advance() {
            match c {
                '\r' | '\n' => {
                    self.new_line = true;
                    Ok(Some(Token::new(TokenKind::NewLine, Location::new(offset, 1))))
                },
                c => {
                    self.new_line = false;
                    match c {
                        '+' => Ok(Some(Token::new(TokenKind::Plus, Location::new(offset, 1)))),
                        '-' => {
                            let (kind, len) = if let Some('>') = self.peek() {
                                self.advance();
                                (TokenKind::Arrow, 2)
                            } else {
                                (TokenKind::Minus, 1)
                            };
                            Ok(Some(Token::new(kind, Location::new(offset, len))))
                        },
                        '*' => Ok(Some(Token::new(TokenKind::Star, Location::new(offset, 1)))),
                        '/' => Ok(Some(Token::new(TokenKind::Slash, Location::new(offset, 1)))),
                        ',' => Ok(Some(Token::new(TokenKind::Comma, Location::new(offset, 1)))),
                        ':' => {
                            let (kind, len) = if let Some(_) = self.consume_if(|c|c=='=') {
                                (TokenKind::ColonEq, 2)
                            } else {
                                (TokenKind::Colon, 1)
                            };
                            Ok(Some(Token::new(kind, Location::new(offset, len))))
                        },
                        '.' => {
                            if let Some(()) = self.consume_string_if("..") {
                                Ok(Some(Token::new(TokenKind::TripleDot, Location::new(offset, 3))))
                            } else {
                                Err(LexerError::InvalidToken(Location::new(offset, 1)))
                            }
                        },
                        '\'' => Ok(Some(Token::new(TokenKind::Apostrophy, Location::new(offset, 1)))),
                        ';' => Ok(Some(Token::new(TokenKind::Semicolon, Location::new(offset, 1)))),
                        '?' => Ok(Some(Token::new(TokenKind::Question, Location::new(offset, 1)))),
                        '>' => {
                            let (kind, len) = if let Some(_) = self.consume_if(|c| c == '=') {
                                (TokenKind::GreaterEq, 2)
                            } else {
                                (TokenKind::Greater, 1)
                            };
                            Ok(Some(Token::new(kind, Location::new(offset, len))))
                        },
                        '<' => {
                            let (kind, len) = if let Some(_) = self.consume_if(|c| c == '=') {
                                (TokenKind::LessEq, 2)
                            } else {
                                (TokenKind::Less, 1)
                            };
                            Ok(Some(Token::new(kind, Location::new(offset, len))))
                        },
                        '=' =>  Ok(Some(Token::new(TokenKind::Eq, Location::new(offset, 1)))),
                        '&' =>  Ok(Some(Token::new(TokenKind::And, Location::new(offset, 1)))),
                        '|' =>  Ok(Some(Token::new(TokenKind::Or, Location::new(offset, 1)))),
                        '!' =>  {
                            let (kind, len) = if let Some(_) = self.consume_if(|c| c == '=') {
                                (TokenKind::Neq, 2)
                            } else {
                                (TokenKind::Not, 1)
                            };
                            Ok(Some(Token::new(kind, Location::new(offset, len))))
                        },
                        '(' =>  Ok(Some(Token::new(TokenKind::LeftParen, Location::new(offset, 1)))),
                        ')' =>  Ok(Some(Token::new(TokenKind::RightParen, Location::new(offset, 1)))),
                        '[' =>  Ok(Some(Token::new(TokenKind::LeftBracket, Location::new(offset, 1)))),
                        ']' =>  Ok(Some(Token::new(TokenKind::RightBracket, Location::new(offset, 1)))),
                        '"' => {
                            self.cursor -= c.len_utf8();
                            Ok(Some(self.parse_string_literal()?))
                        },
                        _ => {
                            if c.is_digit(10) {
                                self.cursor -= c.len_utf8();
                                Ok(Some(self.parse_numeric()?))
                            } else if c.is_alphabetic() || c == '_' {
                                self.cursor -= c.len_utf8();
                                Ok(Some(self.parse_keyword()?))
                            } else {
                                Err(LexerError::UnknownChar { index: self.cursor, c: c })
                            }
                        }
                    }
                }
            }
        } else {
            Ok(None)
        }
    }

    /* Blank and comment-only lines produce no tokens. Every other line
       starts with an `Indent` carrying its width (possibly zero), where a
       tab counts as `TAB_WIDTH` spaces. */
    fn next_line_start(&mut self) -> Result<Option<Token>, LexerError> {
        loop {
            let offset = self.cursor;
            let len = self.consume_while(|c| (c == '\t') || (c == ' '));
            let width = self.src[offset..self.cursor]
                .chars()
                .map(|c| if c == '\t' { TAB_WIDTH } else { 1 })
                .sum::<usize>();
            self.skip_comment();
            match self.peek() {
                None => return Ok(None),
                Some('\r' | '\n') => {
                    self.advance();
                },
                Some(_) => {
                    self.new_line = false;
                    return Ok(Some(Token::new_indent(Location::new(offset, len), width as u32)))
                }
            }
        }
    }

    /* consumes a comment up to, but not including, the line break */
    fn skip_comment(&mut self) {
        if self.consume_string_if("--").is_some() {
            self.consume_until(|c| (c == '\n') || (c == '\r'));
        }
    }

    fn peek(&self) -> Option<char> {
        self.src.get(self.cursor..)?.chars().nth(0)
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.cursor += c.len_utf8();
        Some(c)
    }

    fn consume_if<F>(&mut self, f: F) -> Option<char> where F: Fn(char) -> bool {
        if let Some(c) = self.peek() && f(c) {
            self.advance();
            Some(c)
        } else {
            None
        }
    }
    fn consume_while<F>(&mut self, f: F) -> usize where F: Fn(char)->bool {
        let start = self.cursor;
        loop {
            let c = self.peek();
            match c {
                None => { break; },
                Some(c) => {
                    if !f(c) {
                        break;
                    }
                    self.advance();
                }
            }
        };
        self.cursor - start
    }

    fn consume_until<F>(&mut self, f: F) -> usize where F: Fn(char)->bool {
        let start = self.cursor;
        loop {
            let c = self.peek();
            match c {
                None => { break; },
                Some(c) => {
                    if f(c) {
                        break;
                    }
                    self.advance();
                }
            }
        };
        self.cursor - start
    }

    fn consume_string_if(&mut self, string: &str) -> Option<()> {
        if let Some(substr) = self.src.get(self.cursor..) 
            && substr.starts_with(string) {
            self.cursor += string.len();
            Some(())
        } else {
            None
        }
    }

    fn match_string(&mut self, string: &str) -> bool {
        if let Some(substr) = self.src.get(self.cursor..) {
            substr.starts_with(string)
        } else {
            false
        }
    }

    fn parse_string_literal(&mut self) -> Result<Token, LexerError> {
        let offset = self.cursor;
        self.cursor += '"'.len_utf8();
        let start = self.cursor;
        self.consume_until(|c| (c == '"') || (c == '\n') || (c == '\r'));
        let end = self.cursor;
        if self.consume_if(|c| c == '"').is_none() {
            return Err(LexerError::InvalidToken(Location::new(offset, end - offset)))
        }
        let content = &self.src[start..end];
        let hash = StringPool::hash_string(content);
        let id = self.strpool.insert(content, hash);
        Ok(Token::new_string(Location::new(offset, self.cursor - offset), id))
    }

    fn parse_keyword(&mut self) -> Result<Token, LexerError> {
        let offset = self.cursor;
        while let Some(c) = self.peek() {
            if !(c.is_alphanumeric() || c == '_') {
                break;
            }
            self.advance();
        }
        let view = &self.src[offset..self.cursor];
        let kind 
            = KEYWORDS
                .iter()
                .find(|(word,_)| view == *word)
                .map(|&(_, kind)| kind)
                .unwrap_or(TokenKind::Id);
        let len = view.len();
        if kind == TokenKind::Id {
            let hash = StringPool::hash_string(view);
            let name_id
                = self.strpool.insert(view, hash);
            Ok(Token::new_id(Location::new(offset, len), name_id))
        }  else {
            Ok(Token::new(kind, Location::new(offset, len)))
        }
    }

    fn parse_numeric(&mut self) -> Result<Token, LexerError> {
        let start = self.cursor;
        self.consume_while(|c| c.is_digit(10));
        if Some('.') == self.peek() && !self.match_string("...") {
            self.advance();
            self.consume_while(|c| c.is_digit(10) );
            self.parse_float(start)
        } else {
            self.parse_integer(start)
        }
    }

    fn parse_integer(&mut self, start: usize) -> Result<Token, LexerError> {
        let len = self.cursor - start;
        let ivalue = i64::from_str_radix(&self.src[start..self.cursor], 10)
            .map_err(|_| LexerError::InvalidToken(Location::new(start, len)))?;
        let id = self.literals.insert(super::token::LiteralValue::Int(ivalue));
        Ok(Token::new_literal(TokenKind::Integer, Location::new(start, len), id))
    }

    fn parse_float(&mut self, start: usize) -> Result<Token, LexerError> {
        let len = self.cursor - start;
        let fvalue = self.src[start..self.cursor].parse().unwrap();
        let id = self.literals.insert(super::token::LiteralValue::Float(fvalue));
        Ok(Token::new_literal(TokenKind::Float, Location::new(start, len), id))
    }
}

pub struct IndentAnalyzer {
    tokens: Vec<Token>,
    results: Vec<Token>,
    indent_stack: Vec<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum IndentAnalyzerError {
    ExceedingIndent{max_indent: usize, found: usize},
    Unknown
}

impl IndentAnalyzer {
    pub fn new(tokens: Vec<Token>) -> Self {
        let mut stack = Vec::new();
        stack.push(0);
        Self {
            tokens: tokens,
            results: Vec::new(),
            indent_stack: stack
        }
    }
    /*
        Turns raw per-line indentation into Indent/Dedent tokens. Inside an
        open parenthesis, line breaks and indentation are dropped entirely
        (implicit line joining), which lets any expression span several
        lines when wrapped in `(...)`.
    */
    pub fn process_indent(&mut self) -> Result<(), IndentAnalyzerError> {
        let mut paren_depth: usize = 0;
        for token in &mut self.tokens {
            match token.kind {
                TokenKind::NewLine | TokenKind::Indent if paren_depth > 0 => continue,
                TokenKind::Indent => {
                    // the indentation of the first line is not significant
                    if self.results.is_empty() { continue; }
                    let width = token.value.unwrap_or(0) as usize;
                    if width > *self.indent_stack.last().unwrap() {
                        self.indent_stack.push(width);
                        self.results.push(*token);
                    } else {
                        // dedenting to a width between two levels closes the deeper one
                        while *self.indent_stack.last().unwrap() > width {
                            self.indent_stack.pop();
                            self.results.push(Token::new(TokenKind::Dedent, token.location));
                        }
                    }
                }
                kind => {
                    match kind {
                        TokenKind::LeftParen => paren_depth += 1,
                        TokenKind::RightParen => paren_depth = paren_depth.saturating_sub(1),
                        _ => {}
                    }
                    self.results.push(*token);
                }
            }
        }
        self.close_blocks();
        Ok(())
    }
    /* terminates the last line and closes every block still open at the end of input */
    fn close_blocks(&mut self) {
        let Some(last) = self.results.last().copied() else { return };
        let end = Location::new(last.location.offset + last.location.length, 0);
        if last.kind != TokenKind::NewLine {
            self.results.push(Token::new(TokenKind::NewLine, end));
        }
        while *self.indent_stack.last().unwrap() > 0 {
            self.indent_stack.pop();
            self.results.push(Token::new(TokenKind::Dedent, end));
        }
    }
    pub fn take(self) -> Vec<Token> {
        self.results
    }
}