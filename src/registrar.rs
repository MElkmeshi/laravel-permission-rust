use crate::{
    CreatePermissionTables, Error, Identifier, Permission, PermissionConfig, Result, Role, Subject,
    Wildcard, WildcardPermission,
    user::{RolePermissionsHandle, UserHandle},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use spatie_laravel_contracts::{
    Cache, Event, Events,
    database::{Attributes, Database, Key, Query},
};
use std::sync::{Arc, Mutex, MutexGuard};

pub(crate) struct State<'db> {
    pub database: Box<dyn Database + 'db>,
    dirty: bool,
    pending_events: Option<Vec<Event>>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Snapshot {
    revision: i64,
    #[serde(default)]
    namespace: String,
    context: String,
    pub permissions: Vec<Permission>,
    pub roles: Vec<Role>,
    pub role_permissions: Vec<Attributes>,
}

pub type PermissionRegistrar = Registrar<'static>;

pub struct Registrar<'db> {
    pub(crate) config: PermissionConfig,
    state: Mutex<State<'db>>,
    cache: Arc<dyn Cache>,
    events: Option<Arc<dyn Events + Send + Sync>>,
    pub(crate) user_provider: Option<Arc<dyn spatie_laravel_contracts::http::UserProvider>>,
    pub(crate) wildcard: Arc<dyn Wildcard>,
}

pub(crate) fn rows(
    database: &dyn Database,
    table: &str,
    equals: Attributes,
) -> Result<Vec<Attributes>> {
    Ok(database.query(
        table,
        &Query {
            equals,
            ..Query::default()
        },
    )?)
}

pub(crate) fn attrs(value: Value) -> Attributes {
    value.as_object().expect("object literal").clone()
}

pub(crate) fn id(row: &Attributes) -> Result<i64> {
    row.get("id")
        .and_then(Value::as_i64)
        .ok_or_else(|| Error::Invalid("missing persisted id".into()))
}

pub(crate) fn persisted(id: Option<Key>) -> Result<Key> {
    id.ok_or_else(|| Error::Invalid("model is not persisted".into()))
}

impl<'db> Registrar<'db> {
    pub fn new(
        database: impl Database + 'db,
        cache: Arc<dyn Cache>,
        config: PermissionConfig,
    ) -> Result<Self> {
        if config.default_guard.trim().is_empty() || config.cache_key.trim().is_empty() {
            return Err(Error::Invalid(
                "default guard and cache key must not be empty".into(),
            ));
        }
        let tables = &config.table_names;
        let names = [
            &tables.roles,
            &tables.permissions,
            &tables.model_has_roles,
            &tables.model_has_permissions,
            &tables.role_has_permissions,
            &tables.cache_versions,
        ];
        let mut unique = std::collections::HashSet::new();
        for name in names {
            if !unique.insert(name.to_ascii_lowercase())
                || name.is_empty()
                || name.starts_with(|character: char| character.is_ascii_digit())
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            {
                return Err(Error::Invalid(
                    "table names must be distinct SQL identifiers".into(),
                ));
            }
        }
        config.validate_columns()?;
        let database = crate::storage::PermissionDatabase {
            inner: database,
            config: config.clone(),
        };
        Ok(Self {
            config,
            state: Mutex::new(State {
                database: Box::new(database),
                dirty: false,
                pending_events: None,
            }),
            cache,
            events: None,
            user_provider: None,
            wildcard: Arc::new(WildcardPermission),
        })
    }

    pub fn with_events(mut self, events: Arc<dyn Events + Send + Sync>) -> Self {
        self.events = Some(events);
        self
    }

    pub fn with_user_provider(
        mut self,
        provider: Arc<dyn spatie_laravel_contracts::http::UserProvider>,
    ) -> Self {
        self.user_provider = Some(provider);
        self
    }

    pub fn with_wildcard(mut self, wildcard: Arc<dyn Wildcard>) -> Self {
        self.wildcard = wildcard;
        self
    }

    pub fn config(&self) -> &PermissionConfig {
        &self.config
    }

