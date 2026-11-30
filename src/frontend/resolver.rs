use std::{collections::{BTreeMap, HashMap}, ops::Bound};

use crate::frontend::{ast::{arena::AstArena, decl::{AssignId, BindingId, BindingKind, Decl::{self, Const}, DeclId, DeclIdSpan, InitId, Instantiation, ProbQuery, RewardItem, RewardItemId, RewardTarget, SpecBody, TransitionBranchId}, expr::{Expr, ExprId}, symbol::{self, Name::{self, Resolved, Text}, Symbol, SymbolId, SymbolKind::{self, OwnedState}, SymbolTable}}, parser::{ModelType, ParserOutput}, resolver::ResolverError::TypeMismatch, string::{StringIndex, StringPool}, token::LiteralPool};

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum ResolverError {
    Unimplemented,
    DuplicateName,
    AlreadyResolved,
    UnknownIdentifier,
    TypeMismatch,
    InvalidAssignmentTarget
}

pub struct Resolver {
    ctx: ParserOutput,
    symbol_table: SymbolTable,
    globals: HashMap<StringIndex, SymbolId>,
    module_scopes: HashMap<DeclId, HashMap<StringIndex, SymbolId>>,
    warnings: Vec<ResolverError>,
    shared_labels: Vec<SharedLabelWarning>,
    done: bool,
    cursor: usize,
}

/* an `as` action which several instances of one module leave unbound; they
   all synchronise on its literal name */
#[derive(Debug, Clone, PartialEq)]
pub struct SharedLabelWarning {
    pub label: StringIndex,
    /* the names of the instances which leave it unbound */
    pub instances: Vec<StringIndex>,
}

#[derive(Debug)]
pub struct ResolverOutput {
    pub ast_arena: AstArena,
    pub literals: LiteralPool,
    pub strings: StringPool,
    pub model_type: ModelType,
    pub global_decls: Vec<DeclId>,
    pub symbol_table: SymbolTable,
    pub globals: HashMap<StringIndex, SymbolId>,
    pub module_scopes: HashMap<DeclId, HashMap<StringIndex, SymbolId>>,
    pub shared_labels: Vec<SharedLabelWarning>
}

impl Resolver {
    pub fn new(ctx: ParserOutput) -> Self {
        Self {
            ctx: ctx,
            globals: HashMap::new(),
            symbol_table: SymbolTable::new(),
            module_scopes: HashMap::new(),
            warnings: Vec::new(),
            shared_labels: Vec::new(),
            done: false,
            cursor: 0
        }
    } 

    pub fn warnings(&self) -> &[ResolverError] {
        self.warnings.as_slice()
    }

    pub fn take(self) -> (ResolverOutput, Vec<ResolverError>) {
        (ResolverOutput { 
            ast_arena: self.ctx.ast_arena, 
            literals: self.ctx.literals, 
            strings: self.ctx.strings, 
            model_type: self.ctx.model_type, 
            global_decls: self.ctx.global_decls, 
            symbol_table: self.symbol_table, 
            globals: self.globals,
            module_scopes: self.module_scopes,
            shared_labels: self.shared_labels
        }, self.warnings)
    }
    
    pub fn resolve(&mut self) {
        if !self.done {
            /* - every top-level name, plus a local scope per module keyed by the module's own DeclId. */
            self.register_globals();
            /* Own bindings -- create the global variables */
            self.register_own_bindings();
            /* an instantiation's parenthesised `(local = init, ...)` overrides --
            each local name must be one of the module's own *owned* states and never observed
            and its value is resolved in the same const-only context
            as the module's own `StateDecl.init`. */
            self.register_inits();
            /* `Observe` bindings, now that every `Own` binding exists */
            self.register_observe_bindings();
            /* everything that is just an expression tree to resolve  */
            self.resolve_bodies();
            self.check_label_sharing();
            self.done = true;
        }
    }

