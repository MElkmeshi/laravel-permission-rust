---
title: Teams permissions
weight: 5
---

When enabled, teams permissions offers you flexible control for a variety of scenarios. The idea behind teams permissions is inspired by the default permission implementation of [Laratrust](https://laratrust.santigarcor.me/).

## Enabling Teams Permissions Feature

NOTE: These configuration changes must be made **before** performing the migration when first installing the package.

If you have already run a non-team migration and want to upgrade your implementation, run `permission:setup-teams` in your application's command runner to create a new `xxxx_add_teams_fields.rs` migration, then include it in your migration list and migrate your database tables. You can also call `registrar.generate_team_migration("database/migrations")` directly. Generation does not modify the database.

Teams permissions can be enabled in the permission config:

```rust
let config = spatie_permission::PermissionConfig {
    teams: true,
    ..Default::default()
};
```

Also, if you want to use a custom foreign key for teams you set it in the permission config:

```rust
# let mut config = spatie_permission::PermissionConfig::default();
config.column_names.team_foreign_key = "custom_team_id".into();
```

## Working with Teams Permissions

After implementing a solution for selecting a team on the authentication process, set the selected team on the request's principal or authorization handle. Do not use shared mutable state to store the active team.

Your authentication middleware must set `Principal.tenant` before running authorization middleware. A global role is available for assignment in every team, but its assignment to a user belongs only to the selected team.

Example Team Middleware, with a team ID selected and validated by your application's session middleware:

```rust
use spatie_laravel_contracts::{Result, http::{Middleware, Request, Response}};

struct TeamsPermission { team_id: String }

impl Middleware for TeamsPermission {
    fn handle(&self, request: &Request, next: &dyn Fn(&Request) -> Result<Response>) -> Result<Response> {
        let mut request = request.clone();
        if let Some(mut user) = request.auth.user("web").cloned() {
            // session value set on login
            user.principal.tenant = Some(self.team_id.clone());
            request.auth.login(&user.model_type, user.principal);
        }
        next(&request)
    }
}
```

**YOU MUST ALSO** set middleware priority to include your custom middleware before model binding, else you may get *404 Not Found* responses when a *403 Not Authorized* response might be expected:

```rust
# use spatie_laravel_contracts::routing::Router;
# fn example(router: &Router) -> spatie_laravel_contracts::Result<()> {
router.priority(&["auth", "teams", "role", "permission", "bindings"])?;
# Ok(()) }
```

### Using LiveWire?

Livewire is a PHP integration and is not included. A Rust frontend must send the selected team through its authenticated request context. Do not trust a client-provided team ID without checking membership.

## Roles Creating

When creating a role you can pass the `team_id` as an optional parameter:

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar) -> Result<()> {
// with no team_id it creates a global role; global roles can be assigned to any team and they are unique
registrar.create_role("writer", "web", None)?;

// creates a role with team_id = 1; team roles can have the same name on different teams
registrar.create_role("reader", "web", Some("1"))?;

// creating a role without team_id makes the role take the default global team_id
registrar.create_role("reviewer", "web", None)?;
# Ok(())
# }
```

## Roles/Permissions Assignment and Removal

The role/permission assignment and removal for teams are the same as without teams, but they take the handle's `team_id` which is set on login. Sync and removal do not touch another team's assignments.

## Changing The Active Team ID

While your middleware will set a user's `team_id` upon login, you may later need to set it to another team for various reasons. The two most common reasons are these:

### Switching Teams After Login

Construct a new `Subject` with `for_team(team_id)` and obtain a new user handle. Existing handles keep their original context, including when another thread is handling a different team.

### Administrating Team Details

Use a separate team-scoped handle for the team being administered. Do not change the signed-in user's context just to inspect another team.

### Querying Roles/Permissions for Other Teams

```rust
# use spatie_permission::*;
# fn example(user: &User<'_>, new_team_id: &str, gate: &PermissionGate) -> Result<()> {
// set active team_id for this handle
let user = user.for_team(new_team_id)?;

// Now you can check:
let roles = user.roles()?;
let has_role = user.has_role("my_role")?;
user.has_permission_to("foo")?;
gate.can(user.subject(), "bar", &serde_json::Value::Null)?;
// etc
# Ok(())
# }
```

No relationship cache needs to be unset on the user. Assignment lists are loaded for the current handle on each call.

## Defining a Super-Admin on Teams

Global roles can be assigned to different teams, and the team's ID is part of each assignment.

If you want a "Super Admin" global role for a user, when you create a new team you must assign it to your user. Example:

```rust
# use spatie_permission::*;
# use spatie_laravel_contracts::Events;
# use std::sync::Arc;
# fn example(events: &mut dyn Events, registrar: Arc<PermissionRegistrar>) {
events.listen("model.teams.created", Arc::new(move |event| {
# let result = (|| -> spatie_permission::Result<()> {
    // get the admin user and assign roles/permissions on the new team
    let model = event.payload["id"].as_str().map(str::to_owned).unwrap_or_else(|| event.payload["id"].to_string());
    registrar.user(Subject::new("User", "your_user_id", "web").for_team(model))?
        .assign_role("Super Admin")?;
    Ok(())
# })(); result.map_err(|error| spatie_laravel_contracts::Error::Backend(error.to_string()))
}));
# }
```

The original request context stays unchanged; no global team ID needs to be restored. Register the Super-Admin gate callback as described in [Defining a Super-Admin](super-admin.md).