    /// Use the same connection and transaction for application records and grants.
    /// Authorization handles returned by the callback cannot outlive its transaction.
    pub fn transaction<T>(
        &self,
        work: impl for<'tx> FnOnce(&Registrar<'tx>) -> Result<T>,
    ) -> Result<T> {
        let mut state = self.lock()?;
        state.dirty = true;
        self.cache.forget(&self.config.cache_key)?;
        let mut work = Some(work);
        let mut output = None;
        let mut failure = None;
        let mut pending = Vec::new();
        let transaction = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            state.database.transaction(&mut |database| {
                let scoped = Registrar {
                    config: self.config.clone(),
                    state: Mutex::new(State {
                        database: Box::new(database),
                        dirty: false,
                        pending_events: Some(Vec::new()),
                    }),
                    cache: self.cache.clone(),
                    events: self.events.clone(),
                    user_provider: self.user_provider.clone(),
                    wildcard: self.wildcard.clone(),
                };
                let result = work.take().expect("transaction callback runs once")(&scoped);
                pending = scoped
                    .state
                    .into_inner()
                    .map_err(|_| {
                        spatie_laravel_contracts::Error::Invalid("transaction lock poisoned".into())
                    })?
                    .pending_events
                    .unwrap_or_default();
                match result {
                    Ok(value) => {
                        output = Some(value);
                        Ok(())
                    }
                    Err(error) => {
                        failure = Some(error);
                        Err(spatie_laravel_contracts::Error::Invalid(
                            "permission transaction aborted".into(),
                        ))
                    }
                }
            })
        }));
        let invalidation = self.cache.forget(&self.config.cache_key);
        state.dirty = invalidation.is_err();
        let transaction = match transaction {
            Ok(result) => result,
            Err(panic) => {
                drop(state);
                std::panic::resume_unwind(panic);
            }
        };
        invalidation?;
        if let Some(error) = failure {
            return Err(error);
        }
        transaction?;
        if let Some(outer) = &mut state.pending_events {
            outer.extend(pending);
            drop(state);
        } else {
            drop(state);
            if let Some(events) = &self.events {
                for event in pending {
                    events.dispatch(&event)?;
                }
            }
        }
        output.ok_or_else(|| Error::Invalid("transaction did not execute".into()))
    }

    /// Access the registrar's connection. In a `transaction` callback these writes
    /// commit or roll back with role and permission changes.
    pub fn database<T>(&self, work: impl FnMut(&mut dyn Database) -> Result<T>) -> Result<T> {
        self.write(work)
    }

    pub fn migrate(&self) -> Result<()> {
        let mut state = self.lock()?;
        state.database.migrate(&[
            &CreatePermissionTables(self.config.clone()),
            &crate::schema::AddCacheNamespace(&self.config.table_names.cache_versions),
        ])?;
        self.cache.forget(&self.config.cache_key)?;
        Ok(())
    }

    pub fn upgrade_teams(&self) -> Result<()> {
        if !self.config.teams {
            return Err(Error::TeamsNotEnabled);
        }
        self.lock()?
            .database
            .migrate(&[&crate::schema::AddCacheNamespace(
                &self.config.table_names.cache_versions,
            )])?;
        let config = self.config.clone();
        self.database(|database| {
            database.migrate(&[&crate::AddTeamsFields(config.clone())])?;
            Ok(())
        })
    }

    fn lock(&self) -> Result<MutexGuard<'_, State<'db>>> {
        self.state
            .lock()
            .map_err(|_| Error::Invalid("permission database lock poisoned".into()))
    }

    pub fn forget_cached_permissions(&self) -> Result<()> {
        let mut state = self.lock()?;
        state.dirty = true;
        self.cache.forget(&self.config.cache_key)?;
        state.dirty = false;
        Ok(())
    }

    pub(crate) fn snapshot(&self, database: &dyn Database) -> Result<Snapshot> {
        let names = &self.config.table_names;
        let (revision, namespace) = self.cache_version(database)?;
        Ok(Snapshot {
            revision,
            namespace,
            context: serde_json::to_string(&self.config)?,
            permissions: rows(database, &names.permissions, Attributes::new())?
                .into_iter()
                .map(|row| serde_json::from_value(Value::Object(row)))
                .collect::<std::result::Result<_, _>>()?,
            roles: rows(database, &names.roles, Attributes::new())?
                .into_iter()
                .map(|row| serde_json::from_value(Value::Object(row)))
                .collect::<std::result::Result<_, _>>()?,
            role_permissions: rows(database, &names.role_has_permissions, Attributes::new())?,
        })
    }

    pub(crate) fn read<T>(
        &self,
        work: impl FnOnce(&dyn Database, &Snapshot) -> Result<T>,
    ) -> Result<T> {
        let mut state = self.lock()?;
        if state.pending_events.is_some() {
            let snapshot = self.snapshot(state.database.as_ref())?;
            return work(state.database.as_ref(), &snapshot);
        }
        if state.dirty {
            self.cache.forget(&self.config.cache_key)?;
            state.dirty = false;
        }
        let mut work = Some(work);
        let mut output = None;
        state.database.transaction(&mut |database| {
            output = Some((|| -> Result<T> {
                let cached = self
                    .cache
                    .get(&self.config.cache_key)?
                    .map(serde_json::from_value::<Snapshot>)
                    .transpose()?;
                let (revision, namespace) = self.cache_version(database)?;
                let snapshot = match cached {
                    Some(snapshot)
                        if snapshot.revision == revision
                            && snapshot.namespace == namespace
                            && snapshot.context == serde_json::to_string(&self.config)? =>
                    {
                        snapshot
                    }
                    _ => {
                        let snapshot = self.snapshot(database)?;
                        self.cache.put(
                            &self.config.cache_key,
                            serde_json::to_value(&snapshot)?,
                            self.config.cache_expiration,
                        )?;
                        snapshot
                    }
                };
                work.take().expect("transaction callback runs once")(database, &snapshot)
            })());
            Ok(())
        })?;
        output.expect("transaction callback runs once")
    }

    fn cache_version(&self, database: &dyn Database) -> Result<(i64, String)> {
        database
            .find(&self.config.table_names.cache_versions, 1)?
            .and_then(|row| {
                let revision = row.get("revision")?.as_i64()?;
                let namespace = row.get("namespace")?.as_str()?.to_owned();
                (!namespace.is_empty()).then_some((revision, namespace))
            })
            .ok_or_else(|| {
                Error::Invalid("permission cache version is missing; run migrations".into())
            })
    }

    pub(crate) fn write<T>(
        &self,
        mut work: impl FnMut(&mut dyn Database) -> Result<T>,
    ) -> Result<T> {
        self.transaction(|scoped| {
            let mut state = scoped.lock()?;
            let database = state.database.as_mut();
            let revision = self
                .cache_version(database)?
                .0
                .checked_add(1)
                .ok_or_else(|| Error::Invalid("permission cache revision overflow".into()))?;
            database.update(
                &self.config.table_names.cache_versions,
                1,
                &attrs(json!({"revision": revision})),
            )?;
            work(database)
        })
    }

    pub(crate) fn emit(&self, name: &str, subject: &Value, ids: &[Key]) -> Result<()> {
        if self.config.events_enabled && !ids.is_empty() {
            self.dispatch(Event {
                name: name.into(),
                payload: json!({"model": subject, "ids": ids}),
            })?;
        }
        Ok(())
    }

    pub(crate) fn dispatch(&self, event: Event) -> Result<()> {
        if let Some(events) = &self.events {
            let mut state = self.lock()?;
            if let Some(pending) = &mut state.pending_events {
                pending.push(event);
            } else {
                drop(state);
                events.dispatch(&event)?;
            }
        }
        Ok(())
    }

    pub fn user(&self, subject: Subject) -> Result<UserHandle<'_, 'db>> {
        if subject.id.is_empty() || subject.model_type.is_empty() || subject.guard.is_empty() {
            return Err(Error::Invalid(
                "model type, id and guard must not be empty".into(),
            ));
        }
        self.team(subject.team_id.as_deref())?;
        Ok(UserHandle {
            registrar: self,
            guards: vec![subject.guard.clone()],
            subject,
        })
    }

    pub fn role(&self, role: &Role) -> Result<RolePermissionsHandle<'_, 'db>> {
        let role = self.find_role(
            role,
            &role.guard_name,
            if role.team_id.is_empty() {
                None
            } else {
                Some(&role.team_id)
            },
        )?;
        Ok(RolePermissionsHandle {
            registrar: self,
            role,
        })
    }

    pub(crate) fn team<'a>(&self, team: Option<&'a str>) -> Result<&'a str> {
        if team.is_some() && !self.config.teams {
            return Err(Error::TeamsNotEnabled);
        }
        if team == Some("") {
            return Err(Error::Invalid("team id must not be empty".into()));
        }
        Ok(team.unwrap_or(""))
    }

    pub fn create_permission(&self, name: &str, guard: &str) -> Result<Permission> {
        self.validate_name(name, guard)?;
        if self.config.enable_wildcard_permission {
            self.wildcard.validate(name)?;
        }
        self.write(|database| {
            let attributes = attrs(json!({"name":name,"guard_name":guard}));
            if !rows(
                database,
                &self.config.table_names.permissions,
                attributes.clone(),
            )?
            .is_empty()
            {
                return Err(Error::PermissionAlreadyExists(name.into(), guard.into()));
            }
            let id = database.insert_key(&self.config.table_names.permissions, &attributes)?;
            Ok(Permission {
                id: Some(id),
                name: name.into(),
                guard_name: guard.into(),
            })
        })
    }

    pub fn create_role(&self, name: &str, guard: &str, team: Option<&str>) -> Result<Role> {
        self.validate_name(name, guard)?;
        let team = self.team(team)?;
        self.write(|database| {
            let attributes = attrs(json!({"name":name,"guard_name":guard,"team_id":team}));
            if !rows(database, &self.config.table_names.roles, attributes.clone())?.is_empty() {
                return Err(Error::RoleAlreadyExists(name.into(), guard.into()));
            }
            let id = database.insert_key(&self.config.table_names.roles, &attributes)?;
            Ok(Role {
                id: Some(id),
                name: name.into(),
                guard_name: guard.into(),
                team_id: team.into(),
            })
        })
    }

    fn validate_name(&self, name: &str, guard: &str) -> Result<()> {
        if name.trim().is_empty() || guard.trim().is_empty() {
            return Err(Error::Invalid("name and guard must not be empty".into()));
        }
        Ok(())
    }

    pub fn find_permission(
        &self,
        permission: impl Into<Identifier>,
        guard: &str,
    ) -> Result<Permission> {
        let permission = permission.into();
        self.read(|_, snapshot| resolve_permission(snapshot, &permission, guard))
    }

    pub fn find_role(
        &self,
        role: impl Into<Identifier>,
        guard: &str,
        team: Option<&str>,
    ) -> Result<Role> {
        let role = role.into();
        let team = self.team(team)?;
        self.read(|_, snapshot| resolve_role(snapshot, &role, guard, team))
    }

    pub fn find_or_create_permission(&self, name: &str, guard: &str) -> Result<Permission> {
        match self.find_permission(name, guard) {
            Ok(permission) => Ok(permission),
            Err(Error::PermissionDoesNotExist(..)) => match self.create_permission(name, guard) {
                Err(Error::PermissionAlreadyExists(..)) => self.find_permission(name, guard),
                result => result,
            },
            Err(error) => Err(error),
        }
    }

    pub fn find_or_create_role(&self, name: &str, guard: &str, team: Option<&str>) -> Result<Role> {
        match self.find_role(name, guard, team) {
            Ok(role) => Ok(role),
            Err(Error::RoleDoesNotExist(..)) => match self.create_role(name, guard, team) {
                Err(Error::RoleAlreadyExists(..)) => self.find_role(name, guard, team),
                result => result,
            },
            Err(error) => Err(error),
        }
    }

    pub fn permissions(&self) -> Result<Vec<Permission>> {
        self.read(|_, snapshot| Ok(snapshot.permissions.clone()))
    }
    pub fn roles(&self) -> Result<Vec<Role>> {
        self.read(|_, snapshot| Ok(snapshot.roles.clone()))
    }

    pub fn delete_permission(&self, permission: &Permission) -> Result<()> {
        self.write(|database| {
            let snapshot = self.snapshot(database)?;
            let permission = resolve_permission(
                &snapshot,
                &Identifier::from(permission),
                &permission.guard_name,
            )?;
            let id = persisted(permission.id)?;
            for table in if self.config.permission_model.soft_deletes {
                vec![]
            } else {
                vec![
                    &self.config.table_names.model_has_permissions,
                    &self.config.table_names.role_has_permissions,
                ]
            } {
                delete_matching(database, table, attrs(json!({"permission_id":id})))?;
            }
            database.delete_key(&self.config.table_names.permissions, id)?;
            Ok(())
        })
    }

    pub fn delete_role(&self, role: &Role) -> Result<()> {
        self.write(|database| {
            let snapshot = self.snapshot(database)?;
            let role = resolve_role(
                &snapshot,
                &Identifier::from(role),
                &role.guard_name,
                &role.team_id,
            )?;
            let id = persisted(role.id)?;
            for table in if self.config.role_model.soft_deletes {
                vec![]
            } else {
                vec![
                    &self.config.table_names.model_has_roles,
                    &self.config.table_names.role_has_permissions,
                ]
            } {
                delete_matching(database, table, attrs(json!({"role_id":id})))?;
            }
            database.delete_key(&self.config.table_names.roles, id)?;
            Ok(())
        })
    }

    pub fn delete_model_assignments(&self, model_type: &str, model_id: &str) -> Result<()> {
        self.write(|database| {
            for table in [
                &self.config.table_names.model_has_roles,
                &self.config.table_names.model_has_permissions,
            ] {
                delete_matching(
                    database,
                    table,
                    attrs(json!({"model_type":model_type,"model_id":model_id})),
                )?;
            }
            Ok(())
        })
    }
}