    fn set_decl_name(&mut self, decl_id: DeclId, symbol: SymbolId) {
        match &mut self.ctx.ast_arena[decl_id] {
            Decl::Const(c) => {
                c.name.resolve(symbol)
            },
            Decl::Instantiation(i) => {
                i.name.resolve(symbol);
            },
            Decl::Module(m) => {
                m.name.resolve(symbol);
            },
            Decl::Proposition(prop) => {
                prop.name.resolve(symbol);
            },
            Decl::Rewards(r) => {
                r.name.resolve(symbol);
            },
            Decl::Spec(s) => {
                s.name.resolve(symbol);
            },
            Decl::State(s) => {
                s.name.resolve(symbol);
            },
            Decl::Transition(_) => {}
        }
    }

    fn declare_global(&mut self, name: Name, kind: SymbolKind) -> SymbolId {
        match name {
            Name::Text(id) => {
                if let Some(id) = self.globals.get(&id) {
                    let id = *id;
                    self.warn(ResolverError::DuplicateName);
                    id
                } else {
                    let sym_id = self.symbol_table.add_symbol(Symbol{kind: kind, txt: id});
                    self.globals.insert(id, sym_id);
                    sym_id
                }
            }
            Name::Resolved(id) => {
                id
            }
        }
    }
    
    
    fn register_globals(&mut self) {
        self.cursor = 0;
        while let Some(id) = self.next() {
            let decl = &self.ctx.ast_arena[id];
            match decl {
                Decl::Const(c) => {
                    let name: Name =  c.name;
                    let sym = self.declare_global(name, SymbolKind::Const);
                    self.set_decl_name(id, sym);
                }
                &Decl::Module(module) => {
                    let sym = self.declare_global(module.name, SymbolKind::Module(id));
                    self.set_decl_name(id, sym);
                    self.register_module_scope(id, module.states, module.observed);
                }
                &Decl::Instantiation(instance) => {
                    let sym = self.declare_global(instance.name, SymbolKind::Instance);
                    self.set_decl_name(id, sym);
                }
                Decl::Spec(spec) => {
                    let sym = self.declare_global(spec.name, SymbolKind::Spec);
                    self.set_decl_name(id, sym);
                }
                Decl::Proposition(prop) => {
                    let sym = self.declare_global(prop.name, SymbolKind::Proposition(id));
                    self.set_decl_name(id, sym);
                }
                Decl::Rewards(reward) => {
                    let sym = self.declare_global(reward.name, SymbolKind::Rewards(id));
                    self.set_decl_name(id, sym);
                }
                Decl::State(_) | Decl::Transition(_) => {}
            }
        }
    }

    fn register_module_scope(&mut self, module: DeclId, states: DeclIdSpan, observed: DeclIdSpan) {
        let mut scope = HashMap::<StringIndex, SymbolId>::new();
        
        for state_id in self.ctx.ast_arena[states].to_vec() {
            self.register_local_state(&mut scope, state_id, SymbolKind::OwnedState(state_id));
        }

        for state_id in self.ctx.ast_arena[observed].to_vec() {
            self.register_local_state(&mut scope, state_id, SymbolKind::ObservedState(state_id));
        }

        self.module_scopes.insert(module, scope);
    }

    fn register_local_state(&mut self, scope: &mut HashMap<StringIndex, SymbolId>, state_id: DeclId, kind: SymbolKind) {
        let name = match &self.ctx.ast_arena[state_id] {
            Decl::State(s) => {
                s.name
            }
            _ => return
        };
        let id = name.string_id().unwrap();
        if scope.contains_key(&id) {
            self.warn(ResolverError::DuplicateName);
            return;
        }
        let sym = self.symbol_table.add_symbol(Symbol { kind: kind, txt: id});
        scope.insert(id, sym);
        self.set_decl_name(state_id, sym);
    }

    pub fn resolve_instance_module(&mut self, instance: &mut Instantiation) -> Option<DeclId> {
        let module = instance.module;
        let symbol_id = match module {
            Name::Text(id) => {
                match self.globals.get(&id) {
                    Some(sym) => *sym,
                    _ => {
                        self.warn(ResolverError::UnknownIdentifier);
                        return None
                    }
                }
            },
            Name::Resolved(id) => id
        };
        match self.symbol_table[symbol_id].kind {
            SymbolKind::Module(module_id) => {
                instance.module.resolve(symbol_id);
                Some(module_id)
            },
            _ => {
                self.warn(ResolverError::TypeMismatch);
                None
            }
        }
    }

