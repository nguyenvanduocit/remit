//! The saved New work plus edits awaiting acknowledgement. Results and retry authority belong to the initiating tab.
use crate::calls::{Calls, Purpose};
use crate::drafts::{PAUSE, RETRY};
use crate::index::Index;
use crate::io::Tab;
use crate::records::{Out, read};
use crate::shell::{Model, NewWorkComposer, Notice, What};
use link::{ErrorCode, Failure, Millis, Request};
use model::NewWorkDraft;
use serde_json::{Value, json};
use std::collections::HashMap;
use wire::app::client;

#[cfg(test)]
mod tests;

#[derive(Debug)]
struct Saving {
    draft: NewWorkDraft,
    request: Request,
}
#[derive(Debug)]
enum Starting {
    Saving {
        tab: Tab,
        draft: NewWorkDraft,
    },
    Sending {
        tab: Tab,
        draft: NewWorkDraft,
        request: Request,
        retry_at: Option<Millis>,
    },
}
#[derive(Debug)]
enum Problem {
    Save(Failure),
    Start {
        failure: Failure,
        tab: Tab,
        draft: NewWorkDraft,
    },
}
impl Problem {
    fn failure(&self) -> &Failure {
        match self {
            Self::Save(f) | Self::Start { failure: f, .. } => f,
        }
    }
    fn reloads(&self) -> bool {
        matches!(self.failure().code, ErrorCode::Conflict | ErrorCode::Ended)
    }
    fn retries(&self, tab: Tab, edited: Option<&NewWorkDraft>) -> bool {
        !self.reloads()
            && match self {
                Self::Save(_) => true,
                Self::Start { tab: owner, draft, .. } => {
                    *owner == tab && !edited.unwrap_or(draft).intent.trim().is_empty()
                }
            }
    }
}

