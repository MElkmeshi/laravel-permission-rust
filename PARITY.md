# Real framework integration and remaining differences

This private port uses the published `laravel-rust` 0.1.0, without patches. Its lockfile resolves
the real companion crates from crates.io. The former `framework/` tree and all three local
stand-in dependencies are gone. There is no compatibility implementation of their contracts.

## Working integration

| Area | Implementation and executed coverage |
| --- | --- |
| Persistence | Real `#[model]` Role/Permission, native queries and many-to-many relations, file-backed SQLite, reopen with a second application |
| Schema | Laravel schema builder in registered forward migrations, uniqueness constraints, cascading foreign keys, indexed morph/guard/team pivots |
| User grants | Assign/remove/sync roles and direct permissions, inheritance, deduplicated lists, any/all/exact predicates, typed name/ID inputs |
| Context | ORM morph alias plus authenticatable key; explicit guard namespace and request-local team; team/global roles; mixed-guard sync fails without detaching |
| Transactions | Native application transactions and nested savepoints; application records and grants commit/roll back together |
| Authenticated HTTP | Native web router, actual password checks and session cookies, `Authenticate`, role/permission/either middleware; 401 guests, 403 denied users, live revocation |
| Policies | Native `#[policy]`, `request.authorize`, typed ability methods and native policy `before` super-admin override |
| Cache | Real Laravel cache, configurable key/TTL and post-commit reset; cached administrative names only, never cached authorization decisions |
| Events | Native ORM model lifecycle events; optional typed `AssignmentChanged` for user grant deltas, dispatched through Laravel after commit |
| Wildcards | Existing dot/comma/star matching retained, now checked against real persisted grants |

SQLite is the tested backend and is enabled in Cargo.toml. PostgreSQL/MySQL compatibility is
not claimed. Native application-owned role/permission models support `i64`, UUID, ULID and
string keys. Both grant models share a key type. Application user keys are stored as text.
UUID/ULID integration tests cover custom key/column/table names, extra defaults, timestamps,
scoped queries, inverse relations, real console commands and authenticated requests.

## Framework gaps, not reimplemented

- There is no Blade. The stand-in's template engine, directives and controller macros were
  removed. Use the framework's MiniJinja layer and explicitly supplied authorization data.
- The ORM does not provide soft deletes. Role/Permission deletes are hard deletes; the database
  cascades their assignments. No package-level imitation of soft-delete scopes remains.
- There is no named `Gate` registry or PHP-style gate decoration API in 0.1.0. Policies are typed
  function abilities (`Ability`, `Authorizable`, `request.can`, `request.authorize`). The application
  policy calls this package. A native policy `before` can grant super-admin access. Role/permission
  middleware intentionally does not bypass itself for super-admins.
- The framework has one session guard, not PHP-style named session guards. Additional
  authentication belongs in real `RequestGuard` implementations and `Authenticate::via`.
  A package `guard_name` is only a permission namespace; it never selects an authentication guard.
- There is no Passport/Sanctum or Octane integration. The stand-in adapters and lifecycle flags
  have been removed rather than kept as simulated integrations.

## Package API changes and features not carried forward

This is a breaking integration, not a drop-in API adapter. Public database methods are async
and return `laravel::Result`. Application services register with `.with_services`; there is no
`PermissionServiceProvider` for the deleted runtime. Duplicate names return the real database
constraint error. Use native model create/find/query/update/delete APIs where appropriate.

`Registrar<R>` uses native model metadata and typed columns. `GrantModel`, `RoleModel` and
`PermissionModel` select the real models, creation queries, extra migration columns, scopes and
pivot tables. Native builders compose role/direct-or-inherited permission predicates, negative
predicates and batched roles/direct permissions. Inverse bulk assign/remove/sync helpers share
the same real transactions and post-commit events as individual users.

Five native framework console commands create roles/permissions, assign roles to persisted
accounts, list grants and clear the cache. The obsolete generated team-upgrade command and
automatic old-schema migration are omitted: nothing has been released. Start with the registered
new migration. Morph pivots include an explicit `guard_name`. Runtime diagnostics, custom gate
callbacks and route/controller shortcuts were removed with the simulated runtime; use native
console, routing and typed policy APIs.

The old four string-named assignment events are replaced by `AssignmentChanged`, which contains
the subject, relation, attached IDs and detached IDs. Direct relation/SQL writes do not emit this
package event. Native model create/update/delete events remain the framework's responsibility.

Authorization always reads persisted grants. This deliberately replaces cached snapshots and
custom revision tracking with correctness for direct native ORM edits. The optional cached names
listing can be stale after direct ORM/SQL edits until `forget_cached_permissions` or TTL expiry.
Its cache key must be unique per database/application if a shared store is used. There is no
authorization performance benchmark yet.

Polymorphic pivots cannot have foreign keys to arbitrary application user tables. Applications
must call `delete_model_assignments` in their user-deletion transaction/hook. Team membership
validation also belongs to the application; a team context is not proof of membership.
