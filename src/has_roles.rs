use crate::{Identifier, Permission, PermissionRegistrar, Result};
use laravel::{auth::Authenticatable, container::Inject, model::Model};
use std::future::Future;

async fn registrar() -> Result<Inject<PermissionRegistrar>> {
    laravel::resolve::<PermissionRegistrar>().await
}

/// Role and permission helpers on an account model, like PHP's `HasRoles` trait.
///
/// Every call resolves the application's `PermissionRegistrar` and uses the account's morph
/// alias and key with the default guard, without a team. Use the registrar's `for_model` or
/// `user` for other guards, teams or a custom `RoleModel`.
pub trait HasRoles: Model + Authenticatable
where
    Self::Id: ToString,
{
    /// Check role membership. Unknown roles deny.
    fn has_role(&self, role: impl Into<Identifier>) -> impl Future<Output = Result<bool>> + Send {
        let role = role.into();
        async move { registrar().await?.for_model(self)?.has_role(role).await }
    }

    /// Check any role, returning false for an empty input.
    fn has_any_role(
        &self,
        roles: impl IntoIterator<Item = impl Into<Identifier>>,
    ) -> impl Future<Output = Result<bool>> + Send {
        let roles: Vec<Identifier> = roles.into_iter().map(Into::into).collect();
        async move {
            registrar()
                .await?
                .for_model(self)?
                .has_any_role(roles)
                .await
        }
    }

    /// Check every role, returning true for an empty input.
    fn has_all_roles(
        &self,
        roles: impl IntoIterator<Item = impl Into<Identifier>>,
    ) -> impl Future<Output = Result<bool>> + Send {
        let roles: Vec<Identifier> = roles.into_iter().map(Into::into).collect();
        async move {
            registrar()
                .await?
                .for_model(self)?
                .has_all_roles(roles)
                .await
        }
    }

    /// Load assigned role names in primary-key order.
    fn get_role_names(&self) -> impl Future<Output = Result<Vec<String>>> + Send {
        async move { registrar().await?.for_model(self)?.get_role_names().await }
    }

    /// Attach a persisted role idempotently.
    fn assign_role(&self, role: impl Into<Identifier>) -> impl Future<Output = Result<()>> + Send {
        let role = role.into();
        async move { registrar().await?.for_model(self)?.assign_role(role).await }
    }

    /// Detach a persisted role, leaving other roles untouched.
    fn remove_role(&self, role: impl Into<Identifier>) -> impl Future<Output = Result<()>> + Send {
        let role = role.into();
        async move { registrar().await?.for_model(self)?.remove_role(role).await }
    }

    /// Atomically replace the account's roles in the default guard.
    fn sync_roles(
        &self,
        roles: impl IntoIterator<Item = impl Into<Identifier>>,
    ) -> impl Future<Output = Result<()>> + Send {
        let roles: Vec<Identifier> = roles.into_iter().map(Into::into).collect();
        async move { registrar().await?.for_model(self)?.sync_roles(roles).await }
    }

    /// Check direct or inherited grants. Unknown exact permissions error.
    fn has_permission_to(
        &self,
        permission: impl Into<Identifier>,
    ) -> impl Future<Output = Result<bool>> + Send {
        let permission = permission.into();
        async move {
            registrar()
                .await?
                .for_model(self)?
                .has_permission_to(permission)
                .await
        }
    }

    /// Check direct or inherited grants. Unknown permissions deny.
    fn check_permission_to(
        &self,
        permission: impl Into<Identifier>,
    ) -> impl Future<Output = Result<bool>> + Send {
        let permission = permission.into();
        async move {
            registrar()
                .await?
                .for_model(self)?
                .check_permission_to(permission)
                .await
        }
    }

    /// Check any direct or inherited permission. Unknown names deny.
    fn has_any_permission(
        &self,
        permissions: impl IntoIterator<Item = impl Into<Identifier>>,
    ) -> impl Future<Output = Result<bool>> + Send {
        let permissions: Vec<Identifier> = permissions.into_iter().map(Into::into).collect();
        async move {
            registrar()
                .await?
                .for_model(self)?
                .has_any_permission(permissions)
                .await
        }
    }

    /// Check all direct or inherited permissions. Unknown names deny.
    fn has_all_permissions(
        &self,
        permissions: impl IntoIterator<Item = impl Into<Identifier>>,
    ) -> impl Future<Output = Result<bool>> + Send {
        let permissions: Vec<Identifier> = permissions.into_iter().map(Into::into).collect();
        async move {
            registrar()
                .await?
                .for_model(self)?
                .has_all_permissions(permissions)
                .await
        }
    }

    /// Check a direct grant only. Unknown permissions error.
    fn has_direct_permission(
        &self,
        permission: impl Into<Identifier>,
    ) -> impl Future<Output = Result<bool>> + Send {
        let permission = permission.into();
        async move {
            registrar()
                .await?
                .for_model(self)?
                .has_direct_permission(permission)
                .await
        }
    }

    /// Attach a direct permission idempotently.
    fn give_permission_to(
        &self,
        permission: impl Into<Identifier>,
    ) -> impl Future<Output = Result<()>> + Send {
        let permission = permission.into();
        async move {
            registrar()
                .await?
                .for_model(self)?
                .give_permission_to(permission)
                .await
        }
    }

    /// Detach a direct grant without changing role-inherited permissions.
    fn revoke_permission_to(
        &self,
        permission: impl Into<Identifier>,
    ) -> impl Future<Output = Result<()>> + Send {
        let permission = permission.into();
        async move {
            registrar()
                .await?
                .for_model(self)?
                .revoke_permission_to(permission)
                .await
        }
    }

    /// Atomically replace direct permissions. Role-inherited grants remain untouched.
    fn sync_permissions(
        &self,
        permissions: impl IntoIterator<Item = impl Into<Identifier>>,
    ) -> impl Future<Output = Result<()>> + Send {
        let permissions: Vec<Identifier> = permissions.into_iter().map(Into::into).collect();
        async move {
            registrar()
                .await?
                .for_model(self)?
                .sync_permissions(permissions)
                .await
        }
    }

    /// Load the union of direct and inherited grants in primary-key order.
    fn get_all_permissions(&self) -> impl Future<Output = Result<Vec<Permission>>> + Send {
        async move {
            registrar()
                .await?
                .for_model(self)?
                .get_all_permissions()
                .await
        }
    }

    /// Names of directly assigned permissions, excluding those inherited through roles.
    fn get_permission_names(&self) -> impl Future<Output = Result<Vec<String>>> + Send {
        async move {
            registrar()
                .await?
                .for_model(self)?
                .get_permission_names()
                .await
        }
    }
}

impl<M: Model + Authenticatable> HasRoles for M where M::Id: ToString {}
