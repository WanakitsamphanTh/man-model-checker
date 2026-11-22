use crate::frontend::lexer::LexerOutput;

pub struct Parser {
    ctx: LexerOutput,
    cursor: usize
}