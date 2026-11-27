use crate::route_types::Model;
use yckr_core::model_blocks::model_block::ModelBlock;

pub(super) struct InlineModel {
    pub(super) block: ModelBlock,
    pub(super) model: Model,
}
