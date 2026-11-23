---
title: Defining a Super-Admin
weight: 8
---

We strongly recommend that a Super-Admin be handled by setting a gate `before` or `after` rule which checks for the desired role.

Then you can implement the best-practice of primarily using permission-based controls throughout your app, without always having to check for "is this a super-admin" everywhere. **Best not to use role-checking (ie: `has_role`) (except here in Gate/Policy rules) when you have Super Admin features like this.**

## Gate::before/Policy::before vs HasPermissionTo / HasAnyPermission / HasDirectPermission / HasAllPermissions

IMPORTANT:
The gate's `before` is the best approach for Super-Admin functionality, and aligns well with the described "Best Practices" of using roles as a way of grouping permissions, and assigning that access to Users. Use `PermissionGate::can` to get the Super response.

### HasPermissionTo, HasAllPermissions, HasAnyPermission, HasDirectPermission

Calls to this package's internal API which bypass the gate (such as a direct call to `has_permission_to`) will not go through the gate, and thus will not get the Super response, unless you have actually added that specific permission to the Super-Admin role.

The only reason for giving specific permissions to a Super-Admin role is if you intend to call the `has` methods directly instead of the gate's `can` methods.

## `Gate::before`

If you want a "Super Admin" role to respond `true` to all permissions, without needing to assign all those permissions to a role:

```rust
# use spatie_permission::{PermissionGate, PermissionRegistrar};
# use std::sync::Arc;
# fn gate(registrar: Arc<PermissionRegistrar>) -> PermissionGate {
# let permissions = registrar.clone();
    PermissionGate::new(registrar, "User").before(Arc::new(move |user, _ability, _resource| {
        Ok(if permissions.user(user.clone())?.has_role("Super Admin")? {
            Some(true)
        } else {
            None
        })
    }))
# }
```

NOTE: `before` rules need to return `None` rather than `Some(false)`, else it will interfere with normal policy operation. `Some(false)` explicitly denies the ability.

## Policy `before()`

If you aren't using the gate's `before` as described above, you could alternatively grant super-admin control by checking the role in individual policy implementations. Implement the framework's `Gate` contract and supply it through `PermissionGate::policies`.

```rust
use spatie_permission::{Result, User};

fn before(user: &User<'_>, _ability: &str) -> Result<Option<bool>> {
    if user.has_role("Super Admin")? {
        return Ok(Some(true));
    }

    Ok(None)
}
```

## `Gate::after`

Alternatively you might want to move the Super Admin check to the `after` phase instead, particularly if your Super Admin shouldn't be allowed to do things your app doesn't want "anyone" to do, such as writing more than 1 review, or bypassing unsubscribe rules, etc.

The following code snippet is inspired from [Freek's blog article](https://freek.dev/1325-when-to-use-gateafter-in-laravel) where this topic is discussed further.

```rust
# use spatie_permission::{PermissionGate, PermissionRegistrar};
# use std::sync::Arc;
# fn gate(registrar: Arc<PermissionRegistrar>) -> PermissionGate {
# let permissions = registrar.clone();
    PermissionGate::new(registrar, "User").after(Arc::new(move |user, _ability, _resource, _result| {
        Ok(Some(permissions.user(user.clone())?.has_role("Super Admin")?))
    }))
# }
```

An `after` callback runs even when a decision has already been made, but its return value only fills an undecided result. It cannot override `Some(false)` or `Some(true)` from a `before` callback, a permission grant or a policy. The framework's `Gate::raw` preserves `None` for undefined abilities; gates implementing only `allows` make an explicit boolean decision.
