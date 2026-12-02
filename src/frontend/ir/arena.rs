use std::ops::{Index, IndexMut};

use crate::frontend::{ast::{expr::{Expr, ExprId}, symbol::{Symbol, SymbolId}}, common::Span, ir::{command::{CommandBranch, CommandBranchId, CommandBranchSpan, Update, UpdateId, UpdateSpan}, spec::{StateReward, StateRewardId, StateRewardSpan, TransitionReward, TransitionRewardId, TransitionRewardSpan}}};

#[derive(Debug)]
pub struct LowerArena {
    pub updates: Vec<Update>,
    pub state_rewards: Vec<StateReward>,
    pub transition_rewards: Vec<TransitionReward>,
    pub branches: Vec<CommandBranch>
}

impl LowerArena {
    pub fn new() -> Self {
        Self {
            updates: vec![],
            state_rewards: vec![],
            transition_rewards: vec![],
            branches: vec![]
        }
    }

    pub fn add_branches(&mut self, branches: &mut Vec<CommandBranch>) -> CommandBranchSpan {
        let offset = self.branches.len() as u32;
        let count = branches.len() as u32;
        self.branches.append(branches);
        CommandBranchSpan(Span{offset, count})
    }

    pub fn add_updates(&mut self, updates: &mut Vec<Update>) -> UpdateSpan {
        let offset = self.updates.len() as u32;
        let count = updates.len() as u32;
        self.updates.append(updates);
        UpdateSpan(Span{offset, count})
    }

    pub fn add_state_rewards(&mut self, states: &mut Vec<StateReward>) -> StateRewardSpan {
        let offset = self.state_rewards.len() as u32;
        let count = states.len() as u32;
        self.state_rewards.append(states);
        StateRewardSpan(Span{offset, count})
    }

    pub fn add_transition_rewards(&mut self, trans: &mut Vec<TransitionReward>) -> TransitionRewardSpan {
        let offset = self.transition_rewards.len() as u32;
        let count = trans.len() as u32;
        self.transition_rewards.append(trans);
        TransitionRewardSpan(Span{offset, count})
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

impl Index<UpdateId> for LowerArena {
    type Output = Update;
    fn index(&self, index: UpdateId) -> &Self::Output {
        &self.updates[index.0 as usize]
    }
}

impl Index<CommandBranchId> for LowerArena {
    type Output = CommandBranch;
    fn index(&self, index: CommandBranchId) -> &Self::Output {
        &self.branches[index.0 as usize]
    }
}

impl IndexMut<CommandBranchId> for LowerArena {
    fn index_mut(&mut self, index: CommandBranchId) -> &mut Self::Output {
        &mut self.branches[index.0 as usize]
    }
}

impl Index<TransitionRewardId> for LowerArena {
    type Output = TransitionReward;
    fn index(&self, index: TransitionRewardId) -> &Self::Output {
        &self.transition_rewards[index.0 as usize]
    }
}

impl Index<CommandBranchSpan> for LowerArena {
    type Output = [CommandBranch];
    fn index(&self, span: CommandBranchSpan) -> &Self::Output {
        let beg = span.0.offset as usize;
        &self.branches[beg..beg + span.0.count as usize]
    }
}

impl Index<StateRewardSpan> for LowerArena {
    type Output = [StateReward];
    fn index(&self, span: StateRewardSpan) -> &Self::Output {
        let beg = span.0.offset as usize;
        &self.state_rewards[beg..beg + span.0.count as usize]
    }
}

impl Index<TransitionRewardSpan> for LowerArena {
    type Output = [TransitionReward];
    fn index(&self, span: TransitionRewardSpan) -> &Self::Output {
        let beg = span.0.offset as usize;
        &self.transition_rewards[beg..beg + span.0.count as usize]
    }
}

impl Index<StateRewardId> for LowerArena {
    type Output = StateReward;
    fn index(&self, index: StateRewardId) -> &Self::Output {
        &self.state_rewards[index.0 as usize]
    }
}