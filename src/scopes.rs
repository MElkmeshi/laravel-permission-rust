use crate::{GrantModel, Identifier, PermissionModel, Registrar, Result, Role, RoleModel};
use laravel::{
    db::{self, Builder, col},
    model::Model,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy)]
pub struct Scope<'a> {
    pub guard: &'a str,
    pub team: Option<&'a str>,
}

#[derive(Debug)]
pub struct ModelRelations<M, R: RoleModel = Role> {
    pub model: M,
    pub roles: Vec<R>,
    /// Direct permissions; inherited permissions remain available through the roles.
    pub permissions: Vec<R::Permission>,
}

#[derive(db::FromRow)]
struct Link<K> {
    model_id: String,
    grant_id: K,
}

impl<R: RoleModel> Registrar<R> {
    fn scoped_assignments<M: Model>(&self, scope: &Scope<'_>, table: &str) -> Result<Builder> {
        Ok(db::table(table).filter(
            col("model_type").eq(M::META.morph)
                & col("guard_name").eq(scope.guard)
                & col("team_id").eq(self.team(scope.team)?),
        ))
    }

    /// Add a role predicate to a native model builder, preserving filters, order and pagination.
    pub async fn query_role<M: Model>(
        &self,
        scope: &Scope<'_>,
        roles: &[Identifier<R::Key>],
        without: bool,
        query: Builder<M>,
    ) -> Result<Builder<M>> {
        let mut ids = Vec::new();
        for role in roles {
            ids.push(
                self.find_role(role.clone(), scope.guard, scope.team)
                    .await?
                    .grant_key(),
            );
        }
        let assigned = self
            .scoped_assignments::<M>(scope, R::MODEL_ROLES)?
            .filter(col("role_id").is_in(ids))
            .select(["model_id"]);
        let condition = M::META.key.is_in(assigned);
        Ok(query.filter(if without { !condition } else { condition }))
    }

    pub fn query_without_roles<M: Model>(
        &self,
        scope: &Scope<'_>,
        query: Builder<M>,
    ) -> Result<Builder<M>> {
        let roles = R::query()
            .filter(
                R::GUARD.eq(scope.guard) & (R::TEAM.eq("") | R::TEAM.eq(self.team(scope.team)?)),
            )
            .select_column(R::META.key);
        let assigned = self
            .scoped_assignments::<M>(scope, R::MODEL_ROLES)?
            .filter(col("role_id").is_in(roles))
            .select(["model_id"]);
        Ok(query.filter(!M::META.key.is_in(assigned)))
    }

    /// Match direct or role-inherited persisted permissions. Multiple permissions are ORed.
    pub async fn query_permission<M: Model>(
        &self,
        scope: &Scope<'_>,
        permissions: &[Identifier<R::Key>],
        without: bool,
        query: Builder<M>,
    ) -> Result<Builder<M>> {
        let mut ids = Vec::new();
        for permission in permissions {
            ids.push(
                self.find_permission(permission.clone(), scope.guard)
                    .await?
                    .grant_key(),
            );
        }
        let direct = self
            .scoped_assignments::<M>(scope, R::Permission::MODEL_PERMISSIONS)?
            .filter(col("permission_id").is_in(ids.clone()))
            .select(["model_id"]);
        let role_ids = db::table(R::ROLE_PERMISSIONS)
            .filter(col("permission_id").is_in(ids))
            .select(["role_id"]);
        let roles = R::query()
            .filter(
                R::META.key.is_in(role_ids)
                    & R::GUARD.eq(scope.guard)
                    & (R::TEAM.eq("") | R::TEAM.eq(self.team(scope.team)?)),
            )
            .select_column(R::META.key);
        let inherited = self
            .scoped_assignments::<M>(scope, R::MODEL_ROLES)?
            .filter(col("role_id").is_in(roles))
            .select(["model_id"]);
        let condition = M::META.key.is_in(direct) | M::META.key.is_in(inherited);
        Ok(query.filter(if without { !condition } else { condition }))
    }

    /// Batch load direct permissions and roles for the models selected by a native builder.
    pub async fn models_with_relations<M: Model>(
        &self,
        scope: &Scope<'_>,
        query: Builder<M>,
    ) -> Result<Vec<ModelRelations<M, R>>> {
        let models = query.get().await?;
        let ids: Vec<_> = models
            .iter()
            .map(|model| M::META.key.get(model).to_string())
            .collect();
        let mut links = Vec::new();
        for (table, foreign) in [
            (R::MODEL_ROLES, "role_id"),
            (R::Permission::MODEL_PERMISSIONS, "permission_id"),
        ] {
            let rows: Vec<Link<R::Key>> = self
                .scoped_assignments::<M>(scope, table)?
                .filter(col("model_id").is_in(ids.clone()))
                .select(("model_id", col(foreign).alias("grant_id")))
                .get()
                .await?;
            let mut by_model: BTreeMap<String, BTreeSet<R::Key>> = BTreeMap::new();
            for row in rows {
                by_model
                    .entry(row.model_id)
                    .or_default()
                    .insert(row.grant_id);
            }
            links.push(by_model);
        }
        let role_links = &links[0];
        let permission_links = &links[1];
        let role_ids: Vec<_> = role_links.values().flatten().cloned().collect();
        let permission_ids: Vec<_> = permission_links.values().flatten().cloned().collect();
        let roles = R::query()
            .filter(
                R::META.key.is_in(role_ids)
                    & R::GUARD.eq(scope.guard)
                    & (R::TEAM.eq("") | R::TEAM.eq(self.team(scope.team)?)),
            )
            .order_by(R::META.key)
            .get()
            .await?;
        let permissions = R::Permission::query()
            .filter(
                R::Permission::META.key.is_in(permission_ids)
                    & R::Permission::GUARD.eq(scope.guard),
            )
            .order_by(R::Permission::META.key)
            .get()
            .await?;
        Ok(models
            .into_iter()
            .map(|model| {
                let id = M::META.key.get(&model).to_string();
                ModelRelations {
                    roles: roles
                        .iter()
                        .filter(|role| {
                            role_links
                                .get(&id)
                                .is_some_and(|keys| keys.contains(&role.grant_key()))
                        })
                        .cloned()
                        .collect(),
                    permissions: permissions
                        .iter()
                        .filter(|permission| {
                            permission_links
                                .get(&id)
                                .is_some_and(|keys| keys.contains(&permission.grant_key()))
                        })
                        .cloned()
                        .collect(),
                    model,
                }
            })
            .collect())
    }
}
