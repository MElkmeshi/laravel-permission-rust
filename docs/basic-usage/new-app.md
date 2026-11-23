---
title: Example App
weight: 90
---

## Creating A Demo App

If you want to just try out the features of this package you can get started with the following.

The examples on this page are primarily added for assistance in creating a quick demo app for troubleshooting purposes, for convenient sharing to collaborate or get support.

### Initial setup:

Follow Installation to add the local path dependency and create a registrar. The included `examples/artisan.rs` shows SQLite persistence and service-provider registration without an HTTP server or login screens.

```sh
cargo new mypermissionsdemo
cd mypermissionsdemo
git add .
git commit -m "Fresh application"
```

Add this package as a path dependency as described in Installation, bind your registrar and register the service provider. Run `registrar.migrate()` to create the SQLite tables. Implement `Authenticatable` for your User model. Login screens, password hashing and credential validation belong to your application, not this package.

### Add some basic permissions

```rust
# use spatie_permission::{PermissionRegistrar, Authenticatable, Result};
# #[derive(serde::Serialize, serde::Deserialize)] struct User { id: Option<i64>, name: String, email: String }
# impl spatie_laravel_contracts::database::Model for User { const TABLE: &'static str = "users"; fn id(&self) -> Option<i64> { self.id } fn set_id(&mut self, id: i64) { self.id = Some(id); } }
# impl Authenticatable for User { const MODEL_TYPE: &'static str = "User"; }
# fn permissions_demo_seeder(registrar: &PermissionRegistrar) -> Result<()> {
    // Reset cached roles and permissions
    registrar.forget_cached_permissions()?;

    // create permissions
    registrar.create_permission("edit articles", "web")?;
    registrar.create_permission("delete articles", "web")?;
    registrar.create_permission("publish articles", "web")?;
    registrar.create_permission("unpublish articles", "web")?;

    // create roles and assign existing permissions
    let role1 = registrar.create_role("writer", "web", None)?;
    registrar.role(&role1)?.give_permission_to("edit articles")?;
    registrar.role(&role1)?.give_permission_to("delete articles")?;

    let role2 = registrar.create_role("admin", "web", None)?;
    registrar.role(&role2)?.give_permission_to("publish articles")?;
    registrar.role(&role2)?.give_permission_to("unpublish articles")?;

    let role3 = registrar.create_role("Super-Admin", "web", None)?;
    // gets all permissions via the gate's before rule

    // create demo users
    let mut user = User {
        name: "Example User".into(),
        email: "tester@example.com".into(),
# id: None,
    };
    registrar.save_model(&mut user)?;
# let user = registrar.for_model(&user)?;
    user.assign_role(&role1)?;

    let mut user = User {
        name: "Example Admin User".into(),
        email: "admin@example.com".into(),
# id: None,
    };
    registrar.save_model(&mut user)?;
# let user = registrar.for_model(&user)?;
    user.assign_role(&role2)?;

    let mut user = User {
        name: "Example Super-Admin User".into(),
        email: "superadmin@example.com".into(),
# id: None,
    };
    registrar.save_model(&mut user)?;
# let user = registrar.for_model(&user)?;
    user.assign_role(&role3)?;
# Ok(()) }
```

The package stores assignments, not passwords. `save_model` persists the three application users on the same connection; your application must create its User table first. Call the seeder after running your migrations:

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar, permissions_demo_seeder: impl Fn(&PermissionRegistrar) -> Result<()>) -> Result<()> {
registrar.migrate()?;
permissions_demo_seeder(registrar)?;
# Ok(()) }
```

### Grant Super-Admin access

Super-Admins are a common feature. The following approach allows that when your Super-Admin user is logged in, all permission-checks in your app which call the gate will return true.

- Create a role named `Super-Admin`. (Or whatever name you wish; but use it consistently just like you must with any role name.)
- Add a `before` callback to the gate:

```rust
# use spatie_permission::{PermissionRegistrar, PermissionGate};
# use std::sync::Arc;
# fn example(registrar: Arc<PermissionRegistrar>) {
# let roles = registrar.clone();
let gate = PermissionGate::new(registrar, "User").before(Arc::new(move |user, _, _| {
    Ok(roles.user(user.clone())?.has_role("Super-Admin")?.then_some(true))
}));
# }
```

### Application Code

The permissions created in the seeder above imply that there will be some sort of Posts or Article features, and that various users will have various access control levels to manage/view those objects.

Your app supplies models, controllers, routes, views, factories, policies, tests, middleware, and maybe additional seeders. The bundled example is a command-line application, not an HTTP application generator.

### Quick Examples

If you are creating a demo app for reporting a bug or getting help with troubleshooting something, skip this section and proceed to "Sharing" below.

```blade
<div class="p-6 text-gray-900">
    You're logged in!
</div>
@can('edit articles')
You can EDIT ARTICLES.
@endcan
@can('publish articles')
You can PUBLISH ARTICLES.
@endcan
@can('only super-admins can see this section')
Congratulations, you are a super-admin!
@endcan
```

With the above code, each respective user will see different messages based on that access.

Here's a routes example. Apply the middleware to the profile routes:

```rust
# use spatie_laravel_contracts::{routing::{Router, Route, RouteGroup}, http::{Request, Response}};
# fn edit(_: &Request) -> spatie_laravel_contracts::Result<Response> { Ok(Response { status: 200, body: String::new() }) }
# use edit as update;
# use edit as destroy;
# fn example(router: &Router) -> spatie_laravel_contracts::Result<()> {
RouteGroup::default().middleware(["role_or_permission:publish articles"]).group(router, [
    Route::get("/profile", edit),
    Route::patch("/profile", update),
    Route::delete("/profile", destroy),
])?;
# Ok(()) }
```

With the above change, you will be unable to access the user "Profile" page unless you are logged in with "admin" or "super-admin". You could change `role_or_permission:publish articles` to `role:writer` to make it only available to the test user.

## Sharing

To share your app on GitHub for easy collaboration, create a repository with the appropriate access controls, then link your local repo and upload the code:

```sh
git remote add origin git@github.com:YOURUSERNAME/REPONAME.git
git push -u origin main
```

The above only needs to be done once. Then add the rest of your code by making new commits:

```sh
git add .
git commit -m "Explain what your commit is about here"
git push origin main
```

Repeat the above process whenever you change code that you want to share. Do not publish private dependencies, credentials or application data. For a reproduction, include your `PermissionConfig`, source revision, seed data without personal information, and the failing test.
