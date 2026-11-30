use std::ops::Index;

use crate::frontend::{ast::symbol::{Symbol, SymbolId}, ir::{command::{Update, UpdateSpan}, spec::{StateReward, TransitionReward}}};

#[derive(Debug)]
pub struct LowerArena {
    pub updates: Vec<Update>,
    pub symbols: Vec<Symbol>,
    pub state_rewards: Vec<StateReward>,
    pub transition_rewards: Vec<TransitionReward>
}

impl LowerArena {
    pub fn new() -> Self {
        Self {
            updates: vec![],
            symbols: vec![],
            state_rewards: vec![],
            transition_rewards: vec![],
        }
    }
}

impl Index<UpdateSpan> for LowerArena {
    type Output = [Update];
    fn index(&self, span: UpdateSpan) -> &Self::Output {
        let beg = span.0.offset as usize;
        let end = beg + span.0.count as usize;
        &self.updates[beg..end]
    }
}

impl Index<SymbolId> for LowerArena {
    type Output = Symbol;
    fn index(&self, id: SymbolId) -> &Self::Output {
        &self.symbols[id.0 as usize]
    }
}