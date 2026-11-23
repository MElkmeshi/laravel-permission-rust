---
title: Direct Permissions
weight: 2
---

## Best Practice

INSTEAD OF DIRECT PERMISSIONS, it is better to assign permissions to Roles, and then assign Roles to Users.

See the [Roles vs Permissions](../best-practices/roles-vs-permissions.md) section of the docs for a deeper explanation.

HOWEVER, If you have reason to directly assign individual permissions to specific users (instead of to roles which are assigned to those users), you can do that as well:

## Direct Permissions to Users

### Giving/Revoking direct permissions

A permission can be given to any user:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.give_permission_to("edit articles")?;

// You can also give multiple permissions at once
user.give_permissions_to(["edit articles", "delete articles"])?;

// You may also pass a vector
user.give_permissions_to(vec!["edit articles", "delete articles"])?;
# Ok(())
# }
```

A permission can be revoked from a user:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.revoke_permission_to("edit articles")?;
# Ok(())
# }
```

Or revoke & add new permissions in one go:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.sync_permissions(["edit articles", "delete articles"])?;
# Ok(())
# }
```

## Checking Direct Permissions

Like all permissions assigned via roles, you can check if a user has a permission by using the gate's `can` function. This will also allow you to use Super-Admin features provided by the gate:

```rust
# use spatie_permission::*;
# fn example(gate: &PermissionGate, user: &User<'_>) -> Result<()> {
gate.can(user.subject(), "edit articles", &serde_json::Value::Null)?;
# Ok(())
# }
```

> NOTE: The following `has_permission_to`, `has_any_permission`, `has_all_permissions` functions do not support Super-Admin functionality. Use the gate instead.

You can check if a user has a permission:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.has_permission_to("edit articles")?;
# Ok(())
# }
```

Or you may pass an integer representing the permission id. Strings always represent names, including numeric strings:

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar, user: &User<'_>, some_permission: &Permission) -> Result<()> {
user.has_permission_to("1")?;
user.has_permission_to(registrar.find_permission(1_i64, "web")?.id.unwrap())?;
user.has_permission_to(some_permission.id.unwrap())?;
# Ok(())
# }
```

You can check if a user has Any of an array of permissions:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.has_any_permission(["edit articles", "publish articles", "unpublish articles"])?;
# Ok(())
# }
```

...or if a user has All of an array of permissions:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.has_all_permissions(["edit articles", "publish articles", "unpublish articles"])?;
# Ok(())
# }
```

You may also pass integers to lookup by permission id:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
user.has_any_permission([Identifier::from("edit articles"), 1_i64.into(), 5_i64.into()])?;
# Ok(())
# }
```
