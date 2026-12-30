//! What fills the context of an agent in one session: the request for it, and the answer as long as
//! it is shown.

use super::Request;
use choreographer_core::usage::SessionContext;
use std::cell::Cell;

#[derive(Debug)]
pub struct Context {
    pub session: Option<SessionContext>,
    /// The index of the shown or requested session, and how many there are. Known after the first
    /// answer.
    place: Option<(usize, usize)>,
    /// No agent has worked on it.
    pub is_empty: bool,
    /// Why there is no answer.
    pub problem: Option<String>,
    request: Request,
    is_old: bool,
    /// The first visible line.
    pub top: Cell<usize>,
}

impl Default for Context {
    fn default() -> Self {
        Self {
            session: None,
            place: None,
            is_empty: false,
            problem: None,
            request: Request::None,
            is_old: true,
            top: Cell::new(0),
        }
    }
}

impl Context {
    /// The session to ask for. Without one, the daemon chooses.
    pub fn index(&self) -> Option<usize> {
        self.place.map(|(index, _)| index)
    }

    /// Whether there is an earlier and a later session.
    pub fn others(&self) -> (bool, bool) {
        self.place.map_or((false, false), |(index, count)| {
            (index > 0, index + 1 < count)
        })
    }

    /// Goes to the next session, or to the one before. An answer about this one is not wanted any
    /// more.
    pub fn switch(&mut self, is_later: bool) {
        let (has_earlier, has_later) = self.others();
        let Some((index, _)) = &mut self.place else {
            return;
        };
        match is_later {
            true if has_later => *index += 1,
            false if has_earlier => *index -= 1,
            _ => return,
        }
        self.session = None;
        self.problem = None;
        self.request = Request::None;
        self.is_old = true;
        self.top.set(0);
    }

    /// Something ended, so there can be more.
    pub fn changed(&mut self) {
        self.is_old = true;
    }

    pub fn disconnected(&mut self) {
        self.request = Request::None;
        self.is_old = true;
    }

    /// Whether to send the request now.
    pub fn asks(&mut self) -> bool {
        let asks = self.is_old && self.request == Request::None;
        if asks {
            self.request = Request::Sent;
            self.is_old = false;
        }
        asks
    }

    /// The request got this number, or could not be sent.
    pub fn requested(&mut self, request: Option<u64>) {
        self.request = request.map_or(Request::None, Request::Waits);
    }

    /// Whether this answers the last request. Another one is too late.
    fn answers(&mut self, request: u64) -> bool {
        let answers = self.request == Request::Waits(request);
        if answers {
            self.request = Request::None;
        }
        answers
    }

    pub fn failed(&mut self, request: u64, problem: &str) -> bool {
        let answers = self.answers(request);
        if answers {
            self.session = None;
            self.problem = Some(problem.to_owned());
        }
        answers
    }

    /// Returns whether this is shown now.
    pub fn arrived(&mut self, request: u64, session: Option<SessionContext>) -> bool {
        let answers = self.answers(request);
        if answers {
            self.place = session.as_ref().map(|one| (one.index, one.count));
            self.is_empty = session.is_none();
            self.problem = None;
            self.session = session;
        }
        answers
    }
}
