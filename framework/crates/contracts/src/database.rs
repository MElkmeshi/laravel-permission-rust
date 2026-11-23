use crate::{Error, Event, Events, Result};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::marker::PhantomData;

pub use crate::key::{Key, KeyType, Ulid, Uuid};

pub type Attributes = Map<String, Value>;

#[derive(Debug, Clone, Copy, Serialize, serde::Deserialize)]
pub enum ColumnType {
    Text,
    Integer,
    Boolean,
    Json,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Column {
    pub name: String,
    pub kind: ColumnType,
    pub nullable: bool,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    /// An integer, auto-generated `id` is implicit.
    pub columns: Vec<Column>,
    pub unique: Vec<Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct PrimaryKey {
    pub name: String,
    pub kind: KeyType,
}

#[derive(Debug, Clone)]
pub struct ForeignKey {
    pub column: String,
    pub table: String,
    pub references: String,
    pub cascade: bool,
}

impl Default for PrimaryKey {
    fn default() -> Self {
        Self {
            name: "id".into(),
            kind: KeyType::Integer,
        }
    }
}

pub trait Migration {
    fn name(&self) -> &'static str;
    fn up(&self, database: &mut dyn Database) -> Result<()>;
}

#[derive(Debug, Clone, Default)]
pub struct Query {
    pub equals: Attributes,
    pub predicate: Option<Predicate>,
    pub limit: Option<u32>,
    pub offset: u32,
}

#[derive(Debug, Clone)]
pub enum Predicate {
    Equal(String, Value),
    All(Vec<Predicate>),
    Any(Vec<Predicate>),
    Not(Box<Predicate>),
    Exists {
        table: String,
        local: String,
        foreign: String,
        predicate: Box<Predicate>,
    },
}

/// Minimal relational operations. Results are ordered by integer id ascending.
pub trait Database: Send {
    fn create_table(&mut self, table: &Table) -> Result<()>;
    fn insert(&mut self, table: &str, attributes: &Attributes) -> Result<i64>;
    fn find(&self, table: &str, id: i64) -> Result<Option<Attributes>>;
    fn query(&self, table: &str, query: &Query) -> Result<Vec<Attributes>>;
    fn update(&mut self, table: &str, id: i64, attributes: &Attributes) -> Result<()>;
    fn delete(&mut self, table: &str, id: i64) -> Result<()>;
    fn transaction(&mut self, work: &mut dyn FnMut(&mut dyn Database) -> Result<()>) -> Result<()>;
    /// Apply each unapplied migration atomically, including its journal entry.
    fn migrate(&mut self, migrations: &[&dyn Migration]) -> Result<()>;

    fn create_keyed_table(&mut self, table: &Table, primary: &PrimaryKey) -> Result<()> {
        if primary.name != "id" || primary.kind != KeyType::Integer {
            return Err(Error::Invalid(
                "database adapter does not support custom primary keys".into(),
            ));
        }
        self.create_table(table)
    }
    fn insert_key(&mut self, table: &str, attributes: &Attributes) -> Result<Key> {
        self.insert(table, attributes).map(Key::Integer)
    }
    fn create_related_table(
        &mut self,
        table: &Table,
        primary: &PrimaryKey,
        foreign: &[ForeignKey],
        indexes: &[Vec<String>],
    ) -> Result<()> {
        if !foreign.is_empty() || !indexes.is_empty() {
            return Err(Error::Invalid(
                "database adapter does not support relational schema constraints".into(),
            ));
        }
        self.create_keyed_table(table, primary)
    }
    fn find_key(&self, table: &str, key: Key) -> Result<Option<Attributes>> {
        self.find(table, integer_key(key)?)
    }
    fn update_key(&mut self, table: &str, key: Key, attributes: &Attributes) -> Result<()> {
        self.update(table, integer_key(key)?, attributes)
    }
    fn delete_key(&mut self, table: &str, key: Key) -> Result<()> {
        self.delete(table, integer_key(key)?)
    }
    fn force_delete_key(&mut self, table: &str, key: Key) -> Result<()> {
        self.delete_key(table, key)
    }
    fn query_unscoped(&self, table: &str, query: &Query) -> Result<Vec<Attributes>> {
        self.query(table, query)
    }
    fn has_column(&self, _table: &str, _column: &str) -> Result<bool> {
        Err(Error::Invalid(
            "database adapter does not support schema inspection".into(),
        ))
    }
    fn add_column(&mut self, _table: &str, _column: &Column) -> Result<()> {
        Err(Error::Invalid(
            "database adapter does not support adding columns".into(),
        ))
    }
    fn drop_table(&mut self, _table: &str) -> Result<()> {
        Err(Error::Invalid(
            "database adapter does not support dropping tables".into(),
        ))
    }
}

fn integer_key(key: Key) -> Result<i64> {
    key.integer()
        .ok_or_else(|| Error::Invalid("database adapter requires an integer key".into()))
}

impl<D: Database + ?Sized> Database for &mut D {
    fn create_table(&mut self, table: &Table) -> Result<()> {
        (**self).create_table(table)
    }
    fn insert(&mut self, table: &str, attributes: &Attributes) -> Result<i64> {
        (**self).insert(table, attributes)
    }
    fn find(&self, table: &str, id: i64) -> Result<Option<Attributes>> {
        (**self).find(table, id)
    }
    fn query(&self, table: &str, query: &Query) -> Result<Vec<Attributes>> {
        (**self).query(table, query)
    }
    fn update(&mut self, table: &str, id: i64, attributes: &Attributes) -> Result<()> {
        (**self).update(table, id, attributes)
    }
    fn delete(&mut self, table: &str, id: i64) -> Result<()> {
        (**self).delete(table, id)
    }
    fn transaction(&mut self, work: &mut dyn FnMut(&mut dyn Database) -> Result<()>) -> Result<()> {
        (**self).transaction(work)
    }
    fn migrate(&mut self, migrations: &[&dyn Migration]) -> Result<()> {
        (**self).migrate(migrations)
    }
    fn create_keyed_table(&mut self, table: &Table, primary: &PrimaryKey) -> Result<()> {
        (**self).create_keyed_table(table, primary)
    }
    fn insert_key(&mut self, table: &str, attributes: &Attributes) -> Result<Key> {
        (**self).insert_key(table, attributes)
    }
    fn create_related_table(
        &mut self,
        table: &Table,
        primary: &PrimaryKey,
        foreign: &[ForeignKey],
        indexes: &[Vec<String>],
    ) -> Result<()> {
        (**self).create_related_table(table, primary, foreign, indexes)
    }
    fn find_key(&self, table: &str, key: Key) -> Result<Option<Attributes>> {
        (**self).find_key(table, key)
    }
    fn update_key(&mut self, table: &str, key: Key, attributes: &Attributes) -> Result<()> {
        (**self).update_key(table, key, attributes)
    }
    fn delete_key(&mut self, table: &str, key: Key) -> Result<()> {
        (**self).delete_key(table, key)
    }
    fn force_delete_key(&mut self, table: &str, key: Key) -> Result<()> {
        (**self).force_delete_key(table, key)
    }
    fn query_unscoped(&self, table: &str, query: &Query) -> Result<Vec<Attributes>> {
        (**self).query_unscoped(table, query)
    }
    fn has_column(&self, table: &str, column: &str) -> Result<bool> {
        (**self).has_column(table, column)
    }
    fn add_column(&mut self, table: &str, column: &Column) -> Result<()> {
        (**self).add_column(table, column)
    }
    fn drop_table(&mut self, table: &str) -> Result<()> {
        (**self).drop_table(table)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct ModelRef {
    pub kind: String,
    pub id: i64,
}

/// Serialize models as objects. The `id` field must be `Option<i64>`.
pub trait Model: Serialize + DeserializeOwned {
    const TABLE: &'static str;
    const PRIMARY_KEY: &'static str = "id";
    const KEY_TYPE: KeyType = KeyType::Integer;
    fn id(&self) -> Option<i64>;
    fn set_id(&mut self, id: i64);
    fn key(&self) -> Option<Key> {
        self.id().map(Key::Integer)
    }
    fn set_key(&mut self, key: Key) -> Result<()> {
        self.set_id(integer_key(key)?);
        Ok(())
    }
}

/// Explicit persistence in place of PHP inheritance, traits, and magic properties.
pub struct Models<'a, M> {
    database: &'a mut dyn Database,
    events: &'a dyn Events,
    model: PhantomData<M>,
}

impl<'a, M: Model> Models<'a, M> {
    pub fn new(database: &'a mut dyn Database, events: &'a dyn Events) -> Self {
        Self {
            database,
            events,
            model: PhantomData,
        }
    }

    pub fn save(&mut self, model: &mut M) -> Result<()> {
        let Value::Object(mut attributes) = serde_json::to_value(&*model)? else {
            return Err(Error::Invalid("models must serialize as objects".into()));
        };
        attributes.remove(M::PRIMARY_KEY);
        let action = match model.key() {
            Some(key) => {
                self.database.update_key(M::TABLE, key, &attributes)?;
                "updated"
            }
            None => {
                if let Some(key) = M::KEY_TYPE.generate() {
                    attributes.insert(M::PRIMARY_KEY.into(), key.into());
                }
                model.set_key(self.database.insert_key(M::TABLE, &attributes)?)?;
                "created"
            }
        };
        self.events.dispatch(&Event {
            name: format!("model.{}.{}", M::TABLE, action),
            payload: serde_json::to_value(&*model)?,
        })
    }

    pub fn find(&self, id: i64) -> Result<Option<M>> {
        self.find_key(Key::Integer(id))
    }

    pub fn find_key(&self, key: Key) -> Result<Option<M>> {
        self.database
            .find_key(M::TABLE, key)?
            .map(|attributes| {
                serde_json::from_value(Value::Object(attributes)).map_err(Error::from)
            })
            .transpose()
    }

    pub fn query(&self, query: &Query) -> Result<Vec<M>> {
        self.database
            .query(M::TABLE, query)?
            .into_iter()
            .map(|attributes| Ok(serde_json::from_value(Value::Object(attributes))?))
            .collect()
    }

    pub fn delete(&mut self, model: &M) -> Result<()> {
        let key = model
            .key()
            .ok_or_else(|| Error::Invalid("model is not persisted".into()))?;
        self.database.delete_key(M::TABLE, key)?;
        self.events.dispatch(&Event {
            name: format!("model.{}.deleted", M::TABLE),
            payload: serde_json::to_value(model)?,
        })
    }
}
