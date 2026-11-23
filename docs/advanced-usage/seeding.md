---
title: Database Seeding
weight: 2
---

## Flush cache before/after seeding

You may discover that it is best to flush this package's cache **BEFORE seeding, to avoid cache conflict errors**.

And if you bypass model events in your seeders, flush it **AFTER creating any roles/permissions as well, before assigning or granting them**.

```rust
# use spatie_permission::{PermissionRegistrar, Result};
# fn example(registrar: &PermissionRegistrar) -> Result<()> {
registrar.forget_cached_permissions()?;
# Ok(()) }
```

You can optionally flush the cache before seeding in your test setup (see the Testing page in the docs).

Or it can be done directly in a seeder function, as shown below.

## Database Cache Store

If you supply a database cache adapter, install its cache tables before performing any cache operations. This package does strategic cache resets in various places.

## Roles/Permissions Seeder

Here is a sample seeder, which first clears the cache, creates permissions and then assigns permissions to roles (the order of these steps is intentional):

```rust
# use spatie_permission::{PermissionRegistrar, Result};
# fn roles_and_permissions_seeder(registrar: &PermissionRegistrar) -> Result<()> {
    // Reset cached roles and permissions
    registrar.forget_cached_permissions()?;

    // create permissions
    registrar.create_permission("edit articles", "web")?;
    registrar.create_permission("delete articles", "web")?;
    registrar.create_permission("publish articles", "web")?;
    registrar.create_permission("unpublish articles", "web")?;

    registrar.forget_cached_permissions()?;

    let role = registrar.create_role("writer", "web", None)?;
    registrar.role(&role)?.give_permission_to("edit articles")?;

    let role = registrar.create_role("moderator", "web", None)?;
    registrar.role(&role)?.give_permissions_to(["publish articles", "unpublish articles"])?;

    let role = registrar.create_role("super-admin", "web", None)?;
    registrar.role(&role)?.give_permissions_to(registrar.permissions()?.iter())?;
# Ok(()) }
```

## User Seeding with Factories and States

To use factory states to assign roles after creating users, apply the active state before saving, then assign the role after creating:

```rust
# use spatie_permission::{PermissionRegistrar, Authenticatable, Result};
# #[derive(serde::Serialize, serde::Deserialize)] struct User { id: Option<i64>, status: i64 }
# impl spatie_laravel_contracts::database::Model for User { const TABLE: &'static str = "users"; fn id(&self) -> Option<i64> { self.id } fn set_id(&mut self, id: i64) { self.id = Some(id); } }
# impl Authenticatable for User { const MODEL_TYPE: &'static str = "User"; }
# fn example(registrar: &PermissionRegistrar, definition: impl Fn() -> User) -> Result<()> {
// Factory state:
let active = |mut user: User| -> Result<User> {
    user.status = 1;
    registrar.save_model(&mut user)?;
    registrar.for_model(&user)?.assign_role("ActiveMember")?;
    Ok(user)
};

// Seeder:
// To create 4 users using this 'active' state in a Seeder:
let users = (0..4).map(|_| active(definition())).collect::<Result<Vec<_>>>()?;
# Ok(()) }
```

To seed multiple users and then assign each of them a role, WITHOUT using factory states:

```rust
# use spatie_permission::{PermissionRegistrar, Authenticatable, Result};
# #[derive(serde::Serialize, serde::Deserialize)] struct User { id: Option<i64> }
# impl spatie_laravel_contracts::database::Model for User { const TABLE: &'static str = "users"; fn id(&self) -> Option<i64> { self.id } fn set_id(&mut self, id: i64) { self.id = Some(id); } }
# impl Authenticatable for User { const MODEL_TYPE: &'static str = "User"; }
# fn example(registrar: &PermissionRegistrar, definition: impl Fn() -> User) -> Result<()> {
let users = (0..50).map(|_| {
    let mut user = definition();
    registrar.save_model(&mut user)?;
    Ok(user)
}).collect::<Result<Vec<_>>>()?;
for user in &users {
    registrar.for_model(user)?.assign_role("Member")?;
}
# Ok(()) }
```

## Speeding up seeding for large data sets

When seeding large quantities of roles or permissions you may consider using the framework's `Database::insert` instead of `create_permission`, as this bypasses all the internal checks that this package does when creating permissions (including extra queries to verify existence, test guards, etc).

```rust
# use spatie_laravel_contracts::database::Database;
# fn example(database: &mut dyn Database) -> spatie_laravel_contracts::Result<()> {
let array_of_permission_names = ["writer", "editor"];
let permissions = array_of_permission_names.map(|permission| serde_json::json!({
        "name": permission, "guard_name": "web"
}));

for permission in permissions {
    database.insert("permissions", &serde_json::from_value(permission)?)?;
}
# Ok(()) }
```

Alternatively you could use `Database::insert`, as long as you also provide all the required data fields. One example of this is shown below ... but note that this example hard-codes the table names and field names, thus does not respect any customizations you may have in your permissions config.

```rust
# use spatie_permission::*;
# use serde_json::json;
# use spatie_laravel_contracts::database::Database;
# fn example(registrar: &PermissionRegistrar, database: &mut dyn Database) -> Result<()> {
let permissions_by_role = [
    ("admin", vec!["restore posts", "force delete posts"]),
    ("editor", vec!["create a post", "update a post", "delete a post"]),
    ("viewer", vec!["view all posts", "view a post"]),
];

let mut insert_permissions = |role: &str| -> Result<Vec<i64>> {
    permissions_by_role.iter().find(|(name, _)| *name == role).unwrap().1.iter()
        .map(|name| Ok(database.insert("permissions", &serde_json::from_value(json!({"name":name,"guard_name":"web"}))?)?))
        .collect()
};

let permission_ids_by_role = [
    ("admin", insert_permissions("admin")?),
    ("editor", insert_permissions("editor")?),
    ("viewer", insert_permissions("viewer")?),
];

for (role, permission_ids) in permission_ids_by_role {
    let role = registrar.find_role(role, "web", None)?;
    for id in permission_ids {
        database.insert("role_has_permissions", &serde_json::from_value(json!({
            "role_id":role.id, "permission_id":id,
        }))?)?;
    }
}

// and also add the command to flush the cache again now after doing all these inserts
# Ok(()) }
```

**CAUTION**: ANY TIME YOU DIRECTLY RUN DB QUERIES you are bypassing cache-control features. So you will need to manually flush the package cache AFTER running direct DB queries, even in a seeder.
