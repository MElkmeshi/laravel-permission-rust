use crate::{Error, ModelOptions, Permission, PermissionConfig, Registrar, Result, Role};
use serde_json::Value;
use spatie_laravel_contracts::{
    Event,
    database::{Attributes, Model, Query},
};

pub trait RoleModel: Model {
    fn options() -> ModelOptions {
        ModelOptions {
            key_type: Self::KEY_TYPE,
            ..ModelOptions::default()
        }
    }
}

pub trait PermissionModel: Model {
    fn options() -> ModelOptions {
        ModelOptions {
            key_type: Self::KEY_TYPE,
            ..ModelOptions::default()
        }
    }
}

impl RoleModel for Role {}
impl PermissionModel for Permission {}

impl PermissionConfig {
    pub fn with_role_model<M: RoleModel>(mut self) -> Self {
        self.table_names.roles = M::TABLE.into();
        self.column_names.role_primary_key = M::PRIMARY_KEY.into();
        self.role_model = M::options();
        self
    }

    pub fn with_permission_model<M: PermissionModel>(mut self) -> Self {
        self.table_names.permissions = M::TABLE.into();
        self.column_names.permission_primary_key = M::PRIMARY_KEY.into();
        self.permission_model = M::options();
        self
    }
}

impl Registrar<'_> {
    /// Persist an application or replacement permission model on this connection.
    /// Model events are delivered only after the enclosing transaction commits.
    pub fn save_model<M: Model>(&self, model: &mut M) -> Result<()> {
        let Value::Object(mut attributes) = serde_json::to_value(&*model)? else {
            return Err(Error::Invalid("models must serialize as objects".into()));
        };
        attributes.remove(M::PRIMARY_KEY);
        let mut attributes = self.config.attributes(M::TABLE, &attributes, false);
        if self.config.model_options(M::TABLE).is_some() {
            let name = attributes.get("name").and_then(Value::as_str).unwrap_or("");
            let guard = attributes
                .get("guard_name")
                .and_then(Value::as_str)
                .unwrap_or("");
            if name.trim().is_empty() || guard.trim().is_empty() {
                return Err(Error::Invalid("name and guard must not be empty".into()));
            }
            if M::TABLE == self.config.table_names.permissions
                && self.config.enable_wildcard_permission
            {
                self.wildcard.validate(name)?;
            }
            if M::TABLE == self.config.table_names.roles {
                let team = attributes.entry("team_id").or_insert_with(|| "".into());
                if !team.is_string() || (!self.config.teams && team.as_str() != Some("")) {
                    return Err(Error::Invalid("role has an invalid team".into()));
                }
            }
        }
        for column in ["created_at", "updated_at"] {
            if attributes.get(column).is_some_and(Value::is_null) {
                attributes.remove(column);
            }
        }
        let original = model.key();
        let (key, saved) = self.write(|database| {
            let key = if let Some(key) = original {
                database.update_key(M::TABLE, key, &attributes)?;
                key
            } else {
                let mut attributes = attributes.clone();
                if let Some(key) = M::KEY_TYPE.generate() {
                    let column = if self.config.model_options(M::TABLE).is_some() {
                        "id"
                    } else {
                        M::PRIMARY_KEY
                    };
                    attributes.insert(column.into(), key.into());
                }
                database.insert_key(M::TABLE, &attributes)?
            };
            let row = database
                .find_key(M::TABLE, key)?
                .ok_or_else(|| Error::Invalid("saved model is missing".into()))?;
            let saved = serde_json::from_value(Value::Object(self.config.attributes(
                M::TABLE,
                &row,
                true,
            )))?;
            Ok((key, saved))
        })?;
        *model = saved;
        let mut payload = serde_json::to_value(&*model)?;
        payload["id"] = key.into();
        self.dispatch(Event {
            name: format!(
                "model.{}.{}",
                M::TABLE,
                if original.is_none() {
                    "created"
                } else {
                    "updated"
                }
            ),
            payload,
        })
    }

    pub fn save_role<M: RoleModel>(&self, model: &mut M) -> Result<()> {
        self.validate_model::<M>(&self.config.table_names.roles)?;
        self.save_model(model)
    }

    pub fn save_permission<M: PermissionModel>(&self, model: &mut M) -> Result<()> {
        self.validate_model::<M>(&self.config.table_names.permissions)?;
        self.save_model(model)
    }

    fn validate_model<M: Model>(&self, table: &str) -> Result<()> {
        if M::TABLE != table
            || self
                .config
                .model_options(table)
                .is_some_and(|options| options.key_type != M::KEY_TYPE)
        {
            return Err(Error::Invalid(
                "model does not match the configured table and key type".into(),
            ));
        }
        Ok(())
    }

    /// Predicates, global scopes, soft-delete filtering and pagination execute in SQL.
    pub fn query_models<M: Model>(&self, query: &Query) -> Result<Vec<M>> {
        self.read(|database, _| {
            database
                .query(M::TABLE, query)?
                .into_iter()
                .map(|attributes| {
                    Ok(serde_json::from_value(Value::Object(
                        self.config.attributes(M::TABLE, &attributes, true),
                    ))?)
                })
                .collect()
        })
    }

    pub fn restore_model<M: Model>(&self, model: &M) -> Result<()> {
        if !self
            .config
            .model_options(M::TABLE)
            .is_some_and(|options| options.soft_deletes)
        {
            return Err(Error::Invalid("model does not use soft deletes".into()));
        }
        let key = crate::registrar::persisted(model.key())?;
        self.write(|database| {
            database.update_key(
                M::TABLE,
                key,
                &Attributes::from_iter([("deleted_at".into(), Value::Null)]),
            )?;
            Ok(())
        })?;
        self.dispatch(Event {
            name: format!("model.{}.restored", M::TABLE),
            payload: serde_json::to_value(model)?,
        })
    }

    pub fn delete_model<M: Model>(&self, model: &M) -> Result<()> {
        let key = crate::registrar::persisted(model.key())?;
        let Value::Object(attributes) = serde_json::to_value(model)? else {
            return Err(Error::Invalid("models must serialize as objects".into()));
        };
        let mut payload = Value::Object(self.config.attributes(M::TABLE, &attributes, false));
        payload["id"] = key.into();
        if M::TABLE == self.config.table_names.roles {
            self.delete_role(&serde_json::from_value(payload.clone())?)?;
        } else if M::TABLE == self.config.table_names.permissions {
            self.delete_permission(&serde_json::from_value(payload.clone())?)?;
        } else {
            self.write(|database| {
                database.delete_key(M::TABLE, key)?;
                Ok(())
            })?;
        }
        let soft = self
            .config
            .model_options(M::TABLE)
            .is_some_and(|model| model.soft_deletes);
        if soft {
            payload["deleted_at"] = crate::storage::timestamp().into();
            self.dispatch(Event {
                name: format!("model.{}.trashed", M::TABLE),
                payload: payload.clone(),
            })?;
        }
        self.dispatch(Event {
            name: format!("model.{}.deleted", M::TABLE),
            payload,
        })
    }

    pub fn force_delete_model<M: Model>(&self, model: &M) -> Result<()> {
        let key = crate::registrar::persisted(model.key())?;
        self.write(|database| {
            for (table, column) in if M::TABLE == self.config.table_names.roles {
                vec![
                    (&self.config.table_names.model_has_roles, "role_id"),
                    (&self.config.table_names.role_has_permissions, "role_id"),
                ]
            } else if M::TABLE == self.config.table_names.permissions {
                vec![
                    (
                        &self.config.table_names.model_has_permissions,
                        "permission_id",
                    ),
                    (
                        &self.config.table_names.role_has_permissions,
                        "permission_id",
                    ),
                ]
            } else {
                vec![]
            } {
                crate::registrar::delete_matching(
                    database,
                    table,
                    Attributes::from_iter([(column.into(), key.into())]),
                )?;
            }
            database.force_delete_key(M::TABLE, key)?;
            Ok(())
        })?;
        let mut payload = serde_json::to_value(model)?;
        payload["id"] = key.into();
        payload["deleted_at"] = Value::Null;
        self.dispatch(Event {
            name: format!("model.{}.deleted", M::TABLE),
            payload,
        })
    }
}
