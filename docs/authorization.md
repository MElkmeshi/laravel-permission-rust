---
title: Authenticated routes and policies
weight: 4
---

# Authenticated routes and policies

Use Laravel's real `routing.web`, session provider and `Authenticate` middleware. The package
middleware asks the request for its authenticated model; it does not accept a user ID header.
This route example compiles with the same account model as the installation page:

```rust
use laravel::{Application, auth::{Authenticatable, Authenticate, RememberToken}, hash::PasswordHash, model::model};
use spatie_permission::{MiddlewareKind, PermissionMiddleware, PermissionRegistrar};
# #[model(table = "accounts")] #[derive(Authenticatable)]
# pub struct Account { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }

Application::configure().with_routing(|routing, _| {
    routing.web(|route| {
        route.middleware(Authenticate).group(|route| {
            route.get("/articles", || async { "Articles" }).middleware(
                PermissionMiddleware::<Account>::new(
                    PermissionRegistrar::default(), MiddlewareKind::Permission, ["edit articles"],
                )
            );
        });
    });
});
```

`Role`, `Permission` and `RoleOrPermission` are OR checks over their supplied names. An empty
list denies. Stack middleware to require several independent conditions. `.guard("api")`
selects the grant namespace, not authentication. `.team(17)` is a fixed, application-validated
route context; for dynamic teams, validate membership in application middleware and construct
the corresponding `Subject` in the handler/policy. Guests receive 401 unless the application's
native login-page configuration redirects them. Authenticated denials are 403.

Integrate permission checks in a typed policy method and let Laravel enforce its result:

```rust
use laravel::{auth::{Authenticatable, RememberToken, policy}, hash::PasswordHash, http::Request, model::model};
use spatie_permission::PermissionRegistrar;
# #[model(table = "accounts")] #[derive(Authenticatable)]
# pub struct Account { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken>, pub super_admin: bool }

pub struct ArticlePolicy;

#[policy]
impl ArticlePolicy {
    fn before(user: &Account) -> Option<bool> { user.super_admin.then_some(true) }

    pub async fn edit(user: &Account) -> laravel::Result<bool> {
        let registrar = laravel::resolve::<PermissionRegistrar>().await?;
        registrar.for_model(user)?.check_permission_to("edit articles").await
    }
}

async fn edit(request: Request) -> laravel::Result<&'static str> {
    request.authorize(ArticlePolicy::edit, ()).await?;
    Ok("Allowed")
}
```

Install the package provider as shown in the installation page. The policy's
`before` override applies only to that policy. The framework's `request.can`
and the user's `Authorizable::can` accept these same typed methods.

## Permission abilities and a super-admin

`permission_to(name)` is a Laravel ability for permissions, like PHP's gate integration. Pass it
to `can`, `authorize` or `request.authorize` without writing a policy method. It resolves the
application's `PermissionRegistrar`; use `PermissionTo::<TeamRole>::new(name)` for other models,
and `.guard(...)` or `.team(...)` to select the grant context. Guests and unknown permissions deny.

Laravel Rust has no global gate, so register PHP's `Gate::before` super-admin rule on the
registrar. `Some(true)` allows, `Some(false)` denies and `None` checks the grants:

```rust
use laravel::auth::{Authenticatable, Authorizable, RememberToken};
use laravel::{hash::PasswordHash, model::model};
use spatie_permission::{PermissionConfig, PermissionRegistrar, Subject, permission_to};
# #[model(table = "accounts")] #[derive(Authenticatable)]
# pub struct Account { pub id: i64, pub email: String, #[serde(skip)] pub password: PasswordHash, #[serde(skip)] pub remember_token: Option<RememberToken> }

fn registrar(config: PermissionConfig) -> laravel::Result<PermissionRegistrar> {
    Ok(PermissionRegistrar::new(config)?.before(|subject: Subject| async move {
        let registrar = laravel::resolve::<PermissionRegistrar>().await?;
        let super_admin = registrar.user(subject)?.has_role("Super Admin").await?;
        Ok(super_admin.then_some(true))
    }))
}

async fn publish(account: &Account) -> laravel::Result<&'static str> {
    account.authorize(permission_to("publish articles"), ()).await?;
    Ok("Published")
}
```

Bind that registrar with `.with_services(|services| { services.instance(...); })`, which replaces
the provider's registrar, and pass a registrar with the same callback to permission middleware.
The callback runs for `permission_to`, `User::can` and the `Permission` and `RoleOrPermission`
middleware, like PHP's `can` and `canAny`. `has_permission_to`, `check_permission_to`, role
predicates and `Role` middleware remain exact grant checks.

The callback receives the subject, including its guard and team, but not the permission name.
It does not run for guests or unrelated Laravel policies. Use a policy's own `before` method
when an override depends on that policy or its ability name. Callback and database errors
propagate rather than becoming permission denials.

Required role/permission names are hidden in middleware errors by default. Opt in using
`display_role_in_exception` or `display_permission_in_exception`. `RoleOrPermission` requires
both flags before revealing its shared list, so enabling one never discloses the other kind.

Use native policies, `RequestGuard`/`Authenticate::via`, and explicitly computed template data
to authorize requests and render controls. Applications may attach native queued listeners
to package assignment events.
