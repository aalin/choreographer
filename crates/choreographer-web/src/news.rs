//! What is new in NEEDS YOU of the open projects, and the notifications about it. The rules only
//! calculate, and get the time as a parameter. [`follow`] has the thread and the clock.
//!
//! The TUI has the same rules for its terminal, in its `notify.rs`.

use crate::messages::{About, Need};
use crate::push::{Notification, Push};
use choreographer_core::project::ProjectId;
use choreographer_core::text::printable;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

/// What starts to wait in one project within this time becomes one notification.
const TOGETHER: Duration = Duration::from_secs(2);
/// For a phone that is off or has no connection.
const LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);
/// How many new things a notification names.
const MOST: usize = 3;
/// How many characters of each are shown, so that [`Push`] cuts nothing off.
const LINE: usize = 120;
const NAME: usize = 60;

/// Everything that waits in a project that is open.
pub struct Heard {
    pub project: ProjectId,
    pub name: String,
    pub needs: Vec<Need>,
}

/// Sends what is new to the devices, until the result is dropped.
pub fn follow(push: Arc<Push>) -> Sender<Heard> {
    let (sender, receiver) = mpsc::channel::<Heard>();
    thread::spawn(move || {
        let mut news = News::default();
        loop {
            let heard = match news.due() {
                None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(due) => receiver.recv_timeout(due.saturating_duration_since(Instant::now())),
            };
            match heard {
                Ok(heard) => news.hear(heard, Instant::now()),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            for notification in news.take(Instant::now()) {
                // There is no second try. The page says it if the file cannot be read.
                let _ = push.notify(&notification);
            }
        }
    });
    sender
}

/// What stays the same while something waits, unlike its title. A note is known by its words, and an
/// idea can wait for an answer first and with a draft later.
type Key = (String, Option<About>);

fn key(need: &Need) -> Key {
    (need.words.clone(), need.about.clone())
}

struct Known {
    name: String,
    /// Stays while the project is not open, so that what arrives meanwhile is new afterwards.
    needs: Vec<Need>,
    /// What the next notification is about, and when it is sent.
    unsaid: Vec<Key>,
    due: Option<Instant>,
}

#[derive(Default)]
struct News(BTreeMap<ProjectId, Known>);

impl News {
    /// Nothing is new when a project is heard of for the first time.
    fn hear(&mut self, heard: Heard, now: Instant) {
        let Heard {
            project,
            name,
            needs,
        } = heard;
        let Some(known) = self.0.get_mut(&project) else {
            let known = Known {
                name,
                needs,
                unsaid: Vec::new(),
                due: None,
            };
            self.0.insert(project, known);
            return;
        };
        let before: Vec<_> = known.needs.iter().map(key).collect();
        let new = needs.iter().map(key).filter(|key| !before.contains(key));
        known.unsaid.extend(new);
        known.needs = needs;
        if !known.unsaid.is_empty() {
            known.due.get_or_insert(now + TOGETHER);
        }
    }

    /// When the next notification has to be sent.
    fn due(&self) -> Option<Instant> {
        self.0.values().filter_map(|known| known.due).min()
    }

    /// What has to be sent now.
    fn take(&mut self, now: Instant) -> Vec<Notification> {
        let due = self.0.iter_mut();
        let due = due.filter(|(_, known)| known.due.is_some_and(|due| due <= now));
        let sent = due.filter_map(|(&project, known)| {
            known.due = None;
            let unsaid = std::mem::take(&mut known.unsaid);
            // Some of it may be decided already.
            let new = known
                .needs
                .iter()
                .filter(|need| unsaid.contains(&key(need)));
            let new: Vec<_> = new.collect();
            say(project, &known.name, &new, known.needs.len())
        });
        sent.collect()
    }
}

/// `count` is how many things wait in the project, with those that are not new.
fn say(project: ProjectId, name: &str, new: &[&Need], count: usize) -> Option<Notification> {
    let name = printable(name, NAME);
    let (title, text, target) = match new {
        [] => return None,
        [need] => {
            let tasks: Vec<_> = need
                .tasks
                .iter()
                .map(|task| format!("#{}", task.0))
                .collect();
            let text = match tasks.is_empty() {
                true => name,
                false => format!("{name} · {}", tasks.join(", ")),
            };
            (line(need), text, address(project, need.about.as_ref()))
        }
        _ => {
            let mut lines: Vec<_> = new.iter().take(MOST).map(|need| line(need)).collect();
            if new.len() > MOST {
                lines.push(format!("and {} more", new.len() - MOST));
            }
            let title = format!("{name}: {count} things need you");
            (title, lines.join("\n"), address(project, None))
        }
    };
    Some(Notification {
        title,
        text,
        target,
        is_decision: true,
        lifetime: LIFETIME,
    })
}

/// Titles come from agents.
fn line(need: &Need) -> String {
    printable(&format!("{}: {}", need.words, need.title), LINE)
}

/// Where the page shows this: the same as `inInbox`, `sheetOf` and `addressOf` in
/// `page/src/history.ts`. All is above the Inbox, except for ideas, which have a place of their own.
/// What cannot be opened is in the Inbox itself.
fn address(project: ProjectId, about: Option<&About>) -> String {
    let sheet = match about {
        Some(About::Question { work: None, id }) => format!("&question={}", id.0),
        Some(About::Question {
            work: Some(work),
            id,
        }) => format!("&work={}&question={}", work.0, id.0),
        Some(About::Proposal { id }) => format!("&proposal={}", id.0),
        Some(About::Approach { id, version }) => format!("&work={}&approach={version}", id.0),
        Some(About::Review { id }) => format!("&review={}", id.0),
        Some(About::Work { id }) => format!("&failure={}", id.0),
        Some(About::Idea { id, has_draft }) => {
            let part = if *has_draft { "&draft" } else { "" };
            format!("&idea={}{part}", id.0)
        }
        None => String::new(),
    };
    let place = match about {
        Some(About::Idea { .. }) => "",
        _ => "&inbox",
    };
    format!("/#project={}{place}{sheet}", project.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::Icon;
    use choreographer_core::assignment::AssignmentId;
    use choreographer_core::graph::{ProposalId, TaskId};
    use choreographer_core::idea::IdeaId;
    use choreographer_core::question::QuestionId;

    fn need(words: &str, title: &str, about: Option<About>) -> Need {
        Need {
            icon: Icon::Review,
            words: words.into(),
            tasks: Vec::new(),
            title: title.into(),
            about,
            since: None,
        }
    }

    fn review(id: i64) -> Need {
        let about = About::Review {
            id: AssignmentId(id),
        };
        need("Review", &format!("Work {id}"), Some(about))
    }

    fn failed(id: i64) -> Need {
        let about = About::Work {
            id: AssignmentId(id),
        };
        need("Failed", &format!("Work {id}"), Some(about))
    }

    /// With a clock that only the test moves.
    struct Played {
        news: News,
        now: Instant,
    }

    impl Played {
        fn new() -> Self {
            let (news, now) = (News::default(), Instant::now());
            Self { news, now }
        }

        fn hear(&mut self, project: i64, needs: &[Need]) {
            let heard = Heard {
                project: ProjectId(project),
                name: format!("shop{project}"),
                needs: needs.to_vec(),
            };
            self.news.hear(heard, self.now);
            assert!(self.news.take(self.now).is_empty(), "it is too early");
        }

        /// The titles of what is sent until nothing is left to do.
        fn settle(&mut self) -> Vec<String> {
            let sent = self.send().into_iter();
            sent.map(|notification| notification.title).collect()
        }

        fn send(&mut self) -> Vec<Notification> {
            let mut all = Vec::new();
            while let Some(due) = self.news.due() {
                self.now = due;
                all.extend(self.news.take(self.now));
            }
            all
        }
    }

    #[test]
    fn only_what_is_new_is_sent_and_only_once() {
        let mut played = Played::new();
        played.hear(1, &[review(1)]);
        assert!(played.settle().is_empty(), "it waited before");
        played.hear(1, &[review(1), failed(2)]);
        assert_eq!(played.settle(), ["Failed: Work 2"]);
        let changed = need("Review", "Other", review(1).about);
        played.hear(1, &[changed, failed(2)]);
        assert!(played.settle().is_empty(), "only a title has changed");
        // It fails again after another try.
        played.hear(1, &[review(1)]);
        played.hear(1, &[review(1), failed(2)]);
        assert_eq!(played.settle(), ["Failed: Work 2"]);

        let problem = |text| need("Problem", text, None);
        played.hear(1, &[problem("4 GB are free")]);
        assert_eq!(played.settle(), ["Problem: 4 GB are free"]);
        played.hear(1, &[problem("3 GB are free")]);
        assert!(played.settle().is_empty());
        // After a lost connection, only this is heard, because nothing is while it is lost.
        played.hear(1, &[problem("3 GB are free"), review(3)]);
        assert_eq!(played.settle(), ["Review: Work 3"]);

        let id = AssignmentId(4);
        let approach = |version| need("Approach", "Pay", Some(About::Approach { id, version }));
        for version in [1, 2] {
            played.hear(1, &[approach(version)]);
            assert_eq!(played.settle(), ["Approach: Pay"]);
        }
    }

    #[test]
    fn several_at_once_become_one_for_each_project() {
        let mut played = Played::new();
        played.hear(1, &[review(1)]);
        played.hear(2, &[]);
        played.hear(1, &[review(1), review(2)]);
        played.now += TOGETHER / 2;
        played.hear(1, &[2, 3, 4, 5, 6].map(review));
        played.hear(2, &[failed(7)]);
        // One of them is decided before anything is sent.
        played.hear(1, &[3, 4, 5, 6].map(review));
        let sent = played.send();
        let [first, second] = &sent[..] else {
            panic!("{sent:?}");
        };
        assert_eq!(first.title, "shop1: 4 things need you");
        let text = "Review: Work 3\nReview: Work 4\nReview: Work 5\nand 1 more";
        assert_eq!(first.text, text);
        assert_eq!(first.target, "/#project=1&inbox");
        assert_eq!(second.title, "Failed: Work 7");

        // And nothing is sent if all are.
        played.hear(2, &[review(8)]);
        played.hear(2, &[]);
        assert!(played.settle().is_empty());
    }

    #[test]
    fn one_thing_has_its_project_and_its_tasks() {
        let mut pay = review(1);
        pay.title = "Pay\u{202e}\nby card".into();
        let say = |need: &Need| say(ProjectId(3), "sh\x07op", &[need], 4).unwrap();
        assert_eq!(say(&pay).title, "Review: Pay by card");
        assert_eq!(say(&pay).text, "sh op");
        pay.tasks = vec![TaskId(85), TaskId(86)];
        assert_eq!(say(&pay).text, "sh op · #85, #86");
    }

    /// `page/tests/history.mjs` has the same addresses.
    #[test]
    fn addresses_are_those_of_the_page() {
        let idea = |has_draft| About::Idea {
            id: IdeaId(6),
            has_draft,
        };
        let (work, id) = (AssignmentId(14), QuestionId(2));
        for (about, expected) in [
            (About::Question { work: None, id }, "&inbox&question=2"),
            (
                About::Question {
                    work: Some(work),
                    id,
                },
                "&inbox&work=14&question=2",
            ),
            (About::Proposal { id: ProposalId(5) }, "&inbox&proposal=5"),
            (
                About::Approach {
                    id: work,
                    version: 3,
                },
                "&inbox&work=14&approach=3",
            ),
            (About::Review { id: work }, "&inbox&review=14"),
            (About::Work { id: work }, "&inbox&failure=14"),
            (idea(false), "&idea=6"),
            (idea(true), "&idea=6&draft"),
        ] {
            let address = address(ProjectId(3), Some(&about));
            assert_eq!(address, format!("/#project=3{expected}"));
        }
        assert_eq!(address(ProjectId(3), None), "/#project=3&inbox");
    }
}
