use crate::frontend::{ast::decl::DeclId, common::Span, string::{StringIndex, StringPool}};

#[derive(Debug, Copy, Clone, Eq, PartialEq, PartialOrd, Ord)]
pub struct SymbolId(pub u32);
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SymbolIdSpan(pub Span);
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct NameSpan(pub Span);

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Name {
    Text(StringIndex),
    Resolved(SymbolId)
}

impl Name {
    fn resolved(&self) -> bool {
        matches!(self, Name::Resolved{..})
    }

    fn text<'a>(&self, pool: &'a StringPool) -> Option<&'a str> {
        if let Self::Text(id) = self {
            let loc = pool[*id];
            Some(&pool[loc])
        } else {
            None
        }
    }

    fn symbol<'a>(&self, _table: SymbolTable) -> Option<&'a Symbol> {
        panic!("Unimplemented")
    }
}

#[derive(Debug)]
pub enum SymbolKind {
    Const,
    Module,
    Instance,
    Spec,
    Proposition,
    Rewards,
    OwnedState,
    ObservedState,
    GlobalVar,
}

#[derive(Debug)]
pub struct Symbol {
    kind: SymbolKind,
    decl: DeclId,
    txt: StringIndex
}

#[derive(Debug)]
pub struct SymbolTable {
    arena: Vec<Symbol>,
    storage: Vec<SymbolId>,
    names: Vec<Name>
}