use crate::frontend::{ast::{arena::AstArena, decl::{AssignSpan, Assignment, Binding, BindingKind, ConstDecl, Decl, DeclId, Initialization, Instantiation, ModuleDecl, ProbQuery, PropositionDecl,RewardItem, RewardTarget, RewardsDecl, SpecBody, SpecDecl, StateDecl, StateRange, TransitionBranch, TransitionDecl}, expr::{BinaryOp, Expr, ExprArena, ExprId, UnaryOp}, symbol::{Name, SymbolKind::Spec}}, common::Span, lexer::{LexerError, LexerOutput}, string::{StringIndex, StringPool}, token::{LiteralIndex, LiteralPool, LiteralValue, Token, TokenId, TokenKind::{self, Init, P}, ValueType}};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelType {
    Dtmc, Ctmc, Mdp
}

#[derive(Debug, Clone, Copy)]
pub enum ParserErrorKind {
    Unimplemented,
    NoModelType,
    NotAModelType,
    ExpectedNewline,
    ExpectedIndent,
    ExpectedDedent,
    Unrecoverable,
    NotValidToken,
    NoExpectedToken,
    NotExpectedToken,
    ExpectedDeclarationType,
    NotRewardTarget,
    InvalidBound,
    DuplicateLabel
}

#[derive(Debug, Clone, Copy)]
pub struct ParserError {
    err: ParserErrorKind,
    id: TokenId
}

impl ParserError {
    fn new(err: ParserErrorKind, id: TokenId) -> Self {
        Self {
            err: err,
            id: id
        }
    }
}

struct ParserScratches {
    states: Vec<DeclId>,
    observed: Vec<DeclId>,
    transitions: Vec<DeclId>,
    branches: Vec<TransitionBranch>,
    assignments: Vec<Assignment>,
    items: Vec<RewardItem>,
    inits: Vec<Initialization>,
    bindings: Vec<Binding>
}

impl ParserScratches {
    pub fn new() -> Self {
        Self { 
            states: Vec::new(), 
            observed: Vec::new(), 
            transitions: Vec::new(),
            branches: Vec::new(),
            assignments: Vec::new(),
            items: Vec::new(),
            inits: Vec::new(),
            bindings: Vec::new()
        }
    }
    pub fn shrink(&mut self) {
        self.states.shrink_to_fit();
        self.observed.shrink_to_fit();
        self.transitions.shrink_to_fit();
        self.branches.shrink_to_fit();
        self.assignments.shrink_to_fit();
        self.items.shrink_to_fit();
        self.inits.shrink_to_fit();
        self.bindings.shrink_to_fit();
    }
}


pub struct Parser {
    ctx: LexerOutput,
    arena: AstArena,
    model_type: Option<ModelType>,
    global_decls: Vec<DeclId>,
    cursor: usize,
    scratch: ParserScratches,
}

pub struct ParserOutput {
    pub literals: LiteralPool,
    pub strings: StringPool,
    pub ast_arena: AstArena,
    pub model_type: ModelType,
    pub global_decls: Vec<DeclId>
}

impl Parser {
    pub fn new(ctx: LexerOutput) -> Self {
        Self {
            ctx: ctx,
            arena: AstArena::new(),
            model_type: None,
            cursor: 0,
            global_decls: Vec::new(),
            scratch: ParserScratches::new()
        }
    }
    pub fn take(self) -> ParserOutput {
        ParserOutput { 
            literals: self.ctx.literals, 
            strings: self.ctx.strpool, 
            ast_arena: self.arena, 
            model_type: self.model_type.unwrap(),
            global_decls: self.global_decls 
        }
    }

    pub fn parse(&mut self) -> Result<(), ParserError> {
        if self.model_type.is_none() {
            self.model_type = Some(self.parse_model_type()?);
            self.consume_newline()?;
        }
        while let Some(id) = self.next()? {
            self.global_decls.push(id);
        }
        Ok(())
    }

    pub fn recover(&mut self, err: ParserError) -> Result<(), ParserError> {
        Err(ParserError::new(ParserErrorKind::Unimplemented, self.get_cursor()))
    }

