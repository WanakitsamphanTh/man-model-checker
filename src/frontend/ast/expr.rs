use crate::frontend::{ast::symbol::Name, token::LiteralIndex};

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BinaryOp {
    /* arithmetics */
    Add, Sub, Mul, Div, Mod,
    /* comparison */
    Eq, Neq, Less, LessEq, Greater, GreaterEq,
    /* propositional */
    And, Or, Implies,
    /* temporal:
        phi U psi, phi W psi, phi R psi */
    Until, WeakUntil, Release,
    /* phi and then psi ::= F(phi & F psi) -- a weak "leads to": phi holds at
       some point, and psi holds at some point afterward, with no
       requirement that phi holds continuously in between */
    LeadsTo,
}

impl BinaryOp {
    pub fn is_arithmetics(&self) -> bool {
        matches!(self, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod)
    }
    pub fn is_comparison(&self) -> bool {
        matches!(self,
            BinaryOp::Eq | BinaryOp::Neq
            | BinaryOp::Less | BinaryOp::LessEq
            | BinaryOp::Greater | BinaryOp::GreaterEq)
    }
    pub fn is_temporal(&self) -> bool {
        matches!(self, BinaryOp::Until | BinaryOp::WeakUntil | BinaryOp::Release | BinaryOp::LeadsTo)
    }
    /* binding power, tightest first; used by the parser and the printer */
    pub fn precedence(&self) -> u8 {
        match self {
            BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => 7,
            BinaryOp::Add | BinaryOp::Sub => 6,
            BinaryOp::Less | BinaryOp::LessEq | BinaryOp::Greater | BinaryOp::GreaterEq => 5,
            BinaryOp::Eq | BinaryOp::Neq => 4,
            BinaryOp::And => 3,
            BinaryOp::Or => 2,
            BinaryOp::Implies => 1,
            BinaryOp::Until | BinaryOp::WeakUntil | BinaryOp::Release | BinaryOp::LeadsTo => 0,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum UnaryOp {
    /* arithmetics */
    Minus,
    /* boolean */
    Not,
    /* temporal operator  */
    Next, Finally, Globally
}

impl UnaryOp {
    pub fn is_temporal(&self) -> bool {
        matches!(self, UnaryOp::Next | UnaryOp::Finally | UnaryOp::Globally)
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Ord, PartialOrd)]
pub struct ExprId(pub u32);

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Expr {
    Literal(LiteralIndex),
    Binary{op: BinaryOp, lhs: ExprId, rhs: ExprId},
    Unary{op: UnaryOp, operand: ExprId},
    Id(Name),
     /* `F<=k phi`, `G<=k phi` -- a step-bounded `Finally`/`Globally`. `bound`
       is an expression that must fold to a nonnegative integer constant by
       the time it reaches model generation (see `Lowerer::fold_bound`). */
    BoundedUnary { op: UnaryOp, operand: ExprId, bound: ExprId },
    /* `phi U<=k psi`, `phi W<=k psi`, `phi R<=k psi` */
    BoundedBinary { op: BinaryOp, left: ExprId, right: ExprId, bound: ExprId },
}

impl Expr {
    pub fn is_temporal(&self) -> bool {
        match self {
            Expr::BoundedBinary{..} | Expr::BoundedUnary{..} => true,
            Expr::Binary{op,..} => op.is_temporal(),
            Expr::Unary{op,..} => op.is_temporal(),
            _ => false
        }
    }
}

#[derive(Debug)]
pub struct ExprArena {
    arena: Vec<Expr>
}

impl ExprArena {
    pub fn new() -> Self {
        Self {
            arena: Vec::new()
        }
    }
}