mod frontend;
use std::{env, fs, io::Read, os};

use frontend::token::{*};

use crate::frontend::{lexer::{IndentAnalyzer, Lexer}, parser::Parser, resolver::Resolver};

fn main() {
    let src= {
        let mut args = env::args();
        let mut src: String = String::new();
        let path = args.nth(1).unwrap();
        let mut file: fs::File = fs::File::open(path).unwrap();
        file.read_to_string(&mut src).unwrap();
        src
    };
    let mut lexer = Lexer::new(src.as_str());
    let _ = lexer.scan().unwrap();
    let output = lexer.take().unwrap();

    let mut parser = Parser::new(output);
    parser.parse().unwrap();
    let result = parser.take();

    let mut resolver = Resolver::new(result);
    resolver.resolve();
    let (result, warnings) = resolver.take();

    println!("model type: \n{:#?}", result.model_type);
    println!("==================================================");
    println!("global declarations: \n{:#?}", result.global_decls);
    println!("==================================================");
    println!("AST arena: \n{:#?}", result.ast_arena);

    for warning in &warnings {
        println!("[Warning] {:?}", warning)
    }

    for warning in &result.shared_labels {
        let text = |id| &result.strings[result.strings[id]];
        let label = text(warning.label);
        let instances: Vec<&str> = warning.instances.iter().map(|&id| text(id)).collect();
        println!(
            "[Warning] label `{label}` is left unbound in {} instantiations of the same module ({}) -- they will all synchronise on the literal name `{label}` by default; bind it explicitly (`{label} = ?` for a private copy each, or `{label} = <name>` to share deliberately) if that isn't intended",
            instances.len(), instances.join(", ")
        )
    }

    /* the lowerer needs a fully resolved AST */
    if !warnings.is_empty() {
        eprintln!("{} resolver error(s); not lowering", warnings.len());
        std::process::exit(1);
    }

    let mut lowerer = crate::frontend::lower::Lowerer::new(result);
    if let Err(err) = lowerer.lower() {
        eprintln!("[Error] {:?}", err);
        std::process::exit(1);
    }
    let lowered = lowerer.take();
    println!("commands: {}, vars: {}, specs: {}", lowered.commands.len(), lowered.global_vars.len(), lowered.specs.len());
    println!("{:#?}", lowered);
}