    fn parse_model_type(&mut self) -> Result<ModelType, ParserError> {
        let token 
            = self.peek()
                .ok_or(
                    ParserError::new(
                        ParserErrorKind::NoModelType, 
                        self.get_cursor()
                    )
                )?;
        let kind = match token.kind {
            TokenKind::Ctmc => Ok(ModelType::Ctmc),
            TokenKind::Dtmc => Ok(ModelType::Dtmc),
            TokenKind::Mdp => Ok(ModelType::Mdp),
            _ => {
                return Err(ParserError::new(ParserErrorKind::NotAModelType, self.get_cursor()));
            }
        }?;
        self.advance();
        Ok(kind)
    }

    fn next(&mut self) -> Result<Option<DeclId>, ParserError> {
        let off: TokenId = self.get_cursor();
        match self.peek_kind() {
            None | Some(TokenKind::Eof) => Ok(None),
            Some(TokenKind::Const) => {
                self.advance();
                self.parse_const_block()?;
                self.next()
            },
            Some(TokenKind::Id) => {
                let name = self.consume_name()?;
                self.consume(|token: &Token| token.kind == TokenKind::Eq)?;
                let token
                    = self.advance()
                        .ok_or_else(|| ParserError::new(ParserErrorKind::ExpectedDeclarationType,self.get_cursor()))?;
                match token.kind {
                    TokenKind::Module => Ok(Some(self.parse_module_decl(name)?)),
                    TokenKind::Rewards => Ok(Some(self.parse_rewards_decl(name)?)),
                    TokenKind::Spec => Ok(Some(self.parse_spec_decl(name)?)),
                    TokenKind::Proposition => Ok(Some(self.parse_proposition_decl(name)?)),
                    TokenKind::Id => {
                        let module = Name::Text(token.get_string_id().unwrap());
                        Ok(Some(self.parse_instantiation(name, module)?))
                    },
                    _ => Err(ParserError::new(ParserErrorKind::Unimplemented, off))
                }
            },
            _ => {
                Err(ParserError::new(ParserErrorKind::Unimplemented, off))
            }
        }
    }

    fn advance(&mut self) -> Option<Token> {
        let token = self.peek().map(|token| *token );
        if token.is_some() {
            self.cursor += 1
        }
        token
    }

    fn peek(&self) -> Option<&Token> {
        self.ctx.tokens.get(self.cursor)
    }

    fn peek_kind(&self) -> Option<TokenKind> {
        self.ctx.tokens.get(self.cursor).map(|token| token.kind )
    }

    fn peek_at(&self, i: usize) -> Option<&Token> {
        self.ctx.tokens.get(self.cursor + i)
    }

    fn peek_kind_at(&self, i: usize) -> Option<TokenKind> {
        self.ctx.tokens.get(self.cursor + i).map(|token| token.kind )
    }

    fn consume_if<F>(&mut self, pred: F) -> Option<Token> 
    where F: Fn(&Token) -> bool {
        let token = self.peek()?;
        if pred(token) {
            let token = *token;
            self.advance();
            Some(token)
        } else {
            None
        }
    }

    fn consume<F>(&mut self, pred: F) -> Result<Token, ParserError>
    where F: Fn(&Token) -> bool {
        let token = self.peek();
        if let Some(token) = token {
            if pred(token) {
                let token = *token;
                self.advance();
                Ok(token)
            } else {
                Err(ParserError::new(ParserErrorKind::NotExpectedToken, self.get_cursor()))
            }
        } else {
            Err(ParserError::new(ParserErrorKind::NoExpectedToken, self.get_cursor()))
        }
    }

    fn consume_newline(&mut self) -> Result<(), ParserError> {
        if let Some(TokenKind::NewLine) = self.peek_kind() {
            self.advance();
            Ok(())
        } else {
            Err(ParserError::new(ParserErrorKind::ExpectedNewline, self.get_cursor()))
        }
    }
    
    fn consume_indent(&mut self) -> Result<(), ParserError> {
        if let Some(TokenKind::Indent) = self.peek_kind() {
            self.advance();
            Ok(())
        } else {
            Err(ParserError::new(ParserErrorKind::ExpectedIndent, self.get_cursor()))
        }
    }

    fn consume_dedent(&mut self) -> Result<(), ParserError> {
        if let Some(TokenKind::Dedent) = self.peek_kind() {
            self.advance();
            Ok(())
        } else {
            Err(ParserError::new(ParserErrorKind::ExpectedDedent, self.get_cursor()))
        }
    }

