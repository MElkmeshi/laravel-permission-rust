---
title: Prerequisites
weight: 3
---

## Laravel Version Compatibility

This v1 port requires Rust 1.89 or newer and uses edition 2024. It targets the framework contracts bundled in `framework/`. No compatibility with an unreleased or unavailable framework is claimed.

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

## Must not have a [role] or [roles] property/relation, nor a [roles()] method

The PHP trait naming restriction does not apply. Rust authorization methods live on a separate handle, so your User model can have its own fields and methods without a trait collision.

## Must not have a [permission] or [permissions] property/relation, nor a [permissions()] method

The same applies to permission fields and methods. Use the registrar handle when you mean this package's assignments.

## Config file

This package uses `PermissionConfig`, not a published PHP config file. Construct the registrar with the final config before migrating or checking permissions.

## Database Schema Limitations

The bundled adapter is SQLite and requires a C compiler to build its bundled SQLite library. Role and permission primary keys can be integers, UUIDs or ULIDs. User and team identifiers are text. SQL identifiers in table and column names are validated before use.

MySQL and MariaDB adapters are not bundled. Adapters implementing the framework's `Database` contract must preserve transactions, uniqueness, and ordered query results.

## Note for apps using UUIDs/ULIDs/GUIDs

User and team identifiers accept UUID strings without migration changes. For UUID Role/Permission primary keys, configure the key type and column names before migrating. See the UUID/ULID page.

## Database foreign-key relationship support

The migrations install cascading foreign keys for role and permission pivots and indexes for model and team lookups. Direct SQL changes still bypass cache invalidation; reset the permission cache afterwards. Application-user relationships are polymorphic, so register a user-model observer to clean up assignments on deletion.