    pub fn register_own_bindings(&mut self)  {
        self.cursor = 0;
        while let Some(id) = self.next() {
            let mut instance = match self.ctx.ast_arena[id] {
                Decl::Instantiation(instance) => instance,
                _ => continue
            };
            let module_id = match self.resolve_instance_module(&mut instance) {
                Some(id) => id,
                None => {
                    self.ctx.ast_arena[id] = Decl::Instantiation(instance);
                    continue
                }
            };
            self.ctx.ast_arena[id] = Decl::Instantiation(instance);
            let bindings = instance.bindings;
            let (beg, end) = {
                let beg = bindings.0.offset;
                (beg, beg + bindings.0.count)
            };
            for i in beg..end {
                self.resolve_own_or_action_binding(BindingId(i), module_id);
            }

        }
    }

    /* every label a module declares -- its `as` actions, plus its `label`
       tags unless `actions_only` */
    fn declared_labels(&self, module: DeclId, actions_only: bool) -> Vec<StringIndex> {
        let transitions = match &self.ctx.ast_arena[module] {
            Decl::Module(module) => {
                module.transitions
            }
            _ => { return Vec::new(); }
        };
        let mut labels = Vec::new();
        self.ctx.ast_arena[transitions].iter()
            .flat_map(|decl| match &self.ctx.ast_arena[*decl] {
                Decl::Transition(trans) =>
                    [trans.action, if actions_only { None } else { trans.tag }],
                _ => {
                    [None, None]
                }
            })
            .flatten()
            .filter_map(|name| name.string_id() )
            .for_each(|label| {
                if !labels.contains(&label) {
                    labels.push(label);
                }
            });
        labels
    }

    /* Warns (doesn't error -- an unbound label defaulting to its own
       literal name is legal and often exactly what's wanted between
       *different* module templates) when the *same* module template is
       instantiated more than once and a label it declares is left unbound
       in two or more of those instantiations -- since an unbound label
       shares its literal name, those instantiations will silently
       synchronise on it. Runs after `register_own_bindings`, once every
       binding's `kind` has settled. */
    fn check_label_sharing(&mut self) {
        /* ordered, so that warnings come out in the same order every run */
        let mut by_module = BTreeMap::<DeclId, Vec<Instantiation>>::new();
        for &id in &self.ctx.global_decls {
            let Decl::Instantiation(instance) = self.ctx.ast_arena[id] else { continue };
            let Resolved(module_symbol) = instance.module else { continue };
            if let SymbolKind::Module(module_id) = self.symbol_table[module_symbol].kind {
                by_module.entry(module_id).or_default().push(instance);
            }
        }

        for (module_id, instances) in by_module {
            if instances.len() < 2 {
                continue;
            }
            /* only `as` actions: a `label` tag shared across instances
               just pools their rewards, it never changes behaviour */
            for label in self.declared_labels(module_id, true) {
                let unbound: Vec<StringIndex> = instances.iter()
                    .filter(|instance| {
                        !self.ctx.ast_arena[instance.bindings].iter().any(|binding| {
                            binding.kind == BindingKind::Action && binding.local == Text(label)
                        })
                    })
                    /* instance names are already resolved by this point, so
                       look their text up through the symbol table */
                    .filter_map(|instance| match instance.name {
                        Resolved(symbol) => Some(self.symbol_table[symbol].txt),
                        Text(_) => None
                    })
                    .collect();
                if unbound.len() >= 2 {
                    self.shared_labels.push(SharedLabelWarning { label, instances: unbound });
                }
            }
        }
    }

