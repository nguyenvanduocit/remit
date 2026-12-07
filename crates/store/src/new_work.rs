//! The owner's New work draft, one document in its own table (migration 134).

use model::NewWorkDraft;
use rusqlite::params;

use crate::store::{Error, Reader, Result, Tx, doc, over_read_rev};

/// The id of the one row the owner's draft is.
const DRAFT_ID: &str = "owner";

impl Reader<'_> {
    /// The owner's draft: the default NewWorkDraft when none is stored.
    pub fn new_work_draft(&self) -> Result<NewWorkDraft> {
        match self.one("SELECT doc FROM new_work_draft WHERE id=?", [DRAFT_ID]) {
            Err(Error::NotFound) => Ok(NewWorkDraft::default()),
            other => other,
        }
    }
}

impl Tx<'_> {
    /// Writes s over the revision it carries (0: none stored yet) and returns it at its new revision. `Error::Conflict`
    /// when the stored draft is at another revision: a change made since would otherwise be lost.
    pub fn put_new_work_draft(&self, mut s: NewWorkDraft) -> Result<NewWorkDraft> {
        s.rev = s.rev.saturating_add(1);
        s.rev = self.put_doc(
            concat!(
                "INSERT INTO new_work_draft(id, doc) VALUES(?,?) ON CONFLICT(id) DO UPDATE SET doc=excluded.doc",
                over_read_rev!("new_work_draft"),
                " RETURNING json_extract(doc, '$.rev')"
            ),
            params![DRAFT_ID, doc(&s)?],
        )?;
        Ok(s)
    }
}
