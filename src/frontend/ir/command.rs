use crate::frontend::{ast::{expr::ExprId, symbol::SymbolId}, common::Span, ir::model_ir::InstanceId, string::StringIndex};

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CommandBranchSpan(pub Span);
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct UpdateSpan(pub Span);


#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CommandBranchId(pub u32);
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct UpdateId(pub u32);

// ======================== Command ======================
#[derive(Debug, Clone)]
pub struct Command {
    pub guard: ExprId,
    pub branches: CommandBranchSpan,
    /* the `as` synchronisation action, and rebound per the instantiation 
       `None` for a command that fires on its own. Commands sharing an action fire together across
       instantiations, and are alternatives within one like PRISM*/
    pub action: Option<StringIndex>,
    /* the `label` tag, normalised and rebound the same way; never affects
       how the command fires, only which rewards see it */
    pub tag: Option<StringIndex>,
    pub instance: InstanceId
}

#[derive(Debug, Clone, PartialEq)]
pub enum LabelRebind {
    Private,
    Name(StringIndex)
}

#[derive(Debug, Clone)]
pub struct Update {
    pub symbol: SymbolId,
    pub value: ExprId
}

#[derive(Debug, Clone)]
pub struct CommandBranch {
    pub weight: Option<ExprId>,
    pub updates: UpdateSpan
}