    fn resolve_own_or_action_binding(&mut self, id: BindingId, module_id: DeclId) {
        //let module = self.ctx.ast_arena[module_id].clone();
        let local_name = self.ctx.ast_arena[id].local.string_id().unwrap();
        if self.declared_labels(module_id, false).contains(&local_name) {
            let binding = &mut self.ctx.ast_arena[id];
            binding.kind = BindingKind::Action;
            return;
        }
        let binding = self.ctx.ast_arena[id];
        let local_symbol = self.module_scopes.get(&module_id).and_then(|scope| scope.get(&binding.local.string_id().unwrap()));
        let local_symbol = match local_symbol {
            Some(sym) => *sym,
            None => { self.warn(ResolverError::UnknownIdentifier); return }
        };
        let state_decl_id = match self.symbol_table[local_symbol].kind {
            SymbolKind::OwnedState(id) => id,
            SymbolKind::ObservedState(_) => {
                self.ctx.ast_arena[id].kind = BindingKind::Observe;
                return;
            },
            _ => {
                self.warn(ResolverError::TypeMismatch);
                return;
            }
        };
        self.ctx.ast_arena[id].local.resolve(local_symbol);
        let global = self.ctx.ast_arena[id].global;
        let txt = global.text(&self.ctx.strings).unwrap();
        let string_id = global.string_id().unwrap();
        if txt == "?" {
            // "=?" only works with rebinding labels not states
            self.warn(ResolverError::TypeMismatch);
            return;
        }
        if self.globals.contains_key(&string_id) {
            self.warn(ResolverError::DuplicateName);
            return;
        }
        let global_symbol = self.symbol_table.add_symbol(Symbol { kind: SymbolKind::GlobalVar(state_decl_id), txt: string_id });
        self.globals.insert(string_id, global_symbol);
        self.ctx.ast_arena[id].global.resolve(global_symbol);
    } 

    fn next(&mut self) -> Option<DeclId> {
        let id = self.ctx.global_decls.get(self.cursor).map(|id| *id);
        self.cursor += 1;
        id
    }

    pub fn register_inits(&mut self) {
        self.cursor = 0;
        while let Some(id) = self.next() {
            let instance = match self.ctx.ast_arena[id] {
                Decl::Instantiation(instance) => instance,
                _ => continue
            };
            let module_decl_id = match instance.module {
                Name::Text(_) => { continue },
                Name::Resolved(module_symbol) => {
                    let sym = self.symbol_table[module_symbol].kind;
                    match sym {
                        SymbolKind::Module(id) => id,
                        _ => { continue }
                    }
                }
            };
            let (beg, end) = {
                let span = instance.inits;
                let beg = span.0.offset;
                let end = beg + span.0.count;
                (beg, end)
            };
            for i in beg..end {
                let mut init = self.ctx.ast_arena[InitId(i)];
                if let Some(string_id) = init.target.string_id() {
                    let sym
                        = self.module_scopes
                            .get(&module_decl_id)
                            .and_then(|scope| scope.get(&string_id))
                            .map(|id| (*id, self.symbol_table[*id].kind));
                    match sym {
                        Some((id, SymbolKind::OwnedState(_))) => init.target.resolve(id),
                        Some(_) => self.warn(ResolverError::TypeMismatch),
                        _ => self.warn(ResolverError::UnknownIdentifier)
                    }
                }
                self.resolve_expr(init.initializer, None, false);
                self.ctx.ast_arena[InitId(i)] = init;
            }
        }
    }

    fn register_observe_bindings(&mut self) {
        self.cursor = 0;
        while let Some(id) = self.next() {
            let mut instance = match self.ctx.ast_arena[id] {
                Decl::Instantiation(instance) => instance,
                _ => { continue; }
            };
            let mut module_decl_id = {
                let module = instance.module;
                match module {
                    Name::Resolved(symbol) => {
                        match self.symbol_table[symbol].kind {
                            SymbolKind::Module(id) => id,
                            _ => { continue }
                        }
                    }
                    _ => { continue }
                }
            };
            let (beg, end) = {
                let bindings = instance.bindings;
                let beg = bindings.0.offset;
                let end = bindings.0.count + beg;
                (beg, end)
            };
            for i in beg..end {
                if self.ctx.ast_arena[BindingId(i)].kind == BindingKind::Observe {
                    self.resolve_observe_binding(BindingId(i), module_decl_id);
                }
            }
        }
    }