    fn consume_name(&mut self) -> Result<Name, ParserError> {
        let token = self.consume(|token| token.kind == TokenKind::Id)?;
        Ok(Name::Text(token.get_string_id().unwrap()))
    }

    fn get_cursor(&self) -> TokenId {
        TokenId(self.cursor as u32)
    }

    fn parse_module_decl(&mut self, name: Name) -> Result<DeclId, ParserError> {
        self.scratch.states.clear();
        self.scratch.observed.clear();
        self.scratch.transitions.clear();

        self.consume_newline()?;
        self.consume_indent()?;

        while let Some(TokenKind::Id) = self.peek_kind() {
            let id = self.parse_state_decl()?;
            self.scratch.states.push(id);
        }

        if self.consume_if(|token| token.kind == TokenKind::Observe).is_some() {
            self.consume_until_dedent(|p| {
                let id = p.parse_state_decl()?;
                p.scratch.observed.push(id);
                Ok(())
            })?;
        }

        self.consume(|token| token.kind == TokenKind::Where)?;
        self.consume_until_dedent(|p| {
            let id = p.parse_transition()?;
            p.scratch.transitions.push(id);
            Ok(())
        })?;
        self.consume_dedent()?;

        let state_span = self.arena.add_decl_ids(self.scratch.states.as_slice());
        let observed_span = self.arena.add_decl_ids(self.scratch.observed.as_slice());
        let transition_span = self.arena.add_decl_ids(self.scratch.transitions.as_slice());

        let module = ModuleDecl{
            name: name,
            states: state_span,
            observed: observed_span,
            transitions: transition_span
        };

        let id = self.arena.add_decl(Decl::Module(module));
        Ok(id)
    }

    fn parse_state_decl(&mut self) -> Result<DeclId, ParserError> {
        let name = self.consume_name()?;
        self.consume(|tok| tok.kind == TokenKind::Colon)?;
        let range = self.parse_range()?;
        let init 
            = if self.consume_if(|token| token.kind == TokenKind::Eq).is_some() {
                let id = self.parse_expr()?;
                Some(id)
            } else {
                None
            };
        self.consume_newline()?;
        let id = self.arena.add_decl(Decl::State(StateDecl { name: name, range: range, init: init }));
        Ok(id)
    }

    fn parse_transition(&mut self) -> Result<DeclId, ParserError> {
        let guard = self.parse_expr()?;
        self.consume(|token| token.kind == TokenKind::Arrow)?;

        let mut action = None;
        let mut tag = None;
        // number of continuation indents which are still open
        let mut depth: u32 = 0;
        self.scratch.branches.clear();

        loop {
            match self.peek_kind() {
                Some(TokenKind::Id | TokenKind::LeftBracket) => {
                    let branch = self.parse_transition_branch()?;
                    self.scratch.branches.push(branch);
                },
                Some(kind @ (TokenKind::As | TokenKind::Label)) => {
                    let slot = if kind == TokenKind::As { &mut action } else { &mut tag };
                    if slot.is_some() {
                        return Err(ParserError::new(ParserErrorKind::DuplicateLabel, self.get_cursor()));
                    }
                    self.advance();
                    *slot = Some(self.parse_action_label()?);
                },
                _ => {
                    self.consume_newline()?;
                    if self.consume_if(|token| token.kind == TokenKind::Indent).is_some() {
                        depth += 1;
                        continue;
                    }
                    let mut dedented = false;
                    while depth > 0 && self.consume_if(|token| token.kind == TokenKind::Dedent).is_some() {
                        depth -= 1;
                        dedented = true;
                    }
                    if depth > 0 {
                        // still inside the continuation block
                        continue;
                    }
                    // no guard starts with these, so they extend this transition
                    let extends = !dedented && matches!(
                        self.peek_kind(),
                        Some(TokenKind::LeftBracket | TokenKind::As | TokenKind::Label)
                    );
                    if !extends {
                        break;
                    }
                }
            }
        }

        let branch_span = self.arena.add_transition_branches(self.scratch.branches.as_slice());
        let decl = TransitionDecl{
            guard: guard,
            action: action,
            tag: tag,
            branches: branch_span
        };
        let id = self.arena.add_decl(Decl::Transition(decl));
        self.scratch.branches.clear();

        Ok(id)
    }

