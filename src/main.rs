mod frontend;
use std::{env, fs, io::Read, os};

use frontend::token::{*};

use crate::frontend::lexer::{IndentAnalyzer, Lexer};

fn main() {
    let src= {
        let mut args = env::args();
        let mut src: String = String::new();
        let path = args.nth(1).unwrap();
        let mut file: fs::File = fs::File::open(path).unwrap();
        file.read_to_string(&mut src);
        src
    };
    let mut lexer = Lexer::new(src.as_str());
    let _ = lexer.scan().unwrap();
    let (tokens, literals, strpool) = {
        let output = lexer.take();
        (output.tokens, output.literals, output.strpool)
    };

    println!("{:#?}", tokens.iter().map(|token| (token.kind, token.location)).collect::<Vec<(TokenKind, Location)>>());

    let tokens = {
        let mut analyzer = IndentAnalyzer::new(tokens);
        analyzer.process_indent().unwrap();
        analyzer.take()
    };

    println!("{:#?}", tokens.iter().map(|token| token.kind ).collect::<Vec<TokenKind>>());
    println!("{:#?}", literals);
    println!("{:#?}", strpool);

    for string in &strpool {
        println!("interned {}", string)
    }
}
