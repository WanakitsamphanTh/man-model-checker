use std::ops::Index;

use crate::frontend::{ast::{expr::{BinaryOp, ExprId}, symbol::{Name, SymbolId}}, common::Span, token::ValueType};

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct AssignId(pub u32);
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct DeclId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Assignment {
    pub target: Name,
    pub value: ExprId
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, PartialOrd, Ord)]
pub struct BindingId(pub u32);
#[derive(Debug, Copy, Clone, Eq, PartialEq, PartialOrd, Ord)]
pub struct InitId(pub u32);
#[derive(Debug, Copy, Clone, Eq, PartialEq, PartialOrd, Ord)]
pub struct RewardItemId(pub u32);
#[derive(Debug, Copy, Clone, Eq, PartialEq, PartialOrd, Ord)]
pub struct TransitionBranchId(pub u32);


#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DeclIdSpan(pub Span);
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BindingSpan(pub Span);
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct InitSpan(pub Span);
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RewardItemSpan(pub Span);
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TransitionBranchSpan(pub Span);
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AssignSpan(pub Span);

/* =================== Constant =================== */
#[derive(Debug, Clone)]
pub struct ConstDecl{
    pub name: Name,
    pub value_type: ValueType,
    pub value: ExprId
}

/* =================== State =================== */

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StateRange {
    pub beg: ExprId,
    pub end: ExprId,
}

#[derive(Debug, Clone)]
pub struct StateDecl{
    pub name: Name,
    pub range: StateRange,
    pub init: Option<ExprId>
}

/* =================== Transition =================== */
/*
    guard -> [r1] update [r2] update ... (as action)? (label tag)?

    `action` (`as`) is a synchronising action: commands sharing it in
    different instantiations fire together, while commands sharing it
    within one instantiation are alternatives. `tag` (`label`) never
    synchronises -- it only names the command so rewards can refer to it.
    Both live in one namespace; either may be None.
*/

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct TransitionBranch {
    pub rate: Option<ExprId>,
    pub updates: AssignSpan
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct TransitionDecl{
    pub action: Option<Name>,
    pub tag: Option<Name>,
    pub guard: ExprId,
    pub branches: TransitionBranchSpan
}

/* =================== Module =================== */
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDecl{
    pub name: Name,
    pub states: DeclIdSpan,
    pub observed: DeclIdSpan,
    pub transitions: DeclIdSpan
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BindingKind {
    Own, Observe, Action
}

#[derive(Debug, Eq, PartialEq, Copy, Clone)]
pub struct Binding {
    pub local: Name,
    pub global: Name,
    pub kind: BindingKind
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Initialization {
    pub target: Name,
    pub initializer: ExprId
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Instantiation{
    pub name: Name,
    pub module: Name,
    pub inits: InitSpan,
    pub bindings: BindingSpan
}

impl Instantiation {
    pub fn find_symbol_binding<'a>(&self, bindings: &'a Vec<Binding>, sym: SymbolId) -> Option<&'a Binding> {
        let beg = self.bindings.0.offset;
        let end = beg + self.bindings.0.count;
        for i in beg..end {
            let binding = &bindings[i as usize];
            if binding.local.symbol_id().map(|id| id == sym).unwrap_or_default() {
                return Some(binding)
            }
        }
        None
    }
}

/* =================== Specification =================== */


/*
    The quantitative qualifier of a specification, shared by probability
    (`P`) and reward (`R(name)`) queries.

    None            -> [phi]        , defaults to P=?
    Some(Value)     -> P=? [phi]    , compute the value
    Some(Bound{..}) -> P>=0.9 [phi] , check the value against a bound
*/
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProbQuery {
    Value,
    Bound(BinaryOp, ExprId)
}


/*
    Probability specs carry a pure LTL path formula; reward specs name the
    reward structure to accumulate and what to accumulate it over.
*/
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpecBody {
    Path(ExprId),
    Reward { structure: Name, target: RewardTarget }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RewardTarget {
    Reach(ExprId),
    Cumulative(ExprId),
    Instant(ExprId)
}

/*
    name = spec P=? [phi]
    name = spec R(structure)=? [F phi | C<=k | I=k]

    A path formula is an Expression tree whose temporal operators are
    lowered to CoreLtl by the model builder. A reward spec always has a
    query (`R(name)` alone means nothing); only a probability spec may omit
    it.
*/
#[derive(Debug, Clone)]
pub struct SpecDecl{
    pub name: Name,
    pub query: Option<ProbQuery>,
    pub body: SpecBody
}
/*
    name = proposition
        expr
    A named state formula over global variables, usable wherever a spec or
    reward guard can use a state expression. Lowered by substitution, so
    nothing past the lowerer ever sees one.
*/
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PropositionDecl {
    pub name: Name,
    pub body: ExprId
}

/*
    One line of a `rewards` block:

        guard -> value                 , state reward
        guard on "label" -> value      , transition reward, only from guard states
        on "label" -> value            , transition reward, from any state

    Every line whose guard (and label, for a transition reward) matches
    contributes; overlapping lines add up.
*/

/* =================== Rewards =================== */

#[derive(Debug, Clone)]
pub struct RewardItem {
    pub guard: Option<ExprId>,
    pub action: Option<Name>,
    pub value: ExprId
}

#[derive(Debug, Clone)]
pub struct RewardsDecl{
    pub name: Name,
    pub rewards_items: RewardItemSpan
}

/* =================== Declaration =================== */
#[derive(Debug, Clone)]
pub enum Decl {
    /* global */
    Const(ConstDecl),
    Module(ModuleDecl),
    Instantiation(Instantiation),
    Spec(SpecDecl),
    Proposition(PropositionDecl),
    Rewards(RewardsDecl),
    /* module */
    State(StateDecl),
    Transition(TransitionDecl)
}