#[derive(Debug, Default)]
pub(crate) struct NewWork {
    held: NewWorkDraft,
    loaded: bool,
    version: u64,
    reading: Option<u64>,
    opening: Option<Option<String>>,
    typed: Option<NewWorkDraft>,
    saving: Option<Saving>,
    in_flight: bool,
    due: Option<Millis>,
    starting: Option<Starting>,
    problem: Option<Problem>,
    results: HashMap<Tab, String>,
    shown: HashMap<Tab, Index<()>>,
}
impl NewWork {
    fn can_start(&self, tab: Tab) -> bool {
        let draft = self.typed.as_ref().unwrap_or(&self.held);
        self.loaded
            && self.reading.is_none()
            && !self.results.contains_key(&tab)
            && self.starting.is_none()
            && self.problem.is_none()
            && !draft.intent.trim().is_empty()
    }
    fn show(&mut self, out: &mut Out) {
        let draft = self.typed.as_ref().unwrap_or(&self.held);
        let tabs: Vec<Tab> = self.shown.keys().copied().collect();
        for tab in tabs {
            let state = NewWorkComposer {
                draft: draft.clone(),
                saving: self.problem.is_none() && (self.typed.is_some() || self.saving.is_some()),
                can_start: self.can_start(tab),
                starting: self.starting.is_some(),
                started_chain: self.results.get(&tab).cloned(),
                error: self
                    .problem
                    .as_ref()
                    .map_or_else(String::new, |p| p.failure().message.clone()),
                can_retry: self.reading.is_none()
                    && self
                        .problem
                        .as_ref()
                        .is_some_and(|p| p.retries(tab, self.typed.as_ref())),
                can_reload: self.problem.is_some()
                    && self.reading.is_none()
                    && self.starting.is_none()
                    && self.saving.is_none(),
            };
            if let Some(index) = self.shown.get_mut(&tab) {
                index.reset(vec![(String::new(), (), json!(state))], &mut out.patches);
            }
        }
    }
    pub(crate) fn open(&mut self, tab: Tab, project: Option<String>, out: &mut Out) {
        self.shown
            .entry(tab)
            .or_insert_with(|| Index::of(tab, Model::NewWorkDraft));
        self.opening.get_or_insert(project);
        self.begin();
        self.show(out);
    }
    pub(crate) fn forget(&mut self, tab: Tab) {
        self.shown.remove(&tab);
        self.results.remove(&tab);
    }
    fn begin(&mut self) {
        if !self.loaded {
            return;
        }
        if let Some(project) = self.opening.take()
            && self.held.id.is_empty()
            && self.typed.is_none()
            && self.saving.is_none()
            && self.starting.is_none()
        {
            self.typed = Some(NewWorkDraft {
                project,
                rev: self.held.rev,
                ..NewWorkDraft::default()
            });
            self.due = Some(0);
        }
    }
    pub(crate) fn arrived(&mut self, draft: NewWorkDraft, out: &mut Out) {
        if draft.rev >= self.held.rev {
            self.held = draft;
        }
        self.loaded = true;
        self.begin();
        self.show(out);
    }
    pub(crate) fn write(&mut self, intent: String, calls: &mut Calls, out: &mut Out) {
        let project = self.typed.as_ref().unwrap_or(&self.held).project.clone();
        self.edit(intent, project, calls, out);
    }
    pub(crate) fn clear_project(&mut self, calls: &mut Calls, out: &mut Out) {
        let intent = self.typed.as_ref().unwrap_or(&self.held).intent.clone();
        self.edit(intent, None, calls, out);
    }
    fn edit(&mut self, intent: String, project: Option<String>, calls: &mut Calls, out: &mut Out) {
        if self.starting.is_some() {
            return;
        }
        self.version = self.version.wrapping_add(1);
        let rev = self.typed.as_ref().map_or(self.held.rev, |d| d.rev);
        self.typed = Some(NewWorkDraft {
            intent,
            project,
            rev,
            id: self.held.id.clone(),
        });
        if self.problem.is_none() {
            self.due = Some(calls.now.saturating_add(PAUSE));
        }
        self.show(out);
    }
    pub(crate) fn deadline(&self) -> Option<Millis> {
        let retry = match &self.starting {
            Some(Starting::Sending { retry_at, .. }) => *retry_at,
            _ => None,
        };
        self.due
            .into_iter()
            .chain(retry)
            .chain(self.ready_to_start().then_some(0))
            .min()
    }
    pub(crate) fn tick(&mut self, calls: &mut Calls, out: &mut Out) {
        if !calls.live() {
            return;
        }
        self.save_due(calls, out);
        self.start_due(calls, out);
    }
    fn save_due(&mut self, calls: &mut Calls, out: &mut Out) {
        if self.due.is_none_or(|at| at > calls.now) {
            return;
        }
        self.due = None;
        if self.in_flight {
            return;
        }
        if let Some(s) = &self.saving {
            calls.ask(
                client::new_work_save(s.request.clone(), s.draft.clone()),
                Purpose::NewWorkSave,
            );
            self.in_flight = true;
        } else if let Some(draft) = &self.typed {
            let draft = draft.clone();
            let request = calls.request();
            calls.ask(
                client::new_work_save(request.clone(), draft.clone()),
                Purpose::NewWorkSave,
            );
            self.saving = Some(Saving { draft, request });
            self.in_flight = true;
        }
        self.show(out);
    }
    pub(crate) fn saved(&mut self, result: Result<Value, Failure>, calls: &mut Calls, out: &mut Out) {
        self.in_flight = false;
        match result.and_then(|v| read::<NewWorkDraft>(&v)) {
            Ok(draft) => {
                if let Some(sent) = self.saving.take()
                    && self
                        .typed
                        .as_ref()
                        .is_some_and(|d| d.intent == sent.draft.intent && d.project == sent.draft.project)
                {
                    self.typed = None;
                }
                if let Some(typed) = &mut self.typed {
                    typed.rev = draft.rev;
                    typed.id.clone_from(&draft.id);
                }
                // Only our save's acknowledgement advances the requested Start, never another channel's push.
                if let Some(Starting::Saving { draft: target, .. }) = &mut self.starting
                    && target.intent == draft.intent
                    && target.project == draft.project
                {
                    *target = draft.clone();
                }
                self.arrived(draft, out);
                if self.typed.is_some() {
                    self.due = Some(calls.now);
                }
            }
            Err(failure) if matches!(failure.code, ErrorCode::Disconnected | ErrorCode::Timeout) => {
                self.due = Some(calls.now.saturating_add(RETRY))
            }
            Err(failure) => {
                self.due = None;
                self.saving = None;
                if matches!(self.starting, Some(Starting::Saving { .. })) {
                    self.starting = None;
                }
                out.notice(Notice::CouldNot {
                    what: What::SaveNewWork,
                    failure: failure.clone(),
                });
                self.problem = Some(Problem::Save(failure));
            }
        }
        self.show(out);
    }
    pub(crate) fn reload(&mut self, calls: &mut Calls, out: &mut Out) {
        if self.saving.is_some() || self.starting.is_some() || self.reading.is_some() {
            return;
        }
        self.reading = Some(self.version);
        calls.ask(client::new_work_get(), Purpose::NewWorkLoad);
        self.show(out);
    }
    pub(crate) fn loaded(&mut self, result: Result<Value, Failure>, out: &mut Out) {
        let Some(version) = self.reading.take() else { return };
        match result.and_then(|v| read::<NewWorkDraft>(&v)) {
            Ok(draft) => {
                if version == self.version {
                    self.typed = None;
                }
                self.due = self.typed.as_ref().map(|_| 0);
                self.problem = None;
                self.arrived(draft, out);
            }
            Err(failure) => {
                out.notice(Notice::CouldNot {
                    what: What::SaveNewWork,
                    failure,
                });
                self.show(out);
            }
        }
    }
    pub(crate) fn retry(&mut self, tab: Tab, calls: &mut Calls, out: &mut Out) {
        if self.reading.is_some()
            || !self
                .problem
                .as_ref()
                .is_some_and(|p| p.retries(tab, self.typed.as_ref()))
        {
            return;
        }
        match self.problem.take() {
            Some(Problem::Save(_)) => self.due = Some(calls.now),
            Some(Problem::Start { tab, .. }) if self.typed.is_some() => {
                self.start(tab, calls, out);
                return;
            }
            Some(Problem::Start { tab, draft, .. }) => self.starting = Some(Starting::Saving { tab, draft }),
            None => {}
        }
        self.show(out);
    }
    pub(crate) fn start(&mut self, tab: Tab, calls: &mut Calls, out: &mut Out) {
        if !self.can_start(tab) {
            return;
        }
        let draft = self.typed.as_ref().unwrap_or(&self.held);
        self.starting = Some(Starting::Saving {
            tab,
            draft: draft.clone(),
        });
        if self.typed.is_some() && !self.in_flight {
            self.due = Some(calls.now);
        }
        self.show(out);
    }
    fn ready_to_start(&self) -> bool {
        matches!(self.starting, Some(Starting::Saving { .. })) && self.typed.is_none() && self.saving.is_none()
    }
    fn start_due(&mut self, calls: &mut Calls, out: &mut Out) {
        if self.ready_to_start() {
            if let Some(Starting::Saving { tab, draft }) = self.starting.take() {
                let request = calls.request();
                calls.ask(
                    client::new_work_start(request.clone(), draft.rev),
                    Purpose::NewWorkStart,
                );
                self.starting = Some(Starting::Sending {
                    tab,
                    draft,
                    request,
                    retry_at: None,
                });
                self.show(out);
            }
        } else if let Some(Starting::Sending {
            request,
            draft,
            retry_at,
            ..
        }) = &mut self.starting
            && retry_at.is_some_and(|at| at <= calls.now)
        {
            calls.ask(
                client::new_work_start(request.clone(), draft.rev),
                Purpose::NewWorkStart,
            );
            *retry_at = None;
        }
    }
    pub(crate) fn started(&mut self, result: Result<Value, Failure>, calls: &mut Calls, out: &mut Out) {
        match result.and_then(|v| read::<model::Chain>(&v)) {
            Ok(chain) => {
                if let Some(Starting::Sending { tab, .. }) = self.starting.take()
                    && self.shown.contains_key(&tab)
                {
                    self.results.insert(tab, chain.id);
                }
            }
            Err(failure) if matches!(failure.code, ErrorCode::Disconnected | ErrorCode::Timeout) => {
                if let Some(Starting::Sending { retry_at, .. }) = &mut self.starting {
                    *retry_at = Some(calls.now.saturating_add(RETRY));
                }
            }
            Err(failure) => {
                out.notice(Notice::CouldNot {
                    what: What::StartNewWork,
                    failure: failure.clone(),
                });
                if let Some(Starting::Sending { tab, draft, .. }) = self.starting.take() {
                    self.problem = Some(Problem::Start { failure, tab, draft });
                }
            }
        }
        self.show(out);
    }
    pub(crate) fn seen(&mut self, tab: Tab, chain: &str, out: &mut Out) {
        if self.results.get(&tab).is_some_and(|held| held == chain) {
            self.results.remove(&tab);
            self.show(out);
        }
    }
}
