use crate::registrar::{persisted, resolve_permission, resolve_role};
use crate::{Identifier, Permission, Registrar, Result, Role};
use spatie_laravel_contracts::database::{Model, Predicate, Query};

pub struct Scope<'a> {
    pub model_type: &'a str,
    pub guard: &'a str,
    pub team: Option<&'a str>,
}

pub struct ModelRelations<M> {
    pub model: M,
    pub roles: Vec<Role>,
    pub permissions: Vec<Permission>,
}

impl Registrar<'_> {
    pub fn query_without_roles<M: Model>(
        &self,
        scope: &Scope<'_>,
        query: &Query,
    ) -> Result<Vec<M>> {
        let team = self.team(scope.team)?;
        let roles = self.read(|_, snapshot| {
            Ok(snapshot
                .roles
                .iter()
                .filter(|role| {
                    role.guard_name == scope.guard
                        && (role.team_id.is_empty() || role.team_id == team)
                })
                .map(Identifier::from)
                .collect::<Vec<_>>())
        })?;
        self.query_role(scope, &roles, true, query)
    }

    pub fn models_with_relations<M: Model>(
        &self,
        scope: &Scope<'_>,
        query: &Query,
    ) -> Result<Vec<ModelRelations<M>>> {
        let team = self.team(scope.team)?;
        self.read(|database, snapshot| {
            let models = database
                .query(M::TABLE, query)?
                .into_iter()
                .map(|row| {
                    serde_json::from_value(serde_json::Value::Object(self.config.attributes(
                        M::TABLE,
                        &row,
                        true,
                    )))
                })
                .collect::<std::result::Result<Vec<M>, _>>()?;
            let equals = crate::registrar::attrs(
                serde_json::json!({"model_type":scope.model_type,"team_id":team}),
            );
            let roles = crate::registrar::rows(
                database,
                &self.config.table_names.model_has_roles,
                equals.clone(),
            )?;
            let permissions = crate::registrar::rows(
                database,
                &self.config.table_names.model_has_permissions,
                equals,
            )?;
            models
                .into_iter()
                .map(|model| {
                    let key = persisted(model.key())?.to_string();
                    let assigned = |rows: &Vec<spatie_laravel_contracts::database::Attributes>,
                                    column: &str,
                                    id: Option<crate::Key>| {
                        rows.iter().any(|row| {
                            row.get("model_id").and_then(serde_json::Value::as_str) == Some(&key)
                                && row.get(column).and_then(crate::Key::from_value) == id
                        })
                    };
                    let roles = snapshot
                        .roles
                        .iter()
                        .filter(|role| {
                            role.guard_name == scope.guard
                                && (role.team_id.is_empty() || role.team_id == team)
                                && assigned(&roles, "role_id", role.id)
                        })
                        .cloned()
                        .collect();
                    let permissions = snapshot
                        .permissions
                        .iter()
                        .filter(|permission| {
                            permission.guard_name == scope.guard
                                && assigned(&permissions, "permission_id", permission.id)
                        })
                        .cloned()
                        .collect();
                    Ok(ModelRelations {
                        model,
                        roles,
                        permissions,
                    })
                })
                .collect()
        })
    }

    pub fn query_role<M: Model>(
        &self,
        scope: &Scope<'_>,
        roles: &[Identifier],
        without: bool,
        query: &Query,
    ) -> Result<Vec<M>> {
        let Scope {
            model_type,
            guard,
            team,
        } = *scope;
        let team = self.team(team)?;
        let keys = self.read(|_, snapshot| {
            roles
                .iter()
                .map(|role| persisted(resolve_role(snapshot, role, guard, team)?.id))
                .collect::<Result<Vec<_>>>()
        })?;
        let predicate = Predicate::Exists {
            table: self.config.table_names.model_has_roles.clone(),
            local: M::PRIMARY_KEY.into(),
            foreign: "model_id".into(),
            predicate: Box::new(Predicate::All(vec![
                Predicate::Equal("model_type".into(), model_type.into()),
                Predicate::Equal("team_id".into(), team.into()),
                Predicate::Any(
                    keys.into_iter()
                        .map(|key| Predicate::Equal("role_id".into(), key.into()))
                        .collect(),
                ),
            ])),
        };
        self.scoped_query::<M>(predicate, without, query)
    }

    pub fn query_permission<M: Model>(
        &self,
        scope: &Scope<'_>,
        permissions: &[Identifier],
        without: bool,
        query: &Query,
    ) -> Result<Vec<M>> {
        let Scope {
            model_type,
            guard,
            team,
        } = *scope;
        let team = self.team(team)?;
        let (permissions, roles) = self.read(|_, snapshot| {
            let permissions = permissions
                .iter()
                .map(|permission| persisted(resolve_permission(snapshot, permission, guard)?.id))
                .collect::<Result<Vec<_>>>()?;
            let roles = snapshot
                .roles
                .iter()
                .filter(|role| {
                    role.guard_name == guard && (role.team_id.is_empty() || role.team_id == team)
                })
                .map(|role| persisted(role.id))
                .collect::<Result<Vec<_>>>()?;
            Ok((permissions, roles))
        })?;
        let permission_ids = || {
            Predicate::Any(
                permissions
                    .iter()
                    .map(|key| Predicate::Equal("permission_id".into(), (*key).into()))
                    .collect(),
            )
        };
        let direct = Predicate::Exists {
            table: self.config.table_names.model_has_permissions.clone(),
            local: M::PRIMARY_KEY.into(),
            foreign: "model_id".into(),
            predicate: Box::new(Predicate::All(vec![
                Predicate::Equal("model_type".into(), model_type.into()),
                Predicate::Equal("team_id".into(), team.into()),
                permission_ids(),
            ])),
        };
        let inherited = Predicate::Exists {
            table: self.config.table_names.model_has_roles.clone(),
            local: M::PRIMARY_KEY.into(),
            foreign: "model_id".into(),
            predicate: Box::new(Predicate::All(vec![
                Predicate::Equal("model_type".into(), model_type.into()),
                Predicate::Equal("team_id".into(), team.into()),
                Predicate::Any(
                    roles
                        .into_iter()
                        .map(|key| Predicate::Equal("role_id".into(), key.into()))
                        .collect(),
                ),
                Predicate::Exists {
                    table: self.config.table_names.role_has_permissions.clone(),
                    local: "role_id".into(),
                    foreign: "role_id".into(),
                    predicate: Box::new(permission_ids()),
                },
            ])),
        };
        self.scoped_query::<M>(Predicate::Any(vec![direct, inherited]), without, query)
    }

    fn scoped_query<M: Model>(
        &self,
        predicate: Predicate,
        without: bool,
        query: &Query,
    ) -> Result<Vec<M>> {
        let predicate = if without {
            Predicate::Not(Box::new(predicate))
        } else {
            predicate
        };
        let mut query = query.clone();
        query.predicate = Some(match query.predicate {
            Some(previous) => Predicate::All(vec![previous, predicate]),
            None => predicate,
        });
        self.query_models(&query)
    }
}
