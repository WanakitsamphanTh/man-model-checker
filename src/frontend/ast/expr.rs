#[derive(Debug, Copy, Clone, PartialEq)]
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

enum Expr {

}

struct ExprArena {
    arena: Vec<Expr>
}