    fn parse_transition_branch(&mut self) -> Result<TransitionBranch, ParserError> {
        let rate = {
            if self.consume_if(|tok| tok.kind == TokenKind::LeftBracket).is_some() {
                let id = self.parse_expr()?;
                self.consume(|tok| tok.kind == TokenKind::RightBracket)?;
                Some(id)
            } else {
                None
            }
        };
        self.scratch.assignments.clear();
        let update = self.parse_assignment()?;
        self.scratch.assignments.push(update);
        while self.consume_if(|tok| matches!(tok.kind, TokenKind::Comma | TokenKind::Colon | TokenKind::Semicolon)).is_some() {
            let update = self.parse_assignment()?;
            self.scratch.assignments.push(update);
        }
        let span = {
            let offset = self.arena.assignments.len();
            let count = self.scratch.assignments.len();
            self.arena.assignments.append(&mut self.scratch.assignments);
            AssignSpan(Span{offset: offset as u32, count: count as u32})
        };
        Ok(TransitionBranch{ rate: rate, updates: span })
    }

    fn parse_action_label(&mut self) -> Result<Name, ParserError> {
        match self.peek_kind() {
            Some(TokenKind::StringLiteral) | Some(TokenKind::Id) => {
                let token = self.advance().unwrap();
                let name = Name::Text(StringIndex(token.value.unwrap()));
                Ok(name)
            }
            _ => {
                Err(ParserError::new(ParserErrorKind::NotValidToken, self.get_cursor()))       
            }
        }
    }

    fn parse_range(&mut self) -> Result<StateRange, ParserError> {
        self.consume(|tok| tok.kind == TokenKind::LeftBracket)?;
        let beg = self.parse_expr()?;
        self.consume(|tok| tok.kind == TokenKind::TripleDot)?;
        let end = self.parse_expr()?;
        self.consume(|tok: &Token| tok.kind == TokenKind::RightBracket)?;
        Ok(StateRange{beg: beg, end: end})
    }

    fn parse_rewards_decl(&mut self, name: Name) -> Result<DeclId, ParserError> {
        self.scratch.items.clear();
        self.consume_until_dedent(|p| {
            let item = p.parse_reward_item()?;
            p.scratch.items.push(item);
            Ok(())
        })?;
        let span = self.arena.add_reward_items(&mut self.scratch.items);
        let decl = RewardsDecl{
            name: name,
            rewards_items: span
        };
        let id = self.arena.add_decl(Decl::Rewards(decl));
        Ok(id)
    }

    /* (Expr ("on" ActionLabel)? | "on" ActionLabel) "->" Expr NewLine */
    fn parse_reward_item(&mut self) -> Result<RewardItem, ParserError> {
        let guard 
            = if self.consume_if(|token| token.kind == TokenKind::On).is_some() {
                None
            } else {
                Some(self.parse_expr()?)
            };
        // a missing guard means `on` has already been consumed
        let action = if guard.is_none() || self.consume_if(|token| token.kind == TokenKind::On).is_some() {
            Some(self.parse_action_label()?)
        } else {
            None
        };
        self.consume(|tok| tok.kind == TokenKind::Arrow)?;
        let value = self.parse_expr()?;
        self.consume_newline()?;
        Ok(RewardItem{ guard, action, value})
    }

    /*
        Id "=" "proposition" Expr
        The expression is either on the same line, or pushed onto its own
        indented line.
    */
    fn parse_proposition_decl(&mut self, name: Name) -> Result<DeclId, ParserError> {
        let indented = self.consume_if(|token| token.kind == TokenKind::NewLine).is_some();
        if indented {
            self.consume_indent()?;
        }
        let body = self.parse_expr()?;
        self.consume_newline()?;
        if indented {
            self.consume_dedent()?;
        }
        let id = self.arena.add_decl(Decl::Proposition(PropositionDecl { name, body }));
        Ok(id)
    }

