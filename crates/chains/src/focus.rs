//! The project the owner's views of the work are narrowed to (ADR-0144): one record on the server, `Settings::focus`, so
//! every channel shows the same project and a reload or a new tab keeps it. What is of a project stays the server's to
//! say (`project::project_of`); this only names the one he looks at.

use std::sync::Arc;

use crate::chain_core::Core;
use crate::project::named_project;
use crate::request::{Done, Request, Service};
use crate::{Error, Result};

impl Core {
    /// Narrows the owner's views to project (empty or none: every project), and tells the channels. A project the
    /// server does not hold is refused; naming the one in focus already changes nothing.
    pub async fn set_focus(self: &Arc<Self>, req: Request, project: Option<String>) -> Result<Done> {
        self.act_done(req, "SetFocus", move |o| async move {
            let project = project.as_deref().and_then(named_project);
            let changed = o
                .store
                .update(move |tx| -> Result<Option<model::Focus>> {
                    if let Some(id) = &project {
                        match tx.project(id) {
                            Ok(_) => {}
                            Err(store::Error::NotFound) => return Err(Error::refused(format!("no project {id}"))),
                            Err(err) => return Err(err.into()),
                        }
                    }
                    let mut s = tx.settings()?;
                    if s.focus.project == project {
                        return Ok(None);
                    }
                    s.focus = model::Focus {
                        project,
                        rev: s.focus.rev.saturating_add(1),
                    };
                    Ok(Some(tx.put_settings(s)?.focus))
                })
                .await?;
            if let Some(focus) = changed {
                o.notify.focus_updated(&focus);
            }
            Ok(())
        })
        .await
    }
}
