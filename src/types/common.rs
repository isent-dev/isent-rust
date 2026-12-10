use serde::{Deserialize, Serialize};

/// A JSON object with the caller's own keys, sent and returned exactly as they are.
pub type Metadata = serde_json::Map<String, serde_json::Value>;

/// A list as the API returns it: one page, newest first, for paginated operations (`has_more` tells whether more
/// follow); every item for the others (`has_more` is then `false`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct List<T> {
    /// `"list"`
    pub object: String,
    /// More items follow: pass the last item's id as `after`, or use the `iterate` method.
    pub has_more: bool,
    /// The items.
    pub data: Vec<T>,
}

impl<T> IntoIterator for List<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.into_iter()
    }
}

/// What a delete returns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DeletedObject {
    /// What was deleted: `domain`, `api_key`, `contact`, `segment`, `topic`, `broadcast`, `template` or `webhook`.
    pub object: String,
    /// Its id.
    pub id: String,
    /// Always `true`.
    pub deleted: bool,
}

/// An item of a paginated list: its id is the cursor for the next page.
pub trait Identified {
    /// The item's id.
    fn id(&self) -> &str;
}

macro_rules! identified {
    ($($ty:ty),* $(,)?) => {
        $(impl $crate::types::Identified for $ty {
            fn id(&self) -> &str {
                &self.id
            }
        })*
    };
}
pub(crate) use identified;

/// Appends `name=value` to a query when the value is set.
pub(crate) fn push_query(query: &mut Vec<(&'static str, String)>, name: &'static str, value: Option<impl ToString>) {
    if let Some(value) = value {
        query.push((name, value.to_string()));
    }
}
