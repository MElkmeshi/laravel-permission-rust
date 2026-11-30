---
title: Install and connect the application
weight: 2
---

# Install and connect the application

Use the dependencies and migration in the [README](https://github.com/spatie/laravel-permission-rust/blob/main/README.md). Rust 1.99+ is required by
the framework. Nothing is published from this repository.

Your account model must implement Laravel's `Model` and `Authenticatable`. Use the framework
derive and real provider. This is the same setup the integration tests use:

```rust,no_run
use laravel::{Application, auth::{Authenticatable, RememberToken}, hash::PasswordHash, model::{self, model}};
use spatie_permission::PermissionRegistrar;

#[model(table = "accounts")]
#[derive(Authenticatable)]
pub struct Account {
    pub id: i64,
    pub email: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
}

let app = Application::configure()
    .with_services(|services| { services.instance(PermissionRegistrar::default()); })
    .with_auth(|auth, _| { auth.session::<model::Users<Account>>(); })
    .with_commands(|commands, _| {
        spatie_permission::register_commands::<Account, spatie_permission::Role>(commands);
    })
    .create();
```

Create your `accounts` table in its own registered migration, with an ID, unique email,
password and remember token. Configure the SQLite connection with `DB_CONNECTION=sqlite` and
`DATABASE_URL=sqlite://app.sqlite?mode=rwc`. Real web routes need `APP_KEY` for encrypted cookies.
The framework's `.for_testing(...)` generates a test key; it is not a production key.

The package does not own the application or open a parallel database connection. Every query
uses Laravel's current application context and its ambient transaction. Outside HTTP, use
`app.scope(async || { ... })`. Register the permission migration once; it is not run by the
registrar's constructor.

The default models use integer role and permission keys. For application-owned models, UUIDs,
ULIDs, custom columns or timestamps, see [custom models and IDs](models-and-ids.md). Use the same
model selection for the registrar, migration, commands and middleware.
