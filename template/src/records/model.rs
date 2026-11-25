use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use url::Url;

pub(super) type RecordId = u64;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub(super) enum Content {
    Note(String),
    Url(String),
}

impl Content {
    pub(super) fn label(&self) -> &'static str {
        match self {
            Self::Note(_) => "Note",
            Self::Url(_) => "URL",
        }
    }

    pub(super) fn text(&self) -> &str {
        match self {
            Self::Note(value) | Self::Url(value) => value,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(super) struct Record {
    pub(super) id: RecordId,
    pub(super) title: String,
    #[serde(flatten)]
    pub(super) content: Content,
}

impl Record {
    fn validate(&mut self) -> Result<(), SaveError> {
        let title = self.title.trim();
        if title.is_empty() || title.contains(['\r', '\n']) {
            return Err(SaveError::Title);
        }
        match &mut self.content {
            Content::Note(text) if text.trim().is_empty() => return Err(SaveError::Note),
            Content::Url(value) => {
                let address = value.trim();
                let (scheme, rest) = address.split_once("://").ok_or(SaveError::Url)?;
                if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
                    || rest.starts_with('/')
                    || address.contains('\\')
                    || address
                        .chars()
                        .any(|ch| ch.is_whitespace() || ch.is_control())
                {
                    return Err(SaveError::Url);
                }
                let url = Url::parse(address).map_err(|_| SaveError::Url)?;
                if !url.has_host() {
                    return Err(SaveError::Url);
                }
                *value = url.into();
            }
            Content::Note(_) => {}
        }
        self.title = title.to_owned();
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SaveError {
    Title,
    Note,
    Url,
    MissingRecord,
    NoMoreIds,
}

impl SaveError {
    pub(super) fn message(self) -> &'static str {
        match self {
            Self::Title => "Enter a title on one line.",
            Self::Note => "Write something in the note before saving.",
            Self::Url => "Enter a full http:// or https:// address with a host.",
            Self::MissingRecord => {
                "This record no longer exists. Cancel to return to the collection."
            }
            Self::NoMoreIds => "The collection has run out of record IDs.",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "SavedCollection")]
pub struct Collection {
    pub(super) records: Vec<Record>,
    pub(super) selected: Option<RecordId>,
}

#[derive(Deserialize)]
struct SavedCollection {
    records: Vec<Record>,
    selected: Option<RecordId>,
}

impl TryFrom<SavedCollection> for Collection {
    type Error = String;

    fn try_from(mut saved: SavedCollection) -> Result<Self, Self::Error> {
        let mut ids = HashSet::with_capacity(saved.records.len());
        for record in &mut saved.records {
            if !ids.insert(record.id) {
                return Err(format!("duplicate record ID {}", record.id));
            }
            record
                .validate()
                .map_err(|error| format!("record {}: {}", record.id, error.message()))?;
        }
        if let Some(id) = saved.selected
            && !ids.contains(&id)
        {
            return Err(format!("selected record {id} does not exist"));
        }
        Ok(Self {
            records: saved.records,
            selected: saved.selected,
        })
    }
}

impl Default for Collection {
    fn default() -> Self {
        Self {
            records: vec![Record {
                id: 1,
                title: "Welcome note".into(),
                content: Content::Note(
                    "Use this collection to keep notes and links.\n\nCreate a record to add your own, or edit this note."
                        .into(),
                ),
            }],
            selected: Some(1),
        }
    }
}

impl Collection {
    pub(super) fn selected_row(&self) -> Option<usize> {
        let id = self.selected?;
        self.records.iter().position(|record| record.id == id)
    }

    pub(super) fn selected_record(&self) -> Option<&Record> {
        self.selected_row().map(|row| &self.records[row])
    }

    pub(super) fn save(
        &mut self,
        target: Option<RecordId>,
        title: String,
        content: Content,
    ) -> Result<bool, SaveError> {
        let id = match target {
            Some(id) => id,
            None => self
                .records
                .iter()
                .map(|record| record.id)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or(SaveError::NoMoreIds)?,
        };
        let mut record = Record { id, title, content };
        record.validate()?;
        if target.is_some() {
            let entry = self
                .records
                .iter_mut()
                .find(|record| record.id == id)
                .ok_or(SaveError::MissingRecord)?;
            if *entry == record && self.selected == Some(id) {
                return Ok(false);
            }
            *entry = record;
        } else {
            self.records.push(record);
        }
        self.selected = Some(id);
        Ok(true)
    }
}
