---
title: Custom Permission Check
weight: 6
---

## Default Permission Check Functionality

By default, this package checks stored permissions before consulting the application's policy gate. Whether a user has a permission or not is determined by checking the user's permissions stored in the database.

In `PermissionConfig`, `register_permission_check_method` is set to `true`, which means this package operates using the default behavior described above. Only set this to `false` if you want to bypass the default operation and implement your own custom logic for checking permissions, as described below.

## Using Custom Permission Check Functionality

However, in some cases, you might want to implement custom logic for checking if the user has a permission or not.

Let's say that your application uses access tokens for authentication and when issuing the tokens, you add a custom claim containing all the permissions the user has. In this case, if you want to check whether the user has the required permission or not based on the permissions in your custom claim in the access token, then you need to implement your own logic for handling this.

You could, for example, supply a `before` callback to handle this:

```rust
# use spatie_permission::{PermissionRegistrar, PermissionGate, Result, Subject};
# use std::sync::Arc;
# fn example(registrar: Arc<PermissionRegistrar>, has_token_permission: impl Fn(&Subject, &str) -> bool + Send + Sync + 'static) {
let gate = PermissionGate::new(registrar, "User").before(Arc::new(move |user, ability, _| {
    Ok(has_token_permission(user, ability).then_some(true))
}));
# }
```

Here `has_token_permission` is a **custom function you need to implement yourself, or call some other method on your model**. Return `None` to continue normal authorization; `Some(false)` explicitly denies an ability.
