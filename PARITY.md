# Permission v1 parity

The v1 port implements the package features below against the bundled framework contracts. The differences are explicit rather than hidden behind compatibility shims. It is not published on crates.io. The real replacement framework is unavailable, so compatibility with it remains unverified.

## Sources

- PHP behavior and documentation: `spatie/laravel-permission`, main at `0bd8ab977e53ba68e6cf7bd967b2f86ddd53cff1` (v8 development).
- Framework contracts and test adapters: `spatie/framework-rust` at `134cf5b4b69e998a85ec45ef68d184de33ea08eb`, copied into `framework/` with its MIT license.
- Authentication and model-observer reference: `spatie/laravel-activitylog-rust` at `dee87e9b8832c6a0cbfc03ccb0a6df7882499d4d`. No activitylog package code is a dependency.

The actual replacement framework is unavailable. Its compatibility cannot be tested. Production dependencies use the package-facing contracts; SQLite and the stand-in runtime are development dependencies only.

## Implemented behavior

| PHP feature | Rust API and behavior | Evidence |
| --- | --- | --- |
| Role and permission models | `Role`, `Permission`, create/find/find-or-create/delete; replacement `RoleModel`/`PermissionModel`, custom columns, defaults, scopes, timestamps and soft deletes | `tests/persistence.rs` custom UUID models, restoration and forced deletion |
| User roles | `assign_role(s)`, `remove_role`, `sync_roles`, `roles`, `get_role_names` | Assignment, duplicate and failed-sync tests |
| Role predicates | `has_role`, `has_any_role`, `has_all_roles`, `has_exact_roles` | Role-set tests |
| Direct permissions | `give_permission(s)_to`, `revoke_permission_to`, `sync_permissions`, direct any/all predicates | Direct/inherited and failed-sync tests |
| Role permissions | `registrar.role(&role)` handle, grant/revoke/sync/list/check | Inheritance and revocation tests |
| Permission-to-role inverse | `registrar.permission(&permission, team)` handle, assign/remove/sync/list roles | Inverse sync preserves the other team's assignments |
| Role-to-model inverse | `assign_to_models`, `remove_from_models`, `sync_models`, `models` | Inverse assignment, scope and event tests |
| Names and IDs | `Identifier` accepts string names, `i64` IDs, `&Role`, `&Permission`; enums implement `From` | Numeric-name, wrong-guard, forged and unpersisted-model tests; enum doctest |
| Permission collections | Direct, inherited and deduplicated all-permission vectors; direct permission names | Inheritance tests |
| Guards | Model guard discovery, ordered providers and defaults; multiple allowed guards, atomic mixed-guard assignment, explicit guard selection | Multi-guard model, rollback and sync-isolation tests |
| Polymorphic users | Stable model type and text user ID in `Subject`; users and clients do not collide | Morph isolation and deletion tests |
| Teams | Request-local context, global/team roles, team-scoped role and direct-permission pivots; team membership IDs and candidate filters | Teams, inverse team sync and disabled-teams tests |
| Wildcards | Dot parts, comma subparts, `*`, implicit descendant matching, custom `Wildcard` trait | Wildcard truth table and user checks |
| Cache | Configurable `Cache` adapter/key/TTL, automatic invalidation, manual reset, consistent snapshots and shared database revisions | TTL/reset, separate-cache revocation and invalidation-failure tests |
| Gate | Implements framework `Gate`; super-admin/custom `before` and `after`, tri-state `raw`, package permission check, application policy fallback | Gate, explicit-denial, middleware and directive tests |
| Middleware | Role, Permission and RoleOrPermission; pipe-separated OR, explicit guards, guest/denial 403 | Request/middleware integration tests |
| Conditional directives | Role/HasRole/Any/All/Exact/UnlessRole, HasPermission, Can/Cannot/CanAny | Conditional-evaluation integration tests |
| Events | Four PHP event names with `model` and integer/UUID/ULID `ids`, optional, actual deltas only, after commit | Assignment and inverse-event tests |
| Model observers | Explicit registration for role/permission cache refresh and deletion cleanup, user assignment cleanup | Framework `Models` save/delete integration test |
| Commands | All six command names registered through framework `Commands`; argument validation, usage help, four display styles, guard/team assignment matrix; real SQLite example | Provider/command tests and local CLI checks |
| Candidate scopes | Positive/negative role, permission and team filters over application-supplied subjects | Role and team scope tests |
| Database scopes and eager loading | SQL role/without-role/without-roles/permission/without-permission predicates before pagination; batched direct roles and permissions | SQL pagination, inheritance, negation and relation tests in `tests/persistence.rs` |
| Custom schema | Configurable table, primary, morph, pivot, name, guard and team columns; integer/UUID/ULID keys; cascading foreign keys and indexes | Custom-column integration tests and direct deletion checks |
| Shared transactions | Application models and authorization assignments on one connection, nested savepoints, post-commit events, rollback on error or panic | Commit/rollback, nested application transaction and panic tests |
| Routes and controllers | Alias/priority registration, route/group methods, controller middleware and authorization attributes, dynamic paths | Registered dispatch checks in `tests/web.rs` |
| Templates | Provider registration, nested authorization directives, guards, array/context arguments, policy resources and guests | Actual template rendering in `tests/web.rs` |
| Authentication and gates | `Authenticatable` models, guard providers, selected request guard, guest policies, preserved application gate and optional authenticated client fallback | Guard discovery, existing gate, guest and client integration tests |
| Team upgrade | `permission:setup-teams` generates a Rust migration without changing data; `AddTeamsFields` upgrades legacy tables while preserving rows | Legacy schema regression; generated migration compiled separately with rustc |
| Long-running runtime | Optional termination cache reset and `Spatie Permissions` diagnostics | Lifecycle and diagnostics integration test |

