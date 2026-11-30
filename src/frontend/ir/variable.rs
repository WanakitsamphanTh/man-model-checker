use crate::frontend::ast::{expr::ExprId, symbol::SymbolId};

/* a global variable's concrete, finite domain (both bounds inclusive) */
#[derive(Debug, Clone, Copy)]
pub struct GlobalVar {
    pub symbol: SymbolId,
    pub min: i64,
    pub max: i64,
    pub init: i64
}
