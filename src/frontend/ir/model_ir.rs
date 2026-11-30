use std::process::Command;

use crate::frontend::{ir::{arena::LowerArena, variable::GlobalVar}, parser::ModelType};

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct InstanceId(pub u32);

#[derive(Debug)]
pub struct Ir {
    pub model_type: ModelType,
    pub vars: Vec<GlobalVar>,
    pub commands: Vec<Command>,
    //pub rewards: Vec<RewardStructure>,
    //pub specs: Vec<SpecIr>
    pub arena: LowerArena
}
