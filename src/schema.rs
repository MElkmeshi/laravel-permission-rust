use crate::PermissionConfig;
use spatie_laravel_contracts::{
    Result,
    database::{Column, ColumnType, Database, ForeignKey, KeyType, Migration, PrimaryKey, Table},
};

pub struct CreatePermissionTables(pub PermissionConfig);

pub(crate) struct AddCacheNamespace<'a>(pub &'a str);

impl Migration for AddCacheNamespace<'_> {
    fn name(&self) -> &'static str {
        "add_permission_cache_namespace_v1"
    }

    fn up(&self, database: &mut dyn Database) -> Result<()> {
        if database.has_column(self.0, "namespace")? {
            return Ok(());
        }
        database.add_column(
            self.0,
            &Column {
                name: "namespace".into(),
                kind: ColumnType::Text,
                nullable: true,
            },
        )?;
        database.update(
            self.0,
            1,
            &serde_json::from_value(serde_json::json!({
                "namespace": spatie_laravel_contracts::database::Uuid::new_v4().to_string()
            }))?,
        )
    }
}

impl Migration for CreatePermissionTables {
    fn name(&self) -> &'static str {
        "create_permission_tables_v1"
    }

    fn up(&self, database: &mut dyn Database) -> Result<()> {
        self.create_tables(database)?;
        let names = &self.0.table_names;
        database.create_table(&Table {
            name: names.cache_versions.clone(),
            columns: vec![Column {
                name: "revision".into(),
                kind: ColumnType::Integer,
                nullable: false,
            }],
            unique: vec![],
        })?;
        database.insert(
            &names.cache_versions,
            &serde_json::from_value(serde_json::json!({"revision": 0}))?,
        )?;
        AddCacheNamespace(&names.cache_versions).up(database)
    }
}

impl CreatePermissionTables {
    fn create_tables(&self, database: &mut dyn Database) -> Result<()> {
        let names = &self.0.table_names;
        for (name, fields, unique) in [
            (
                &names.permissions,
                vec!["name", "guard_name"],
                vec!["name", "guard_name"],
            ),
            (
                &names.roles,
                vec!["name", "guard_name", "team_id"],
                vec!["name", "guard_name", "team_id"],
            ),
            (
                &names.model_has_roles,
                vec!["role_id", "model_type", "model_id", "team_id"],
                vec!["role_id", "model_type", "model_id", "team_id"],
            ),
            (
                &names.model_has_permissions,
                vec!["permission_id", "model_type", "model_id", "team_id"],
                vec!["permission_id", "model_type", "model_id", "team_id"],
            ),
            (
                &names.role_has_permissions,
                vec!["role_id", "permission_id"],
                vec!["role_id", "permission_id"],
            ),
        ] {
            let model = self.0.model_options(name);
            let mut table = Table {
                name: name.clone(),
                columns: fields
                    .into_iter()
                    .map(|field| Column {
                        name: field.into(),
                        kind: match field {
                            "role_id" if self.0.role_model.key_type == KeyType::Integer => {
                                ColumnType::Integer
                            }
                            "permission_id"
                                if self.0.permission_model.key_type == KeyType::Integer =>
                            {
                                ColumnType::Integer
                            }
                            _ => ColumnType::Text,
                        },
                        nullable: false,
                    })
                    .collect(),
                unique: vec![unique.into_iter().map(String::from).collect()],
            };
            if let Some(model) = model {
                table.columns.extend(model.columns.clone());
                if model.soft_deletes {
                    table.columns.push(Column {
                        name: "deleted_at".into(),
                        kind: ColumnType::Text,
                        nullable: true,
                    });
                }
            }
            if model
                .map(|model| model.timestamps)
                .unwrap_or(self.0.pivot_timestamps)
            {
                for column in ["created_at", "updated_at"] {
                    table.columns.push(Column {
                        name: column.into(),
                        kind: ColumnType::Text,
                        nullable: true,
                    });
                }
            }
            let mut foreign = Vec::new();
            if name == &names.model_has_roles || name == &names.role_has_permissions {
                foreign.push(ForeignKey {
                    column: "role_id".into(),
                    table: names.roles.clone(),
                    references: "id".into(),
                    cascade: true,
                });
            }
            if name == &names.model_has_permissions || name == &names.role_has_permissions {
                foreign.push(ForeignKey {
                    column: "permission_id".into(),
                    table: names.permissions.clone(),
                    references: "id".into(),
                    cascade: true,
                });
            }
            let indexes = if name == &names.model_has_roles || name == &names.model_has_permissions
            {
                vec![
                    vec!["model_id".into(), "model_type".into()],
                    vec!["team_id".into()],
                ]
            } else {
                vec![]
            };
            database.create_related_table(
                &table,
                &PrimaryKey {
                    kind: model.map(|model| model.key_type).unwrap_or_default(),
                    ..PrimaryKey::default()
                },
                &foreign,
                &indexes,
            )?;
        }
        Ok(())
    }
}

