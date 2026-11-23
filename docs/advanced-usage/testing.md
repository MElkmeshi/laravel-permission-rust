---
title: Testing
weight: 1
---

## Clear Cache During Tests

In your tests simply clear the permission cache after setting up the database:

```rust
# use spatie_permission::{PermissionRegistrar, Result};
# fn example(registrar: &PermissionRegistrar) -> Result<()> {
registrar.forget_cached_permissions()?;
# Ok(()) }
```

The gate reads permissions when checking an ability, so permissions created after gate registration are available without re-registering the gate.

## Clear Cache When Using Seeders

If you reuse a database between tests, seed it after refreshing the database and clear the permission cache AFTER seeding. This prevents an earlier test's snapshot from being reused after direct database writes.

## Bypassing Cache When Testing

The caching infrastructure for this package is "always on", but when running your test suite you may wish to reduce its impact.

Two things you might wish to explore include:

- Use a fresh `MemoryCache` for each test.
- Shorten cache lifetime to 1 second by setting `cache_expiration`:

```rust
use spatie_permission::PermissionConfig;
use std::time::Duration;

let config = PermissionConfig {
    cache_expiration: Duration::from_secs(1),
    ..PermissionConfig::default()
};
```

## Testing Using Factories

Many applications do not require using factories to create fake roles/permissions for testing, because they use a Seeder to create specific roles and permissions that the application uses; thus tests are performed using the declared roles and permissions.

However, if your application allows users to define their own roles and permissions you may wish to use factory functions that call `create_role` and `create_permission` as part of your test suite. No factory inheritance or model trait is required.
