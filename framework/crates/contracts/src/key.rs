use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

pub use ulid::Ulid;
pub use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Key {
    Integer(i64),
    Uuid(Uuid),
    Ulid(Ulid),
}

impl Key {
    pub fn integer(self) -> Option<i64> {
        match self {
            Self::Integer(value) => Some(value),
            _ => None,
        }
    }

    pub fn from_value(value: &Value) -> Option<Self> {
        serde_json::from_value(value.clone()).ok()
    }
}

impl From<i64> for Key {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<Uuid> for Key {
    fn from(value: Uuid) -> Self {
        Self::Uuid(value)
    }
}

impl From<Ulid> for Key {
    fn from(value: Ulid) -> Self {
        Self::Ulid(value)
    }
}

impl From<Key> for Value {
    fn from(value: Key) -> Self {
        match value {
            Key::Integer(value) => Value::from(value),
            Key::Uuid(value) => Value::String(value.to_string()),
            Key::Ulid(value) => Value::String(value.to_string()),
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(value) => value.fmt(formatter),
            Self::Uuid(value) => value.fmt(formatter),
            Self::Ulid(value) => value.fmt(formatter),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyType {
    #[default]
    Integer,
    Uuid,
    Ulid,
}

impl KeyType {
    pub fn generate(self) -> Option<Key> {
        match self {
            Self::Integer => None,
            Self::Uuid => Some(Uuid::new_v4().into()),
            Self::Ulid => Some(Ulid::new().into()),
        }
    }
}
