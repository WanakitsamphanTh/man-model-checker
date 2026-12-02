use std::ops::{Index, IndexMut};

use crate::frontend::{ast::{decl::{AssignId, AssignSpan, Assignment, Binding, BindingId, BindingSpan, Decl, DeclId, DeclIdSpan, InitId, InitSpan, Initialization, RewardItem, RewardItemId, RewardItemSpan, TransitionBranch, TransitionBranchId, TransitionBranchSpan, TransitionDecl}, expr::{Expr, ExprId}}, common::Span};


#[derive(Debug)]
pub struct AstArena {
    pub decl_arena: Vec<Decl>,
    pub expr_arena: Vec<Expr>,
    pub decls: Vec<DeclId>,
    pub bindings: Vec<Binding>,
    pub inits: Vec<Initialization>,
    pub reward_items: Vec<RewardItem>,
    pub branches: Vec<TransitionBranch>,
    pub assignments: Vec<Assignment>
}

impl AstArena {
    pub fn new() -> Self {
        Self {
            decl_arena: Vec::new(),
            expr_arena: Vec::new(),
            decls: Vec::new(),
            bindings: Vec::new(),
            inits: Vec::new(),
            reward_items: Vec::new(),
            branches: Vec::new(),
            assignments: Vec::new(),
        }
    }
    pub fn add_decl(&mut self, decl: Decl) -> DeclId {
        let id = self.decl_arena.len();
        self.decl_arena.push(decl);
        DeclId(id as u32)
    }

    pub fn add_expr(&mut self, expr: Expr) -> ExprId {
        let id = self.expr_arena.len();
        self.expr_arena.push(expr);
        ExprId(id as u32)
    }

    pub fn add_decl_ids<'a>(&mut self, ids: &'a [DeclId]) -> DeclIdSpan {
        let off = self.decls.len();
        let count = ids.len();
        for id in ids {
            self.decls.push(*id);
        }
        let span = Span{offset: off as u32, count: count as u32};
        DeclIdSpan(span)
    }

    pub fn get_branch(&mut self, id: TransitionBranchId) -> Option<&'_ TransitionBranch> {
        self.branches.get(id.0 as usize)
    }

    pub fn add_transition_branches<'a>(&mut self, branches: &'a [TransitionBranch]) -> TransitionBranchSpan {
        let off = self.branches.len();
        let count = branches.len();
        for branch in branches {
            self.branches.push(*branch);
        }
        let span = Span{offset: off as u32, count: count as u32};
        TransitionBranchSpan(span)
    }

    pub fn add_reward_items<'a>(&mut self, items: &mut Vec<RewardItem>) -> RewardItemSpan {
        let off = self.reward_items.len();
        let count = items.len();
        self.reward_items.append(items);
        let span = Span{offset: off as u32, count: count as u32};
        RewardItemSpan(span)
    }

    pub fn add_inits<'a>(&mut self, inits: &mut Vec<Initialization>) -> InitSpan {
        let off = self.inits.len();
        let count = inits.len();
        self.inits.append(inits);
        let span = Span{offset: off as u32, count: count as u32};
        InitSpan(span)
    }

    pub fn add_bindings<'a>(&mut self, bindings: &mut Vec<Binding>) -> BindingSpan {
        let off = self.bindings.len();
        let count = bindings.len();
        self.bindings.append(bindings);
        let span = Span{offset: off as u32, count: count as u32};
        BindingSpan(span)
    }
}

impl Index<ExprId> for AstArena {
    type Output = Expr;
    fn index(&self, index: ExprId) -> &Self::Output {
        &self.expr_arena[index.0 as usize]
    }
}

impl IndexMut<ExprId> for AstArena {
    fn index_mut(&mut self, index: ExprId) -> &mut Self::Output {
        &mut self.expr_arena[index.0 as usize]
    }
}

impl Index<DeclId> for AstArena {
    type Output = Decl;
    fn index(&self, index: DeclId) -> &Self::Output {
        &self.decl_arena[index.0 as usize]
    }
}

impl IndexMut<DeclId> for AstArena {
    fn index_mut(&mut self, index: DeclId) -> &mut Self::Output {
        &mut self.decl_arena[index.0 as usize]
    }
}

