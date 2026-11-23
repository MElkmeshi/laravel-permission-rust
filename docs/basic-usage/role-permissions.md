---
title: Using Permissions via Roles
weight: 3
---

## Assigning Roles

A role can be assigned to any user:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.assign_role("writer")?;

// You can also assign multiple roles at once
user.assign_roles(["writer", "admin"])?;
// or as a vector
user.assign_roles(vec!["writer", "admin"])?;
# Ok(())
# }
```

A role can be removed from a user:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.remove_role("writer")?;
# Ok(())
# }
```

Roles can also be synced:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
// All current roles in this guard and team will be replaced by the array given
user.sync_roles(["writer", "admin"])?;
# Ok(())
# }
```

## Assigning Models to a Role

Sometimes it is more convenient to work from the role's side, for example when building an admin screen that lists every user with a given role. The `assign_to_models`, `remove_from_models`, and `sync_models` methods on a role do the inverse of `assign_role`, `remove_role`, and `sync_roles`:

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar, user1: Subject, user2: Subject, user3: Subject) -> Result<()> {
let role = registrar.find_role("writer", "web", None)?;
# let role = registrar.role(&role)?;

// Give the role to two users at once.
role.assign_to_models(&[user1.clone(), user2.clone()])?;

// Remove it from one user.
role.remove_from_models(&[user1])?;

// Replace every model that currently has this role with a new set.
role.sync_models(&[user2, user3], None)?;
# Ok(())
# }
```

Each method accepts model identities. `assign_to_model_ids` also accepts an iterator of raw IDs:

```rust
# use spatie_permission::*;
# fn example(role: &RolePermissions<'_>, user: Subject, user1: Subject, user2: Subject, users: Vec<Subject>) -> Result<()> {
role.assign_to_models(&[user.clone()])?;                  // a single model
role.assign_to_model_ids([&user.id], None, None)?;        // a single ID
role.assign_to_model_ids([1, 2, 3], None, None)?;          // an array of IDs
role.assign_to_models(&users)?;                          // a collection
role.assign_to_models(&[user1, Subject::new("User", 5, "web"), user2])?; // mixed
# Ok(()) }
```

When you pass raw IDs, the package needs to know which model class they belong to. By default it uses the model registered for the role's guard (the same model authentication returns).

Pass the model type as the second argument:

```rust
# use spatie_permission::*;
# fn example(role: &RolePermissions<'_>) -> Result<()> {
role.assign_to_model_ids([1, 2, 3], Some("User"), None)?;
# Ok(()) }
```

Or set a default once in `PermissionConfig`:

```rust
# use spatie_permission::*;
let config = PermissionConfig {
    default_model: Some("User".into()),
    ..PermissionConfig::default()
};
```

If you need to assign the role to different model types in the same call, pass their identities. The role can be assigned to any model that implements `Authenticatable`, not just users:

```rust
# use spatie_permission::*;
# fn example(role: &RolePermissions<'_>, user: Subject, admin: Subject, api_client: Subject) -> Result<()> {
role.assign_to_models(&[user, admin, api_client])?;
# Ok(()) }
```

## Checking Roles

You can determine if a user has a certain role:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.has_role("writer")?;

// or at least one role from an array of roles:
user.has_any_role(["editor", "moderator"])?;
# Ok(()) }
```

You can also determine if a user has any of a given list of roles:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.has_any_role(["writer", "reader"])?;
// or
user.has_any_role(vec!["writer", "reader"])?;
# Ok(()) }
```

You can also determine if a user has all of a given list of roles:

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar, user: &User<'_>) -> Result<()> {
user.has_all_roles(registrar.roles()?.iter())?;
# Ok(()) }
```

You can also determine if a user has exactly all of a given list of roles:

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar, user: &User<'_>) -> Result<()> {
user.has_exact_roles(registrar.roles()?.iter())?;
# Ok(()) }
```

Role methods accept a name, integer ID, or `&Role`. Iterable methods accept arrays, vectors, or iterators of these values. For mixed values, use `Identifier`.

## Assigning Permissions to Roles

A permission can be given to a role:

```rust
# use spatie_permission::*;
# fn example(role: &RolePermissions<'_>) -> Result<()> {
role.give_permission_to("edit articles")?;
# Ok(()) }
```

You can determine if a role has a certain permission:

```rust
# use spatie_permission::*;
# fn example(role: &RolePermissions<'_>) -> Result<()> {
role.has_permission_to("edit articles")?;
# Ok(()) }
```

A permission can be revoked from a role:

```rust
# use spatie_permission::*;
# fn example(role: &RolePermissions<'_>) -> Result<()> {
role.revoke_permission_to("edit articles")?;
# Ok(()) }
```

Or revoke & add new permissions in one go:

```rust
# use spatie_permission::*;
# fn example(role: &RolePermissions<'_>) -> Result<()> {
role.sync_permissions(["edit articles", "delete articles"])?;
# Ok(())
# }
```

**NOTE: Permissions are inherited from roles automatically.**

## What Permissions Does A Role Have?

The `permissions()` method on any given role returns a vector with all the related permission objects:

```rust
# use spatie_permission::*;
# fn example(role: &RolePermissions<'_>) -> Result<()> {
// get collection
role.permissions()?;

// return only the permission names:
role.permissions()?.into_iter().map(|permission| permission.name).collect::<Vec<_>>();

// count the number of permissions assigned to a role
role.permissions()?.len();
// or
role.permissions()?.iter().count();
# Ok(())
# }
```

## Assigning Direct Permissions To A User

Additionally, individual permissions can be assigned to the user too.

For instance:

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar, user: &User<'_>) -> Result<()> {
let role = registrar.find_role("writer", "web", None)?;
registrar.role(&role)?.give_permission_to("edit articles")?;

user.assign_role("writer")?;

user.give_permission_to("delete articles")?;
# Ok(())
# }
```

In the above example, a role is given permission to edit articles and this role is assigned to a user.
Now the user can edit articles and additionally delete articles. The permission of 'delete articles' is the user's direct permission because it is assigned directly to them.
When we call `user.has_direct_permission("delete articles")?` it returns `true`, but `false` for `user.has_direct_permission("edit articles")?`.

This method is useful if one builds a form for setting permissions for roles and users in an application and wants to restrict or change inherited permissions of roles of the user, i.e. allowing to change only direct permissions of the user.

You can check if the user has a Specific or All or Any of a set of permissions directly assigned:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.has_direct_permission("edit articles")?;
user.has_all_direct_permissions(["edit articles", "delete articles"])?;
user.has_any_direct_permission(["create articles", "delete articles"])?;
# Ok(()) }
```

By following the previous example, `user.has_all_direct_permissions(["edit articles", "delete articles"])?` returns `false`, because the user does not have `edit articles` as a direct permission. `user.has_any_direct_permission(["create articles", "delete articles"])?` returns `true` because the user has one of the provided permissions.

You can examine all of these permissions:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
// Direct permissions
user.get_direct_permissions()?;

// Permissions inherited from the user's roles
user.get_permissions_via_roles()?;

// All permissions which apply on the user (inherited and direct)
user.get_all_permissions()?;
# Ok(())
# }
```

All these responses are vectors of `Permission` objects. In the example above, the first response contains `delete articles`, the second contains `edit articles`, and the third contains both.
