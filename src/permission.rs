use crate::{
    Error, Identifier, Permission, Registrar, Result, Role,
    registrar::{attrs, id, persisted, resolve_permission, resolve_role, rows},
};
use serde_json::json;
use spatie_laravel_contracts::database::Key;
use std::collections::BTreeSet;

pub type PermissionRoles<'a> = PermissionRolesHandle<'a, 'static>;

pub struct PermissionRolesHandle<'a, 'db> {
    pub(crate) registrar: &'a Registrar<'db>,
    pub(crate) permission: Permission,
    pub(crate) team: String,
}

impl<'db> Registrar<'db> {
    pub fn permission(
        &self,
        permission: &Permission,
        team: Option<&str>,
    ) -> Result<PermissionRolesHandle<'_, 'db>> {
        let team = self.team(team)?.into();
        let permission = self.find_permission(permission, &permission.guard_name)?;
        Ok(PermissionRolesHandle {
            registrar: self,
            permission,
            team,
        })
    }
}

impl PermissionRolesHandle<'_, '_> {
    pub fn models(&self, model_type: &str) -> Result<Vec<crate::Subject>> {
        self.registrar.read(|database, snapshot| {
            resolve_permission(snapshot, &Identifier::from(&self.permission), &self.permission.guard_name)?;
            rows(database, &self.registrar.config.table_names.model_has_permissions, attrs(json!({"permission_id":persisted(self.permission.id)?, "model_type":model_type,"team_id":self.team})))?.into_iter().map(|row| {
                let id = row.get("model_id").and_then(serde_json::Value::as_str).ok_or_else(|| Error::Invalid("missing model id".into()))?;
                let mut subject = crate::Subject::new(model_type, id, &self.permission.guard_name);
                subject.team_id = (!self.team.is_empty()).then(|| self.team.clone());
                Ok(subject)
            }).collect()
        })
    }

    pub fn assign_role(&self, role: impl Into<Identifier>) -> Result<&Self> {
        self.change(&[role.into()], false, false)?;
        Ok(self)
    }
    pub fn remove_role(&self, role: impl Into<Identifier>) -> Result<&Self> {
        self.change(&[role.into()], false, true)?;
        Ok(self)
    }
    pub fn sync_roles<I, K>(&self, roles: I) -> Result<&Self>
    where
        I: IntoIterator<Item = K>,
        K: Into<Identifier>,
    {
        self.change(
            &roles.into_iter().map(Into::into).collect::<Vec<_>>(),
            true,
            false,
        )?;
        Ok(self)
    }
    pub fn roles(&self) -> Result<Vec<Role>> {
        self.registrar.read(|_, snapshot| {
            let permission = resolve_permission(
                snapshot,
                &Identifier::from(&self.permission),
                &self.permission.guard_name,
            )?;
            Ok(snapshot
                .roles
                .iter()
                .filter(|role| {
                    role.guard_name == permission.guard_name
                        && (role.team_id.is_empty() || role.team_id == self.team)
                        && snapshot.role_permissions.iter().any(|row| {
                            row.get("permission_id").and_then(Key::from_value) == permission.id
                                && row.get("role_id").and_then(Key::from_value) == role.id
                        })
                })
                .cloned()
                .collect())
        })
    }
    fn change(&self, roles: &[Identifier], sync: bool, remove: bool) -> Result<()> {
        let (attached, detached) = self.registrar.write(|database| {
            let snapshot = self.registrar.snapshot(database)?;
            let permission = resolve_permission(
                &snapshot,
                &Identifier::from(&self.permission),
                &self.permission.guard_name,
            )?;
            let permission_id = persisted(permission.id)?;
            let desired: BTreeSet<Key> = roles
                .iter()
                .map(|key| {
                    persisted(resolve_role(&snapshot, key, &permission.guard_name, &self.team)?.id)
                })
                .collect::<Result<_>>()?;
            let table = &self.registrar.config.table_names.role_has_permissions;
            let existing = rows(
                database,
                table,
                attrs(json!({"permission_id":permission_id})),
            )?;
            let visible: BTreeSet<Key> = snapshot
                .roles
                .iter()
                .filter(|role| {
                    role.guard_name == permission.guard_name
                        && (role.team_id.is_empty() || role.team_id == self.team)
                })
                .filter_map(|role| role.id)
                .collect();
            let current: BTreeSet<Key> = existing
                .iter()
                .filter_map(|row| Key::from_value(row.get("role_id")?))
                .filter(|id| visible.contains(id))
                .collect();
            let attached: Vec<_> = if remove {
                vec![]
            } else {
                desired.difference(&current).copied().collect()
            };
            let detached: Vec<_> = if remove {
                current.intersection(&desired).copied().collect()
            } else if sync {
                current.difference(&desired).copied().collect()
            } else {
                vec![]
            };
            for row in existing {
                let role_id = row
                    .get("role_id")
                    .and_then(Key::from_value)
                    .ok_or_else(|| Error::Invalid("missing role id".into()))?;
                if detached.contains(&role_id) {
                    database.delete(table, id(&row)?)?;
                }
            }
            for role_id in &attached {
                database.insert(
                    table,
                    &attrs(json!({"permission_id":permission_id,"role_id":role_id})),
                )?;
            }
            Ok((attached, detached))
        })?;
        let model = serde_json::to_value(&self.permission)?;
        self.registrar
            .emit("RoleDetachedEvent", &model, &detached)?;
        self.registrar.emit("RoleAttachedEvent", &model, &attached)
    }
}
