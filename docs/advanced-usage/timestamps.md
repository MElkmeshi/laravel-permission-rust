---
title: Timestamps
weight: 10
---

## Excluding Timestamps from JSON

If you want to exclude timestamps from JSON output of role/permission pivots, you can use your own Role and Permission models and mark the pivot as hidden:

```rust
# #[derive(serde::Serialize)]
# struct Role {
    #[serde(skip_serializing)]
    pivot: serde_json::Value,
# }
```

The built-in `Role` and `Permission` values contain only authorization fields. Replacement models can include `created_at` and `updated_at`; both are populated automatically as UTC RFC 3339 strings.

## Adding Timestamps to Pivots

If you want to add timestamps to your pivot tables, set `pivot_timestamps: true` in `PermissionConfig` before running `CreatePermissionTables`. This adds `created_at` and `updated_at` to all three pivot tables and populates them on attachment. Existing assignments keep their creation timestamp when assigned again.
