use std::ops::Index;

use crate::frontend::{string::StringIndex, token::{LiteralValue::Float, TokenKind::Integer}};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TokenId(pub u32);

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TokenKind {
    Eof,

    /* keywords */
    Module, Init, Ctmc, Dtmc, Mdp, Label, Formula,
    Const, Let, Observe, Where, IntType, FloatType,
    With, As, Spec, Proposition, Rewards, On,
    True, False,
    AndWord, Then,

    /* ids */
    Id,
    
    /* symbols */
    Comma, Colon, ColonEq, Semicolon, TripleDot,
    Arrow, Apostrophy, Question,
    /* arithmetics */
    Plus, Minus, Star, Slash, Mod,
    /* Comparison */
    Greater, GreaterEq, Less, LessEq,
    Eq, Neq, And, Or, Not,
    /* parentheses */
    LeftParen, RightParen,
    LeftBracket, RightBracket,

    /* Spec: `R` doubles as release (`phi R psi`) and the reward query
       (`R(name)=? [...]`). A reward query's `C<=k`/`I=k` aren't keywords
       -- they lex as identifiers; see `Parser::parse_reward_target` */
    P, X, G, F, U, W, R, S,

    /* indents & new lines */
    Indent, Dedent, NewLine,

    /* literals */
    Integer, Float, StringLiteral,
}

#[derive(Copy, Clone, Eq, PartialEq, PartialOrd, Ord, Debug)]
pub struct LiteralIndex(pub u32);

#[derive(Copy, Clone, Eq, PartialEq, PartialOrd, Ord, Debug)]
pub struct Location {
    pub offset: usize,
    pub length: usize,
}

impl Location {
    pub fn new(off: usize, len: usize) -> Self {
        Self {
            offset: off,
            length: len
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Token {
    pub kind: TokenKind,
    pub location: Location,
    pub value: Option<u32>
}

impl Token {
    pub fn new(kind: TokenKind, loc: Location) -> Self {
        Self {
            kind: kind,
            location: loc,
            value: None
        }
    }
    pub fn new_literal(kind: TokenKind, loc: Location, id: LiteralIndex) -> Self {
        Self {
            kind: kind,
            location: loc,
            value: Some(id.0)
        }
    }
    pub fn new_id(loc: Location, id: StringIndex) -> Self {
        Self {
            kind: TokenKind::Id,
            location: loc,
            value: Some(id.0)
        }
    }
    pub fn new_string(loc: Location, id: StringIndex) -> Self {
        Self {
            kind: TokenKind::StringLiteral,
            location: loc,
            value: Some(id.0)
        }
    }
    /* `width` is the column width of the indentation, which differs from
       the byte length in `loc` when tabs are used */
    pub fn new_indent(loc: Location, width: u32) -> Self {
        Self {
            kind: TokenKind::Indent,
            location: loc,
            value: Some(width)
        }
    }
    pub fn is_literal(&self) -> bool {
        match self.kind {
            TokenKind::Integer | TokenKind::Float => true,
            _ => false
        }
    }
    pub fn get_literal_id(&self) -> Option<LiteralIndex> {
        if self.is_literal() {
            Some(LiteralIndex(self.value.unwrap()))
        } else {
            None
        }
    }
    pub fn get_string_id(&self) -> Option<StringIndex> {
        match self.kind {
            TokenKind::StringLiteral | TokenKind::Id => {
                Some(StringIndex(self.value.unwrap()))
            }
            _ => {
                None
            }
        }
    }
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum LiteralValue {
    Int(i64),
    Float(f64),
    Bool(bool)
}

pub enum LiteralValueType {
    Int, Float, Bool
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ValueType {
    Float, Int, Bool
}

impl LiteralValue {
    pub fn get_type(&self) -> ValueType {
        match self {
            &LiteralValue::Int(_) => ValueType::Int,
            &LiteralValue::Float(_) => ValueType::Float,
            &LiteralValue::Bool(_) => ValueType::Bool,
        }
    }
}

#[derive(Debug)]
pub struct LiteralPool {
    arena: Vec<LiteralValue>
}

impl LiteralPool {
    pub fn new() -> Self {
        Self { arena: Vec::new() }
    }

    pub fn insert(&mut self, val: LiteralValue) -> LiteralIndex {
        if let Some(id) = self.arena.iter().position(|&x|x == val) {
            LiteralIndex(id as u32)
        } else {
            let id = self.arena.len();
            self.arena.push(val);
            LiteralIndex(id as u32)
        }
    }
}

impl Index<LiteralIndex> for LiteralPool {
    type Output = LiteralValue;
    fn index(&self, i: LiteralIndex) -> &Self::Output {
        &self.arena[i.0 as usize]
    }
}