use std::{collections::HashMap, fmt::{Binary, Formatter}, hash::Hash};

use crate::frontend::{ast::{arena::AstArena, decl::{AssignId, Binding, BindingId, BindingKind, Decl, DeclId, InitId, Initialization, ProbQuery, RewardItemId, RewardTarget, SpecBody, TransitionBranch, TransitionBranchId}, expr::{BinaryOp, Expr, ExprId, UnaryOp}, symbol::{Name, Symbol, SymbolId, SymbolKind, SymbolTable}}, common::Span, ir::{arena::LowerArena, command::{Command, CommandBranch, CommandBranchSpan, LabelRebind, Update, UpdateSpan}, model_ir::InstanceId, spec::{RewardStructure, RewardStructureId, RewardTargetIR, SpecBodyIR, SpecIR, StateReward, TransitionReward, TransitionRewardSpan}, variable::GlobalVar}, lexer::LexerError, lower::LowerErrorKind::TypeMismatch, parser::{ModelType, ParserOutput}, resolver::{ResolverError, ResolverOutput}, string::{StringIndex, StringPool}, token::{LiteralIndex, LiteralPool, LiteralValue::{self, Float, Int}, TokenId, ValueType}};

type Subst = [(SymbolId, SymbolId)];
type LabelSubst = [(StringIndex, LabelRebind)];

