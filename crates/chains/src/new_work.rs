//! The owner keeps a New work draft before any chain or card exists.
use crate::Result;
use crate::chain_core::Core;
use crate::request::{Request, Service};
use model::NewWorkDraft;
use std::sync::Arc;

impl Core {
    /// The owner's saved New work, before any chain exists.
    pub async fn new_work_draft(&self) -> Result<NewWorkDraft> {
        self.store.read(|r| r.new_work_draft()).await.map_err(Into::into)
    }

    pub async fn save_new_work(self: &Arc<Self>, req: Request, draft: NewWorkDraft) -> Result<NewWorkDraft> {
        self.act(req, "SaveNewWork", move |o| async move {
            let saved = o
                .store
                .update(move |tx| {
                    let mut draft = draft;
                    let held = tx.new_work_draft()?;
                    draft.id = if held.id.is_empty() {
                        crate::chain_core::new_id("nw_")
                    } else {
                        held.id
                    };
                    if let Some(id) = &draft.project {
                        tx.project(id)?;
                    }
                    tx.put_new_work_draft(draft)
                })
                .await?;
            o.notify.new_work_updated(&saved);
            Ok(saved)
        })
        .await
    }
}
