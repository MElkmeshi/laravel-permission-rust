use crate::{
    Error, Identifier, Permission, Registrar, Result, Role, Subject,
    registrar::{
        Snapshot, attrs, guard_matches, id, persisted, resolve_permission, resolve_role, rows,
    },
};
use serde_json::{Value, json};
use spatie_laravel_contracts::database::{Attributes, Database, Key};
use std::collections::BTreeSet;

pub type User<'a> = UserHandle<'a, 'static>;
pub type RolePermissions<'a> = RolePermissionsHandle<'a, 'static>;

pub struct UserHandle<'a, 'db> {
    pub(crate) registrar: &'a Registrar<'db>,
    pub(crate) subject: Subject,
    pub(crate) guards: Vec<String>,
}

pub struct RolePermissionsHandle<'a, 'db> {
    pub(crate) registrar: &'a Registrar<'db>,
    pub(crate) role: Role,
}

#[derive(Clone, Copy)]
enum Change {
    Attach,
    Detach,
    Sync,
}

enum Owner<'a> {
    User(&'a Subject),
    Role(&'a Role),
}

impl Registrar<'_> {
    fn change(
        &self,
        owner: Owner<'_>,
        permissions: bool,
        keys: &[Identifier],
        change: Change,
    ) -> Result<()> {
        let (guard, team, table, base, model) = match &owner {
            Owner::User(subject) => (
                subject.guard.as_str(),
                subject.team_id.as_deref().unwrap_or(""),
                if permissions {
                    &self.config.table_names.model_has_permissions
                } else {
                    &self.config.table_names.model_has_roles
                },
                subject_attributes(subject),
                serde_json::to_value(subject)?,
            ),
            Owner::Role(role) => (
                role.guard_name.as_str(),
                role.team_id.as_str(),
                &self.config.table_names.role_has_permissions,
                attrs(json!({"role_id":persisted(role.id)?})),
                serde_json::to_value(role)?,
            ),
        };
        let column = if permissions {
            "permission_id"
        } else {
            "role_id"
        };
        let (attached, detached) = self.write(|database| {
            let snapshot = self.snapshot(database)?;
            if let Owner::Role(role) = &owner {
                resolve_role(&snapshot, &Identifier::from(*role), guard, team)?;
            }
            let wanted: BTreeSet<Key> = keys
                .iter()
                .map(|key| {
                    if permissions {
                        persisted(resolve_permission(&snapshot, key, guard)?.id)
                    } else {
                        persisted(resolve_role(&snapshot, key, guard, team)?.id)
                    }
                })
                .collect::<Result<_>>()?;
            let existing = rows(database, table, base.clone())?;
            let current: BTreeSet<Key> = existing
                .iter()
                .filter_map(|row| Key::from_value(row.get(column)?))
                .filter(|id| {
                    if permissions {
                        snapshot.permissions.iter().any(|permission| {
                            permission.id == Some(*id) && permission.guard_name == guard
                        })
                    } else {
                        snapshot
                            .roles
                            .iter()
                            .any(|role| role.id == Some(*id) && role.guard_name == guard)
                    }
                })
                .collect();
            let attached: Vec<_> = if matches!(change, Change::Detach) {
                Vec::new()
            } else {
                wanted.difference(&current).copied().collect()
            };
            let detached: Vec<_> = match change {
                Change::Attach => Vec::new(),
                Change::Detach => current.intersection(&wanted).copied().collect(),
                Change::Sync => current.difference(&wanted).copied().collect(),
            };
            for row in existing {
                if row
                    .get(column)
                    .and_then(Key::from_value)
                    .is_some_and(|key| detached.contains(&key))
                {
                    database.delete(table, id(&row)?)?;
                }
            }
            for key in &attached {
                let mut attributes = base.clone();
                attributes.insert(column.into(), json!(key));
                database.insert(table, &attributes)?;
            }
            Ok((attached, detached))
        })?;
        let kind = if permissions { "Permission" } else { "Role" };
        self.emit(&format!("{kind}DetachedEvent"), &model, &detached)?;
        self.emit(&format!("{kind}AttachedEvent"), &model, &attached)
    }

    /// Filter supplied model identities without requiring a particular application's user table.
    pub fn scope_role(
        &self,
        subjects: &[Subject],
        roles: &[Identifier],
        without: bool,
    ) -> Result<Vec<Subject>> {
        subjects
            .iter()
            .filter_map(|subject| {
                match self
                    .user(subject.clone())
                    .and_then(|user| user.has_any_role(roles.iter().cloned()))
                {
                    Ok(matches) if matches != without => Some(Ok(subject.clone())),
                    Ok(_) => None,
                    Err(error) => Some(Err(error)),
                }
            })
            .collect()
    }

    pub fn scope_permission(
        &self,
        subjects: &[Subject],
        permissions: &[Identifier],
        without: bool,
    ) -> Result<Vec<Subject>> {
        subjects
            .iter()
            .filter_map(|subject| {
                match self
                    .user(subject.clone())
                    .and_then(|user| user.has_any_permission(permissions.iter().cloned()))
                {
                    Ok(matches) if matches != without => Some(Ok(subject.clone())),
                    Ok(_) => None,
                    Err(error) => Some(Err(error)),
                }
            })
            .collect()
    }

    pub fn scope_team(
        &self,
        subjects: &[Subject],
        teams: &[&str],
        without: bool,
    ) -> Result<Vec<Subject>> {
        if !self.config.teams {
            return Err(Error::TeamsNotEnabled);
        }
        subjects
            .iter()
            .filter_map(
                |subject| match self.user(subject.clone()).and_then(|user| user.teams()) {
                    Ok(assigned)
                        if assigned.iter().any(|team| teams.contains(&team.as_str()))
                            != without =>
                    {
                        Some(Ok(subject.clone()))
                    }
                    Ok(_) => None,
                    Err(error) => Some(Err(error)),
                },
            )
            .collect()
    }
}

