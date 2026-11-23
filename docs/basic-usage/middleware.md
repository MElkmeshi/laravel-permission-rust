---
title: Middleware
weight: 11
---

## Default Middleware

For checking against a single permission (see Best Practices) using `can`, you can use the built-in authorization middleware like this:

```rust
use spatie_laravel_contracts::routing::Route;
# use spatie_laravel_contracts::http::{Request, Response};
# fn handler(_: &Request) -> spatie_laravel_contracts::Result<Response> { Ok(Response { status: 200, body: String::new() }) }

Route::get("/", handler).middleware(["can:publish articles"]);

// or with an associated method
use spatie_permission::PermissionRouteExt;
Route::get("/", handler).permission("publish articles");
```

## Package Middleware

This package comes with Role, Permission and RoleOrPermission middleware, selected with `MiddlewareKind`.

The service provider registers their aliases for easy reference elsewhere in your app:

```rust
# use spatie_laravel_contracts::{Runtime, ServiceProvider};
# fn example(app: &mut dyn Runtime) -> spatie_laravel_contracts::Result<()> {
use spatie_permission::PermissionServiceProvider;

PermissionServiceProvider.register(app)?;
PermissionServiceProvider.boot(app)?;
# Ok(()) }
```

Bind a configured `PermissionRegistrar` first, as described in Installation. Existing middleware aliases are preserved.

### Middleware Priority

If your app is triggering *404 Not Found* responses when a *403 Not Authorized* response might be expected, it might be a middleware priority clash. Explore reordering priorities so that this package's middleware runs before your route model-binding middleware. `Router::priority` accepts middleware aliases in execution order.

## Using Middleware in Routes and Controllers

After the provider has registered the aliases as shown above, you can use them in your Routes and Controllers much the same way you use any other middleware:

### Routes

```rust
# use spatie_laravel_contracts::{routing::{Route, RouteGroup, Router}, http::{Request, Response}};
# fn handler(_: &Request) -> spatie_laravel_contracts::Result<Response> { Ok(Response { status: 200, body: String::new() }) }
# fn example(router: &Router) -> spatie_laravel_contracts::Result<()> {
// You can apply middleware to a group of routes:
RouteGroup::default().middleware(["role:manager"]).group(router, [
    // ...
])?;

// Or, for individual routes, apply the middleware directly:
router.add(Route::get("/admin", handler).middleware(["role:manager"]))?;
router.add(Route::get("/articles/create", handler).middleware(["permission:publish articles"]))?;
router.add(Route::get("/articles/{id}", handler).middleware(["role_or_permission:publish articles"]))?;

// for a specific guard:
router.add(Route::get("/api/admin", handler).middleware(["role:manager,api"]))?;

// multiple middleware
router.add(Route::get("/admin/publish", handler).middleware([
    "role:manager",
    "permission:publish articles",
]))?;
# Ok(()) }
```

You can specify multiple roles or permissions with a `|` (pipe) character, which is treated as `OR`:

```rust
# use spatie_laravel_contracts::routing::RouteGroup;
RouteGroup::default().middleware(["role:manager|writer"]);
RouteGroup::default().middleware(["permission:publish articles|edit articles"]);
RouteGroup::default().middleware(["role_or_permission:manager|edit articles"]);

// for a specific guard
RouteGroup::default().middleware(["permission:publish articles|edit articles,api"]);
```

The package also registers `role`, `permission` and `role_or_permission` route methods, which accept a string, an array or an enum converted to `Names`. They can be used on individual routes and on route groups:

```rust
# use spatie_laravel_contracts::{routing::{Route, RouteGroup, Router}, http::{Request, Response}};
# use spatie_permission::PermissionRouteExt;
# fn handler(_: &Request) -> spatie_laravel_contracts::Result<Response> { Ok(Response { status: 200, body: String::new() }) }
# fn example(router: &Router) -> spatie_laravel_contracts::Result<()> {
Route::get("/admin", handler).role("manager");
Route::get("/articles/create", handler).permission(["publish articles", "edit articles"]);

RouteGroup::default().permission("publish articles").group(router, [
    // ...
])?;

RouteGroup::default().prefix("admin").middleware(["auth"]).role("manager").group(router, [
    // ...
])?;
# Ok(()) }
```

The `can_any` and `can_all` methods check a list of permissions, requiring any one of them or all of them. They work on individual routes and groups:

```rust
# use spatie_laravel_contracts::{routing::{Route, RouteGroup, Router}, http::{Request, Response}};
# use spatie_permission::PermissionRouteExt;
# fn handler(_: &Request) -> spatie_laravel_contracts::Result<Response> { Ok(Response { status: 200, body: String::new() }) }
# fn example(router: &Router) -> spatie_laravel_contracts::Result<()> {
Route::get("/articles", handler).can_any(["publish articles", "edit articles"]);
Route::get("/articles", handler).can_all(["publish articles", "edit articles"]);

RouteGroup::default().middleware(["auth:admin"]).can_all(["publish articles", "edit articles"]).group(router, [
    // Requires both permissions for the authenticated admin.
])?;
# Ok(()) }
```

These methods use this package's permission middleware. `can_any()` is an alias for `permission()`. `can_all()` adds a permission middleware check for each array entry, so use separate entries to require separate permissions: a pipe-separated string still means OR within that entry. An empty `can_all([] as [&str; 0])` adds no checks; apply authentication middleware separately when needed.

**Middleware order on groups:** Call `middleware()` before `role()`, `permission()`, `role_or_permission()`, `can_any()` or `can_all()`. A route group's middleware is replaced when `middleware()` is called again, so calling it after a group method removes the role or permission check:

```rust
# use spatie_laravel_contracts::routing::{RouteGroup, Router};
# use spatie_permission::PermissionRouteExt;
# fn example(router: &Router) -> spatie_laravel_contracts::Result<()> {
RouteGroup::default().middleware(["auth"]).role("manager").permission("publish articles").group(router, [
    // Requires authentication, the manager role and the publish articles permission.
])?;
# Ok(()) }
```

To add more middleware without replacing the group's authorization checks, put it on the routes in that group:

```rust
# use spatie_laravel_contracts::{routing::{Route, RouteGroup, Router}, http::{Request, Response}};
# use spatie_permission::PermissionRouteExt;
# fn handler(_: &Request) -> spatie_laravel_contracts::Result<Response> { Ok(Response { status: 200, body: String::new() }) }
# fn example(router: &Router) -> spatie_laravel_contracts::Result<()> {
RouteGroup::default().middleware(["auth"]).role("manager").group(router, [
    Route::get("/", handler).middleware(["throttle:60,1"]),
    // Requires authentication, the manager role and the rate limit.
])?;
# Ok(()) }
```

Individual routes, such as `Route::get(...).role("manager").middleware(["auth"])`, append middleware rather than replace it. Register application middleware such as `throttle` with `Router::alias` before dispatching those routes.

### Controllers

If your controller implements the `HasMiddleware` interface, you can register controller middleware using the `middleware()` method:

```rust
use spatie_laravel_contracts::routing::{HasMiddleware, ControllerMiddleware};

struct ArticleController;

impl HasMiddleware for ArticleController {
    fn middleware() -> Vec<ControllerMiddleware> {
        vec![
            // examples with aliases, pipe-separated names, guards, etc:
            ControllerMiddleware::new("role_or_permission:manager|edit articles"),
            ControllerMiddleware::new("role:author").only(&["index"]),
            ControllerMiddleware::new("role:manager").except(&["show"]),
            ControllerMiddleware::new("permission:delete records,api").only(&["destroy"]),
        ]
    }
}
```

Alternatively, you can use the middleware attribute or the authorization attribute to apply middleware to your controller classes or methods:

```rust
use spatie_permission::controller;

struct ArticleController;

#[controller]
impl ArticleController {
    #[middleware("role:manager", only("index"))]
    fn index() {
        // ...
    }

    #[authorize("publish articles")]
    fn store() {
        // ...
    }
}
```

Attach the controller metadata with `Route::controller::<ArticleController>("index")`. Guests and authenticated users without the required access receive 403. Backend failures remain errors and must not be converted to an allow result.

You can also use the framework's policy gate in your controller methods. See the Model Policies section of these docs.

## Middleware via Static Methods

All of the middleware can also be constructed by calling the associated `using` method, with the registrar, gate, kind, a `|`-separated string and an optional guard:

```rust
# use spatie_permission::*;
# use std::sync::Arc;
# fn example(registrar: Arc<PermissionRegistrar>, gate: Arc<PermissionGate>) -> Result<()> {
PermissionMiddleware::using(registrar.clone(), gate.clone(), MiddlewareKind::Role, "manager", None)?;

PermissionMiddleware::using(
    registrar.clone(), gate.clone(), MiddlewareKind::Permission, "publish articles|edit articles", None,
)?;

PermissionMiddleware::using(
    registrar, gate, MiddlewareKind::RoleOrPermission, "manager|edit articles", None,
)?;
# Ok(()) }
```