    fn resolve_observe_binding(&mut self, id: BindingId, module_id: DeclId) {
        let (local, global) = {
            let binding = &self.ctx.ast_arena[id];
            (binding.local, binding.global)
        };
        if let Text(string_id) = local {
            let local_sym 
                = self.module_scopes[&module_id]
                    .get(&string_id)
                    .map(|id| (*id, self.symbol_table[*id].kind));            
            match local_sym {
                Some((sym_id, SymbolKind::ObservedState(_))) => {
                    self.ctx.ast_arena[id].local.resolve(sym_id);
                },
                Some(_) => { self.warn(ResolverError::TypeMismatch)},
                None => { self.warn(ResolverError::UnknownIdentifier);}
            }
        }

        if let Text(string_id) = global {
            if &self.ctx.strings[self.ctx.strings[string_id]] == "?" {
                self.warn(ResolverError::TypeMismatch);
                return;
            }
            match self.globals.get(&string_id).copied() {
                Some(sym_id) => match self.symbol_table[sym_id].kind {
                    SymbolKind::GlobalVar(_) => self.ctx.ast_arena[id].global.resolve(sym_id),
                    _ => self.warn(ResolverError::TypeMismatch)
                },
                None => { self.warn(ResolverError::UnknownIdentifier);}
            }
        }
    }

    fn resolve_bodies(&mut self) {
        self.cursor = 0;
        while let Some(id) = self.next() {
            match &self.ctx.ast_arena[id] {
                Decl::Const(c) => {
                    self.resolve_expr(c.value, None, false);
                },
                Decl::Module(m) => {
                    let m = m.clone();
                    for span in [m.states, m.observed] {
                        for state_id in self.ctx.ast_arena[span].to_vec() {
                            self.resolve_state_decl(state_id);
                        }
                    }
                    for trans_id in self.ctx.ast_arena[m.transitions].to_vec() {
                        self.resolve_transition_decl(trans_id, id);
                    }
                },
                Decl::Rewards(reward) => {
                    let (beg, end) = {
                        let beg = reward.rewards_items.0.offset;
                        (beg, beg + reward.rewards_items.0.count)
                    };
                    for i in beg..end {
                        let item = self.ctx.ast_arena[RewardItemId(i)].clone();
                        if let Some(guard) = item.guard {
                            self.resolve_expr(guard, None, false);
                        }
                        self.resolve_expr(item.value, None, false);
                    }
                },
                Decl::Spec(spec) => {
                    let spec = spec.clone();
                    match spec.body {
                        SpecBody::Path(expr) => {
                            self.resolve_expr(expr, None, true);
                        },
                        SpecBody::Reward { structure, target } => {
                            self.resolve_rewards_structure(id, structure);
                            /* `F phi`'s target and the `C<=k`/`I=k` step
                               counts are all plain state expressions */
                            let (RewardTarget::Reach(e) | RewardTarget::Cumulative(e) | RewardTarget::Instant(e)) = target;
                            self.resolve_expr(e, None, false);
                        },
                    }
                    if let Some(ProbQuery::Bound(op, expr)) = spec.query {
                        self.resolve_expr(expr, None, false);
                    }
                },
                Decl::Proposition(prop) => {
                    self.resolve_expr(prop.body, None, false);
                },
                Decl::Instantiation(_) | Decl::State(_) | Decl::Transition(_) => {}
            }
        }
    }

    fn resolve_state_decl(&mut self, id: DeclId) {
        let (range, init) = match &self.ctx.ast_arena[id] {
            Decl::State(state) => (state.range.clone(), state.init),
            _ => { return }
        };
        if let Some(id) = init {
            self.resolve_expr(id, None, false);
        }

        self.resolve_expr(range.beg, None, false);
        self.resolve_expr(range.end, None, false);
    }

    fn resolve_transition_decl(&mut self, id: DeclId, module_id: DeclId) {
        let trans = match &self.ctx.ast_arena[id] {
            Decl::Transition(trans) => trans.clone(),
            _ => { return }
        };
        self.resolve_expr(trans.guard, Some(module_id), false);
        let beg = trans.branches.0.offset;
        let end = beg + trans.branches.0.count;
        for i in beg..end {
            let branch = self.ctx.ast_arena[TransitionBranchId(i)];
            if let Some(rate) = branch.rate {
                self.resolve_expr(rate, Some(module_id), false);
            }
            let beg = branch.updates.0.offset;
            let end = beg + branch.updates.0.count;
            for j in beg..end {
                self.resolve_assignment(AssignId(j), module_id);
            }
        }
    }