/* the latest binding wins, as it did when this was a map */
fn lookup(subst: &Subst, local: SymbolId) -> Option<SymbolId> {
    subst.iter().rev().find(|(l, _)| *l == local).map(|&(_, global)| global)
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum LabelType {
    Action,
    Tag
}

#[derive(Debug, Clone, Copy)]
pub enum LowerErrorKind {
    TypeMismatch,
    NotConstExpr,
    DivisionByZero,
    UnboundState,
    CyclicProposition,
    MissingRate,
    LabelKindConflict(StringIndex),
    NegativeReward,
    InvalidBound,
    EmptyRange,
    Overflow,
    AmbiguousDefaultWeight,
    InvalidProbability,
    UnknownAction
}

#[derive(Debug, Clone, Copy)]
pub struct LowerError {
    /* the offending expression; None for an error with no expression to
       point at (e.g. a label), whose `kind` carries what identifies it */
    id: Option<ExprId>,
    kind: LowerErrorKind
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State { ToStart, OnProgress, Finished }

impl State {
    fn start(&mut self) {
        *self = State::OnProgress;
    }

    fn is_finished(self) -> bool {
        self == State::Finished
    }

    fn finish(&mut self) {
        *self = State::Finished
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LowerState {
    idle: State,
    eval_const: State,
    build_var: State,
    init_overrides: State,
    build_commands: State,
    build_rewards: State,
    build_specs: State,
    done: bool
}

impl LowerState {
    fn new() -> Self {
        Self {
            idle: State::ToStart,
            eval_const: State::ToStart,
            build_var: State::ToStart,
            init_overrides: State::ToStart,
            build_commands: State::ToStart,
            build_rewards: State::ToStart,
            build_specs: State::ToStart,
            done: false
        }
    }
}

#[derive(Debug,)]
pub struct Lowerer {
    ctx: ResolverOutput,
    overrides: HashMap::<SymbolId,ExprId>,
    /* per-instance caches: local state -> global variable, and local label
       -> its rebinding. Short, so a linear scan beats a HashMap, and the
       allocation is reused for every instance. */
    subst: Vec<(SymbolId, SymbolId)>,
    label_subst: Vec<(StringIndex, LabelRebind)>,
    arena: LowerArena,

    consts: HashMap<SymbolId, LiteralIndex>,
    labels: HashMap<StringIndex, LabelType>,
    global_vars: Vec<GlobalVar>,
    commands: Vec<Command>,
    rewards: Vec<RewardStructure>,
    specs: Vec<SpecIR>,

    cursor: usize,
    instance_id: InstanceId,

    state: LowerState,

    // scratches
    branches: Vec<CommandBranch>,
    updates: Vec<Update>,
    string: String,
    transition_rewards: Vec<TransitionReward>,
    state_rewards: Vec<StateReward>,
    expandings: Vec<SymbolId>,

    // cache
    one: ExprId,
}

#[derive(Debug)]
pub struct LowererOutput {
    pub literals: LiteralPool,
    pub strings: StringPool,
    pub model_type: ModelType,
    pub lower_arena: LowerArena,
    pub ast_arena: AstArena,
    /* names every `GlobalVar`, `Update` target and reward structure */
    pub symbol_table: SymbolTable,

    pub consts: HashMap<SymbolId, LiteralIndex>,
    pub labels: HashMap<StringIndex, LabelType>,
    pub global_vars: Vec<GlobalVar>,
    pub commands: Vec<Command>,
    pub rewards: Vec<RewardStructure>,
    pub specs: Vec<SpecIR>,
}

impl Lowerer {
    pub fn new(mut ctx: ResolverOutput) -> Self {
        let one = ctx.literals.insert(LiteralValue::Float(1.0));
        let one = ctx.ast_arena.add_expr(Expr::Literal(one));
        Self {
            ctx: ctx,
            overrides: HashMap::new(),
            subst: Vec::new(),
            label_subst: Vec::new(),
            arena: LowerArena::new(),

            consts: HashMap::new(),
            labels: HashMap::new(),
            global_vars: Vec::new(),
            commands: Vec::new(),
            instance_id: InstanceId(0),
            expandings: Vec::new(),
            rewards: Vec::new(),
            specs: Vec::new(),

            cursor: 0,
            state: LowerState::new(),

            branches: Vec::new(),
            updates: Vec::new(),
            string: String::new(),
            transition_rewards: Vec::new(),
            state_rewards: Vec::new(),

            one: one
        }
    }

    pub fn lower(&mut self) -> Result<(), LowerError>{
        if self.state.done {
            return Ok(())
        }
        if !self.state.eval_const.is_finished() {
            self.state.eval_const.start();
            self.eval_consts()?;
        }
        if !self.state.build_var.is_finished() {
            self.state.build_var.start();
            self.build_var()?;
        }
        if !self.state.build_commands.is_finished() {
            self.state.build_commands.start();
            self.build_commands()?;
        }
        if !self.state.build_rewards.is_finished() {
            self.state.build_rewards.start();
            self.build_rewards()?;
        }
        if !self.state.build_specs.is_finished() {
            self.state.build_specs.start();
            self.build_specs()?;
        }
        self.state.done = true;
        Ok(())
    }

    pub fn take(self) -> LowererOutput {
        LowererOutput { 
            literals: self.ctx.literals, 
            strings: self.ctx.strings, 
            model_type: self.ctx.model_type, 

            lower_arena: self.arena,
            ast_arena: self.ctx.ast_arena,
            symbol_table: self.ctx.symbol_table,
            consts: self.consts, 
            labels: self.labels,
            global_vars: self.global_vars,
            rewards: self.rewards,
            commands: self.commands,
            specs: self.specs
        }
    }

    fn eval_consts(&mut self) -> Result<(), LowerError> {
        while let Some(id) = self.next() {
            let c = match &self.ctx.ast_arena[id] {
                Decl::Const(c) => c.clone(),
                _ => continue
            };
            let value_id = {
                let id = self.eval_const_expr(c.value)?;
                let val = self.ctx.literals[id];
                if val.get_type() != c.value_type {
                    if c.value_type == ValueType::Float && let Int(i) = val {
                        let converted = LiteralValue::Float((i as f64));
                        self.ctx.literals.insert(converted)
                    } else {
                        return Err(self.err_at(c.value, LowerErrorKind::TypeMismatch))   
                    }
                } else {
                    id
                }
            };
            self.consts.insert(c.name.symbol_id().unwrap(), value_id);
        }
        self.cursor = 0;
        self.state.eval_const.finish();
        Ok(())
    }

    fn eval_const_expr(&mut self, id: ExprId) -> Result<LiteralIndex, LowerError> {
        match self.ctx.ast_arena[id] {
            Expr::Literal(id) => Ok(id),
            Expr::Binary { op, lhs, rhs } => {
                let lhs = self.eval_const_expr(lhs)?;
                let rhs = self.eval_const_expr(rhs)?;
                self.eval_binary_expr(id, op, lhs, rhs)
            },
            Expr::Unary { op, operand } => {
                let value_id = self.eval_const_expr(operand)?;
                match (op, self.ctx.literals[value_id]) {
                    (UnaryOp::Minus,LiteralValue::Int(i)) => {
                        match i.checked_neg() {
                            Some(n) => Ok(self.ctx.literals.insert(LiteralValue::Int(n))),
                            None => Err(self.err_at(id, LowerErrorKind::Overflow))
                        }
                    },
                    (UnaryOp::Minus,LiteralValue::Float(f)) => {
                        let id = self.ctx.literals.insert(LiteralValue::Float(-f));
                        Ok(id)
                    }
                    (UnaryOp::Not,LiteralValue::Bool(b)) => {
                        let id = self.ctx.literals.insert(LiteralValue::Bool(!b));
                        Ok(id)
                    }
                    _ => {
                        return Err(self.err_at(id, TypeMismatch))
                    }
                }
            }
            Expr::Id(name) => {
                let sym = Self::symbol(name);
                self.consts.get(&sym)
                        .copied()
                        .ok_or_else(|| self.err_at(id, LowerErrorKind::NotConstExpr))
            }
            Expr::BoundedBinary {..} 
            | Expr::BoundedUnary {..} => {
                Err(self.err_at(id, LowerErrorKind::NotConstExpr))
            }
        }
    }

    fn eval_binary_expr(&mut self, id: ExprId, op: BinaryOp, lhs: LiteralIndex, rhs: LiteralIndex) -> Result<LiteralIndex, LowerError> {
        let lhs = self.ctx.literals[lhs];
        let rhs = self.ctx.literals[rhs];
        use LiteralValue::*;
        use BinaryOp::*;
        let value = match (op, lhs, rhs) {
            (Add, Int(l), Int(r)) => { Int(l.checked_add(r).ok_or_else(|| self.err_at(id, LowerErrorKind::Overflow))?) },
            (Add, Float(l), Float(r)) => { Float(l + r) },
            (Add, Int(i), Float(f))
            | (Add, Float(f), Int(i)) => { Float((i as f64) + f) },

            (Sub, Int(l), Int(r)) => { Int(l.checked_sub(r).ok_or_else(|| self.err_at(id, LowerErrorKind::Overflow))?) },
            (Sub, Float(l), Float(r)) => { Float(l - r) },
            (Sub, Int(l), Float(r)) => { Float((l as f64) - r)},
            (Sub, Float(l), Int(r)) => { Float(l - (r as f64))},
            
            (Mul, Int(l), Int(r)) => { Int(l.checked_mul(r).ok_or_else(|| self.err_at(id, LowerErrorKind::Overflow))?) },
            (Mul, Float(l), Float(r)) => { Float(l * r) },
            (Mul, Int(i), Float(f))
            | (Mul, Float(f), Int(i)) => { Float((i as f64) * f) },

            (Div, Int(_) | Float(_), Int(0)) => { return Err(self.err_at(id, LowerErrorKind::DivisionByZero)) }
            (Div, Int(_) | Float(_), Float(r)) if r == 0f64 => { return Err(self.err_at(id, LowerErrorKind::DivisionByZero)) }

            (Div, Int(l), Int(r)) => { Int(l.checked_div(r).ok_or_else(|| self.err_at(id, LowerErrorKind::Overflow))?) },
            (Div, Float(l), Float(r)) => { Float(l / r) },
            (Div, Int(l), Float(r)) => { Float((l as f64) / r)},
            (Div, Float(l), Int(r)) => { Float(l / (r as f64))},

            (Mod, Int(_), Int(r)) if r == 0 => { return Err(self.err_at(id, LowerErrorKind::DivisionByZero)) },
            (Mod, Int(l), Int(r)) => { Int(l.checked_rem_euclid(r).ok_or_else(|| self.err_at(id, LowerErrorKind::Overflow))?) },

            (Greater, Int(l), Int(r)) => { Bool(l > r) },
            (Greater, Float(l), Float(r)) => { Bool(l > r) },
            (Greater, Float(l), Int(r)) => { Bool(l > (r as f64)) },
            (Greater, Int(l), Float(r)) => { Bool((l as f64) > r) },

            (GreaterEq, Int(l), Int(r)) => { Bool(l >= r) },
            (GreaterEq, Float(l), Float(r)) => { Bool(l >= r) },
            (GreaterEq, Float(l), Int(r)) => { Bool(l >= (r as f64)) },
            (GreaterEq, Int(l), Float(r)) => { Bool((l as f64) >= r) },

            (Less, Int(l), Int(r)) => { Bool(l < r) },
            (Less, Float(l), Float(r)) => { Bool(l < r) },
            (Less, Float(l), Int(r)) => { Bool(l < (r as f64)) },
            (Less, Int(l), Float(r)) => { Bool((l as f64) < r) },

            (LessEq, Int(l), Int(r)) => { Bool(l <= r) },
            (LessEq, Float(l), Float(r)) => { Bool(l <= r) },
            (LessEq, Float(l), Int(r)) => { Bool(l <= (r as f64)) },
            (LessEq, Int(l), Float(r)) => { Bool((l as f64) <= r) },

            (Eq, l, r)
            | (Neq, l, r) => {
                let eq = match (l,r) {
                    (Int(i), Float(f))
                    | (Float(f), Int(i)) => {
                        (i as f64) == f
                    },
                    _ => {
                        if l.get_type() != r.get_type() {
                            return Err(self.err_at(id, LowerErrorKind::TypeMismatch))
                        }
                        l == r
                    }
                };
                Bool(if op == Neq { !eq } else { eq })
            },
            
            (And, Bool(l), Bool(r)) => { Bool(l && r)},
            (Or, Bool(l), Bool(r)) => { Bool(l || r) },
            (Implies, Bool(l), Bool(r)) => { Bool(!l || r) },

            _ => { return Err(self.err_at(id, LowerErrorKind::TypeMismatch)) }
        };
        Ok(self.ctx.literals.insert(value))
    }

    fn init_overrides(&mut self) -> Result<(), LowerError> {
        while let Some(id) = self.next() {
            let instance = match &self.ctx.ast_arena[id] {
                Decl::Instantiation(instance) => instance,
                _ => continue
            };
            let beg = instance.inits.0.offset;
            let end = beg + instance.inits.0.count;
            for i in beg..end {
                let init_id = InitId(i);
                let &Initialization{target, initializer} = &self.ctx.ast_arena[init_id];
                /* an unresolved target was already reported by the resolver */
                let Some(local_sym) = target.symbol_id() else { continue };
                /* overrides are keyed by the *global* variable they end up affecting */
                let global_sym = instance
                    .find_symbol_binding(&self.ctx.ast_arena.bindings, local_sym)
                    .filter(|&binding| matches!(binding.kind, BindingKind::Own) )
                    .and_then(|binding| binding.global.symbol_id());
                if let Some(id) = global_sym {
                    self.overrides.insert(id, initializer);
                }
            }
        }
        self.cursor = 0;
        self.state.init_overrides.finish();
        Ok(())
    }

    fn build_var(&mut self) -> Result<(), LowerError> {
        if !self.state.init_overrides.is_finished() {
            self.state.init_overrides.start();
            self.init_overrides()?;
        }
        
        while let Some(sym) = self.next_symbol() {
            let id = SymbolId((self.cursor - 1) as u32);
            let decl = match sym.kind {
                SymbolKind::GlobalVar(owner) => {
                    match &self.ctx.ast_arena[owner] {
                        Decl::State(decl) => decl.clone(),
                        _ => panic!("A GlobalVar always owns a StateDecl")
                    }
                },
                _ => continue
            };
            let min = {
                    let min = self.eval_const_expr(decl.range.beg)?;
                    match self.ctx.literals[min] {
                    LiteralValue::Int(i) => i,
                    _ => return Err(self.err_at(decl.range.beg, LowerErrorKind::TypeMismatch))
                }
            };
            let max = {
                    let max = self.eval_const_expr(decl.range.end)?;
                    match self.ctx.literals[max] {
                    LiteralValue::Int(i) => i,
                    _ => return Err(self.err_at(decl.range.end, LowerErrorKind::TypeMismatch))
                }
            };
            if min > max {
                return Err(self.err_at(decl.range.beg, LowerErrorKind::EmptyRange));
            }
            let init_id = self.overrides.get(&id).copied().or_else(|| decl.init);
            let init = if let Some(init_id) = init_id {
                let init = self.eval_const_expr(init_id)?;
                match self.ctx.literals[init] {
                    LiteralValue::Int(i) => i,
                    _ => return Err(self.err_at(init_id, LowerErrorKind::TypeMismatch))
                }
            } else {
                min
            };
            self.global_vars.push(GlobalVar {
                symbol: id,
                min,
                max,
                init
            });
        }
        
        self.cursor = 0;
        self.state.build_var.finish();
        Ok(())
    }

    fn build_commands(&mut self) -> Result<(), LowerError> {
        while let Some(decl_id) = self.next() {
            let instance = match &self.ctx.ast_arena[decl_id] {
                Decl::Instantiation(inst) => *inst,
                _ => continue
            };
            let instance_id = self.instance_id.next();
            let module_id = match instance.module.symbol_id().map(|sym| self.ctx.symbol_table[sym].kind) {
                Some(SymbolKind::Module(id)) => id,
                _ => continue /* module name never resolved; already reported by the resolver */
            };

            /* the caches are lent out for this instance and handed back
               below, so their allocations are reused by every instance */
            let mut subst = std::mem::take(&mut self.subst);
            let mut label_subst = std::mem::take(&mut self.label_subst);
            subst.clear();
            label_subst.clear();

            /* only this instantiation's own bindings */
            let beg = instance.bindings.0.offset;
            let end= beg + instance.bindings.0.count;
            for i in beg..end {
                let binding = self.ctx.ast_arena[BindingId(i as u32)];
                match binding.kind {
                    BindingKind::Action => {
                        /* labels are never symbols: both sides stay plain text */
                        let local = binding.local.string_id().expect("a label binding's local name is always text");
                        let global = binding.global.string_id().expect("a label binding's global side is always text");
                        let rebind = match &self.ctx.strings[self.ctx.strings[global]] {
                            "?" => LabelRebind::Private,
                            _ => LabelRebind::Name(global)
                        };
                        label_subst.push((local, rebind));
                    },
                    BindingKind::Own | BindingKind::Observe => {
                        subst.push((Self::symbol(binding.local), Self::symbol(binding.global)));
                    }
                }
            }

            let instance_name = self.ctx.symbol_table[Self::symbol(instance.name)].txt;
            let transitions = match &self.ctx.ast_arena[module_id] {
                Decl::Module(module) => module.transitions,
                _ => panic!("An instance module must be a ModuleDecl; already reported by the resolver")
            };
            /* index, don't copy the span out: `build_command` needs `&mut self` */
            for t in 0..transitions.0.count as usize {
                let transition_id = self.ctx.ast_arena[transitions][t];
                let command = self.build_command(transition_id, &subst, &label_subst, instance_name, instance_id)?;
                self.commands.push(command);
            }
            self.subst = subst;
            self.label_subst = label_subst;
        }

        self.cursor = 0;
        self.state.build_commands.finish();
        Ok(())
    }

    /* One transition of a module, flattened into global-variable terms via
       its instantiation's own bindings: every module-local name in the
       guard, the weights and the updates is rewritten to the global
       variable it was bound to. */
    fn build_command(
        &mut self,
        trans_id: DeclId,
        subst: &Subst,
        label_subst: &LabelSubst,
        instance_name: StringIndex,
        instance: InstanceId
    ) -> Result<Command, LowerError> {
        let trans = match &self.ctx.ast_arena[trans_id] {
            Decl::Transition(t) => *t,
            _ => panic!("a module's transitions only ever hold TransitionDecl ids"),
        };
        /* a previous command which failed half way leaves these dirty */
        self.branches.clear();
        self.updates.clear();

        let guard = self.substitute(trans.guard, subst)?;
        for b in 0..trans.branches.0.count as usize {
            let branch = self.ctx.ast_arena[trans.branches][b];
            let weight = match branch.rate {
                Some(rate) => Some(self.substitute(rate, subst)?),
                None => None
            };
            for a in 0..branch.updates.0.count as usize {
                let assign = self.ctx.ast_arena[branch.updates][a];
                let target = Self::symbol(assign.target);
                let global = match lookup(subst, target) {
                    Some(global) => global,
                    None => return Err(self.err_at(assign.value, LowerErrorKind::UnboundState))
                };
                let value = self.substitute(assign.value, subst)?;
                self.updates.push(Update { symbol: global, value });
            }
            let updates = self.arena.add_updates(&mut self.updates);
            self.branches.push(CommandBranch { weight, updates });
        }
        let branches = self.resolve_weights(guard)?;
        let action = self.final_label(trans.action, LabelType::Action, label_subst, instance_name)?;
        let tag = self.final_label(trans.tag, LabelType::Tag, label_subst, instance_name)?;
        Ok(Command { guard, branches, action, tag, instance })
    }

    fn final_label(
        &mut self,
        name: Option<Name>,
        label_type: LabelType,
        label_subst: &LabelSubst,
        instance_name: StringIndex,
    ) -> Result<Option<StringIndex>, LowerError> {
        let Some(name) = name else { return Ok(None) };
        /* a declared label is plain text, never a symbol */
        let declared = name.string_id().expect("a declared label is always text");
        let label = declared;
        let rebind = label_subst.iter().rev().find(|(local, _)| *local == label).map(|(_, rebind)| rebind);
        let label = match rebind {
            None => label,
            Some(&LabelRebind::Name(id)) => id,
            Some(LabelRebind::Private) => {
                let label = &self.ctx.strings[self.ctx.strings[label]];
                self.string.push_str(label);
                self.string.push('.');
                let instance_name = &self.ctx.strings[self.ctx.strings[instance_name]];
                self.string.push_str(instance_name);
                let id = self.ctx.strings.insert(self.string.as_str(), StringPool::hash_string(self.string.as_str()));
                self.string.clear();
                id
            }
        };
        match self.labels.get(&label) {
            None => {
                self.labels.insert(label, label_type);
            },
            /* actions and tags share one namespace: a name can't be both */
            Some(&kind) if kind != label_type => {
                return Err(LowerError { id: None, kind: LowerErrorKind::LabelKindConflict(declared) });
            }
            Some(_) => {}
        }
        Ok(Some(label))
    }

    fn resolve_weights(&mut self, guard: ExprId) -> Result<CommandBranchSpan, LowerError> {
        match self.ctx.model_type {
            ModelType::Mdp => {
                /* weights mean nothing for an mdp, but every branch still
                   needs some concrete weight to carry */
                for i in 0..self.branches.len() {
                    if self.branches[i].weight.is_none() {
                        self.branches[i].weight = Some(self.one);
                    }
                }
            }
            ModelType::Ctmc => {
                if self.branches.len() > 1 {
                    for branch in & self.branches {
                        if branch.weight.is_none() {
                            return Err(self.err_at(guard, LowerErrorKind::MissingRate))
                        }
                    }
                } else if let Some(weight) = self.branches.first().map(|branch| branch.weight) {
                    /* a lone branch may omit its rate, defaulting to 1 */
                    if weight.is_none() {
                        self.branches[0].weight = Some(self.one);
                    }
                }
            }
            ModelType::Dtmc => {
                /* everything below works on `self.branches`: this command's
                   already-substituted weights. The AST branches belong to the
                   module template, shared by every instance of it. */
                let mut default_index = None;
                for i in 0..self.branches.len() {
                    if self.branches[i].weight.is_none() {
                        if default_index.is_some() {
                            return Err(self.err_at(guard, LowerErrorKind::AmbiguousDefaultWeight))
                        }
                        default_index = Some(i);
                    }
                }

                /* `None` as soon as any explicit weight isn't a constant */
                let mut folded = Some(0.0f64);
                for i in 0..self.branches.len() {
                    let Some(weight) = self.branches[i].weight else { continue };
                    let value = self.eval_const_expr(weight).ok().and_then(|id| match self.ctx.literals[id] {
                        LiteralValue::Bool(_) => None,
                        LiteralValue::Int(i) => Some(i as f64),
                        LiteralValue::Float(f) => Some(f)
                    });
                    folded = match (folded, value) {
                        (Some(sum), Some(value)) => Some(sum + value),
                        _ => None
                    };
                }

                const EPS: f64 = 1e-9;

                let remainder = match folded {
                    Some(f) if f > 1.0 + EPS => return Err(self.err_at(guard, LowerErrorKind::InvalidProbability)),
                    Some(f) if f >= 1.0 - EPS => None,
                    Some(f) => Some(self.new_literal_expr(LiteralValue::Float(1.0 - f))),
                    None => Some(self.build_remainder_expr())
                };

                match (remainder, default_index) {
                    (Some(remainder), Some(i)) => { self.branches[i].weight = Some(remainder) },
                    /* no branch omitted its weight: an implicit self-loop absorbs the rest */
                    (Some(remainder), None) => {
                        let updates = self.arena.add_updates(&mut self.updates);
                        self.branches.push(CommandBranch { weight: Some(remainder), updates });
                    },
                    /* nothing left over, so the omitted branch never fires */
                    (None, Some(i)) => {
                        self.branches[i].weight = Some(self.new_literal_expr(LiteralValue::Float(0.0)));
                    },
                    (None, None) => {}
                }
            }
        }
        Ok(self.arena.add_branches(&mut self.branches))
    }

    /* `1 - w1 - w2 - ...` over this command's explicit weights, left
       associative; used when some weight isn't a constant. */
    fn build_remainder_expr(&mut self) -> ExprId {
        let mut remainder = self.one;
        for i in 0..self.branches.len() {
            if let Some(rhs) = self.branches[i].weight {
                let expr = Expr::Binary { op: BinaryOp::Sub, lhs: remainder, rhs };
                remainder = self.ctx.ast_arena.add_expr(expr);
            }
        }
        remainder
    }

    fn substitute(&mut self, id: ExprId, subst: &Subst) -> Result<ExprId, LowerError> {
        let result = self.substitute_expr(id, subst)?;
        Ok(result.unwrap_or(id))
    }

    /* clones an expression tree into the arena, rewriting every module-local
       state reference to the global variable this instantiation bound it
       to; a Const reference is left untouched since it is already global */
    fn substitute_expr(&mut self, id: ExprId, subst: &Subst) -> Result<Option<ExprId>, LowerError> {
        let expr = self.ctx.ast_arena[id];
        let new_expr = match expr {
            Expr::Binary { op, lhs, rhs } => {
                let sub_lhs = self.substitute_expr(lhs, subst)?;
                let sub_rhs = self.substitute_expr(rhs, subst)?;
                match (sub_lhs, sub_rhs) {
                    (None,None) => return Ok(None),
                    _ => Expr::Binary { op, lhs: sub_lhs.unwrap_or(lhs), rhs: sub_rhs.unwrap_or(rhs) }
                }
            },
            Expr::Unary { op, operand } => {
                let operand = self.substitute_expr(operand, subst)?;
                if let Some(operand) = operand {
                    Expr::Unary { op, operand }
                } else {
                    return Ok(None)
                }
            },
            Expr::BoundedBinary { op, left, right, bound } => {
                let sub_left = self.substitute_expr(left, subst)?;
                let sub_right = self.substitute_expr(right, subst)?;
                let folded = self.fold_bound(bound)?;

                /* a bound which still needs folding counts as a change */
                match (sub_left, sub_right) {
                    (None,None) if folded == bound => { return Ok(None) },
                    _ => Expr::BoundedBinary { op, left: sub_left.unwrap_or(left), right: sub_right.unwrap_or(right), bound: folded }
                }
            },
            Expr::BoundedUnary { op, operand, bound } => {
                let sub_operand = self.substitute_expr(operand, subst)?;
                let folded = self.fold_bound(bound)?;
                if sub_operand.is_none() && folded == bound {
                    return Ok(None)
                }
                Expr::BoundedUnary { op, operand: sub_operand.unwrap_or(operand), bound: folded }
            },
            Expr::Id(name) => {
                let sym = Self::symbol(name);
                match self.ctx.symbol_table[sym].kind {
                    SymbolKind::OwnedState(_) | SymbolKind::ObservedState(_) => {
                        let global = match lookup(subst, sym) {
                            Some(global) => global,
                            None => return Err(self.err_at(id, LowerErrorKind::UnboundState))
                        };
                        Expr::Id(Name::Resolved(global))
                    },
                    SymbolKind::Const => {
                        let global = match self.consts.get(&sym) {
                            Some(&index) => index,
                            None => return Err(self.err_at(id, LowerErrorKind::NotConstExpr))
                        };
                        Expr::Literal(global)
                    },
                    /* a proposition is expanded in place, its own body
                       lowered recursively (it may name further
                       propositions) -- nothing past the lowerer ever sees
                       one. The body is already a tree, so no Group is
                       needed to keep its precedence. */
                    SymbolKind::Proposition(decl) => {
                        if self.expandings.contains(&sym) {
                            return Err(self.err_at(id, LowerErrorKind::CyclicProposition));
                        }
                        let body = match &self.ctx.ast_arena[decl] {
                            Decl::Proposition(prop) => prop.body,
                            _ => panic!("a Proposition symbol always names a PropositionDecl")
                        };
                        self.expandings.push(sym);
                        let lowered = self.substitute(body, subst)?;
                        self.expandings.pop();
                        return Ok(Some(lowered))
                    },
                    _ => return Ok(None)
                } 
            }
            Expr::Literal{..} => return Ok(None)
        };
        let expr_id = self.ctx.ast_arena.add_expr(new_expr);
        Ok(Some(expr_id))
    }

    /* a temporal bound (`F<=k`, `phi U<=k psi`, ...) must be a nonnegative
       integer constant, and unlike an ordinary subexpression it has to be
       fully evaluated here rather than just const-substituted -- the checker
       reads it back as a plain number, with no arithmetic evaluator of its
       own for it */
    fn fold_bound(&mut self, id: ExprId) -> Result<ExprId, LowerError> {
        let bound = self.eval_const_expr(id)?;
        match self.ctx.literals[bound] {
            /* already a plain literal: keep the node */
            Int(v) if v >= 0 && matches!(self.ctx.ast_arena[id], Expr::Literal(_)) => Ok(id),
            Int(v) if v >= 0 => Ok(self.new_literal_expr(Int(v))),
            _ => Err(self.err_at(id, LowerErrorKind::InvalidBound))
        }
    }

    /* every `rewards` declaration. Like a spec, a reward line is written
       over global names directly, so `substitute` only has to fold consts
       and expand propositions. `commands` supplies the final action and
       tag names an `on "label"` line has to match -- either kind will do. */
    fn build_rewards(&mut self) -> Result<(), LowerError> {
        while let Some(id) = self.next() {
            let rewards = match &self.ctx.ast_arena[id] {
                Decl::Rewards(decl) => decl.clone(),
                _ => continue
            };

            let symbol = Self::symbol(rewards.name);
            let beg = rewards.rewards_items.0.offset;
            let end = beg + rewards.rewards_items.0.count;

            for i in beg..end {
                let item = self.ctx.ast_arena[RewardItemId(i)].clone();
                /* only a literally negative value is caught here; one that
                   depends on state can only be caught while checking */
                let neg = match self.eval_const_expr(item.value) {
                    Ok(value) => match self.ctx.literals[value] {
                        Int(i) => i < 0,
                        Float(f) => f < 0.0,
                        _ => false
                    },
                    Err(_) => false
                };
                if neg { return Err(self.err_at(item.value, LowerErrorKind::NegativeReward)) }
                let guard = match item.guard {
                    Some(id) => self.substitute(id, &[])?,
                    None => self.new_literal_expr(LiteralValue::Bool(true))
                };
                let value = self.substitute(item.value, &[])?;
                match item.action {
                    None => { 
                        self.state_rewards.push(StateReward { guard, value });
                    },
                    Some(action) => { 
                        /* a label is plain text, never a symbol; any command's
                           final action or tag name will do */
                        let action = action.string_id().expect("a reward's `on` label is always text");
                        if !self.labels.contains_key(&action) {
                            return Err(self.err_at(value, LowerErrorKind::UnknownAction))
                        }
                        self.transition_rewards.push(TransitionReward { action: action, guard, value });
                    }
                }
            }

            let state_rewards = self.arena.add_state_rewards(&mut self.state_rewards);
            let transition_rewards = self.arena.add_transition_rewards( &mut self.transition_rewards);

            let reward_structure = RewardStructure{ symbol: symbol, state: state_rewards, transitions: transition_rewards};
            self.rewards.push(reward_structure);
        }

        self.cursor = 0;
        self.state.build_rewards = State::Finished;
        Ok(())
    }

    fn build_specs(&mut self) -> Result<(), LowerError> {
        while let Some(id) = self.next() {
            let spec = match &self.ctx.ast_arena[id] {
                Decl::Spec(spec) => spec.clone(),
                _ => continue
            };
            let body = match spec.body {
                SpecBody::Path(id) => {
                    let id = self.substitute(id, &[])?;
                    SpecBodyIR::Path(id)
                },
                SpecBody::Reward { structure, target } => {
                    let sym = Self::symbol(structure);
                    let structure 
                        = self.rewards
                            .iter()
                            .position(|reward| reward.symbol == sym)
                            .map(|pos| RewardStructureId(pos as u32))
                            .expect("the resolver only lets `R(name)` name a rewards declaration");
                    let target = match target {
                        RewardTarget::Cumulative(id) => RewardTargetIR::Cumulative(self.eval_step_count(id)?),
                        RewardTarget::Instant(id) => RewardTargetIR::Instant(self.eval_step_count(id)?),
                        RewardTarget::Reach(id) => RewardTargetIR::Reach(self.substitute(id, &[])?)
                    };
                    SpecBodyIR::Reward { structure: structure, target }
                }
            };
            let query = match spec.query {
                /* the threshold is a plain number: fold it like a bound */
                Some(ProbQuery::Bound(op, k)) => {
                    let value = self.eval_const_expr(k)?;
                    if matches!(self.ctx.literals[value], LiteralValue::Bool(_)) {
                        return Err(self.err_at(k, LowerErrorKind::TypeMismatch))
                    }
                    let k = self.ctx.ast_arena.add_expr(Expr::Literal(value));
                    Some(ProbQuery::Bound(op, k))
                },
                other => other
            };
            let name = self.ctx.symbol_table[Self::symbol(spec.name)].txt;
            self.specs.push(SpecIR { name, query, body });
        }
        self.cursor = 0;
        self.state.build_specs = State::Finished;
        Ok(())
    }

    fn eval_step_count(&mut self, id: ExprId) -> Result<u64, LowerError> {
        let result = self.eval_const_expr(id)?;
        match self.ctx.literals[result] {
            Int(i) if i >= 0 => Ok(i as u64),
            _ => Err(self.err_at(id, LowerErrorKind::TypeMismatch))
        }
    }

    /* the next top-level declaration */
    fn next(&mut self) -> Option<DeclId> {
        let decl = self.ctx.global_decls.get(self.cursor).copied();
        self.cursor += 1;
        decl
    }

    fn next_symbol(&mut self) -> Option<Symbol> {
        let symbol = self.ctx.symbol_table.get(SymbolId(self.cursor as u32)).cloned();
        self.cursor += 1;
        symbol
    }

    fn symbol(name: Name) -> SymbolId {
        name.symbol_id().expect("lowering requires a fully resolved AST")
    }

    fn err_at(&mut self, id: ExprId, kind: LowerErrorKind) -> LowerError {
        LowerError{ id: Some(id), kind }
    }

    fn new_literal_expr(&mut self, literal: LiteralValue) -> ExprId {
        let id = self.ctx.literals.insert(literal);
        self.ctx.ast_arena.add_expr(Expr::Literal(id))
    }
    
}