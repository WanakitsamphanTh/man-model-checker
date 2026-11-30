use std::{collections::HashMap, hash::Hash};

use crate::frontend::{ast::{arena::AstArena, decl::{Decl, DeclId}, symbol::Symbol}, ir::{arena::LowerArena, command::Update, spec::{StateReward, TransitionReward}}, parser::{ModelType, ParserOutput}, string::{StringIndex, StringPool}, token::{LiteralIndex, LiteralPool, TokenId}};

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum LabelType {
    Action,
    Tag
}

pub struct Lowerer {
    ctx: ParserOutput,
    arena: LowerArena,
    consts: HashMap<StringIndex, LiteralIndex>,
    labels: HashMap<StringIndex, LabelType>
}

#[derive(Debug, Clone, Copy)]
pub enum LowerErrorkind {
    Unimplemented
}

#[derive(Debug, Clone, Copy)]
pub struct LowerError {
    kind: LowerErrorkind,
}

pub struct LowererOutput {
    pub literals: LiteralPool,
    pub strings: StringPool,
    pub ast_arena: AstArena,
    pub model_type: ModelType,
    pub global_decls: Vec<DeclId>,

    pub consts: HashMap<StringIndex, LiteralIndex>,
    pub labels: HashMap<StringIndex, LabelType>,

    pub updates: Vec<Update>,
    pub symbols: Vec<Symbol>,
    pub state_rewards: Vec<StateReward>,
    pub transition_rewards: Vec<TransitionReward>
}

impl Lowerer {
    pub fn new(ctx: ParserOutput) -> Self {
        Self {
            ctx: ctx,
            arena: LowerArena::new(),
            consts: HashMap::new(),
            labels: HashMap::new()
        }
    }

    pub fn lower(&mut self) -> Result<(), LowerError> {
        self.eval_consts()?;
        for &id in &self.ctx.global_decls {
            let c = match &self.ctx.ast_arena[id] {
                Decl::Const(c) => c,
                _ => continue
            };
            
        }
        Err(LowerError { kind: LowerErrorkind::Unimplemented }) 
    }

    pub fn recover(&mut self, _err: &LowerError) -> Result<(), LowerError> {
        Err(LowerError { kind: LowerErrorkind::Unimplemented }) 
    }

    pub fn take(self) -> LowererOutput {
        panic!("unimplemented")
    }

    fn eval_consts(&mut self) -> Result<(), LowerError> {
        Err(LowerError { kind: LowerErrorkind::Unimplemented }) 
    }

}