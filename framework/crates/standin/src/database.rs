use rusqlite::{Connection, params, params_from_iter, types::Value as SqlValue};
use serde_json::Value;
use spatie_laravel_contracts::{
    Error, Result,
    database::{
        Attributes, Column, ColumnType, Database, ForeignKey, Key, KeyType, Migration, Predicate,
        PrimaryKey, Query, Table,
    },
};
use std::{collections::HashSet, path::Path};

/// SQLite is a real local backend; it is not an Eloquent or SQL-dialect compatibility layer.
pub struct SqliteDatabase {
    connection: Connection,
    transaction_depth: usize,
}

fn backend(error: rusqlite::Error) -> Error {
    Error::Backend(error.to_string())
}

fn identifier(name: &str) -> Result<String> {
    if name.is_empty()
        || name.to_ascii_lowercase().starts_with("_standin_")
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        || name.as_bytes()[0].is_ascii_digit()
    {
        return Err(Error::Invalid(format!("invalid SQL identifier: {name}")));
    }
    Ok(format!("\"{name}\""))
}

struct Field {
    name: String,
    kind: String,
    nullable: bool,
    primary: bool,
}

impl SqliteDatabase {
    pub fn memory() -> Result<Self> {
        Self::from_connection(Connection::open_in_memory().map_err(backend)?)
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_connection(Connection::open(path).map_err(backend)?)
    }

    fn from_connection(connection: Connection) -> Result<Self> {
        connection
            .execute_batch(
                "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS _standin_migrations (name TEXT PRIMARY KEY NOT NULL);",
            )
            .map_err(backend)?;
        Ok(Self {
            connection,
            transaction_depth: 0,
        })
    }

