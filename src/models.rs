use serde::{Deserialize, Serialize};
use spatie_laravel_contracts::database::{Key, Model, Ulid, Uuid};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Permission {
    pub id: Option<Key>,
    pub name: String,
    pub guard_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Role {
    pub id: Option<Key>,
    pub name: String,
    pub guard_name: String,
    /// Empty means a global role. A nonempty value identifies its team.
    pub team_id: String,
}

macro_rules! model {
    ($model:ty, $table:literal) => {
        impl Model for $model {
            const TABLE: &'static str = $table;
            fn id(&self) -> Option<i64> {
                self.id.and_then(Key::integer)
            }
            fn set_id(&mut self, id: i64) {
                self.id = Some(id.into());
            }
            fn key(&self) -> Option<Key> {
                self.id
            }
            fn set_key(&mut self, key: Key) -> spatie_laravel_contracts::Result<()> {
                self.id = Some(key);
                Ok(())
            }
        }
    };
}
model!(Permission, "permissions");
model!(Role, "roles");

/// A typed key avoids PHP's ambiguity between numeric permission names and IDs.
#[derive(Debug, Clone)]
pub enum Identifier {
    Name(String),
    Id(Key),
    Permission(Permission),
    Role(Role),
}

impl From<&str> for Identifier {
    fn from(value: &str) -> Self {
        Self::Name(value.into())
    }
}
impl From<String> for Identifier {
    fn from(value: String) -> Self {
        Self::Name(value)
    }
}
impl From<i64> for Identifier {
    fn from(value: i64) -> Self {
        Self::Id(value.into())
    }
}
impl From<Key> for Identifier {
    fn from(value: Key) -> Self {
        Self::Id(value)
    }
}
impl From<Uuid> for Identifier {
    fn from(value: Uuid) -> Self {
        Self::Id(value.into())
    }
}
impl From<Ulid> for Identifier {
    fn from(value: Ulid) -> Self {
        Self::Id(value.into())
    }
}
impl From<&Permission> for Identifier {
    fn from(value: &Permission) -> Self {
        Self::Permission(value.clone())
    }
}
impl From<&Role> for Identifier {
    fn from(value: &Role) -> Self {
        Self::Role(value.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subject {
    pub model_type: String,
    pub id: String,
    pub guard: String,
    pub team_id: Option<String>,
}

impl Subject {
    pub fn new(model_type: &str, id: impl ToString, guard: &str) -> Self {
        Self {
            model_type: model_type.into(),
            id: id.to_string(),
            guard: guard.into(),
            team_id: None,
        }
    }

    pub fn for_team(mut self, team: impl ToString) -> Self {
        self.team_id = Some(team.to_string());
        self
    }
}
