use crate::{ModelOptions, PermissionConfig};
use spatie_laravel_contracts::{
    Result,
    database::{
        Attributes, Database, ForeignKey, Key, Migration, Predicate, PrimaryKey, Query, Table,
    },
};

pub(crate) struct PermissionDatabase<D> {
    pub inner: D,
    pub config: PermissionConfig,
}

impl PermissionConfig {
    pub(crate) fn validate_columns(&self) -> crate::Result<()> {
        for (table, columns) in [
            (
                &self.table_names.roles,
                vec!["id", "name", "guard_name", "team_id"],
            ),
            (
                &self.table_names.permissions,
                vec!["id", "name", "guard_name"],
            ),
            (
                &self.table_names.model_has_roles,
                vec!["id", "role_id", "model_type", "model_id", "team_id"],
            ),
            (
                &self.table_names.model_has_permissions,
                vec!["id", "permission_id", "model_type", "model_id", "team_id"],
            ),
            (
                &self.table_names.role_has_permissions,
                vec!["id", "role_id", "permission_id"],
            ),
        ] {
            let mut columns: Vec<String> = columns.into_iter().map(str::to_owned).collect();
            if let Some(model) = self.model_options(table) {
                columns.extend(model.columns.iter().map(|column| column.name.clone()));
                if model.soft_deletes {
                    columns.push("deleted_at".into());
                }
            }
            if self
                .model_options(table)
                .map(|model| model.timestamps)
                .unwrap_or(self.pivot_timestamps)
            {
                columns.extend(["created_at".into(), "updated_at".into()]);
            }
            let mut unique = std::collections::HashSet::new();
            for column in columns {
                let name = self.column(table, &column);
                if !unique.insert(name.to_ascii_lowercase())
                    || name.is_empty()
                    || name.starts_with(|character: char| character.is_ascii_digit())
                    || !name
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                {
                    return Err(crate::Error::Invalid(format!(
                        "columns in {table} must be distinct SQL identifiers"
                    )));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn model_options(&self, table: &str) -> Option<&ModelOptions> {
        if table == self.table_names.roles {
            Some(&self.role_model)
        } else if table == self.table_names.permissions {
            Some(&self.permission_model)
        } else {
            None
        }
    }

    fn columns(&self, table: &str) -> Vec<(&str, &str)> {
        let names = &self.table_names;
        let columns = &self.column_names;
        if table == names.roles || table == names.permissions {
            let mut mappings = vec![
                (
                    "id",
                    if table == names.roles {
                        columns.role_primary_key.as_str()
                    } else {
                        columns.permission_primary_key.as_str()
                    },
                ),
                ("name", columns.name.as_str()),
                ("guard_name", columns.guard_name.as_str()),
            ];
            if table == names.roles {
                mappings.push(("team_id", columns.team_foreign_key.as_str()));
            }
            return mappings;
        }
        if table == names.model_has_roles
            || table == names.model_has_permissions
            || table == names.role_has_permissions
        {
            let mut mappings = Vec::new();
            if table != names.model_has_permissions {
                mappings.push(("role_id", columns.role_pivot_key.as_str()));
            }
            if table != names.model_has_roles {
                mappings.push(("permission_id", columns.permission_pivot_key.as_str()));
            }
            if table != names.role_has_permissions {
                mappings.extend([
                    ("model_id", columns.model_morph_key.as_str()),
                    ("model_type", columns.model_type.as_str()),
                    ("team_id", columns.team_foreign_key.as_str()),
                ]);
            }
            return mappings;
        }
        vec![]
    }

    fn predicate(&self, table: &str, predicate: &Predicate) -> Predicate {
        match predicate {
            Predicate::Equal(column, value) => {
                Predicate::Equal(self.column(table, column), value.clone())
            }
            Predicate::All(children) => Predicate::All(
                children
                    .iter()
                    .map(|child| self.predicate(table, child))
                    .collect(),
            ),
            Predicate::Any(children) => Predicate::Any(
                children
                    .iter()
                    .map(|child| self.predicate(table, child))
                    .collect(),
            ),
            Predicate::Not(child) => Predicate::Not(Box::new(self.predicate(table, child))),
            Predicate::Exists {
                table: related,
                local,
                foreign,
                predicate,
            } => {
                let mut predicates = vec![*predicate.clone()];
                if let Some(model) = self.model_options(related) {
                    predicates.extend(
                        model
                            .scope
                            .iter()
                            .map(|(column, value)| Predicate::Equal(column.clone(), value.clone())),
                    );
                    if model.soft_deletes {
                        predicates.push(Predicate::Equal(
                            "deleted_at".into(),
                            serde_json::Value::Null,
                        ));
                    }
                }
                Predicate::Exists {
                    table: related.clone(),
                    local: self.column(table, local),
                    foreign: self.column(related, foreign),
                    predicate: Box::new(self.predicate(related, &Predicate::All(predicates))),
                }
            }
        }
    }

    pub(crate) fn column(&self, table: &str, name: &str) -> String {
        self.columns(table)
            .into_iter()
            .find_map(|(canonical, stored)| (canonical == name).then_some(stored))
            .unwrap_or(name)
            .into()
    }

    pub(crate) fn attributes(
        &self,
        table: &str,
        attributes: &Attributes,
        stored: bool,
    ) -> Attributes {
        let mappings = self.columns(table);
        attributes
            .iter()
            .map(|(name, value)| {
                let name = mappings
                    .iter()
                    .find_map(|(canonical, physical)| {
                        if stored {
                            (*canonical == name).then_some(*physical)
                        } else {
                            (*physical == name).then_some(*canonical)
                        }
                    })
                    .unwrap_or(name);
                (name.into(), value.clone())
            })
            .collect()
    }
}

impl<D: Database> Database for PermissionDatabase<D> {
    fn has_column(&self, table: &str, column: &str) -> Result<bool> {
        self.inner
            .has_column(table, &self.config.column(table, column))
    }
    fn add_column(
        &mut self,
        table: &str,
        column: &spatie_laravel_contracts::database::Column,
    ) -> Result<()> {
        let mut column = column.clone();
        column.name = self.config.column(table, &column.name);
        self.inner.add_column(table, &column)
    }
    fn drop_table(&mut self, table: &str) -> Result<()> {
        self.inner.drop_table(table)
    }
    fn query_unscoped(&self, table: &str, query: &Query) -> Result<Vec<Attributes>> {
        let mut query = query.clone();
        query.equals = self.config.attributes(table, &query.equals, true);
        query.predicate = query
            .predicate
            .as_ref()
            .map(|predicate| self.config.predicate(table, predicate));
        self.inner
            .query_unscoped(table, &query)?
            .into_iter()
            .map(|row| Ok(self.config.attributes(table, &row, false)))
            .collect()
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
        let mut table = table.clone();
        for column in &mut table.columns {
            column.name = self.config.column(&table.name, &column.name);
        }
        for index in &mut table.unique {
            for column in index {
                *column = self.config.column(&table.name, column);
            }
        }
        let primary = PrimaryKey {
            name: self.config.column(&table.name, &primary.name),
            kind: primary.kind,
        };
        let foreign = foreign
            .iter()
            .map(|key| ForeignKey {
                column: self.config.column(&table.name, &key.column),
                table: key.table.clone(),
                references: self.config.column(&key.table, &key.references),
                cascade: key.cascade,
            })
            .collect::<Vec<_>>();
        let indexes = indexes
            .iter()
            .map(|columns| {
                columns
                    .iter()
                    .map(|column| self.config.column(&table.name, column))
                    .collect()
            })
            .collect::<Vec<_>>();
        self.inner
            .create_related_table(&table, &primary, &foreign, &indexes)
    }

    fn insert(&mut self, table: &str, attributes: &Attributes) -> Result<i64> {
        let attributes = self.insert_attributes(table, attributes);
        self.inner.insert(table, &attributes)
    }
    fn insert_key(&mut self, table: &str, attributes: &Attributes) -> Result<Key> {
        let attributes = self.insert_attributes(table, attributes);
        self.inner.insert_key(table, &attributes)
    }
    fn find(&self, table: &str, id: i64) -> Result<Option<Attributes>> {
        self.find_key(table, id.into())
    }
    fn find_key(&self, table: &str, key: Key) -> Result<Option<Attributes>> {
        self.inner
            .find_key(table, key)
            .map(|row| row.map(|row| self.config.attributes(table, &row, false)))
    }
    fn query(&self, table: &str, query: &Query) -> Result<Vec<Attributes>> {
        let mut query = query.clone();
        if let Some(model) = self.config.model_options(table) {
            for (column, value) in &model.scope {
                if query.equals.get(column).is_some_and(|query| query != value) {
                    return Ok(Vec::new());
                }
                query.equals.insert(column.clone(), value.clone());
            }
            if model.soft_deletes {
                query
                    .equals
                    .insert("deleted_at".into(), serde_json::Value::Null);
            }
        }
        query.equals = self.config.attributes(table, &query.equals, true);
        query.predicate = query
            .predicate
            .as_ref()
            .map(|predicate| self.config.predicate(table, predicate));
        self.inner.query(table, &query).map(|rows| {
            rows.iter()
                .map(|row| self.config.attributes(table, row, false))
                .collect()
        })
    }
    fn update(&mut self, table: &str, id: i64, attributes: &Attributes) -> Result<()> {
        self.update_key(table, id.into(), attributes)
    }
    fn update_key(&mut self, table: &str, key: Key, attributes: &Attributes) -> Result<()> {
        let mut attributes = attributes.clone();
        if self
            .config
            .model_options(table)
            .is_some_and(|model| model.timestamps)
        {
            attributes.insert("updated_at".into(), timestamp().into());
        }
        self.inner.update_key(
            table,
            key,
            &self.config.attributes(table, &attributes, true),
        )
    }
    fn delete(&mut self, table: &str, id: i64) -> Result<()> {
        self.delete_key(table, id.into())
    }
    fn delete_key(&mut self, table: &str, key: Key) -> Result<()> {
        if self
            .config
            .model_options(table)
            .is_some_and(|model| model.soft_deletes)
        {
            return self.update_key(
                table,
                key,
                &Attributes::from_iter([("deleted_at".into(), timestamp().into())]),
            );
        }
        self.inner.delete_key(table, key)
    }
    fn force_delete_key(&mut self, table: &str, key: Key) -> Result<()> {
        self.inner.force_delete_key(table, key)
    }
    fn transaction(&mut self, work: &mut dyn FnMut(&mut dyn Database) -> Result<()>) -> Result<()> {
        let config = self.config.clone();
        self.inner.transaction(&mut |database| {
            work(&mut PermissionDatabase {
                inner: database,
                config: config.clone(),
            })
        })
    }
    fn migrate(&mut self, migrations: &[&dyn Migration]) -> Result<()> {
        struct MappedMigration<'a> {
            migration: &'a dyn Migration,
            config: PermissionConfig,
        }
        impl Migration for MappedMigration<'_> {
            fn name(&self) -> &'static str {
                self.migration.name()
            }
            fn up(&self, database: &mut dyn Database) -> Result<()> {
                self.migration.up(&mut PermissionDatabase {
                    inner: database,
                    config: self.config.clone(),
                })
            }
        }
        let mapped: Vec<_> = migrations
            .iter()
            .map(|migration| MappedMigration {
                migration: *migration,
                config: self.config.clone(),
            })
            .collect();
        self.inner.migrate(
            &mapped
                .iter()
                .map(|migration| migration as &dyn Migration)
                .collect::<Vec<_>>(),
        )
    }
}

impl<D> PermissionDatabase<D> {
    fn insert_attributes(&self, table: &str, attributes: &Attributes) -> Attributes {
        let mut values = self
            .config
            .model_options(table)
            .map(|model| model.defaults.clone())
            .unwrap_or_default();
        values.extend(attributes.clone());
        let timestamps = self
            .config
            .model_options(table)
            .map(|model| model.timestamps)
            .unwrap_or(
                self.config.pivot_timestamps
                    && [
                        self.config.table_names.model_has_roles.as_str(),
                        self.config.table_names.model_has_permissions.as_str(),
                        self.config.table_names.role_has_permissions.as_str(),
                    ]
                    .contains(&table),
            );
        if timestamps {
            let now = serde_json::Value::String(timestamp());
            values.entry("created_at").or_insert_with(|| now.clone());
            values.entry("updated_at").or_insert(now);
        }
        if let Some(model) = self.config.model_options(table) {
            if let Some(key) = model.key_type.generate() {
                values.entry("id").or_insert_with(|| key.into());
            }
            if model.soft_deletes {
                values
                    .entry("deleted_at")
                    .or_insert(serde_json::Value::Null);
            }
        }
        self.config.attributes(table, &values, true)
    }
}

pub(crate) fn timestamp() -> String {
    jiff::Timestamp::now().to_string()
}