Rust uses snake_case, owned vectors and `Result` instead of camelCase, Eloquent collections and exceptions. Iterable methods accept arrays, vectors and iterators. Mixed keys use `Identifier`; nested heterogeneous PHP arrays are not reproduced. A subject is an authorization identity, not proof of authentication or an application-user record.

## Deliberate differences and safety choices

1. **No process-global guard or team resolver.** Each `Subject` keeps its guard and optional team. Switching teams creates a new handle and cannot alter another request's context. Calls supplying a team when teams are disabled return an error instead of warning and continuing.
2. **Atomic sync.** All inputs are resolved before any detachment; failure leaves assignments unchanged. Sync removes assignments only for the selected guard and guards explicitly supplied in model inputs, in the current team. This avoids losing another guard's assignments in shared morph tables.
3. **Typed IDs.** `"123"` is always a name and `123_i64` is an ID, matching current PHP string-name behavior without runtime coercion. Model inputs are reloaded and checked against their persisted guard/team; unsaved models cannot create grants. Deferred assignment to an unsaved user is not supported.
4. **Stricter validation.** Empty/whitespace-only names and guards, empty identity components, explicit empty team IDs, malformed wildcard grants and malformed wildcard requests are rejected. PHP's wildcard matcher validates its built index, whereas Rust also validates requested patterns. Role names are not subject to wildcard syntax validation. Configured table names must be distinct SQL identifiers.
5. **Cache failures are errors, not permission grants.** Package writes advance `permission_cache_versions` in the same database transaction. Readers compare the cache's revision, persisted database namespace and configuration inside a transaction. Independently created databases cannot reuse each other's grants just because their revision counters match. Run `registrar.migrate()` on existing databases to add the namespace; the team-upgrade entry point also applies this migration. Old cached snapshots without a namespace are refreshed. Use separate cache keys to avoid cache churn between databases. Cloning or restoring a database also copies its namespace; independent applications using those copies must use different cache keys. A post-commit cache failure is returned even though the database mutation has committed; a later read retries invalidation. Applications must not assume every returned error means a write rolled back.
6. **No cached user relations.** User assignments are loaded on each check. There is no `unsetRelation` step after changing teams and no per-user relation cache to become stale.
7. **Events describe changes.** Repeating an assignment produces no second attach event. Payloads always contain a JSON model object and an array of typed IDs instead of multiple possible PHP input shapes. UUID/ULID IDs serialize as strings. Listener failures do not roll back committed database work. A cache error after commit can prevent event dispatch; no durable outbox is provided.
8. **Explicit identity lookup for commands.** `permission:assign-role` requires a framework `UserProvider`, rejects missing users before role creation, and verifies its returned identity and guard. The standalone CLI has no application user provider. Normal library calls accept already-authenticated or application-validated `Subject` values.
9. **No blanket exception swallowing.** `check_permission_to` treats an unknown permission as false but propagates backend failures. Any/all permission checks follow this behavior; the all-direct variant retains unknown-permission errors like PHP.
10. **Global-team storage.** An empty string in role and pivot `team_id` columns is the internal global/null sentinel. This makes uniqueness work consistently without nullable compound-key ambiguity. It is not a valid explicit team ID.
11. **Wildcard requests follow source behavior.** A requested name need not have its own Permission row when wildcard checks are enabled, despite older PHP documentation saying otherwise. Comma subparts expand assigned grants; a requested comma string is not an automatic any/all query. A prefix grant implies descendants, not the other way around.

## Framework additions and changes

