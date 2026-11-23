---
title: Cache
weight: 5
---

Role and Permission data are cached to speed up performance.

## Global scopes and multitenancy

The permission cache contains permissions and their associated roles. When rebuilding it, the package queries the configured Permission and Role models. Their configured global scopes and soft-delete filters apply to these queries.

By default, this snapshot is shared between requests. A request-specific scope can therefore affect permission checks in later requests. If a scope must restrict authorization to the current tenant, use a separate permission cache namespace for each tenant. Do not bypass all global scopes to make missing permissions reappear; doing so also bypasses soft-delete and other visibility restrictions.

Enabling the package's teams feature does not create a separate cache for each team. Teams filter assignments, not the shared registry of role and permission definitions.

Use a separate database and cache namespace for each tenant if tenants have separate registries. Every code path that reads or rebuilds the cache must select the matching tenant and cache context, including queue jobs and commands. Never share the same cache key between different permission databases, even if their revision numbers happen to match.

After correcting the scope or cache setup, reset the affected permission cache in each affected cache context.

## Automatic Cache Refresh Using Built-In Functions

When you **use the built-in functions** for manipulating roles and permissions, the cache is automatically reset for you:

```rust
# use spatie_permission::{PermissionRegistrar, Role, Permission, Result};
# fn example(registrar: &PermissionRegistrar, role: &Role, permission: &Permission) -> Result<()> {
# let role = registrar.role(role)?;
role.give_permission_to("edit articles")?;
role.revoke_permission_to("edit articles")?;
role.sync_permissions(["edit articles"])?;

# let permission = registrar.permission(permission, None)?;
permission.assign_role("writer")?;
permission.remove_role("writer")?;
permission.sync_roles(["writer"])?;
# Ok(()) }
```

HOWEVER, if you manipulate permission/role data directly in the database instead of calling the supplied methods, then you will not see the changes reflected in the application unless you manually reset the cache. Register `observe_permission_models` on the event dispatcher used by framework `Models` to refresh the cache after model saves and deletes.

User-specific role/permission assignments are not cached. They are read in the same transaction as the definitions. Each package mutation advances a database revision, so another registrar notices changes even if it uses a separate cache instance.

Examples:
```rust
# use spatie_permission::*;
# fn example(user: &User<'_>, params: Vec<Identifier>) -> Result<()> {
user.assign_role("writer")?;
user.remove_role("writer")?;
user.sync_roles(params)?;
# Ok(()) }
```

## Manual cache reset

To manually reset the cache for this package, you can run the following in your app code:

```rust
# use spatie_permission::{PermissionRegistrar, Result};
# fn example(registrar: &PermissionRegistrar) -> Result<()> {
registrar.forget_cached_permissions()?;
# Ok(()) }
```

Or you can use a command:

```bash
cargo run --example artisan -- permission:cache-reset
```

The command uses the configured registrar and cache. The bundled example uses a process-local memory cache; use your application's shared cache adapter when invoking this command to clear a shared cache.

## Octane cache reset

In many cases a long-running application will not need additional cache resets; however, if you find that cache results are stale or crossing over between requests, set `register_octane_reset_listener: true`. The provider then flushes the permission cache on the framework's `Lifecycle::terminate()` hook. The command runtime calls this at the end of each command; an HTTP adapter must call it at the end of each request. Guard and team context remain request-local regardless of this setting.

## Cache Configuration Settings

This package allows you to customize cache-related operations via `PermissionConfig`. In most cases the defaults are fine; however, in a multitenancy situation you may wish to use separate registrars when switching tenants.

### Cache Expiration Time

The default `cache_expiration` is `24 hours`. Set it to a `std::time::Duration` to change it.

### Cache Key

The default cache key is `spatie.permission.cache`.

### Cache Identifier / Prefix

To prevent other applications from accidentally using/changing your cached data, set `cache_key` to something unique for each application and database which shares the same caching service. Build a registrar with the matching cache and config when switching tenants. There is no retained per-user relation collection to clear.

```rust
# use spatie_permission::*;
# use spatie_laravel_contracts::{Cache, database::Database};
# use std::sync::Arc;
# fn example(database: impl Database + 'static, cache: Arc<dyn Cache>, config: PermissionConfig) -> Result<()> {
let registrar = PermissionRegistrar::new(database, cache, config)?;
# Ok(()) }
```

Reinitializing the registrar discards the previous context. The next permission check reloads from the newly configured cache/tenant instead of reusing the previous tenant's collection.

### Custom Cache Store

You can configure the package to use any adapter implementing the framework's `Cache` contract. Pass it to `PermissionRegistrar::new`.

## Disabling Cache

Use a fresh `MemoryCache` per test or request to avoid caching between requests. A zero `cache_expiration` makes the bundled memory adapter expire entries immediately.

## File cache Store

This situation is not specific to this package, but is mentioned here due to the common question being asked.

If you supply a file cache adapter and run into problems clearing the cache, work with your server administrator to fix filesystem ownership on your cache files. A file cache adapter is not bundled.

## Database cache Store

If you supply a database cache adapter, install its cache tables before performing any cache operations. This package does strategic cache resets in various places. A database cache adapter is not bundled.
