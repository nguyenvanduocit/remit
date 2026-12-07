use serde::{Deserialize, Serialize};

/// The owner's unsent New work intent and project, shared by every channel. Revision zero is empty;
/// starting consumes exactly one revision in the transaction that queues its chain.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NewWorkDraft {
    /// Empty when no composer has opened since the last Start.
    pub id: String,
    pub intent: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub rev: i64,
}
