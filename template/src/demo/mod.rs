use std::time::Duration;

use futures::{StreamExt as _, stream, stream::BoxStream};
use gpui_kit::BackgroundExecutor;

use crate::chat::{ChatProvider, ChatRequest, ProviderEvent, TaskItem};

pub struct DemoProvider {
    executor: BackgroundExecutor,
}

impl DemoProvider {
    pub fn new(executor: BackgroundExecutor) -> Self {
        Self { executor }
    }
}

impl ChatProvider for DemoProvider {
    fn name(&self) -> &str {
        "Offline demo"
    }

    fn start(&self, request: ChatRequest) -> BoxStream<'static, ProviderEvent> {
        let executor = self.executor.clone();
        stream::iter(note_summary(&request.prompt))
            .then(move |event| {
                let pause = executor.timer(Duration::from_millis(320));
                async move {
                    pause.await;
                    event
                }
            })
            .boxed()
    }
}

fn note_summary(prompt: &str) -> Vec<ProviderEvent> {
    let mut words = prompt.split_whitespace();
    let title: Vec<_> = words.by_ref().take(6).collect();
    let word_count = title.len() + words.count();
    let line_count = prompt.lines().count();
    let word_unit = if word_count == 1 { "word" } else { "words" };
    let line_unit = if line_count == 1 { "line" } else { "lines" };

    let checklist = |completed| {
        ProviderEvent::Tasks(
            ["Count words and lines", "Suggest a title"]
                .into_iter()
                .enumerate()
                .map(|(index, label)| TaskItem {
                    label: label.into(),
                    done: index < completed,
                })
                .collect(),
        )
    };

    vec![
        checklist(0),
        ProviderEvent::TextDelta(format!("I counted {word_count} {word_unit} ")),
        ProviderEvent::TextDelta(format!("across {line_count} {line_unit}.")),
        checklist(1),
        ProviderEvent::TextDelta("\n\nSuggested title: ".into()),
        ProviderEvent::TextDelta(title.join(" ")),
        checklist(2),
        ProviderEvent::Complete,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_script_streams_the_summary_and_finishes_its_actual_task_list() {
        let events = note_summary("Map the new trail\nbefore the rain starts");
        assert!(matches!(events.last(), Some(ProviderEvent::Complete)));
        let mut reply = String::new();
        let mut checklists = Vec::new();
        for event in events {
            match event {
                ProviderEvent::TextDelta(text) => reply.push_str(&text),
                ProviderEvent::Tasks(tasks) => checklists.push(tasks),
                ProviderEvent::Complete => {}
                other => panic!("unexpected event: {other:?}"),
            }
        }
        assert_eq!(
            reply,
            "I counted 8 words across 2 lines.\n\nSuggested title: Map the new trail before the"
        );
        let completed: Vec<_> = checklists
            .iter()
            .map(|tasks| tasks.iter().filter(|task| task.done).count())
            .collect();
        assert_eq!(completed, [0, 1, 2]);
        assert_eq!(
            checklists[2]
                .iter()
                .map(|task| task.label.as_str())
                .collect::<Vec<_>>(),
            ["Count words and lines", "Suggest a title"]
        );
    }
}
