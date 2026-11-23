---
title: Performance Tips
weight: 10
---

On small apps, most of the following will be moot, and unnecessary.

Often we think in terms of "roles have permissions" so we lookup a Role, and call `role.give_permission_to()` to indicate what users with that role are allowed to do. This is perfectly fine!

You can also lookup the permission and assign it to the role, like `permission.assign_role(role)`. The end result is the same. Do not assume the PHP package's relative performance carries over to these adapters; measure your workload.

Also, because of the way this package enforces some protections for you, on large databases you may find that instead of creating permissions with:

```rust
# use spatie_permission::{PermissionRegistrar, Result};
# fn example(registrar: &PermissionRegistrar) -> Result<()> {
registrar.create_permission("edit articles", "web")?;
# Ok(()) }
```

it might be faster to persist a model directly:

```rust
# use spatie_laravel_contracts::{database::{Database, Models}, Events};
# use spatie_permission::Permission;
# fn example(database: &mut dyn Database, events: &dyn Events) -> spatie_laravel_contracts::Result<()> {
let mut permission = Permission { id: None, name: "edit articles".into(), guard_name: "web".into() };
Models::new(database, events).save(&mut permission)?;
# Ok(()) }
```

As always, if you choose to bypass the provided object methods for adding/removing/syncing roles and permissions by manipulating Role and Permission objects directly in the database, **you will need to manually reset the package cache**, or register the model observers described in the Cache section of the docs.

Use the database-side role and permission scopes when filtering application models. These apply SQL `EXISTS` predicates before pagination rather than loading all candidates into memory. Every authorization check opens a consistent database transaction. Benchmark your application's workload before choosing a cache adapter or changing query patterns.