    /*
        Id "=" "spec" ("P" Query)? "[" Expr "]"
        Id "=" "spec" "R" "(" Id ")" Query "[" RewardTarget "]"
    */
    fn parse_spec_decl(&mut self, name: Name) -> Result<DeclId, ParserError> {
        let (query, body) = {
            if self.consume_if(|token| token.kind == TokenKind::R).is_some() {
                self.consume(|token| token.kind == TokenKind::LeftParen)?;
                let structure = self.consume(|token| token.kind == TokenKind::Id)?;
                self.consume(|token| token.kind == TokenKind::RightParen)?;
                let query = self.parse_query()?;

                self.consume(|token| token.kind == TokenKind::LeftBracket)?;
                let target = self.parse_reward_target()?;
                self.consume(|token| token.kind == TokenKind::RightBracket)?;
        
                let structure = Name::Text(structure.get_string_id().unwrap());
                let body = SpecBody::Reward { structure, target };
                (Some(query), body)
            } else {
                let query = match self.consume_if(|token| token.kind == TokenKind::P) {
                    Some(_) => Some(self.parse_query()?),
                    _ => None
                };
                self.consume(|token| token.kind == TokenKind::LeftBracket)?;
                let formula = self.parse_expr()?;
                self.consume(|token| token.kind == TokenKind::RightBracket)?;
                let body: SpecBody = SpecBody::Path(formula);
                (query, body)
            }
        };
        self.consume_newline()?;
        let spec_decl = SpecDecl{name, query, body};
        let id = self.arena.add_decl(Decl::Spec(spec_decl));
        Ok(id)
    }

    /* "=" "?" | CompareOp Expr -- follows `P` or `R(name)`; `=?` is checked
       first, since `=` on its own is also a comparison */
    fn parse_query(&mut self) -> Result<ProbQuery, ParserError> {
        if self.peek_kind() == Some(TokenKind::Eq) && self.peek_kind_at(1) == Some(TokenKind::Question) {
            self.advance();
            self.advance();
            Ok(ProbQuery::Value)
        } else {
            let op = match self.peek_kind() {
                Some(TokenKind::Eq) => BinaryOp::Eq,
                Some(TokenKind::Neq) => BinaryOp::Neq,
                Some(TokenKind::LessEq) => BinaryOp::LessEq,
                Some(TokenKind::Less) => BinaryOp::Less,
                Some(TokenKind::GreaterEq) => BinaryOp::GreaterEq,
                Some(TokenKind::Greater) => BinaryOp::Greater,
                _ => {
                    return Err(ParserError::new(ParserErrorKind::NotValidToken, self.get_cursor()));
                }
            };
            self.advance();
            let expr = self.parse_expr()?;
            Ok(ProbQuery::Bound(op, expr))
        }
    }

    /*
        RewardTarget ::= "F" Expr | "C" "<=" term | "I" "=" term

        `F` takes no step bound here (`F<=k` is rejected outright): only
        unbounded reachability rewards are supported. `C` and `I` are
        contextual -- ordinary identifiers everywhere else, so a spec or
        variable may still be named `C` or `I`.
    */
    fn parse_reward_target(&mut self) -> Result<RewardTarget, ParserError> {
        match self.peek_kind() {
            Some(TokenKind::F) => {
                self.advance();
                if self.peek_kind() == Some(TokenKind::LessEq) {
                    return Err(ParserError::new(ParserErrorKind::InvalidBound, self.get_cursor()))
                }
                let expr = self.parse_expr()?;
                Ok(RewardTarget::Reach(expr))
            },
            Some(TokenKind::Id) => {
                let id = self.peek().unwrap().get_string_id().unwrap();
                let loc = self.ctx.strpool[id];
                match &self.ctx.strpool[loc] {
                    "C" => {
                        self.advance();
                        self.consume(|token| token.kind == TokenKind::LessEq)?;
                        let expr = self.parse_term()?;
                        Ok(RewardTarget::Cumulative(expr))
                    },
                    "I" => {
                        self.advance();
                        self.consume(|token| token.kind == TokenKind::Eq)?;
                        let expr = self.parse_term()?;
                        Ok(RewardTarget::Instant(expr))
                    },
                    _ => { return Err(ParserError::new(ParserErrorKind::NotRewardTarget, self.get_cursor())) }
                }
            }
            _ => Err(ParserError::new(ParserErrorKind::NotValidToken, self.get_cursor()))
        }
    }

