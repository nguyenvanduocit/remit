//! The project the owner works on (ADR-0144): one record on the server, `Settings::focus`, that a view he opens fresh is
//! narrowed to. A tab sets it with each pick of its own (`set_focus`); the Assistant moves it on his word (`move_focus`,
//! its tool `focus_project`), and then every tab follows. What is of a project stays the server's to say
//! (`project::project_of`); this only names the one he works on.

use std::sync::Arc;

use model::{Actor, Focus};

use crate::chain_core::Core;
use crate::project::named_project;
use crate::request::{Done, Request, Service};
use crate::{Error, Result};

impl Core {
    /// The owner's pick in a tab: project (empty or none: every project), as `move_focus` keeps it.
    pub async fn set_focus(self: &Arc<Self>, req: Request, project: Option<String>) -> Result<Done> {
        let by = req.by.clone();
        self.act_done(req, "SetFocus", move |o| async move {
            o.move_focus(by, project, String::new()).await.map(|_| ())
        })
        .await
    }

    /// Moves the focus to project (empty or none: every project), by who and why, and tells the channels; answers the
    /// focus as it stands. A project the server does not hold is refused; naming the one in focus changes nothing.
    pub async fn move_focus(&self, by: Actor, project: Option<String>, why: String) -> Result<Focus> {
        let project = project.as_deref().and_then(named_project);
        let (focus, changed) = self
            .store
            .update(move |tx| -> Result<(Focus, bool)> {
                if let Some(id) = &project {
                    match tx.project(id) {
                        Ok(_) => {}
                        Err(store::Error::NotFound) => return Err(Error::refused(format!("no project {id}"))),
                        Err(err) => return Err(err.into()),
                    }
                }
                let mut s = tx.settings()?;
                if s.focus.project == project {
                    return Ok((s.focus, false));
                }
                s.focus = Focus {
                    project,
                    by: Some(by),
                    why,
                    rev: s.focus.rev.saturating_add(1),
                };
                Ok((tx.put_settings(s)?.focus, true))
            })
            .await?;
        if changed {
            self.notify.focus_updated(&focus);
        }
        Ok(focus)
    }
}