pub(crate) fn delete_matching(
    database: &mut dyn Database,
    table: &str,
    equals: Attributes,
) -> Result<()> {
    for row in rows(database, table, equals)? {
        database.delete(table, id(&row)?)?;
    }
    Ok(())
}

pub(crate) fn guard_matches(given: &str, expected: &str) -> Result<()> {
    if given != expected {
        return Err(Error::GuardDoesNotMatch {
            given: given.into(),
            expected: expected.into(),
        });
    }
    Ok(())
}

pub(crate) fn resolve_permission(
    snapshot: &Snapshot,
    key: &Identifier,
    guard: &str,
) -> Result<Permission> {
    let found = match key {
        Identifier::Name(name) => snapshot
            .permissions
            .iter()
            .find(|permission| permission.name == *name && permission.guard_name == guard),
        Identifier::Id(id) => snapshot
            .permissions
            .iter()
            .find(|permission| permission.id == Some(*id) && permission.guard_name == guard),
        Identifier::Permission(permission) => {
            guard_matches(&permission.guard_name, guard)?;
            snapshot.permissions.iter().find(|stored| {
                stored.id.is_some() && stored.id == permission.id && stored.guard_name == guard
            })
        }
        Identifier::Role(_) => {
            return Err(Error::Invalid("expected a permission, not a role".into()));
        }
    };
    found
        .cloned()
        .ok_or_else(|| Error::PermissionDoesNotExist(format!("{key:?}"), guard.into()))
}

pub(crate) fn resolve_role(
    snapshot: &Snapshot,
    key: &Identifier,
    guard: &str,
    team: &str,
) -> Result<Role> {
    if let Identifier::Role(role) = key {
        guard_matches(&role.guard_name, guard)?;
    }
    snapshot
        .roles
        .iter()
        .find(|role| {
            role.guard_name == guard
                && (role.team_id.is_empty() || role.team_id == team)
                && match key {
                    Identifier::Name(name) => role.name == *name,
                    Identifier::Id(id) => role.id == Some(*id),
                    Identifier::Role(model) => role.id.is_some() && role.id == model.id,
                    Identifier::Permission(_) => false,
                }
        })
        .cloned()
        .ok_or_else(|| Error::RoleDoesNotExist(format!("{key:?}"), guard.into()))
}
