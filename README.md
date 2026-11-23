# Associate users with roles and permissions

This package allows you to manage user permissions and roles in a database.

The Rust port uses the package-facing contracts in `framework/`. The permission library depends on those contracts, not on the SQLite implementation. Replace the framework adapter without changing role and permission rules.

```rust
use spatie_permission::{PermissionRegistrar, Subject};

# fn example(registrar: &PermissionRegistrar) -> spatie_permission::Result<()> {
    let role = registrar.create_role("writer", "web", None)?;
    let permission = registrar.create_permission("edit articles", "web")?;
    registrar.role(&role)?.give_permission_to(&permission)?;

    let user = registrar.user(Subject::new("User", 1, "web"))?;
    user.assign_role("writer")?;
    assert!(user.has_permission_to("edit articles")?);
# Ok(()) }
```

## Documentation

Start with the [v1 documentation](docs/_index.md). [PARITY.md](PARITY.md) records implemented behavior, framework additions and deliberate differences. This package is not published on crates.io. Compatibility with an unavailable replacement framework has not been tested.

## Requirements

- Rust 1.89 or newer, edition 2024.
- A C compiler for the bundled SQLite test adapter.

## Testing

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo test --workspace --doc --locked
cargo audit --deny warnings
```

CI runs these checks on Linux, macOS and Windows with MSRV and stable. Documentation examples are also compiled and dependency advisories are checked with `cargo audit`.

## Credits

The API and documentation are based on [spatie/laravel-permission](https://github.com/spatie/laravel-permission), copyright Spatie, under the MIT license. Source revisions and framework additions are recorded in [PARITY.md](PARITY.md).
