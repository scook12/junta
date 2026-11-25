use futures::stream::BoxStream;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transcript {
    turns: Vec<Turn>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub prompt: String,
    pub reply: String,
    pub tasks: Vec<TaskItem>,
    pub status: RunStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskItem {
    pub label: String,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Waiting,
    Streaming,
    Complete,
    Failed(String),
    Canceled,
    Interrupted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RequestId(usize);

#[derive(Debug)]
pub struct ChatRequest {
    pub id: RequestId,
    pub prompt: String,
}

#[derive(Debug)]
pub enum ProviderEvent {
    TextDelta(String),
    /// A replacement checklist, in display order.
    Tasks(Vec<TaskItem>),
    Complete,
    Failed(String),
    Canceled,
}

pub trait ChatProvider {
    fn name(&self) -> &str;

    /// Return without blocking and finish with `Complete`, `Failed`, or `Canceled`.
    /// Dropping this request's stream cancels its work.
    fn start(&self, request: ChatRequest) -> BoxStream<'static, ProviderEvent>;
}

impl Transcript {
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    pub fn recover_interrupted(&mut self) {
        for turn in &mut self.turns {
            if turn.status.is_active() {
                turn.status = RunStatus::Interrupted;
            }
        }
    }

    pub(super) fn active_request(&self) -> Option<RequestId> {
        self.turns
            .last()
            .filter(|turn| turn.status.is_active())
            .map(|_| RequestId(self.turns.len() - 1))
    }

    pub(super) fn begin(&mut self, prompt: String) -> Option<ChatRequest> {
        if prompt.trim().is_empty() || self.active_request().is_some() {
            return None;
        }

        // Turns are append-only. An ordinal stays unique without a second saved counter.
        let id = RequestId(self.turns.len());
        self.turns.push(Turn {
            prompt: prompt.clone(),
            reply: String::new(),
            tasks: Vec::new(),
            status: RunStatus::Waiting,
        });
        Some(ChatRequest { id, prompt })
    }

    pub(super) fn apply(&mut self, id: RequestId, event: ProviderEvent) -> bool {
        if self.active_request() != Some(id) {
            return false;
        }
        let turn = &mut self.turns[id.0];
        turn.status = match event {
            ProviderEvent::TextDelta(text) => {
                if text.is_empty() {
                    return false;
                }
                turn.reply.push_str(&text);
                RunStatus::Streaming
            }
            ProviderEvent::Tasks(tasks) => {
                if turn.tasks == tasks {
                    return false;
                }
                turn.tasks = tasks;
                RunStatus::Streaming
            }
            ProviderEvent::Complete => RunStatus::Complete,
            ProviderEvent::Failed(error) => RunStatus::Failed(error),
            ProviderEvent::Canceled => RunStatus::Canceled,
        };
        true
    }
}

impl RunStatus {
    pub(super) fn is_active(&self) -> bool {
        matches!(self, Self::Waiting | Self::Streaming)
    }
}

impl Turn {
    pub fn progress(&self) -> Option<(usize, usize)> {
        (!self.tasks.is_empty()).then(|| {
            let done = self.tasks.iter().filter(|task| task.done).count();
            (done, self.tasks.len())
        })
    }
}