    /*
        Id "=" Id ("(" Id "=" Expr ("," Id "=" Expr)* ")")? "with" Binding ("," Binding)*
        The optional parenthesised list overrides an owned state's initial
        value for this instantiation only (module default otherwise); the
        "with" clause is either inline on the instantiation's own line, or
        pushed onto its own indented line.
    */
    fn parse_instantiation(&mut self, name: Name, module: Name) -> Result<DeclId, ParserError> {
        self.scratch.inits.clear();
        if self.consume_if(|token| token.kind == TokenKind::LeftParen).is_some() {
            let init = self.parse_init_param()?;
            self.scratch.inits.push(init);
            while self.consume_if(|token| token.kind == TokenKind::Comma).is_some() {
                let init = self.parse_init_param()?;
                self.scratch.inits.push(init);
            }
            self.consume(|token| token.kind == TokenKind::RightParen)?;
        }

        let indented = self.consume_if(|token| token.kind == TokenKind::NewLine).is_some();
        if indented {
            self.consume_indent()?;
        }
        self.consume(|token| token.kind == TokenKind::With)?;
        
        self.scratch.bindings.clear();
        let binding = self.parse_binding()?;
        self.scratch.bindings.push(binding);
        while self.consume_if(|token| token.kind == TokenKind::Comma).is_some() {
            let binding = self.parse_binding()?;
            self.scratch.bindings.push(binding);
        }

        self.consume_newline()?;
        if indented {
            self.consume_dedent()?;
        }

        let init_span  = self.arena.add_inits(&mut self.scratch.inits);
        let binding_span = self.arena.add_bindings(&mut self.scratch.bindings);

        let decl = Instantiation{
            name: name,
            module: module,
            inits: init_span,
            bindings: binding_span
        };
        let id = self.arena.add_decl(Decl::Instantiation(decl));

        Ok(id)
    }

    fn parse_init_param(&mut self) -> Result<Initialization, ParserError> {
        let name = self.consume_name()?;
        self.consume(|token| token.kind == TokenKind::Eq)?;
        let value = self.parse_expr()?;
        Ok(Initialization{target: name, initializer: value})
    }

    fn parse_binding(&mut self) -> Result<Binding, ParserError> {
        let local = {
            let name = self.consume(|token| token.kind == TokenKind::Id)?;
            Name::Text(name.get_string_id().unwrap())
        };
        self.consume(|token| token.kind == TokenKind::Eq)?;
        let global = if self.consume_if(|token| token.kind == TokenKind::Question).is_some() {
            // `?` is kept as a name of its own, so the resolver can tell it
            // apart from a binding to `local`'s own name
            let hash = StringPool::hash_string("?");
            Name::Text(self.ctx.strpool.insert("?", hash))
        } else {
            let name = self.consume(|token| token.kind == TokenKind::Id)?;
            Name::Text(name.get_string_id().unwrap())
        };
        Ok(Binding{local: local, global: global, kind: BindingKind::Own})
    }

    fn parse_const_block(&mut self) -> Result<(), ParserError> {
        self.consume_until_dedent(|p| p.parse_const_decl() )?;
        Ok(())
    }

    fn parse_const_decl(&mut self) -> Result<(), ParserError> {
        let name 
            = self.consume(|tok| tok.kind == TokenKind::Id)
                .map(|tok| Name::Text(tok.get_string_id().unwrap()))?;
        self.consume(|tok| tok.kind == TokenKind::Colon)?;
        let const_type 
            = self.consume(|tok| matches!(tok.kind, TokenKind::IntType | TokenKind::FloatType))
                .map(|tok| match tok.kind {
                    TokenKind::IntType => ValueType::Int,
                    TokenKind::FloatType => ValueType::Float,
                    _ => panic!("Unexpected value type")
                })?;
        self.consume(|tok| tok.kind == TokenKind::Eq)?;
        let init = self.parse_expr()?;
        self.consume_newline()?;
        let decl = ConstDecl{name: name, value_type: const_type, value: init};
        let id = self.arena.add_decl(Decl::Const(decl));
        self.global_decls.push(id);
        Ok(())
    }

    fn parse_assignment(&mut self) -> Result<Assignment, ParserError> {
        let target = {
            let token= self.consume(|tok| tok.kind == TokenKind::Id)?;
            Name::Text(token.get_string_id().unwrap())
        };
        self.consume(|tok| tok.kind == TokenKind::Apostrophy)?;
        self.consume(|tok| tok.kind == TokenKind::Eq)?;
        let value = self.parse_expr()?;
        Ok( Assignment{ target: target, value: value })
    }

