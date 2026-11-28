use crate::frontend::{ir::variable::GlobalVar, parser::ModelType};

#[derive(Debug)]
pub struct Ir {
    pub model_type: ModelType,
    pub vars: Vec<GlobalVar>,
    //pub commands: Vec<Command>,
    //pub rewards: Vec<RewardStructure>,
    //pub specs: Vec<SpecIr>
}
