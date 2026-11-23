---
title: Using multiple guards
weight: 9
---

When using the default `web` guard all of the core methods of this package will work out of the box, with no extra configuration required.

However, when using multiple guards they will act like namespaces for your permissions and roles: Every guard has its own set of permissions and roles that can be assigned to its user model.

## The Downside To Multiple Guards

Note that this package requires you to register a permission name (same for roles) for each guard you want to authenticate with. So, "edit-article" would have to be created multiple times for each guard your app uses. An error will be returned if you try to look up a non-existing permission+guard combination. Same for roles.

## Forcing Use Of A Single Guard

If your app structure does NOT differentiate between guards when it comes to roles/permissions, (ie: if ALL your roles/permissions are the SAME for ALL guards), you can override `default_guard_name` on your User model, and specify your desired guard. Then you only need to create roles/permissions for that single guard, not duplicating them. The example here sets it to `web`, but use whatever your application's default is:

```rust
# use spatie_permission::Authenticatable;
# #[derive(serde::Serialize, serde::Deserialize)] struct User { id: Option<i64> }
# impl spatie_laravel_contracts::database::Model for User { const TABLE: &'static str = "users"; fn id(&self) -> Option<i64> { self.id } fn set_id(&mut self, id: i64) { self.id = Some(id); } }
impl Authenticatable for User {
# const MODEL_TYPE: &'static str = "User";
    fn guard_name_property(&self) -> Option<Vec<String>> { Some(vec!["web".into()]) }
    fn default_guard_name(&self) -> Option<String> { Some("web".into()) }
}
```

## Using permissions and roles with multiple guards

When creating new permissions and roles, specify the guard. When converting an application model with `registrar.for_model(&user)`, the configured default guard is preferred if allowed, otherwise the first matching guard/provider is used.

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar) -> Result<()> {
// Create a manager role for users authenticating with the admin guard:
let role = registrar.create_role("manager", "admin", None)?;

// Define a `publish articles` permission for the admin users belonging to the admin guard
let permission = registrar.create_permission("publish articles", "admin")?;

// Define a *different* `publish articles` permission for the regular users belonging to the web guard
let permission = registrar.create_permission("publish articles", "web")?;
# Ok(())
# }
```

To check if a user has permission for a specific guard:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.has_permission_to_on("publish articles", "admin")?;
# Ok(())
# }
```

> **Note**: When determining whether a role/permission is valid on a given model, `for_model` checks the first matching source in this order:
- first the `guard_names()` method if it returns a list;
- then `guard_name_property()` if it returns a list;
- then the ordered guard/provider combinations in `PermissionConfig::guards` matching the model's `MODEL_TYPE`;
- then `PermissionConfig::default_guard`.

## Assigning permissions and roles to guard users

You can use the same core methods to assign permissions and roles to users; just make sure the `guard_name` on the permission or role matches the guard of the user, otherwise a `GuardDoesNotMatch` or `Role/PermissionDoesNotExist` error will be returned.

If your User is able to consume multiple roles or permissions from different guards, make sure `guard_name_property()` or `guard_names()` returns all allowed guards as an array:

```rust
# use spatie_permission::Authenticatable;
# #[derive(serde::Serialize, serde::Deserialize)] struct User { id: Option<i64> }
# impl spatie_laravel_contracts::database::Model for User { const TABLE: &'static str = "users"; fn id(&self) -> Option<i64> { self.id } fn set_id(&mut self, id: i64) { self.id = Some(id); } }
# impl Authenticatable for User { const MODEL_TYPE: &'static str = "User";
fn guard_name_property(&self) -> Option<Vec<String>> { Some(vec!["web".into(), "admin".into()]) }
# }
```
or
```rust
# use spatie_permission::Authenticatable;
# #[derive(serde::Serialize, serde::Deserialize)] struct User { id: Option<i64> }
# impl spatie_laravel_contracts::database::Model for User { const TABLE: &'static str = "users"; fn id(&self) -> Option<i64> { self.id } fn set_id(&mut self, id: i64) { self.id = Some(id); } }
# impl Authenticatable for User { const MODEL_TYPE: &'static str = "User";
fn guard_names(&self) -> Option<Vec<String>> { Some(vec!["web".into(), "admin".into()]) }
# }
```

Model inputs carry their guard. Name inputs use the selected guard; use `user.for_guard("admin")?` to change it explicitly. Mixed-guard assignment is atomic. Synchronizing one guard does not remove another guard's assignments unless that guard is explicitly included.

## Using blade directives with multiple guards

You can use all of the blade directives offered by this package by passing in the guard you wish to use as the second argument to the directive:

```blade
@role('super-admin', 'admin')
    I am a super-admin!
@else
    I am not a super-admin...
@endrole
```