impl Index<AssignId> for AstArena {
    type Output = Assignment;
    fn index(&self, index: AssignId) -> &Self::Output {
        &self.assignments[index.0 as usize]
    }
}

impl IndexMut<AssignId> for AstArena {
    fn index_mut(&mut self, index: AssignId) -> &mut Self::Output {
        &mut self.assignments[index.0 as usize]
    }
}

impl Index<DeclIdSpan> for AstArena {
    type Output = [DeclId];
    fn index(&self, index: DeclIdSpan) -> &Self::Output {
        let (beg, end) = {
            let offset = index.0.offset as usize;
            let count = index.0.count as usize;
            (offset, offset + count)
        };
        self.decls.get(beg..end).unwrap()
    }
}

impl Index<BindingSpan> for AstArena {
    type Output = [Binding];
    fn index(&self, index: BindingSpan) -> &Self::Output {
        let (beg, end) = {
            let offset = index.0.offset as usize;
            let count = index.0.count as usize;
            (offset, offset + count)
        };
        self.bindings.get(beg..end).unwrap()
    }
}

impl Index<BindingId> for AstArena {
    type Output = Binding;
    fn index(&self, index: BindingId) -> &Self::Output {
        &self.bindings[index.0 as usize]
    }
}

impl IndexMut<BindingId> for AstArena {
    fn index_mut(&mut self, index: BindingId) -> &mut Self::Output {
        &mut self.bindings[index.0 as usize]
    }
}

impl Index<InitSpan> for AstArena {
    type Output = [Initialization];
    fn index(&self, index: InitSpan) -> &Self::Output {
        let (beg, end) = {
            let offset = index.0.offset as usize;
            let count = index.0.count as usize;
            (offset, offset + count)
        };
        self.inits.get(beg..end).unwrap()
    }
}

impl Index<InitId> for AstArena {
    type Output = Initialization;
    fn index(&self, index: InitId) -> &Self::Output {
        &self.inits[index.0 as usize]
    }
}

impl IndexMut<InitId> for AstArena {
    fn index_mut(&mut self, index: InitId) -> &mut Self::Output {
        &mut self.inits[index.0 as usize]
    }
}

impl Index<RewardItemSpan> for AstArena {
    type Output = [RewardItem];
    fn index(&self, index: RewardItemSpan) -> &Self::Output {
        let (beg, end) = {
            let offset = index.0.offset as usize;
            let count = index.0.count as usize;
            (offset, offset + count)
        };
        self.reward_items.get(beg..end).unwrap()
    }
}

impl Index<RewardItemId> for AstArena {
    type Output = RewardItem;
    fn index(&self, index: RewardItemId) -> &Self::Output {
        &self.reward_items[index.0 as usize]
    }
}

impl IndexMut<RewardItemId> for AstArena {
    fn index_mut(&mut self, index: RewardItemId) -> &mut Self::Output {
        &mut self.reward_items[index.0 as usize]
    }
}

impl Index<TransitionBranchSpan> for AstArena {
    type Output = [TransitionBranch];
    fn index(&self, index: TransitionBranchSpan) -> &Self::Output {
        let (beg, end) = {
            let offset = index.0.offset as usize;
            let count = index.0.count as usize;
            (offset, offset + count)
        };
        self.branches.get(beg..end).unwrap()
    }
}

impl Index<TransitionBranchId> for AstArena {
    type Output = TransitionBranch;
    fn index(&self, index: TransitionBranchId) -> &Self::Output {
        &self.branches[index.0 as usize]
    }
}

impl IndexMut<TransitionBranchId> for AstArena {
    fn index_mut(&mut self, index: TransitionBranchId) -> &mut Self::Output {
        &mut self.branches[index.0 as usize]
    }
}

impl Index<AssignSpan> for AstArena {
    type Output = [Assignment];
    fn index(&self, index: AssignSpan) -> &Self::Output {
        let (beg, end) = {
            let offset = index.0.offset as usize;
            let count = index.0.count as usize;
            (offset, offset + count)
        };
        self.assignments.get(beg..end).unwrap()
    }
}