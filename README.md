# Associate users with permissions and roles

[![Tests](https://img.shields.io/github/actions/workflow/status/spatie/laravel-permission-rust/ci.yml?branch=main&style=flat-square)](https://github.com/spatie/laravel-permission-rust/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](LICENSE.md)

This package allows you to manage user permissions and roles in a database.

## Support us

[<img src="https://spatie.be/github-ad-image/spatie-permission.jpg" alt="Support Spatie's open source work" width="419px" />](https://spatie.be/github-ad-click/spatie-permission)

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Installation

Requires Rust 1.89 or newer, edition 2024, and a C compiler for bundled SQLite. This private package is not published on crates.io. Use a local path dependency:

```toml
[dependencies]
spatie-permission = { path = "../laravel-permission-rust" }
```

## Usage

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

Start with the [v1 documentation](docs/_index.md). [PARITY.md](PARITY.md) records implemented behavior, framework additions and deliberate differences. This package is not published on crates.io. Compatibility with an unavailable replacement framework has not been tested.

## Testing

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo test --workspace --doc --locked
cargo audit --deny warnings
```

CI runs stable checks on Linux, macOS and Windows, with separate MSRV and security audit jobs on Linux. Documentation examples are also compiled and dependency advisories are checked with `cargo audit`.

## Changelog

See [CHANGELOG.md](CHANGELOG.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/).

Using an AI coding agent? Load Apollo's [rust-best-practices skill](https://github.com/apollographql/skills/tree/main/skills/rust-best-practices) when writing or reviewing code in this package.

## Security Vulnerabilities

Report vulnerabilities privately using the instructions in [SECURITY.md](SECURITY.md).

## Credits

The API and documentation are based on [spatie/laravel-permission](https://github.com/spatie/laravel-permission), copyright Spatie, under the MIT license. Source revisions and framework additions are recorded in [PARITY.md](PARITY.md).

- [Freek Van der Herten](https://github.com/freekmurze)
- [All contributors](https://github.com/spatie/laravel-permission-rust/graphs/contributors)

## License

The MIT License (MIT). See [LICENSE.md](LICENSE.md).
