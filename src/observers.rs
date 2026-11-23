use crate::{
    Error, PermissionRegistrar,
    registrar::{attrs, delete_matching},
};
use serde_json::{Value, json};
use spatie_laravel_contracts::Events;
use spatie_laravel_contracts::database::Key;
use std::sync::Arc;

impl PermissionRegistrar {
    /// Register once on the event dispatcher passed to the framework's `Models`.
    pub fn observe_permission_models(self: &Arc<Self>, events: &mut dyn Events) {
        for (table, column, pivots) in [
            (
                &self.config.table_names.roles,
                "role_id",
                [
                    &self.config.table_names.model_has_roles,
                    &self.config.table_names.role_has_permissions,
                ],
            ),
            (
                &self.config.table_names.permissions,
                "permission_id",
                [
                    &self.config.table_names.model_has_permissions,
                    &self.config.table_names.role_has_permissions,
                ],
            ),
        ] {
            for action in ["created", "updated", "deleted"] {
                let registrar = self.clone();
                let pivots = pivots.map(Clone::clone);
                events.listen(
                    &format!("model.{table}.{action}"),
                    Arc::new(move |event| {
                        if action == "deleted"
                            && event.payload.get("deleted_at").is_none_or(Value::is_null)
                        {
                            let id = event
                                .payload
                                .get("id")
                                .and_then(Key::from_value)
                                .ok_or_else(|| {
                                    spatie_laravel_contracts::Error::Invalid(
                                        "deleted permission model needs a persisted key".into(),
                                    )
                                })?;
                            registrar
                                .write(|database| {
                                    for table in &pivots {
                                        delete_matching(
                                            database,
                                            table,
                                            attrs(json!({column:id})),
                                        )?;
                                    }
                                    Ok(())
                                })
                                .map_err(as_framework)?;
                            return Ok(());
                        }
                        // Advance the shared revision, including updates made through Models.
                        registrar.write(|_| Ok(())).map_err(as_framework)
                    }),
                );
            }
        }
    }

    pub fn observe_user_model(
        self: &Arc<Self>,
        events: &mut dyn Events,
        model_type: &str,
        table: &str,
    ) {
        let registrar = self.clone();
        let model_type = model_type.to_owned();
        events.listen(
            &format!("model.{table}.deleted"),
            Arc::new(move |event| {
                if event
                    .payload
                    .get("deleted_at")
                    .is_some_and(|value| !value.is_null())
                {
                    return Ok(());
                }
                let id = match event.payload.get("id") {
                    Some(Value::String(id)) => id.clone(),
                    Some(Value::Number(id)) => id.to_string(),
                    _ => {
                        return Err(spatie_laravel_contracts::Error::Invalid(
                            "deleted user needs a string or integer id".into(),
                        ));
                    }
                };
                registrar
                    .delete_model_assignments(&model_type, &id)
                    .map_err(as_framework)
            }),
        );
    }
}

fn as_framework(error: Error) -> spatie_laravel_contracts::Error {
    spatie_laravel_contracts::Error::Backend(error.to_string())
}
