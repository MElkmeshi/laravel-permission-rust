---
title: Basic Usage
weight: 1
---

## Add The Trait

First, implement the `Authenticatable` trait for your `User` model(s):

```rust
# #[derive(serde::Serialize, serde::Deserialize)]
# struct User { id: Option<i64> }
# impl spatie_laravel_contracts::database::Model for User {
# const TABLE: &'static str = "users";
# fn id(&self) -> Option<i64> { self.id }
# fn set_id(&mut self, id: i64) { self.id = Some(id); }
# }
use spatie_permission::Authenticatable;

impl Authenticatable for User {
    const MODEL_TYPE: &'static str = "User";
}
```

## Create Roles and Permissions

This package allows for users to be associated with permissions and roles. A permission is a specific ability or capability, and a role is a named group of permissions.
A `Role` and a `Permission` are regular framework models. They require a `name` and can be created like this:

```rust
# use spatie_permission::{PermissionRegistrar, Result};
# fn example(registrar: &PermissionRegistrar) -> Result<()> {
use spatie_permission::Role;
use spatie_permission::Permission;

let role = registrar.create_role("writer", "web", None)?;
let permission = registrar.create_permission("edit articles", "web")?;
# Ok(()) }
```

## Assign A Permission To A Role

A permission can be assigned to a role using either of these methods:

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar, role: &Role, permission: &Permission) -> Result<()> {
registrar.role(role)?.give_permission_to(permission)?;
registrar.permission(permission, None)?.assign_role(role)?;
# Ok(())
# }
```

## Sync Permissions To A Role

Multiple permissions can be synced to a role using either of these methods:

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar, role: &Role, permission: &Permission, permissions: &[Permission], roles: &[Role]) -> Result<()> {
registrar.role(role)?.sync_permissions(permissions.iter())?;
registrar.permission(permission, None)?.sync_roles(roles.iter())?;
# Ok(())
# }
```

## Remove Permission From A Role

A permission can be removed from a role using either of these methods:

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar, role: &Role, permission: &Permission) -> Result<()> {
registrar.role(role)?.revoke_permission_to(permission)?;
registrar.permission(permission, None)?.remove_role(role)?;
# Ok(())
# }
```

## Guard Name

If you're using multiple guards then the `guard_name` attribute must be set as well. Read about it in the [using multiple guards](multiple-guards.md) documentation.

## Get Permissions For A User

The user handle adds relationships to your models, which can be accessed directly or used as a base query:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
let permission_names = user.get_permission_names()?;
let permissions = user.get_direct_permissions()?;

let permissions = user.get_direct_permissions()?;
let permissions = user.get_permissions_via_roles()?;
let permissions = user.get_all_permissions()?;

let roles = user.get_role_names()?;
# Ok(())
# }
```

## Scopes

The registrar adds `query_role` scopes to your models to scope the query to certain roles or permissions:

```rust
# use spatie_permission::*;
# use spatie_laravel_contracts::database::{Model, Query};
# fn example<User: Model>(registrar: &PermissionRegistrar, scope: &Scope<'_>) -> Result<()> {
let users = registrar.query_role::<User>(scope, &["writer".into()], false, &Query::default())?;
let non_editors = registrar.query_role::<User>(scope, &["editor".into()], true, &Query::default())?;
# Ok(()) }
```

The role scopes can accept strings, `Role` objects or collections through `Identifier`.

The registrar also adds scopes to only get users that have or don't have a certain permission.

```rust
# use spatie_permission::*;
# use spatie_laravel_contracts::database::{Model, Query};
# fn example<User: Model>(registrar: &PermissionRegistrar, scope: &Scope<'_>) -> Result<()> {
let users = registrar.query_permission::<User>(scope, &["edit articles".into()], false, &Query::default())?;
let users_who_cannot_edit_articles = registrar.query_permission::<User>(scope, &["edit articles".into()], true, &Query::default())?;
# Ok(()) }
```

The scope can accept strings, `Permission` objects or collections through `Identifier`. Filtering, relationship existence checks and pagination run in the database. `Scope` supplies the model's morph type, guard and optional team.

## Eloquent Calls

Since Role and Permission models implement the framework's `Model` contract, basic model calls can be used as well:

```rust
# use spatie_permission::*;
# use spatie_laravel_contracts::database::{Model, Query, Predicate};
# fn example<User: Model>(registrar: &PermissionRegistrar, scope: &Scope<'_>) -> Result<()> {
let all_users_with_all_their_roles = registrar.models_with_relations::<User>(scope, &Query::default())?;
let all_users_with_all_their_direct_permissions = registrar.models_with_relations::<User>(scope, &Query::default())?;
let all_roles_in_database: Vec<_> = registrar.roles()?.into_iter().map(|role| role.name).collect();
let users_without_any_roles = registrar.query_without_roles::<User>(scope, &Query::default())?;
let all_roles_except_a_and_b = registrar.query_models::<Role>(&Query {
    predicate: Some(Predicate::Not(Box::new(Predicate::Any(vec![
        Predicate::Equal("name".into(), "role A".into()),
        Predicate::Equal("name".into(), "role B".into()),
    ])))),
    ..Query::default()
})?;
# Ok(()) }
```

## Counting Users Having A Role

One way to count all users who have a certain role is by filtering the collection of all Users with their Roles:

```rust
# use spatie_permission::*;
# use spatie_laravel_contracts::database::{Model, Query};
# fn example<User: Model>(registrar: &PermissionRegistrar, scope: &Scope<'_>) -> Result<()> {
let managers_count = registrar.models_with_relations::<User>(scope, &Query::default())?
    .into_iter().filter(|user| user.roles.iter().any(|role| role.name == "Manager")).count();
# Ok(()) }
```
