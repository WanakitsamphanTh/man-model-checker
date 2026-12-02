use std::ops::Index;

use crate::frontend::{ast::decl::DeclId, common::Span, string::{StringIndex, StringPool}};

#[derive(Debug, Copy, Clone, Eq, PartialEq, PartialOrd, Ord, Hash)]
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

    pub fn string_id(&self) -> Option<StringIndex> {
        match *self {
            Name::Text(id) => Some(id),
            _ => None
        }
    }

    pub fn symbol_id(&self) -> Option<SymbolId> {
        match self {
            &Name::Resolved(sym) => Some(sym),
            _ => None
        }
    }

    pub fn text<'a>(&self, pool: &'a StringPool) -> Option<&'a str> {
        if let Self::Text(id) = self {
            let loc = pool[*id];
            Some(&pool[loc])
        } else {
            None
        }
    }

    pub fn resolve(&mut self, id: SymbolId) {
        *self = Name::Resolved(id)
    }

    pub fn symbol<'a>(&self, table: &'a SymbolTable) -> Option<&'a Symbol> {
        self.symbol_id().map(|id| &table[id])
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum SymbolKind {
    Const,
    Module(DeclId),
    Instance,
    Spec,
    Proposition(DeclId),
    Rewards(DeclId),
    OwnedState(DeclId),
    ObservedState(DeclId),
    GlobalVar(DeclId),
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Symbol {
    pub kind: SymbolKind,
    pub txt: StringIndex
}

#[derive(Debug)]
pub struct SymbolTable {
    arena: Vec<Symbol>,
    storage: Vec<SymbolId>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self {
            arena: Vec::new(),
            storage: Vec::new(),
        }
    }

    pub fn add_symbol(&mut self, sym: Symbol) -> SymbolId {
        let id = self.arena.len();
        self.arena.push(sym);
        SymbolId(id as u32)
    }

    pub fn get(&self, id: SymbolId) -> Option<&Symbol> {
        self.arena.get(id.0 as usize)
    } 
}

impl Index<SymbolId> for SymbolTable {
    type Output = Symbol;
    fn index(&self, index: SymbolId) -> &Self::Output {
        &self.arena[index.0 as usize]
    }
}