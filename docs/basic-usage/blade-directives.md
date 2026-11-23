---
title: Blade directives
weight: 7
---

## Permissions

This package lets you use the `@can` directive to check if a user has a certain permission (whether you gave them that permission directly or if you granted it indirectly via a role):

```blade
@can('edit articles')
  //
@endcan
```
or check in application code:
```rust
# use spatie_permission::*;
# use spatie_laravel_contracts::{Gate, Principal};
# fn example(gate: &PermissionGate, user: &Principal, some_other_condition: bool) -> spatie_laravel_contracts::Result<()> {
if gate.allows(user, "edit articles", &serde_json::Value::Null)? && some_other_condition {
    //
}
# Ok(()) }
```

You can use `@can`, `@cannot`, `@canany`, and `@guest` to test for permission-related access.

When using a permission-name associated with permissions created in this package, you can use `@can('permission-name', 'guard_name')` if you need to check against a specific guard.

Example:
```blade
@can('edit articles', 'guard_name')
  //
@endcan
```

You can also use `@haspermission('permission-name')` or `@haspermission('permission-name', 'guard_name')` in similar fashion. With corresponding `@endhaspermission`.

There is no `@hasanypermission` directive: use `@canany` instead.

## Roles

As discussed in the Best Practices section of the docs, **it is strongly recommended to always use permission directives**, instead of role directives.

Additionally, if your reason for testing against Roles is for a Super-Admin, see the [Defining A Super-Admin](super-admin.md) section of the docs.

If you actually need to directly test for Roles, this package offers some Blade directives to verify whether the currently logged in user has all or any of a given list of roles.

Optionally you can pass in the `guard` that the check will be performed on as a second argument.

## Blade and Roles

Check for a specific role:
```blade
@role('writer')
    I am a writer!
@else
    I am not a writer...
@endrole
```
is the same as
```blade
@hasrole('writer')
    I am a writer!
@else
    I am not a writer...
@endhasrole
```
which is also the same as
```rust
# use spatie_permission::*;
# fn example(user: &User<'_>) -> Result<()> {
if user.has_role("writer")? {
    //
}
# Ok(()) }
```

Check for any role in a list:
```blade
@hasanyrole($collectionOfRoles)
    I have one or more of these roles!
@else
    I have none of these roles...
@endhasanyrole
// or
@hasanyrole('writer|admin')
    I am either a writer or an admin or both!
@else
    I have none of these roles...
@endhasanyrole
```
Check for all roles:

```blade
@hasallroles($collectionOfRoles)
    I have all of these roles!
@else
    I do not have all of these roles...
@endhasallroles
// or
@hasallroles('writer|admin')
    I am both a writer and an admin!
@else
    I do not have all of these roles...
@endhasallroles
```

Alternatively, `@unlessrole` gives the reverse for checking a singular role, like this:

```blade
@unlessrole('does not have this role')
    I do not have the role
@else
    I do have the role
@endunlessrole
```

You can also determine if a user has exactly all of a given list of roles:

```blade
@hasexactroles('writer|admin')
    I am both a writer and an admin and nothing else!
@else
    I do not have all of these roles or have more other roles...
@endhasexactroles
```

`PermissionServiceProvider` registers these directives with the framework's `Templates` service. Compile a template with `Templates::compile` and render it with the current request and a `TemplateContext`. Context variables such as `collectionOfRoles` contain a JSON array of role names. `@can` uses the application's gate, including policies for guests; `@haspermission` checks package permissions directly.
