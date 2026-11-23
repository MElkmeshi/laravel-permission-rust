---
title: UUID/ULID
weight: 7
---

If you're using UUIDs (ULID, GUID, etc) for your User models or Role/Permission models there are a few considerations to note.

> NOTE: THIS IS NOT A FULL LESSON ON HOW TO IMPLEMENT UUIDs IN YOUR APP.

Since each UUID implementation approach is different, some of these may or may not benefit you. As always, your implementation may vary.

We use "uuid" in the examples below. Adapt for ULID or GUID as needed.

## Migrations

**User Models using UUIDs**

User identifiers are stored as text in both `model_has_permissions` and `model_has_roles`. No migration change is needed for user UUIDs. Both tables use the configured morph key.

**Roles and Permissions using UUIDS**

If you also want the roles and permissions to use a UUID for their `id` value, then you'll need to change the id fields accordingly, and manually set the primary key. Set these options before running the migration:

```rust
# use spatie_permission::*;
# let mut config = PermissionConfig::default();
config.permission_model.key_type = KeyType::Uuid;
config.column_names.permission_primary_key = "uuid".into();

config.role_model.key_type = KeyType::Uuid;
config.column_names.role_primary_key = "uuid".into();
```

The migration uses UUID text columns for both primary keys and all corresponding pivot foreign keys. Cascading foreign keys reference `uuid` rather than `id`. Use `KeyType::Ulid` instead for ULIDs.

## Configuration (OPTIONAL)

You might want to change the pivot table field name from `model_id` to `model_uuid`, just for semantic purposes. Set `column_names.model_morph_key`:

```rust
# use spatie_permission::*;
# let mut config = PermissionConfig::default();
config.column_names.model_morph_key = "model_uuid".into();
```

If you use custom models in your app, be sure to list those models in your configuration. See the Extending section of the documentation and the Models section below.

## Models

If you want all the role/permission objects to have a UUID instead of an integer, use custom Role and Permission models to set some specific properties. See the Extending section of the docs.

Examples:

Create new Role and Permission models, using the framework's UUID key type:

`src/role.rs`
```rust
use spatie_permission::{Uuid, Key, KeyType, RoleModel};
use spatie_laravel_contracts::database::Model;

#[derive(serde::Serialize, serde::Deserialize)]
struct Role {
    uuid: Option<Uuid>,
# name: String,
# guard_name: String,
# team_id: String,
}

impl Model for Role {
    const TABLE: &'static str = "roles";
    const PRIMARY_KEY: &'static str = "uuid";
    const KEY_TYPE: KeyType = KeyType::Uuid;
# fn id(&self) -> Option<i64> { None }
# fn set_id(&mut self, _: i64) { unreachable!("UUID model"); }
# fn key(&self) -> Option<Key> { self.uuid.map(Key::Uuid) }
# fn set_key(&mut self, key: Key) -> spatie_laravel_contracts::Result<()> { if let Key::Uuid(uuid) = key { self.uuid = Some(uuid); Ok(()) } else { Err(spatie_laravel_contracts::Error::Invalid("expected UUID".into())) } }
}
impl RoleModel for Role {}
```

`src/permission.rs`
```rust
use spatie_permission::{Uuid, Key, KeyType, PermissionModel};
use spatie_laravel_contracts::database::Model;

#[derive(serde::Serialize, serde::Deserialize)]
struct Permission {
    uuid: Option<Uuid>,
# name: String,
# guard_name: String,
}

impl Model for Permission {
    const TABLE: &'static str = "permissions";
    const PRIMARY_KEY: &'static str = "uuid";
    const KEY_TYPE: KeyType = KeyType::Uuid;
# fn id(&self) -> Option<i64> { None }
# fn set_id(&mut self, _: i64) { unreachable!("UUID model"); }
# fn key(&self) -> Option<Key> { self.uuid.map(Key::Uuid) }
# fn set_key(&mut self, key: Key) -> spatie_laravel_contracts::Result<()> { if let Key::Uuid(uuid) = key { self.uuid = Some(uuid); Ok(()) } else { Err(spatie_laravel_contracts::Error::Invalid("expected UUID".into())) } }
}
impl PermissionModel for Permission {}
```

And edit your configuration:

```rust
# use spatie_permission::{PermissionConfig, Uuid, Key, KeyType, RoleModel, PermissionModel};
# use spatie_laravel_contracts::database::Model;
# #[derive(serde::Serialize, serde::Deserialize)] struct Role { uuid: Option<Uuid>, name: String, guard_name: String, team_id: String }
# impl Model for Role {
# const TABLE: &'static str = "roles";
# const PRIMARY_KEY: &'static str = "uuid";
# const KEY_TYPE: KeyType = KeyType::Uuid;
# fn id(&self) -> Option<i64> { None }
# fn set_id(&mut self, _: i64) { unreachable!("UUID model"); }
# fn key(&self) -> Option<Key> { self.uuid.map(Key::Uuid) }
# fn set_key(&mut self, key: Key) -> spatie_laravel_contracts::Result<()> { if let Key::Uuid(uuid) = key { self.uuid = Some(uuid); Ok(()) } else { Err(spatie_laravel_contracts::Error::Invalid("expected UUID".into())) } }
# }
# impl RoleModel for Role {}
# #[derive(serde::Serialize, serde::Deserialize)] struct Permission { uuid: Option<Uuid>, name: String, guard_name: String }
# impl Model for Permission {
# const TABLE: &'static str = "permissions";
# const PRIMARY_KEY: &'static str = "uuid";
# const KEY_TYPE: KeyType = KeyType::Uuid;
# fn id(&self) -> Option<i64> { None }
# fn set_id(&mut self, _: i64) { unreachable!("UUID model"); }
# fn key(&self) -> Option<Key> { self.uuid.map(Key::Uuid) }
# fn set_key(&mut self, key: Key) -> spatie_laravel_contracts::Result<()> { if let Key::Uuid(uuid) = key { self.uuid = Some(uuid); Ok(()) } else { Err(spatie_laravel_contracts::Error::Invalid("expected UUID".into())) } }
# }
# impl PermissionModel for Permission {}
let config = PermissionConfig::default()
    .with_permission_model::<Permission>()
    .with_role_model::<Role>();
# assert_eq!(config.permission_model.key_type, KeyType::Uuid);
# assert_eq!(config.role_model.key_type, KeyType::Uuid);
```

Import your application's `Role` and `Permission` in this last example, not the built-in types. UUIDs are generated when saving a new record. Assignment and lookup methods accept a `Uuid` or `Key::Uuid` directly; string inputs remain names.
