---
title: Upgrading
weight: 6
---

## Upgrade Essentials

ALL upgrades of this package should follow these steps:

1. Cargo. Update your path dependency or package version and review `Cargo.lock`.
2. Migrations. Compare `CreatePermissionTables` in the NEW version against the migrations you've already run inside your app. If necessary, create a new migration to apply any new database changes.
3. Config. Incorporate changes to `PermissionConfig`, keeping your existing customizations.
4. Models. Compare the package's old and new models and apply any relevant updates to your application wrappers.
5. Custom methods. Review application adapters and custom wildcard implementations against the updated API.
6. Contract/Interface updates. Check method signatures if you implement framework contracts.
7. Apply any version-specific special updates.
8. Review `PARITY.md` and the changelog.

This is the first Rust version. The PHP package's v1-v8 upgrade recipes are not migrations for this port. Existing PHP database records require an explicit data migration, including text user IDs, the global-team sentinel, and the cache revision table. No automatic PHP database importer is provided.