pub struct AddTeamsFields(pub PermissionConfig);

impl Migration for AddTeamsFields {
    fn name(&self) -> &'static str {
        "add_teams_fields_v1"
    }
    fn up(&self, database: &mut dyn Database) -> Result<()> {
        if !self.0.teams {
            return Err(spatie_laravel_contracts::Error::Invalid(
                "teams must be enabled before applying the upgrade".into(),
            ));
        }
        let names = &self.0.table_names;
        if [
            &names.roles,
            &names.model_has_roles,
            &names.model_has_permissions,
        ]
        .iter()
        .map(|table| database.has_column(table, "team_id"))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .all(|present| present)
        {
            return Ok(());
        }
        let tables = [
            &names.permissions,
            &names.roles,
            &names.model_has_roles,
            &names.model_has_permissions,
            &names.role_has_permissions,
        ];
        let mut records = tables
            .iter()
            .map(|table| {
                database
                    .query_unscoped(table, &spatie_laravel_contracts::database::Query::default())
            })
            .collect::<Result<Vec<_>>>()?;
        for table in tables.iter().rev() {
            database.drop_table(table)?;
        }
        CreatePermissionTables(self.0.clone()).create_tables(database)?;
        for (table, rows) in tables.into_iter().zip(&mut records) {
            for row in rows {
                if (table == &names.roles
                    || table == &names.model_has_roles
                    || table == &names.model_has_permissions)
                    && row.get("team_id").is_none_or(serde_json::Value::is_null)
                {
                    row.insert("team_id".into(), "".into());
                }
                database.insert_key(table, row)?;
            }
        }
        Ok(())
    }
}

impl crate::Registrar<'_> {
    pub fn generate_team_migration(
        &self,
        directory: impl AsRef<std::path::Path>,
    ) -> crate::Result<std::path::PathBuf> {
        use std::io::Write;
        if !self.config.teams {
            return Err(crate::Error::TeamsNotEnabled);
        }
        std::fs::create_dir_all(directory.as_ref())?;
        let timestamp: String = crate::storage::timestamp()
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        let filename = format!("{timestamp}_add_teams_fields.rs");
        let path = directory.as_ref().join(filename);
        let config = serde_json::to_string(&self.config)?;
        let source = format!(
            "pub struct AddTeamsFields;\nimpl spatie_laravel_contracts::database::Migration for AddTeamsFields {{\n    fn name(&self) -> &'static str {{ \"add_teams_fields_v1\" }}\n    fn up(&self, database: &mut dyn spatie_laravel_contracts::database::Database) -> spatie_laravel_contracts::Result<()> {{\n        let config = serde_json::from_str({config:?})?;\n        spatie_permission::AddTeamsFields(config).up(database)\n    }}\n}}\n"
        );
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?
            .write_all(source.as_bytes())?;
        Ok(path)
    }
}