    fn resolve_rewards_structure(&mut self, id: DeclId, structure: Name){
        let string_id = match structure {
            Text(id) => id,
            Resolved(_) => { return; }
        };
        let sym 
            = match self.globals.get(&string_id) {
                Some(&id) => id,
                None => { self.warn(ResolverError::UnknownIdentifier); return; }
            };
        if !matches!(self.symbol_table[sym].kind, SymbolKind::Rewards(_)) {
            self.warn(ResolverError::TypeMismatch);
            return;
        }
        if let Decl::Spec(spec) = &mut self.ctx.ast_arena[id] {
            if let SpecBody::Reward { structure, .. } = &mut spec.body {
                structure.resolve(sym);
            }
        }
    }

    fn resolve_assignment(&mut self, id: AssignId, module_id: DeclId) {
        let (target, value) = {
            let assign = &self.ctx.ast_arena[id];
            (assign.target, assign.value)
        };
        if let Name::Text(index) = target {
            let sym_id = self.module_scopes[&module_id].get(&index);
            let kind = sym_id.map(|&id| self.symbol_table[id].kind);
            match kind {
                Some(SymbolKind::OwnedState(_)) => {
                    self.ctx.ast_arena[id].target.resolve(sym_id.cloned().unwrap());
                },
                Some(_) => {
                    self.warn(ResolverError::InvalidAssignmentTarget);
                }
                None => {
                    self.warn(ResolverError::UnknownIdentifier);
                }
            }
        }
        /* the value is checked even when the target is bad */
        self.resolve_expr(value,Some(module_id), false);
    }

    fn resolve_expr(&mut self, expr_id: ExprId, module_decl: Option<DeclId>, allow_temporal: bool) {
        match &self.ctx.ast_arena[expr_id] {
            &Expr::Binary { op, lhs, rhs } => {
                if op.is_temporal() && !allow_temporal {
                    self.warn(ResolverError::TypeMismatch);
                }
                self.resolve_expr(lhs, module_decl, allow_temporal);
                self.resolve_expr(rhs, module_decl, allow_temporal);
            },
            &Expr::Unary { op, operand } => {
                if op.is_temporal() && !allow_temporal {
                    self.warn(ResolverError::TypeMismatch);
                }
                self.resolve_expr(operand, module_decl, allow_temporal);
            },
            &Expr::BoundedBinary { op, left, right, bound } => {
                if !allow_temporal {
                    self.warn(ResolverError::TypeMismatch);
                }
                self.resolve_expr(left, module_decl, allow_temporal);
                self.resolve_expr(right, module_decl, allow_temporal);
                /* the bound is a step count, never a path formula */
                self.resolve_expr(bound, module_decl, false);
            },
            &Expr::BoundedUnary { op, operand, bound } => {
                if !allow_temporal {
                    self.warn(ResolverError::TypeMismatch);
                }
                self.resolve_expr(operand, module_decl, allow_temporal);
                /* the bound is a step count, never a path formula */
                self.resolve_expr(bound, module_decl, false);
            },
            &Expr::Id(id) => { self.resolve_identifier(id, expr_id, module_decl); },
            Expr::Literal(_) => {}
        }
    }

    fn resolve_identifier(&mut self, name: Name, expr_id: ExprId, module_id: Option<DeclId>) {
        let string_id = match name {
            Resolved(_) => { return },
            Text(id) => id
        };
        let sym 
            = module_id
                .and_then(|m| self.module_scopes.get(&m))
                .and_then(|table| table.get(&string_id))
                .or_else(|| self.globals.get(&string_id))
                .copied();
        let sym = match sym {
            Some(sym) => sym,
            None => { self.warn(ResolverError::UnknownIdentifier); return }
        };
        let valid = match self.symbol_table[sym].kind {
            SymbolKind::Const => true,
            SymbolKind::OwnedState(_) | SymbolKind::ObservedState(_) => module_id.is_some(),
            SymbolKind::GlobalVar(_) | SymbolKind::Proposition(_) => module_id.is_none(),
            _ => false
        };
        if !valid {
            self.warn(TypeMismatch);
            return;
        }
        if let Expr::Id(name) = &mut self.ctx.ast_arena[expr_id] {
            name.resolve(sym);
        }
    }

    fn warn(&mut self, err: ResolverError) {
        self.warnings.push(err);
    }
}