fn subject_attributes(subject: &Subject) -> Attributes {
    attrs(
        json!({"model_type":subject.model_type,"model_id":subject.id,"team_id":subject.team_id.as_deref().unwrap_or("")}),
    )
}

fn user_roles(
    registrar: &Registrar<'_>,
    subject: &Subject,
    database: &dyn Database,
    snapshot: &Snapshot,
) -> Result<Vec<Role>> {
    let assigned = rows(
        database,
        &registrar.config.table_names.model_has_roles,
        subject_attributes(subject),
    )?;
    Ok(snapshot
        .roles
        .iter()
        .filter(|role| {
            role.guard_name == subject.guard
                && (role.team_id.is_empty()
                    || role.team_id == subject.team_id.as_deref().unwrap_or(""))
                && assigned
                    .iter()
                    .any(|row| row.get("role_id").and_then(Key::from_value) == role.id)
        })
        .cloned()
        .collect())
}

fn permissions_for_ids(snapshot: &Snapshot, ids: &BTreeSet<Key>, guard: &str) -> Vec<Permission> {
    snapshot
        .permissions
        .iter()
        .filter(|permission| {
            permission.guard_name == guard && permission.id.is_some_and(|id| ids.contains(&id))
        })
        .cloned()
        .collect()
}

fn user_permissions(
    registrar: &Registrar<'_>,
    subject: &Subject,
    database: &dyn Database,
    snapshot: &Snapshot,
    direct: bool,
    via_roles: bool,
) -> Result<Vec<Permission>> {
    let mut ids = BTreeSet::new();
    if direct {
        ids.extend(
            rows(
                database,
                &registrar.config.table_names.model_has_permissions,
                subject_attributes(subject),
            )?
            .iter()
            .filter_map(|row| Key::from_value(row.get("permission_id")?)),
        );
    }
    if via_roles {
        let roles = user_roles(registrar, subject, database, snapshot)?;
        ids.extend(
            snapshot
                .role_permissions
                .iter()
                .filter(|row| {
                    roles
                        .iter()
                        .any(|role| role.id == row.get("role_id").and_then(Key::from_value))
                })
                .filter_map(|row| Key::from_value(row.get("permission_id")?)),
        );
    }
    Ok(permissions_for_ids(snapshot, &ids, &subject.guard))
}

