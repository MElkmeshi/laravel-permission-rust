---
title: Enums
weight: 4
---

## Enum Prerequisites

Rust enums do not have PHP's implicit `BackedEnum` interface. Implement `From<YourEnum> for Identifier` to pass your enum to assignment and checking methods. Creation methods take a name string.

## Code Requirements

You can create your Enum object for use with Roles and/or Permissions. You will probably create separate Enums for Roles and for Permissions, although if your application needs are simple you might choose a single Enum for both.

Usually the list of application Roles is much shorter than the list of Permissions, so having separate objects for them can make them easier to manage.

Here is an example Enum for Roles. You would do similarly for Permissions.

```rust
use spatie_permission::Identifier;

enum RolesEnum { Writer, Editor, UserManager }

impl RolesEnum {
    fn value(&self) -> &'static str {
        match self {
            Self::Writer => "writer",
            Self::Editor => "editor",
            Self::UserManager => "user-manager",
        }
    }
    fn label(&self) -> &'static str {
        match self {
            Self::Writer => "Writers",
            Self::Editor => "Editors",
            Self::UserManager => "User Managers",
        }
    }
}

impl From<RolesEnum> for Identifier {
    fn from(role: RolesEnum) -> Self { role.value().into() }
}
```

## Creating Roles/Permissions using Enums

Pass `RolesEnum::Writer.value()` to `create_role`, `find_role`, or `find_or_create_role`. Use the permission enum's name in the corresponding permission methods.

```rust
# use spatie_permission::*;
# enum RolesEnum { Writer }
# impl RolesEnum { fn value(&self) -> &'static str { "writer" } }
# enum PermissionsEnum { EditPosts }
# impl PermissionsEnum { fn value(&self) -> &'static str { "edit posts" } }
# impl From<RolesEnum> for Identifier { fn from(role: RolesEnum) -> Self { role.value().into() } }
# impl From<PermissionsEnum> for Identifier { fn from(permission: PermissionsEnum) -> Self { permission.value().into() } }
# fn example(registrar: &PermissionRegistrar) -> Result<()> {
let role = registrar.create_role(RolesEnum::Writer.value(), "web", None)?;
let role = registrar.find_role(RolesEnum::Writer, "web", None)?;
let role = registrar.find_or_create_role(RolesEnum::Writer.value(), "web", None)?;

let permission = registrar.create_permission(PermissionsEnum::EditPosts.value(), "web")?;
let permission = registrar.find_permission(PermissionsEnum::EditPosts, "web")?;
let permission = registrar.find_or_create_permission(PermissionsEnum::EditPosts.value(), "web")?;
# Ok(()) }
```

### Authorizing using Enums

In your application code, when checking for authorization using features of this package, you can use the enum directly in most cases, without passing `.value()` to convert to a string.

There may occasionally be times where you will need to manually fall back to adding `.value()` when using features that expect `&str`, including the gate and middleware constructor.

Examples:

```rust
# use spatie_permission::*;
# enum PermissionsEnum { ViewPosts }
# impl PermissionsEnum { fn value(&self) -> &'static str { "view posts" } }
# impl From<PermissionsEnum> for Identifier { fn from(permission: PermissionsEnum) -> Self { permission.value().into() } }
# fn example(user: &User<'_>) -> Result<()> {
// the following are identical because has_permission_to supports Identifier conversion:
user.has_permission_to(PermissionsEnum::ViewPosts)?;
user.has_permission_to(PermissionsEnum::ViewPosts.value())?;
user.has_permission_to(Identifier::from(PermissionsEnum::ViewPosts))?;
# Ok(()) }
```

For templates, pass the enum's string value in the template context, then use `@can($permission)`.

## Package methods supporting BackedEnums:

All methods taking `impl Into<Identifier>` accept enums with this conversion. Iterable methods accept iterators of the enum:

```rust
# use spatie_permission::*;
# enum RolesEnum { Writer, Editor, Manager }
# impl RolesEnum { fn value(&self) -> &'static str { match self { Self::Writer => "writer", Self::Editor => "editor", Self::Manager => "manager" } } }
# enum PermissionsEnum { EditPosts, ViewPosts }
# impl PermissionsEnum { fn value(&self) -> &'static str { match self { Self::EditPosts => "edit posts", Self::ViewPosts => "view posts" } } }
# impl From<RolesEnum> for Identifier { fn from(role: RolesEnum) -> Self { role.value().into() } }
# impl From<PermissionsEnum> for Identifier { fn from(permission: PermissionsEnum) -> Self { permission.value().into() } }
# fn example(registrar: &PermissionRegistrar, user: &User<'_>, role: &RolePermissions<'_>) -> Result<()> {
// Creating
registrar.create_role(RolesEnum::Writer.value(), "web", None)?;
registrar.find_role(RolesEnum::Writer, "web", None)?;
registrar.find_or_create_role(RolesEnum::Writer.value(), "web", None)?;

registrar.create_permission(PermissionsEnum::EditPosts.value(), "web")?;
registrar.find_permission(PermissionsEnum::EditPosts, "web")?;
registrar.find_or_create_permission(PermissionsEnum::EditPosts.value(), "web")?;

user.assign_role(RolesEnum::Writer)?;
user.remove_role(RolesEnum::Editor)?;

role.give_permission_to(PermissionsEnum::EditPosts)?;
role.revoke_permission_to(PermissionsEnum::EditPosts)?;

user.give_permission_to(PermissionsEnum::EditPosts)?;
user.revoke_permission_to(PermissionsEnum::EditPosts)?;

user.has_permission_to(PermissionsEnum::EditPosts)?;
user.has_any_permission([PermissionsEnum::EditPosts, PermissionsEnum::ViewPosts])?;
user.has_direct_permission(PermissionsEnum::EditPosts)?;

user.has_role(RolesEnum::Writer)?;
user.has_all_roles([RolesEnum::Writer, RolesEnum::Editor])?;
user.has_exact_roles([RolesEnum::Writer, RolesEnum::Editor, RolesEnum::Manager])?;
# Ok(()) }
```

Rust has no automatic reflection over an enum's variants; define that list in your application if you need it.
