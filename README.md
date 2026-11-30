# Roles and permissions

Private, unpublished integration with `laravel-rust` **0.1.0**. Requires Rust **1.99+**.
Keep this repository and its documentation private. Do not publish the crate or announce it.

`Role` and `Permission` are Laravel models;
their relations, queries, migrations, cache store, authentication and middleware run on the
published framework. No framework source is vendored or patched.

## Install

```toml
[dependencies]
laravel = { package = "laravel-rust", version = "=0.1.0", features = ["database-sqlite"] }
spatie-permission = { path = "../laravel-permission-rust" }
```

Add a forward migration, for example `database/migrations/2026_11_30_000000_permissions.rs`:

```rust
pub async fn migrate(tx: &mut laravel::db::AnyTransaction<'_>) -> laravel::Result<()> {
    spatie_permission::migrate(tx).await
}
```

Register your migrations with
`.with_migrations(laravel::db::migrations!("database/migrations"))`, then run the application's
`migrate` command. Application accounts remain your own real Laravel models and tables.

## Assign and check permissions

Run these operations inside an application handler or `app.scope(async || { ... })`.

```no_run
use spatie_permission::{PermissionRegistrar, Subject};

# async fn example() -> laravel::Result<()> {
let registrar = PermissionRegistrar::default();
let writer = registrar.create_role("writer", "web", None).await?;
let edit = registrar.create_permission("edit articles", "web").await?;
writer.give_permission_to(&edit).await?;

let user = registrar.user(Subject::new("account", 42, "web"))?;
user.assign_role(&writer).await?;
assert!(user.has_permission_to("edit articles").await?);
assert_eq!(writer.permissions().query().get().await?.len(), 1);
# Ok(()) }
```

Prefer `registrar.for_model(&authenticated_account)?` when you have an authenticated model.
It uses Laravel's `Model::META.morph` and `Authenticatable::auth_id`. A `Subject` alone does not
authenticate anyone. Do not build one from an unvalidated request parameter.

See [installation and HTTP integration](docs/installation-laravel.md),
[usage](docs/basic-usage.md), [policies and middleware](docs/authorization.md),
[querying users and bulk assignment](docs/querying-users.md),
[console commands](docs/commands.md), [custom models and IDs](docs/models-and-ids.md),
[cache and events](docs/cache-and-events.md), and [tests](docs/testing.md).

## Verification

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
cargo test --doc --locked
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
cargo audit --deny warnings
```

The integration suite migrates a file-backed SQLite database through Laravel's migration
runner. HTTP tests check real password login, encrypted session cookies, guest rejection,
role and direct grants, revocation, guard isolation, and native policy authorization. They do
not use `acting_as`, a mock database, or a substitute router.

## Credits and license

Based on [spatie/laravel-permission](https://github.com/spatie/laravel-permission).
Copyright Spatie. [MIT license](LICENSE.md).
