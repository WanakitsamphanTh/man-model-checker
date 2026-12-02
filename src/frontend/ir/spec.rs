use crate::frontend::{ast::{decl::ProbQuery, expr::ExprId, symbol::SymbolId}, common::Span, string::StringIndex};

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TransitionRewardSpan(pub Span);
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct StateRewardSpan(pub Span);

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TransitionRewardId(pub u32);
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct StateRewardId(pub u32);
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RewardStructureId(pub u32);


#[derive(Debug, Clone)]
pub struct SpecIR {
    pub name: StringIndex,
    pub query: Option<ProbQuery>,
    pub body: SpecBodyIR
}

#[derive(Debug, Clone)]
pub enum SpecBodyIR {
    Path(ExprId),
    /* `structure` indexes `Ir::rewards` */
    Reward { structure: RewardStructureId, target: RewardTargetIR }
}

#[derive(Debug, Clone)]
pub enum RewardTargetIR {
    Reach(ExprId),
    Cumulative(u64),
    Instant(u64)
}

/*
    A `rewards` declaration, split by kind. A state reward is earned each
    step spent in a state satisfying `guard`; a transition reward each time
    a command labelled `action` fires from such a state. An omitted guard
    is lowered to `true`, and `action` is the label's final, post-rebinding
    name -- the same text `Command::action` carries.
*/
#[derive(Debug, Clone)]
pub struct RewardStructure {
    pub symbol: SymbolId,
    pub state: StateRewardSpan,
    pub transitions: TransitionRewardSpan
}


#[derive(Debug, Clone)]
pub struct StateReward {
    pub guard: ExprId,
    pub value: ExprId
}

#[derive(Debug, Clone)]
pub struct TransitionReward {
    pub action: StringIndex,
    pub guard: ExprId,
    pub value: ExprId
}