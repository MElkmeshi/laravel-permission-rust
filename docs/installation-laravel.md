---
title: Installation
weight: 4
---

## Laravel Version Compatibility

See the "Prerequisites" documentation page for compatibility details. This local v1 port targets the package-facing framework contracts bundled in `framework/`, not a published framework release.

## Installing

1. Consult the **Prerequisites** page for important considerations regarding your **User** models!
2. Configuration is a `PermissionConfig` value; no `config/permission.php` file is published.
3. You can **install the package via a Cargo path dependency**:

   ```toml
   [dependencies]
   spatie-permission = { path = "../laravel-permission-rust" }
   ```

4. Bind a configured `PermissionRegistrar` in the framework container before registering `PermissionServiceProvider`. See `examples/artisan.rs` for a complete application.
5. No publishing command is required. `CreatePermissionTables` is a framework `Migration` and can be included in your application's migration list.
6. BEFORE RUNNING MIGRATIONS
   - **If you are using UUIDs**, see the Advanced section of the docs on UUID steps.
   - **If you are going to use the TEAMS features** set `teams: true` in `PermissionConfig`.
   - If you supply a database cache adapter, install its tables first.
7. Choose a cache key unique to the application and permission database. Do not share snapshots between tenant databases.
8. **Run the migrations** with `registrar.migrate()`.
9. **Use a subject for your User model**:

   ```rust
   # use spatie_permission::{PermissionRegistrar, Subject, Result};
   # fn example(registrar: &PermissionRegistrar) -> Result<()> {
   let user = registrar.user(Subject::new("User", 1, "web"))?;
   # Ok(()) }
   ```

10. Consult the **Basic Usage** section of the docs to get started using the features of this package.

## Default config file contents

The default configuration is declared in `src/config.rs`. Table and column names, replacement role/permission models, key types, timestamps, guard providers, teams, wildcard permissions, events, gate permission registration, cache key, and cache expiration are configurable. Use `with_role_model` and `with_permission_model` for replacement models, as described in Extending.