impl UserHandle<'_, '_> {
    fn change_for_guards(
        &self,
        permissions: bool,
        keys: Vec<Identifier>,
        change: Change,
    ) -> Result<&Self> {
        let mut grouped = std::collections::BTreeMap::<String, Vec<Identifier>>::new();
        grouped.insert(self.subject.guard.clone(), Vec::new());
        for key in keys {
            let guard = match &key {
                Identifier::Role(role) => &role.guard_name,
                Identifier::Permission(permission) => &permission.guard_name,
                _ => &self.subject.guard,
            };
            self.for_guard(guard)?;
            grouped.entry(guard.clone()).or_default().push(key);
        }
        self.registrar.transaction(|transaction| {
            for (guard, keys) in grouped {
                let mut subject = self.subject.clone();
                subject.guard = guard;
                transaction.change(Owner::User(&subject), permissions, &keys, change)?;
            }
            Ok(())
        })?;
        Ok(self)
    }

    pub fn subject(&self) -> &Subject {
        &self.subject
    }

    pub fn teams(&self) -> Result<Vec<String>> {
        if !self.registrar.config.teams {
            return Ok(vec![]);
        }
        self.registrar.read(|database, snapshot| {
            let assigned = rows(
                database,
                &self.registrar.config.table_names.model_has_roles,
                attrs(json!({"model_type":self.subject.model_type,"model_id":self.subject.id})),
            )?;
            Ok(assigned
                .iter()
                .filter(|row| {
                    snapshot.roles.iter().any(|role| {
                        role.guard_name == self.subject.guard
                            && role.id == row.get("role_id").and_then(Key::from_value)
                    })
                })
                .filter_map(|row| {
                    row.get("team_id")?
                        .as_str()
                        .filter(|team| !team.is_empty())
                        .map(str::to_owned)
                })
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect())
        })
    }

