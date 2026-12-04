use crate::{Registrar, Role, RoleModel, Subject};
use laravel::{
    auth::{Ability, Access, Authenticatable},
    model::Model,
};
use std::marker::PhantomData;

/// A Laravel ability backed by a direct or inherited permission.
///
/// Pass it to `can`, `authorize` or `request.authorize`. It resolves the application's
/// `Registrar<R>` and runs its [`before`](Registrar::before) callback first, like PHP's gate.
#[derive(Debug)]
#[must_use]
pub struct PermissionTo<'a, R: RoleModel = Role> {
    permission: &'a str,
    guard: Option<&'a str>,
    team: Option<&'a str>,
    model: PhantomData<fn() -> R>,
}

impl<R: RoleModel> Clone for PermissionTo<'_, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R: RoleModel> Copy for PermissionTo<'_, R> {}

/// Check a permission through the application's default `PermissionRegistrar`.
pub fn permission_to(permission: &str) -> PermissionTo<'_> {
    PermissionTo::new(permission)
}

impl<'a, R: RoleModel> PermissionTo<'a, R> {
    /// Check a permission in the registrar's default guard and the global team context.
    pub fn new(permission: &'a str) -> Self {
        Self {
            permission,
            guard: None,
            team: None,
            model: PhantomData,
        }
    }

    /// Selects a permission namespace, not a Laravel authentication guard.
    pub fn guard(mut self, guard: &'a str) -> Self {
        self.guard = Some(guard);
        self
    }

    /// Use only a team the application has validated for this user.
    pub fn team(mut self, team: &'a str) -> Self {
        self.team = Some(team);
        self
    }
}

impl<U, R> Ability<U, (), ()> for PermissionTo<'_, R>
where
    U: Model + Authenticatable,
    U::Id: ToString,
    R: RoleModel,
{
    async fn check(self, user: Option<&U>, _args: ()) -> laravel::Result<Access> {
        let Some(user) = user else {
            return Ok(false.into());
        };
        let registrar = laravel::resolve::<Registrar<R>>().await?;
        let mut subject = Subject::for_model(
            user,
            self.guard.unwrap_or(&registrar.config().default_guard),
        );
        subject.team_id = self.team.map(str::to_owned);
        Ok(registrar.user(subject)?.can(self.permission).await?.into())
    }
}
