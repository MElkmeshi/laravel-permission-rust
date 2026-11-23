---
title: Introduction
weight: 1
---

This package allows you to manage user permissions and roles in a database.

Think of a `Permission` as a specific ability or capability your app checks for, such as `edit articles`. Think of a `Role` as a named group of permissions that can be assigned to users or other models.

Once installed you can do stuff like this:

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>, role: &RolePermissions<'_>) -> Result<()> {
// Adding permissions to a user
user.give_permission_to("edit articles")?;

// Adding permissions via a role
user.assign_role("writer")?;

role.give_permission_to("edit articles")?;
# Ok(())
# }
```

If you're using multiple guards we've got you covered as well. Every guard will have its own set of permissions and roles that can be assigned to the guard's users. Read about it in the [using multiple guards](basic-usage/multiple-guards.md) section.

Because permissions can be registered on the framework's gate, you can check if a user has a permission with `can`:

```rust
# use spatie_permission::*;
# fn example(gate: &PermissionGate, user: &User<'_>) -> Result<()> {
gate.can(user.subject(), "edit articles", &serde_json::Value::Null)?;
# Ok(())
# }
```

and [Blade directives](basic-usage/blade-directives.md):

```blade
@can('edit articles')
...
@endcan
```