    /*
        Expression grammar, loosest to tightest:
            until   ::= temporal ((("U" | "W" | "R") bound? | "and" "then") temporal)*
            temporal::= ("X" | ("F" | "G") bound?) temporal | or
            bound   ::= "<=" term
            or      ::= and ("|" and)*
            and     ::= equality ("&" equality)*
            equality::= comparison (("=" | "!=") comparison)*
            comparison ::= term (("<" | "<=" | ">" | ">=") term)*
            term    ::= factor (("+" | "-") factor)*
            factor  ::= unary (("*" | "/" | "mod") unary)*
            unary   ::= ("-" | "!") unary | primary
            primary ::= Integer | Float | "true" | "false" | Id | "(" Expr ")"

        One tree covers both state expressions and path formulae: the
        temporal operators only make sense inside a `spec`, but nothing
        stops the guard/rate/init productions from calling parse_expr too --
        the resolver is the one that rejects them there.
    */
    fn parse_expr(&mut self) -> Result<ExprId, ParserError> {
        self.parse_until()
    }

    fn parse_until(&mut self) -> Result<ExprId, ParserError> {
        let mut left = self.parse_temporal()?;
        loop {
            if let Some(TokenKind::AndWord) = self.peek_kind() && let Some(TokenKind::Then) = self.peek_kind_at(1) {
                self.advance();
                self.advance();
                let right = self.parse_temporal()?;
                let expr = Expr::Binary { op: BinaryOp::LeadsTo, lhs: left, rhs: right };
                left = self.arena.add_expr(expr);
                continue;
            } 
            let op = match self.peek_kind() {
                Some(TokenKind::U) => BinaryOp::Until,
                Some(TokenKind::W) => BinaryOp::WeakUntil,
                Some(TokenKind::R) => BinaryOp::Release,
                _ => break
            };
            self.advance();
            let bound = self.parse_bound()?;
            let right = self.parse_temporal()?;
            let expr = match bound {
                Some(bound) => Expr::BoundedBinary { op, left, right: right, bound: bound },
                None => Expr::Binary { op, lhs: left, rhs: right }
            };
            left = self.arena.add_expr(expr);
        }
        Ok(left)
    }

    fn parse_temporal(&mut self) -> Result<ExprId, ParserError> {
        let op = match self.peek_kind() {
            Some(TokenKind::X) => Some(UnaryOp::Next),
            Some(TokenKind::F) => Some(UnaryOp::Finally),
            Some(TokenKind::G) => Some(UnaryOp::Globally),
            _ => None
        };
        match op {
            Some(op) => {
                self.advance();
                let bound = if op != UnaryOp::Next { self.parse_bound()? } else { None };
                let operand = self.parse_temporal()?;
                let expr = match bound {
                    Some(bound) => Expr::BoundedUnary { op, operand, bound },
                    None => Expr::Unary { op, operand }
                };
                let id = self.arena.add_expr(expr);
                Ok(id)
            },
            None => self.parse_or()
        }
    }

    fn parse_bound(&mut self) -> Result<Option<ExprId>, ParserError> {
        if self.consume_if(|token| token.kind == TokenKind::LessEq).is_some() {
            Ok(Some(self.parse_term()?))
        } else {
            Ok(None)
        }
    }

