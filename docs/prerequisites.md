---
title: Prerequisites
weight: 3
---

## Toolchain and runtime

Requires Rust 1.89 or newer and edition 2024. The package-facing runtime contracts are bundled in `framework/`.

## User Model / Contract/Interface

This package uses the framework's Gate layer to provide authorization capabilities. Implement `Authenticatable` for your User model to enable this package's features.

```rust
use spatie_permission::Authenticatable;
# #[derive(serde::Serialize, serde::Deserialize)] struct User { id: Option<i64> }
# impl spatie_laravel_contracts::database::Model for User { const TABLE: &'static str = "users"; fn id(&self) -> Option<i64> { self.id } fn set_id(&mut self, id: i64) { self.id = Some(id); } }

impl Authenticatable for User {
    const MODEL_TYPE: &'static str = "User";
    // ...
}
```

In the Installation instructions you'll see how to obtain the authorization handle with `registrar.for_model(&user)`. Your authentication adapter supplies a `Principal` and a stable model type; `Subject` combines that identity with its guard and optional team. The package does not authenticate your application users.

## Authorization handles

Authorization methods live on a separate registrar handle. Your User model can have its own role and permission fields and methods without a trait collision. Use the handle to access this package's assignments.

## Config file

Construct the registrar with the final `PermissionConfig` before migrating or checking permissions.

## Database Schema Limitations

The bundled adapter is SQLite and requires a C compiler to build its bundled SQLite library. Role and permission primary keys can be integers, UUIDs or ULIDs. User and team identifiers are text. SQL identifiers in table and column names are validated before use.

MySQL and MariaDB adapters are not bundled. Adapters implementing the framework's `Database` contract must preserve transactions, uniqueness, and ordered query results.

## Note for apps using UUIDs/ULIDs/GUIDs

User and team identifiers accept UUID strings without migration changes. For UUID Role/Permission primary keys, configure the key type and column names before migrating. See the UUID/ULID page.

## Database foreign-key relationship support

The migrations install cascading foreign keys for role and permission pivots and indexes for model and team lookups. Direct SQL changes still bypass cache invalidation; reset the permission cache afterwards. Application-user relationships are polymorphic, so register a user-model observer to clean up assignments on deletion.