    pub fn assign_role(&self, role: impl Into<Identifier>) -> Result<&Self> {
        self.assign_roles([role])
    }
    pub fn assign_roles<I, K>(&self, roles: I) -> Result<&Self>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        self.change_for_guards(
            false,
            roles.into_iter().map(Into::into).collect(),
            Change::Attach,
        )
    }
    pub fn remove_role(&self, role: impl Into<Identifier>) -> Result<&Self> {
        self.change_for_guards(false, vec![role.into()], Change::Detach)
    }
    pub fn sync_roles<I, K>(&self, roles: I) -> Result<&Self>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        self.change_for_guards(
            false,
            roles.into_iter().map(Into::into).collect(),
            Change::Sync,
        )
    }
    pub fn give_permission_to(&self, permission: impl Into<Identifier>) -> Result<&Self> {
        self.give_permissions_to([permission])
    }
    pub fn give_permissions_to<I, K>(&self, permissions: I) -> Result<&Self>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        self.change_for_guards(
            true,
            permissions.into_iter().map(Into::into).collect(),
            Change::Attach,
        )
    }
    pub fn revoke_permission_to(&self, permission: impl Into<Identifier>) -> Result<&Self> {
        self.change_for_guards(true, vec![permission.into()], Change::Detach)
    }
    pub fn sync_permissions<I, K>(&self, permissions: I) -> Result<&Self>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        self.change_for_guards(
            true,
            permissions.into_iter().map(Into::into).collect(),
            Change::Sync,
        )
    }
    pub fn roles(&self) -> Result<Vec<Role>> {
        self.registrar.read(|database, snapshot| {
            user_roles(self.registrar, &self.subject, database, snapshot)
        })
    }
    pub fn get_role_names(&self) -> Result<Vec<String>> {
        Ok(self.roles()?.into_iter().map(|role| role.name).collect())
    }

    pub fn has_role(&self, role: impl Into<Identifier>) -> Result<bool> {
        let role = role.into();
        if let Identifier::Role(role) = &role
            && role.guard_name != self.subject.guard
        {
            return self.for_guard(&role.guard_name)?.has_role(role);
        }
        self.registrar.read(|database, snapshot| {
            let role = match resolve_role(
                snapshot,
                &role,
                &self.subject.guard,
                self.subject.team_id.as_deref().unwrap_or(""),
            ) {
                Ok(role) => role,
                Err(Error::RoleDoesNotExist(..)) => return Ok(false),
                Err(error) => return Err(error),
            };
            Ok(
                user_roles(self.registrar, &self.subject, database, snapshot)?
                    .iter()
                    .any(|assigned| assigned.id == role.id),
            )
        })
    }
    pub fn has_any_role<I, K>(&self, roles: I) -> Result<bool>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        for role in roles {
            if self.has_role(role)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    pub fn has_all_roles<I, K>(&self, roles: I) -> Result<bool>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        for role in roles {
            if !self.has_role(role)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    pub fn has_exact_roles<I, K>(&self, roles: I) -> Result<bool>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        let roles: Vec<_> = roles.into_iter().map(Into::into).collect();
        let mut wanted = BTreeSet::new();
        for role in &roles {
            match self.registrar.find_role(
                role.clone(),
                &self.subject.guard,
                self.subject.team_id.as_deref(),
            ) {
                Ok(role) => {
                    wanted.insert(persisted(role.id)?);
                }
                Err(Error::RoleDoesNotExist(..)) => return Ok(false),
                Err(error) => return Err(error),
            }
        }
        let assigned = self
            .roles()?
            .into_iter()
            .map(|role| persisted(role.id))
            .collect::<Result<BTreeSet<_>>>()?;
        Ok(wanted == assigned)
    }

    pub fn get_direct_permissions(&self) -> Result<Vec<Permission>> {
        self.registrar.read(|database, snapshot| {
            user_permissions(
                self.registrar,
                &self.subject,
                database,
                snapshot,
                true,
                false,
            )
        })
    }
    pub fn get_permissions_via_roles(&self) -> Result<Vec<Permission>> {
        self.registrar.read(|database, snapshot| {
            user_permissions(
                self.registrar,
                &self.subject,
                database,
                snapshot,
                false,
                true,
            )
        })
    }
    pub fn get_all_permissions(&self) -> Result<Vec<Permission>> {
        self.registrar.read(|database, snapshot| {
            user_permissions(
                self.registrar,
                &self.subject,
                database,
                snapshot,
                true,
                true,
            )
        })
    }
    pub fn get_permission_names(&self) -> Result<Vec<String>> {
        Ok(self
            .get_direct_permissions()?
            .into_iter()
            .map(|permission| permission.name)
            .collect())
    }
    pub fn has_direct_permission(&self, permission: impl Into<Identifier>) -> Result<bool> {
        let permission = self
            .registrar
            .find_permission(permission, &self.subject.guard)?;
        Ok(self
            .get_direct_permissions()?
            .iter()
            .any(|assigned| assigned.id == permission.id))
    }
    pub fn has_permission_via_role(&self, permission: impl Into<Identifier>) -> Result<bool> {
        let permission = self
            .registrar
            .find_permission(permission, &self.subject.guard)?;
        Ok(self
            .get_permissions_via_roles()?
            .iter()
            .any(|assigned| assigned.id == permission.id))
    }
    pub fn has_permission_to(&self, permission: impl Into<Identifier>) -> Result<bool> {
        let permission = permission.into();
        if let Identifier::Permission(permission) = &permission
            && permission.guard_name != self.subject.guard
        {
            return self
                .for_guard(&permission.guard_name)?
                .has_permission_to(permission);
        }
        self.registrar.read(|database, snapshot| {
            if self.registrar.config.enable_wildcard_permission {
                let name = match &permission {
                    Identifier::Name(name) => name.clone(),
                    _ => resolve_permission(snapshot, &permission, &self.subject.guard)?.name,
                };
                self.registrar.wildcard.validate(&name)?;
                for assigned in user_permissions(
                    self.registrar,
                    &self.subject,
                    database,
                    snapshot,
                    true,
                    true,
                )? {
                    if self.registrar.wildcard.implies(&assigned.name, &name)? {
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
            let permission = resolve_permission(snapshot, &permission, &self.subject.guard)?;
            Ok(user_permissions(
                self.registrar,
                &self.subject,
                database,
                snapshot,
                true,
                true,
            )?
            .iter()
            .any(|assigned| assigned.id == permission.id))
        })
    }
    pub fn check_permission_to(&self, permission: impl Into<Identifier>) -> Result<bool> {
        match self.has_permission_to(permission) {
            Err(Error::PermissionDoesNotExist(..)) => Ok(false),
            result => result,
        }
    }
    pub fn has_any_permission<I, K>(&self, permissions: I) -> Result<bool>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        for permission in permissions {
            if self.check_permission_to(permission)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    pub fn has_all_permissions<I, K>(&self, permissions: I) -> Result<bool>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        for permission in permissions {
            if !self.check_permission_to(permission)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    pub fn has_any_direct_permission<I, K>(&self, permissions: I) -> Result<bool>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        for permission in permissions {
            match self.has_direct_permission(permission) {
                Ok(true) => return Ok(true),
                Ok(false) | Err(Error::PermissionDoesNotExist(..)) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(false)
    }
    pub fn has_all_direct_permissions<I, K>(&self, permissions: I) -> Result<bool>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        for permission in permissions {
            if !self.has_direct_permission(permission)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

impl RolePermissionsHandle<'_, '_> {
    pub fn model(&self) -> &Role {
        &self.role
    }
    pub fn give_permission_to(&self, permission: impl Into<Identifier>) -> Result<&Self> {
        self.give_permissions_to([permission])
    }
    pub fn give_permissions_to<I, K>(&self, permissions: I) -> Result<&Self>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        self.registrar.change(
            Owner::Role(&self.role),
            true,
            &permissions.into_iter().map(Into::into).collect::<Vec<_>>(),
            Change::Attach,
        )?;
        Ok(self)
    }
    pub fn revoke_permission_to(&self, permission: impl Into<Identifier>) -> Result<&Self> {
        self.registrar.change(
            Owner::Role(&self.role),
            true,
            &[permission.into()],
            Change::Detach,
        )?;
        Ok(self)
    }
    pub fn sync_permissions<I, K>(&self, permissions: I) -> Result<&Self>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        self.registrar.change(
            Owner::Role(&self.role),
            true,
            &permissions.into_iter().map(Into::into).collect::<Vec<_>>(),
            Change::Sync,
        )?;
        Ok(self)
    }
    pub fn permissions(&self) -> Result<Vec<Permission>> {
        self.registrar.read(|_, snapshot| {
            let role = resolve_role(
                snapshot,
                &Identifier::from(&self.role),
                &self.role.guard_name,
                &self.role.team_id,
            )?;
            let ids = snapshot
                .role_permissions
                .iter()
                .filter(|row| row.get("role_id").and_then(Key::from_value) == role.id)
                .filter_map(|row| Key::from_value(row.get("permission_id")?))
                .collect();
            Ok(permissions_for_ids(snapshot, &ids, &role.guard_name))
        })
    }
    pub fn has_permission_to(&self, permission: impl Into<Identifier>) -> Result<bool> {
        let permission = permission.into();
        if self.registrar.config.enable_wildcard_permission {
            let name = match permission {
                Identifier::Name(name) => name,
                _ => {
                    self.registrar
                        .find_permission(permission, &self.role.guard_name)?
                        .name
                }
            };
            for assigned in self.permissions()? {
                if self.registrar.wildcard.implies(&assigned.name, &name)? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        let permission = self
            .registrar
            .find_permission(permission, &self.role.guard_name)?;
        Ok(self
            .permissions()?
            .iter()
            .any(|assigned| assigned.id == permission.id))
    }

    pub fn models(&self, model_type: &str, team: Option<&str>) -> Result<Vec<Subject>> {
        let team = self.registrar.team(team)?;
        self.registrar.read(|database, _| {
            rows(database, &self.registrar.config.table_names.model_has_roles, attrs(json!({"role_id":persisted(self.role.id)?,"model_type":model_type,"team_id":team})))?.iter().map(|row| {
                let id = row.get("model_id").and_then(Value::as_str).ok_or_else(|| Error::Invalid("missing model id".into()))?;
                let mut subject = Subject::new(model_type, id, &self.role.guard_name);
                subject.team_id = if team.is_empty() { None } else { Some(team.into()) };
                Ok(subject)
            }).collect()
        })
    }

    pub fn assign_to_model_ids<I: IntoIterator<Item = impl ToString>>(
        &self,
        ids: I,
        model_type: Option<&str>,
        team: Option<&str>,
    ) -> Result<&Self> {
        let model_type = model_type
            .or(self.registrar.config.default_model.as_deref())
            .or_else(|| {
                self.registrar
                    .config
                    .guards
                    .iter()
                    .find(|guard| guard.name == self.role.guard_name)
                    .map(|guard| guard.model_type.as_str())
            })
            .unwrap_or("User");
        let subjects = ids
            .into_iter()
            .map(|id| {
                let mut subject = Subject::new(model_type, id, &self.role.guard_name);
                subject.team_id = team.map(str::to_owned);
                subject
            })
            .collect::<Vec<_>>();
        self.assign_to_models(&subjects)
    }

    pub fn assign_to_models(&self, subjects: &[Subject]) -> Result<&Self> {
        self.change_models(subjects, Change::Attach, None)?;
        Ok(self)
    }
    pub fn remove_from_models(&self, subjects: &[Subject]) -> Result<&Self> {
        self.change_models(subjects, Change::Detach, None)?;
        Ok(self)
    }
    pub fn sync_models(&self, subjects: &[Subject], team: Option<&str>) -> Result<&Self> {
        self.registrar.team(team)?;
        self.change_models(subjects, Change::Sync, team)?;
        Ok(self)
    }

    fn change_models(
        &self,
        subjects: &[Subject],
        change: Change,
        team: Option<&str>,
    ) -> Result<()> {
        let changes = self.registrar.write(|database| {
            let snapshot = self.registrar.snapshot(database)?;
            resolve_role(&snapshot, &Identifier::from(&self.role), &self.role.guard_name, &self.role.team_id)?;
            let mut changes = Vec::new();
            for subject in subjects {
                self.registrar.user(subject.clone())?;
                guard_matches(&self.role.guard_name, &subject.guard)?;
                resolve_role(
                    &snapshot,
                    &Identifier::from(&self.role),
                    &subject.guard,
                    subject.team_id.as_deref().unwrap_or(""),
                )?;
                if matches!(change, Change::Sync) && subject.team_id.as_deref() != team {
                    return Err(Error::Invalid(
                        "sync models must belong to the selected team".into(),
                    ));
                }
            }
            let table = &self.registrar.config.table_names.model_has_roles;
            if matches!(change, Change::Sync) {
                let existing = rows(
                    database,
                    table,
                    attrs(json!({"role_id":persisted(self.role.id)?,"team_id":team.unwrap_or("")})),
                )?;
                for row in existing {
                    if !subjects.iter().any(|subject| {
                        row.get("model_type") == Some(&json!(subject.model_type))
                            && row.get("model_id") == Some(&json!(subject.id))
                    }) {
                        database.delete(table, id(&row)?)?;
                        changes.push(("RoleDetachedEvent", json!({"model_type":row["model_type"],"id":row["model_id"],"guard":self.role.guard_name,"team_id":team})));
                    }
                }
            }
            for subject in subjects {
                let mut base = subject_attributes(subject);
                base.insert("role_id".into(), json!(persisted(self.role.id)?));
                let existing = rows(database, table, base.clone())?;
                if matches!(change, Change::Detach) {
                    for row in existing {
                        database.delete(table, id(&row)?)?;
                        changes.push(("RoleDetachedEvent", serde_json::to_value(subject)?));
                    }
                } else if existing.is_empty() {
                    database.insert(table, &base)?;
                    changes.push(("RoleAttachedEvent", serde_json::to_value(subject)?));
                }
            }
            Ok(changes)
        })?;
        for (name, subject) in changes {
            self.registrar
                .emit(name, &subject, &[persisted(self.role.id)?])?;
        }
        Ok(())
    }
}