The framework is bundled under `framework/` as a path dependency. No upstream framework repository was modified. Existing required methods remain usable; new database/gate/runtime capabilities have defaults so existing adapters can explicitly reject unsupported operations.

- Added `contracts::http`: request-local `Authentication`, `Authenticated`, `UserProvider`, `Request`, `Response`, `Middleware`, and `ConditionalDirective`. Authentication here stores an identity validated by the application; it does not verify passwords, sessions, bearer tokens or team membership.
- Added `Authenticatable`, ordered guard/provider definitions, model guard overrides, selected-guard request context and authenticated client identities. These follow the activitylog authentication/observer approach without depending on that package.
- Added `contracts::routing`: a router with aliases, priorities, groups, GET/PATCH/DELETE routes, dynamic segments, controller metadata and `HasMiddleware`. The `spatie-framework-macros` crate supplies controller middleware/authorization attributes. No network HTTP server is included.
- Added `contracts::templates::Templates` to register and render nested conditional directives, else branches, argument arrays and context/resource expressions. The permission provider registers the package's directives and aliases automatically.
- Added `Gate::raw` and guest evaluation without changing `allows`. Existing boolean gates make an explicit decision; adapters can preserve an undefined ability as `None`. The provider decorates an existing application gate instead of replacing its policy behavior.
- Added typed integer/UUID/ULID keys, keyed model persistence, primary-key definitions, foreign keys, indexes, table alteration, unscoped reads and SQL predicate/EXISTS queries. The SQLite adapter implements these; adapters can reject unsupported capabilities through the default methods.
- Changed the SQLite adapter to own `Connection` instead of `Rc<Connection>`, allowing the registrar to move the database between threads behind a mutex without unsafe code. Transactions use `BEGIN IMMEDIATE` and roll back on errors and unwinding panics. The existing framework integration suite is retained, with panic rollback added to its transaction regression case.
- Nested SQLite transactions use savepoints. Borrowed database adapters let application persistence and permissions share a transaction; events and cache invalidation wait until its commit.
- Added `Lifecycle` termination hooks, `About` diagnostics and runtime services for router/templates. The command runtime terminates each operation; an HTTP adapter must terminate each request.

## Integration boundaries

The package-level gaps in the earlier local parity list are implemented. These application/framework responsibilities are not supplied by the PHP permission package either:

- Credential/token validation, sessions, login screens, application User tables, team membership validation, policy discovery and a network HTTP server belong to the application. The authenticated-client adapter consumes an identity already validated by an OAuth provider; it does not implement Passport's token server.
- Redis/file/database cache implementations and shared cache namespace provisioning belong to the framework adapter. The package accepts the framework `Cache` contract. A manual reset of one independent cache cannot flush unrelated caches after unversioned direct SQL writes; use a shared adapter, reset each context or let TTL expire.
- Configuration and migrations are Rust values/traits rather than published PHP files. Shell completion belongs to the application's command runner. The standalone CLI needs an application `UserProvider` for assignment commands. Four permission table styles render without Symfony; team IDs appear in role columns instead of spanning header cells.
- PHP database import is an application data migration, not an automatic conversion. Review typed keys, polymorphic model names, the global-team sentinel and the revision table before importing existing rows.
- Replacement model scopes support equality predicates through `ModelOptions::scope`; richer application predicates use `Query::predicate`. Built-in role/permission snapshots contain authorization fields only; use replacement models to expose timestamps and extra fields.
- Runtime configuration describes the registrar's supplied `PermissionConfig`. Rebuild/rebind the registrar to change it; mutating a separate runtime config object does not change an existing registrar.
- The copied framework docs describe the upstream stand-in. Use this package's docs for the additions listed above and run checks from the package root.

The docs retain the PHP page structure and applicable headings/order. PHP-only historical upgrade recipes are omitted because v1 has no Rust upgrade history. Rust examples follow their source examples' operations, identifiers and values, with compilation-only setup in hidden rustdoc lines. PHP/framework-specific installation and frontend tooling are identified as such rather than simulated.

No differential execution of the PHP test suite, large-registry performance benchmark or integration with the unavailable real framework has been performed. Integration tests and compiled examples establish the tested contracts, not a proof of identical behavior for every possible PHP application.

## Reproducing checks

Run from the package root with a C compiler available:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo test --workspace --doc --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo +stable clippy --workspace --all-targets --locked -- -D warnings
cargo +stable test --workspace --all-targets --locked
cargo +stable test --workspace --doc --locked
cargo audit --deny warnings
```

`rust-toolchain.toml` pins 1.89.0. `.github/workflows/ci.yml` runs Linux/macOS/Windows jobs on 1.89.0 and stable, plus a dependency-audit job. The package and all three framework crates have `publish = false`.
