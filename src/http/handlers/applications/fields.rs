pub mod options;

use serde::Deserialize;

use crate::models::schema::NodeId;

#[derive(Deserialize)]
pub struct FieldParams {
    field: NodeId,
}
