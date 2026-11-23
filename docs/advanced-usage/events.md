---
title: Events
weight: 5
---

By default Events are not enabled, because not all apps need to fire events related to roles and permissions.

However, you may enable events by setting `events_enabled: true` in `PermissionConfig` and supplying a dispatcher with `with_events`.

Events carry JSON with a `model` object and an `ids` array of integer, UUID or ULID role or permission IDs. Events describe actual changes, not duplicate assignments. They are dispatched after the database transaction commits. A listener error is returned to the caller but does not roll back an already committed assignment.

## Available Events

The following events are available since `v1`:

```text
RoleAttachedEvent
RoleDetachedEvent
PermissionAttachedEvent
PermissionDetachedEvent
```

Use the framework's `Events::listen` to register listeners for these names. Model lifecycle observers are separate from assignment events and do not require `events_enabled`.