    fn parse_or(&mut self) -> Result<ExprId, ParserError> {
        let mut left = self.parse_and()?;
        while self.consume_if(|token| token.kind == TokenKind::Or).is_some() {
            let right = self.parse_and()?;
            let expr = Expr::Binary { op: BinaryOp::Or, lhs: left, rhs: right };
            left = self.arena.add_expr(expr);
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<ExprId, ParserError> {
        let mut left = self.parse_equality()?;
        while self.consume_if(|token| token.kind == TokenKind::And).is_some() {
            let right = self.parse_equality()?;
            let expr = Expr::Binary { op: BinaryOp::And, lhs: left, rhs: right };
            left = self.arena.add_expr(expr);
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<ExprId, ParserError> {
        let mut left = self.parse_comparison()?;
        loop {
            let op = match self.peek_kind() {
                Some(TokenKind::Eq) => BinaryOp::Eq,
                Some(TokenKind::Neq) => BinaryOp::Neq,
                _ => break
            };
            self.advance();
            let right = self.parse_comparison()?;
            let expr = Expr::Binary { op, lhs: left, rhs: right };
            left = self.arena.add_expr(expr)
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<ExprId, ParserError> {
        let mut left = self.parse_term()?;
        loop {
            let op = match self.peek_kind() {
                Some(TokenKind::Greater) => BinaryOp::Greater,
                Some(TokenKind::GreaterEq) => BinaryOp::GreaterEq,
                Some(TokenKind::Less) => BinaryOp::Less,
                Some(TokenKind::LessEq) => BinaryOp::LessEq,
                _ => break   
            };
            self.advance();
            let right = self.parse_term()?;
            let expr = Expr::Binary { op, lhs: left, rhs: right };
            left = self.arena.add_expr(expr);
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<ExprId, ParserError> {
        let mut left = self.parse_factor()?;
        loop {
            let op = match self.peek_kind() {
                Some(TokenKind::Plus) => BinaryOp::Add,
                Some(TokenKind::Minus) => BinaryOp::Sub,
                _ => break   
            };
            self.advance();
            let right = self.parse_factor()?;
            let expr = Expr::Binary { op, lhs: left, rhs: right };
            left = self.arena.add_expr(expr);
        }
        Ok(left)
    }

    fn parse_factor(&mut self) -> Result<ExprId, ParserError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek_kind() {
                Some(TokenKind::Star) => BinaryOp::Mul,
                Some(TokenKind::Slash) => BinaryOp::Div,
                Some(TokenKind::Mod) => BinaryOp::Mod,
                _ => break   
            };
            self.advance();
            let right = self.parse_unary()?;
            let expr = Expr::Binary { op, lhs: left, rhs: right };
            left = self.arena.add_expr(expr);
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<ExprId, ParserError> {
        let op = match self.peek_kind() {
            Some(TokenKind::Minus) => Some(UnaryOp::Minus),
            Some(TokenKind::Not) => Some(UnaryOp::Not),
            _ => None
        };
        match op {
            Some(op) => {
                self.advance();
                let operand = self.parse_unary()?;
                let expr = Expr::Unary { op, operand };
                let id = self.arena.add_expr(expr);
                Ok(id)
            },
            None => self.parse_primary()
        }
    }

    fn parse_primary(&mut self) -> Result<ExprId, ParserError> {
        match self.peek_kind() {
            Some(TokenKind::Integer) | Some(TokenKind::Float) => {
                let token = self.advance().unwrap();
                let expr = Expr::Literal(LiteralIndex(token.value.unwrap()));
                Ok(self.arena.add_expr(expr))
            },
            Some(TokenKind::True) => {
                self.advance();
                let true_id = self.ctx.literals.insert(LiteralValue::Bool(true));
                let expr = Expr::Literal(true_id);
                Ok(self.arena.add_expr(expr))
            },
            Some(TokenKind::False) => {
                self.advance();
                let false_id = self.ctx.literals.insert(LiteralValue::Bool(false));
                let expr = Expr::Literal(false_id);
                Ok(self.arena.add_expr(expr))
            },
            Some(TokenKind::Id) => {
                let token = self.advance().unwrap();
                let expr = Expr::Id(Name::Text(StringIndex(token.value.unwrap())));
                Ok(self.arena.add_expr(expr))
            },
            Some(TokenKind::LeftParen) => {
                self.advance();
                let inner = self.parse_expr()?;
                self.consume(|token| token.kind == TokenKind::RightParen)?;
                Ok(inner)
            },
            _ => {
                let err = ParserErrorKind::NotValidToken;
                let pos = self.get_cursor();
                Err(ParserError::new(err, pos))
            }
        }
    }

    fn consume_until_dedent<F>(&mut self, mut f: F) -> Result<(), ParserError>
        where F: FnMut(&mut Self) -> Result<(), ParserError>{
            self.consume_newline()?;
            self.consume_indent()?;
            while self.consume_if(|tok| tok.kind == TokenKind::Dedent).is_none() {
                f(self)?
            }
            Ok(())
        }
}