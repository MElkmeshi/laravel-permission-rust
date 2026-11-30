---
title: Cache and events
weight: 8
---

# Cache and events

Authorization queries the real database on each check. Native ORM revocation or rename takes
effect on the next check, even if a registrar or session has been kept alive. There are no
cached user authorization decisions.

`cached_permission_names(guard).await?` is an administrative listing stored in Laravel's selected
cache store. Configure `cache_key` and `cache_expiration` on `PermissionConfig`. The cache key must
be unique per database/application when the store is shared. Creating/deleting a permission
through the registrar resets the listing after the surrounding transaction commits. Direct
ORM/SQL edits require `forget_cached_permissions().await?` or waiting for TTL. Inside a transaction,
the listing can remain stale until commit. Cache misses are stored only after commit, so rolled-back
names cannot populate the shared cache. Do not use that listing to make authorization decisions.
Cache backend errors propagate. A post-commit reset failure does not undo committed database writes.

Set `events_enabled: true` to dispatch `AssignmentChanged` through Laravel's real event dispatcher.
Register a typed listener with `.with_events(|events, _| { events.listen(listener); })`. The event
contains `subject`, `relation` (`role_id` or `permission_id`), `attached` and `detached`. Repeating
an assignment emits no change. Native transaction rollback discards listeners; successful outer
commit runs them. Listener failures after commit do not roll back the grant.

These events cover user assignment helpers. Direct SQL, native relation attach/detach, role
permission helpers and cascade deletes do not emit them. Model creation/update/deletion use
Laravel's native ORM lifecycle events.

For application-user deletion, call `registrar.delete_model_assignments(morph, key).await?` in the
same transaction or the user's real ORM hook. Polymorphic pivots cannot reference every possible
application user table with a database foreign key. Role/Permission deletion does cascade through
real foreign keys without relying on application observers.
