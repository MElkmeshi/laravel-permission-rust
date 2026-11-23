---
title: Passport Client Credentials Grant usage
weight: 12
---

Passport itself is not ported or bundled. The permission package accepts non-user subjects, including an authenticated client supplied by your authentication adapter.

## Install Passport

For PHP applications, follow the [Passport documentation](https://laravel.com/docs/passport). There is no Rust Passport installation command provided by this package.

## Extend the Client model

The client model should implement `Authenticatable`, using a distinct model type and the configured guard name:

```rust
use spatie_permission::Authenticatable;
# #[derive(serde::Serialize, serde::Deserialize)] struct Client { id: Option<i64> }
# impl spatie_laravel_contracts::database::Model for Client { const TABLE: &'static str = "clients"; fn id(&self) -> Option<i64> { self.id } fn set_id(&mut self, id: i64) { self.id = Some(id); } }

impl Authenticatable for Client {
    const MODEL_TYPE: &'static str = "Client";
    fn guard_name_property(&self) -> Option<Vec<String>> { Some(vec!["api".into()]) }

    // or

    fn guard_names(&self) -> Option<Vec<String>> { Some(vec!["api".into()]) }
}
```

The client should either provide `guard_name_property()` or `guard_names()`. They should return the configured guard name for the token driver. The authentication adapter must validate its credentials before placing it in the request's authentication context:

```rust
# use spatie_laravel_contracts::{Principal, http::Authentication};
# fn example(auth: &mut Authentication, client: Principal) {
auth.login_client("Client", client);
# }
```

## Middleware

All middleware provided by this package work with the Client. Wrap client routes in your credential-validation middleware, not `auth:api`, which requires a user identity. Use the client's actual model type so its assignments cannot collide with User assignments.

## Config

Finally, update the configuration as well. Setting `use_passport_client_credentials` to `true` will make sure that the right checks are performed.

```rust
# use spatie_permission::PermissionConfig;
let config = PermissionConfig {
    use_passport_client_credentials: true,
    ..PermissionConfig::default()
};
```
