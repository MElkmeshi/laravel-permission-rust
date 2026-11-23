---
title: Extending
weight: 4
---

## Adding fields to your models

You can add your own migrations to make changes to the role/permission tables, as you would for adding/changing fields in any other tables in your project.

Following that, you can add any necessary logic for interacting with those fields into your custom/extended Models.

Here is an example of adding a 'description' field to your Permissions and Roles tables. Create `add_description_to_permissions_tables.rs`, then add the migration to your application's migration list:

```rust
# use spatie_laravel_contracts::database::{Column, ColumnType, Database, Migration};
# struct AddDescriptionToPermissionsTables;
# impl Migration for AddDescriptionToPermissionsTables {
# fn name(&self) -> &'static str { "add_description_to_permissions_tables" }
fn up(&self, database: &mut dyn Database) -> spatie_laravel_contracts::Result<()> {
    database.add_column("permissions", &Column {
        name: "description".into(), kind: ColumnType::Text, nullable: true,
    })?;
    database.add_column("roles", &Column {
        name: "description".into(), kind: ColumnType::Text, nullable: true,
    })?;
    Ok(())
}
# }
```

## Adding a description to roles and permissions

A common question is "how do I add a description for my roles or permissions?".

By default, a 'description' field is not included in this package, to keep the model memory usage low, because not every app has a need for displayed descriptions.

But you are free to add it yourself if you wish. You can use the example above. For a fresh database, include the field in `ModelOptions::columns` instead; `CreatePermissionTables` will create it with the other columns.

### Multiple Language Descriptions

If you need your 'description' to support multiple languages, store a translation key in your application metadata and use your application's language features.

## Extending User Models

Authorization features are available for models implementing `Authenticatable`. If you are creating your own User models and wish Authorization features to be available, implement this contract, then call `registrar.for_model(&user)` for authorization and assignment methods.

## Child User Models

Assignments are polymorphic. If a child model should use its parent's permissions instead of independent assignments, use the parent's morph type in `Authenticatable`:

```rust
# use spatie_permission::Authenticatable;
# #[derive(serde::Serialize, serde::Deserialize)] struct User { id: Option<i64> }
# impl spatie_laravel_contracts::database::Model for User { const TABLE: &'static str = "users"; fn id(&self) -> Option<i64> { self.id } fn set_id(&mut self, id: i64) { self.id = Some(id); } }
impl Authenticatable for User {
    const MODEL_TYPE: &'static str = "users";
}
```

This is useful only if you're willing to give up the child's independence for roles/permissions.

## Extending Role and Permission Models

If you are extending or replacing the role/permission models, you will need to specify your new models in `PermissionConfig` using `with_role_model::<Role>()` and `with_permission_model::<Permission>()`.

Note the following requirements when extending/replacing the models:

### Extending

Rust uses composition rather than inheritance. Your Role or Permission model must implement the framework's `Model` and the package's `RoleModel` or `PermissionModel` contract. You can flatten the built-in model to retain its fields:

```rust
use spatie_permission::{Role as SpatieRole, RoleModel};
# use spatie_laravel_contracts::database::Model;

#[derive(serde::Serialize, serde::Deserialize)]
struct Role {
    #[serde(flatten)]
    role: SpatieRole,
    // You might set a guard name or override other model options.
}
# impl Model for Role { const TABLE: &'static str = "roles"; fn id(&self) -> Option<i64> { self.role.id.and_then(|key| key.integer()) } fn set_id(&mut self, id: i64) { self.role.id = Some(id.into()); } }

impl RoleModel for Role {}
```

Call `registrar.save_role(&mut role)` or `save_permission` to persist replacement models; `query_models::<Role>` returns them with their extra fields. Override `options()` for extra schema columns, defaults, equality global scopes, timestamps, soft deletes or a key type. Global scopes are applied to lookups, authorization snapshots and database queries. A separate registrar/cache namespace is required for each scoped tenant registry.

### Replacing

In MOST cases you will only compose the models as described above. To replace a model entirely, implement `Model` together with `RoleModel` or `PermissionModel`, preserving the name and guard columns (and team column for roles). Configure the replacement before running migrations.

### Tips

If you implement custom lookup methods, accept `impl Into<Identifier>` to resolve enum values:

```rust
# use spatie_permission::*;
fn find_by_name(registrar: &PermissionRegistrar, name: impl Into<Identifier>, guard_name: &str) -> Result<Role> {
    let name = name.into();
    registrar.find_role(name, guard_name, None)
}
```