    fn atomic(&mut self, work: &mut dyn FnMut(&mut Self) -> Result<()>) -> Result<()> {
        let depth = self.transaction_depth;
        let savepoint = format!("_standin_tx_{depth}");
        let (begin, commit, rollback) = if depth == 0 {
            ("BEGIN IMMEDIATE".into(), "COMMIT".into(), "ROLLBACK".into())
        } else {
            (
                format!("SAVEPOINT {savepoint}"),
                format!("RELEASE SAVEPOINT {savepoint}"),
                format!("ROLLBACK TO SAVEPOINT {savepoint}; RELEASE SAVEPOINT {savepoint}"),
            )
        };
        self.connection.execute_batch(&begin).map_err(backend)?;
        self.transaction_depth += 1;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(self)));
        self.transaction_depth = depth;
        match result {
            Ok(Ok(())) => {
                if let Err(error) = self.connection.execute_batch(&commit) {
                    self.connection.execute_batch(&rollback).map_err(backend)?;
                    return Err(backend(error));
                }
                Ok(())
            }
            Ok(Err(error)) => {
                self.connection.execute_batch(&rollback).map_err(backend)?;
                Err(error)
            }
            Err(panic) => {
                let _ = self.connection.execute_batch(&rollback);
                std::panic::resume_unwind(panic)
            }
        }
    }

    fn fields(&self, table: &str) -> Result<Vec<Field>> {
        let mut statement = self
            .connection
            .prepare(&format!("PRAGMA table_info({})", identifier(table)?))
            .map_err(backend)?;
        let fields = statement
            .query_map([], |row| {
                Ok(Field {
                    name: row.get(1)?,
                    kind: row.get(2)?,
                    nullable: row.get::<_, i64>(3)? == 0,
                    primary: row.get::<_, i64>(5)? != 0,
                })
            })
            .map_err(backend)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(backend)?;
        if fields.is_empty() {
            return Err(Error::NotFound(table.into()));
        }
        Ok(fields)
    }

    fn predicate(
        &self,
        table: &str,
        alias: &str,
        predicate: &Predicate,
        values: &mut Vec<SqlValue>,
        depth: usize,
    ) -> Result<String> {
        Ok(match predicate {
            Predicate::Equal(column, value) => {
                values.push(Self::encode(&self.fields(table)?, column, value)?);
                format!("{}.{} IS ?", identifier(alias)?, identifier(column)?)
            }
            Predicate::All(children) | Predicate::Any(children) => {
                let all = matches!(predicate, Predicate::All(_));
                if children.is_empty() {
                    return Ok(if all { "1" } else { "0" }.into());
                }
                let children = children
                    .iter()
                    .map(|child| self.predicate(table, alias, child, values, depth))
                    .collect::<Result<Vec<_>>>()?;
                format!("({})", children.join(if all { " AND " } else { " OR " }))
            }
            Predicate::Not(child) => format!(
                "NOT ({})",
                self.predicate(table, alias, child, values, depth)?
            ),
            Predicate::Exists {
                table: related,
                local,
                foreign,
                predicate,
            } => {
                if !self.fields(table)?.iter().any(|field| field.name == *local)
                    || !self
                        .fields(related)?
                        .iter()
                        .any(|field| field.name == *foreign)
                {
                    return Err(Error::Invalid(
                        "relationship references an unknown column".into(),
                    ));
                }
                let nested = format!("relation_{depth}");
                let filter = self.predicate(related, &nested, predicate, values, depth + 1)?;
                format!(
                    "EXISTS (SELECT 1 FROM {} AS {} WHERE {}.{} = {}.{} AND ({filter}))",
                    identifier(related)?,
                    identifier(&nested)?,
                    identifier(&nested)?,
                    identifier(foreign)?,
                    identifier(alias)?,
                    identifier(local)?
                )
            }
        })
    }

    fn encode(fields: &[Field], key: &str, value: &Value) -> Result<SqlValue> {
        let field = fields
            .iter()
            .find(|field| field.name == key)
            .ok_or_else(|| Error::Invalid(format!("unknown column: {key}")))?;
        let encoded = match (field.kind.as_str(), value) {
            (_, Value::Null) if field.nullable => SqlValue::Null,
            ("TEXT", Value::String(value)) => SqlValue::Text(value.clone()),
            ("INTEGER", Value::Number(value)) if value.is_i64() => {
                SqlValue::Integer(value.as_i64().unwrap())
            }
            ("BOOLEAN", Value::Bool(value)) => SqlValue::Integer(i64::from(*value)),
            ("JSON", value) if !value.is_null() => SqlValue::Text(serde_json::to_string(value)?),
            _ => {
                return Err(Error::Invalid(format!(
                    "invalid value for {key} ({})",
                    field.kind
                )));
            }
        };
        Ok(encoded)
    }

    fn write_values(
        &self,
        table: &str,
        attributes: &Attributes,
        inserting: bool,
    ) -> Result<(Vec<String>, Vec<SqlValue>)> {
        let fields = self.fields(table)?;
        if !inserting
            && fields
                .iter()
                .any(|field| field.primary && attributes.contains_key(&field.name))
        {
            return Err(Error::Invalid("primary keys cannot be updated".into()));
        }
        let values = attributes
            .iter()
            .map(|(key, value)| Ok((identifier(key)?, Self::encode(&fields, key, value)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(values.into_iter().unzip())
    }
}

impl Database for SqliteDatabase {
    fn has_column(&self, table: &str, column: &str) -> Result<bool> {
        Ok(self.fields(table)?.iter().any(|field| field.name == column))
    }
    fn add_column(&mut self, table: &str, column: &Column) -> Result<()> {
        let kind = match column.kind {
            ColumnType::Text => "TEXT",
            ColumnType::Integer => "INTEGER",
            ColumnType::Boolean => "BOOLEAN",
            ColumnType::Json => "JSON",
        };
        self.connection
            .execute_batch(&format!(
                "ALTER TABLE {} ADD COLUMN {} {kind} {}",
                identifier(table)?,
                identifier(&column.name)?,
                if column.nullable { "" } else { "NOT NULL" }
            ))
            .map_err(backend)
    }
    fn drop_table(&mut self, table: &str) -> Result<()> {
        let tables = self
            .connection
            .prepare(
                "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            )
            .map_err(backend)?
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(backend)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(backend)?;
        for related in tables
            .into_iter()
            .filter(|related| related != table && !related.starts_with("_standin_"))
        {
            let referenced = self
                .connection
                .prepare(&format!(
                    "PRAGMA foreign_key_list({})",
                    identifier(&related)?
                ))
                .map_err(backend)?
                .query_map([], |row| row.get::<_, String>(2))
                .map_err(backend)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(backend)?;
            if referenced.iter().any(|referenced| referenced == table) {
                return Err(Error::Invalid(format!(
                    "cannot drop {table} while {related} references it"
                )));
            }
        }
        self.connection
            .execute_batch(&format!("DROP TABLE {}", identifier(table)?))
            .map_err(backend)
    }

    fn create_table(&mut self, table: &Table) -> Result<()> {
        self.create_keyed_table(table, &PrimaryKey::default())
    }

    fn create_keyed_table(&mut self, table: &Table, primary: &PrimaryKey) -> Result<()> {
        self.create_related_table(table, primary, &[], &[])
    }

    fn create_related_table(
        &mut self,
        table: &Table,
        primary: &PrimaryKey,
        foreign: &[ForeignKey],
        indexes: &[Vec<String>],
    ) -> Result<()> {
        let mut names = HashSet::from([primary.name.clone()]);
        let kind = match primary.kind {
            KeyType::Integer => "INTEGER PRIMARY KEY AUTOINCREMENT",
            KeyType::Uuid | KeyType::Ulid => "TEXT PRIMARY KEY NOT NULL",
        };
        let mut definitions = vec![format!("{} {kind}", identifier(&primary.name)?)];
        for column in &table.columns {
            if !names.insert(column.name.clone()) {
                return Err(Error::Duplicate(column.name.clone()));
            }
            let kind = match column.kind {
                ColumnType::Text => "TEXT",
                ColumnType::Integer => "INTEGER",
                ColumnType::Boolean => "BOOLEAN",
                ColumnType::Json => "JSON",
            };
            definitions.push(format!(
                "{} {kind}{}",
                identifier(&column.name)?,
                if column.nullable { "" } else { " NOT NULL" }
            ));
        }
        for unique in &table.unique {
            if unique.is_empty() || unique.iter().any(|name| !names.contains(name)) {
                return Err(Error::Invalid(
                    "unique index must reference existing columns".into(),
                ));
            }
            let columns = unique
                .iter()
                .map(|name| identifier(name))
                .collect::<Result<Vec<_>>>()?;
            definitions.push(format!("UNIQUE ({})", columns.join(", ")));
        }
        for key in foreign {
            if !names.contains(&key.column) {
                return Err(Error::Invalid(
                    "foreign key references an unknown column".into(),
                ));
            }
            definitions.push(format!(
                "FOREIGN KEY ({}) REFERENCES {} ({}) ON DELETE {}",
                identifier(&key.column)?,
                identifier(&key.table)?,
                identifier(&key.references)?,
                if key.cascade { "CASCADE" } else { "RESTRICT" }
            ));
        }
        let mut sql = format!(
            "CREATE TABLE {} ({})",
            identifier(&table.name)?,
            definitions.join(", ")
        );
        for (index, columns) in indexes.iter().enumerate() {
            if columns.is_empty() || columns.iter().any(|column| !names.contains(column)) {
                return Err(Error::Invalid(
                    "index must reference existing columns".into(),
                ));
            }
            sql.push_str(&format!(
                "; CREATE INDEX {} ON {} ({})",
                identifier(&format!("{}_index_{index}", table.name))?,
                identifier(&table.name)?,
                columns
                    .iter()
                    .map(|column| identifier(column))
                    .collect::<Result<Vec<_>>>()?
                    .join(", ")
            ));
        }
        self.connection.execute_batch(&sql).map_err(backend)
    }

    fn insert(&mut self, table: &str, attributes: &Attributes) -> Result<i64> {
        let fields = self.fields(table)?;
        let primary = fields
            .iter()
            .find(|field| field.primary)
            .ok_or_else(|| Error::Invalid("table has no primary key".into()))?;
        if primary.kind != "INTEGER" || attributes.contains_key(&primary.name) {
            return Err(Error::Invalid(
                "use insert_key for explicit or noninteger primary keys".into(),
            ));
        }
        self.insert_key(table, attributes)?
            .integer()
            .ok_or_else(|| Error::Invalid("expected integer primary key".into()))
    }

    fn insert_key(&mut self, table: &str, attributes: &Attributes) -> Result<Key> {
        let fields = self.fields(table)?;
        let primary = fields
            .iter()
            .find(|field| field.primary)
            .ok_or_else(|| Error::Invalid("table has no primary key".into()))?;
        let explicit = attributes
            .get(&primary.name)
            .map(|value| {
                Key::from_value(value).ok_or_else(|| Error::Invalid("invalid primary key".into()))
            })
            .transpose()?;
        let (columns, values) = self.write_values(table, attributes, true)?;
        let sql = if columns.is_empty() {
            format!("INSERT INTO {} DEFAULT VALUES", identifier(table)?)
        } else {
            format!(
                "INSERT INTO {} ({}) VALUES ({})",
                identifier(table)?,
                columns.join(", "),
                vec!["?"; columns.len()].join(", ")
            )
        };
        self.connection
            .execute(&sql, params_from_iter(values))
            .map_err(backend)?;
        Ok(explicit.unwrap_or(Key::Integer(self.connection.last_insert_rowid())))
    }

    fn find(&self, table: &str, id: i64) -> Result<Option<Attributes>> {
        self.find_key(table, Key::Integer(id))
    }

    fn find_key(&self, table: &str, key: Key) -> Result<Option<Attributes>> {
        let primary = self
            .fields(table)?
            .into_iter()
            .find(|field| field.primary)
            .ok_or_else(|| Error::Invalid("table has no primary key".into()))?;
        self.query(
            table,
            &Query {
                equals: Attributes::from_iter([(primary.name, Value::from(key))]),
                limit: Some(1),
                ..Query::default()
            },
        )
        .map(|mut rows| rows.pop())
    }

    fn query(&self, table: &str, query: &Query) -> Result<Vec<Attributes>> {
        let fields = self.fields(table)?;
        let mut values = Vec::new();
        let mut predicates = Vec::new();
        for (key, value) in &query.equals {
            values.push(Self::encode(&fields, key, value)?);
            predicates.push(format!("{} IS ?", identifier(key)?));
        }
        if let Some(predicate) = &query.predicate {
            predicates.push(self.predicate(table, table, predicate, &mut values, 0)?);
        }
        let filter = if predicates.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", predicates.join(" AND "))
        };
        let primary = fields
            .iter()
            .find(|field| field.primary)
            .ok_or_else(|| Error::Invalid("table has no primary key".into()))?;
        let sql = format!(
            "SELECT * FROM {}{filter} ORDER BY {} ASC LIMIT ? OFFSET ?",
            identifier(table)?,
            identifier(&primary.name)?
        );
        values.push(SqlValue::Integer(query.limit.map(i64::from).unwrap_or(-1)));
        values.push(SqlValue::Integer(i64::from(query.offset)));
        let mut statement = self.connection.prepare(&sql).map_err(backend)?;
        let mut rows = statement.query(params_from_iter(values)).map_err(backend)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(backend)? {
            let mut attributes = Attributes::new();
            for (index, field) in fields.iter().enumerate() {
                let sql_value: SqlValue = row.get(index).map_err(backend)?;
                let value = match (field.kind.as_str(), sql_value) {
                    (_, SqlValue::Null) => Value::Null,
                    ("BOOLEAN", SqlValue::Integer(value)) => Value::Bool(value != 0),
                    ("JSON", SqlValue::Text(value)) => serde_json::from_str(&value)?,
                    (_, SqlValue::Integer(value)) => Value::from(value),
                    (_, SqlValue::Text(value)) => Value::String(value),
                    _ => {
                        return Err(Error::Invalid(format!(
                            "unsupported stored type for {}",
                            field.name
                        )));
                    }
                };
                attributes.insert(field.name.clone(), value);
            }
            result.push(attributes);
        }
        Ok(result)
    }

    fn update(&mut self, table: &str, id: i64, attributes: &Attributes) -> Result<()> {
        self.update_key(table, Key::Integer(id), attributes)
    }

    fn update_key(&mut self, table: &str, key: Key, attributes: &Attributes) -> Result<()> {
        let primary = self
            .fields(table)?
            .into_iter()
            .find(|field| field.primary)
            .ok_or_else(|| Error::Invalid("table has no primary key".into()))?;
        let (columns, mut values) = self.write_values(table, attributes, false)?;
        if columns.is_empty() {
            return self
                .find_key(table, key)?
                .map(|_| ())
                .ok_or_else(|| Error::NotFound(format!("{table}:{key}")));
        }
        let assignments = columns
            .iter()
            .map(|column| format!("{column} = ?"))
            .collect::<Vec<_>>()
            .join(", ");
        values.push(Self::encode(
            &self.fields(table)?,
            &primary.name,
            &key.into(),
        )?);
        let changed = self
            .connection
            .execute(
                &format!(
                    "UPDATE {} SET {assignments} WHERE {} = ?",
                    identifier(table)?,
                    identifier(&primary.name)?
                ),
                params_from_iter(values),
            )
            .map_err(backend)?;
        if changed == 0 {
            return Err(Error::NotFound(format!("{table}:{key}")));
        }
        Ok(())
    }

    fn delete(&mut self, table: &str, id: i64) -> Result<()> {
        self.delete_key(table, Key::Integer(id))
    }

    fn delete_key(&mut self, table: &str, key: Key) -> Result<()> {
        let fields = self.fields(table)?;
        let primary = fields
            .iter()
            .find(|field| field.primary)
            .ok_or_else(|| Error::Invalid("table has no primary key".into()))?;
        let changed = self
            .connection
            .execute(
                &format!(
                    "DELETE FROM {} WHERE {} = ?",
                    identifier(table)?,
                    identifier(&primary.name)?
                ),
                [Self::encode(&fields, &primary.name, &key.into())?],
            )
            .map_err(backend)?;
        if changed == 0 {
            return Err(Error::NotFound(format!("{table}:{key}")));
        }
        Ok(())
    }

    fn transaction(&mut self, work: &mut dyn FnMut(&mut dyn Database) -> Result<()>) -> Result<()> {
        self.atomic(&mut |database| work(database))
    }

    fn migrate(&mut self, migrations: &[&dyn Migration]) -> Result<()> {
        let mut names = HashSet::new();
        for migration in migrations {
            if migration.name().is_empty() || !names.insert(migration.name()) {
                return Err(Error::Invalid(
                    "migration names must be nonempty and unique".into(),
                ));
            }
        }
        for migration in migrations {
            self.atomic(&mut |database| {
                let applied: bool = database
                    .connection
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM _standin_migrations WHERE name = ?)",
                        [migration.name()],
                        |row| row.get(0),
                    )
                    .map_err(backend)?;
                if !applied {
                    migration.up(database)?;
                    database
                        .connection
                        .execute(
                            "INSERT INTO _standin_migrations (name) VALUES (?)",
                            params![migration.name()],
                        )
                        .map_err(backend)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}
