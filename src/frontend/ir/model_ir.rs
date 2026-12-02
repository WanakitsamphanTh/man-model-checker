use crate::frontend::{ir::{arena::LowerArena, command::Command, variable::GlobalVar}, parser::ModelType};

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct InstanceId(pub u32);

impl InstanceId {
    pub fn next(&mut self) -> Self {
        let tmp = *self;
        self.0 += 1;
        tmp
    }
}

#[derive(Debug)]
pub struct Ir {
    pub model_type: ModelType,
    pub vars: Vec<GlobalVar>,
    pub commands: Vec<Command>,
    //pub rewards: Vec<RewardStructure>,
    //pub specs: Vec<SpecIr>
    pub arena: LowerArena
}
