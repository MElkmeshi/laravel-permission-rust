---
title: Exceptions
weight: 3
---

If you need to override errors returned by this package, match its `Error` variants in your application's error handling.

An example is shown below for your convenience, but nothing here is specific to this package other than the name of the error.

```rust
use spatie_permission::Error;
use serde_json::{Value, json};

fn render(error: &Error) -> Option<Value> {
    match error {
        Error::Unauthorized | Error::NotLoggedIn => Some(json!({
            "responseMessage": "You do not have the required authorization.",
            "responseStatus": 403,
        })),
        _ => None,
    }
}
```

All package errors are declared in `src/error.rs`. Unknown role and permission checks have distinct errors. `check_permission_to` converts an unknown permission to `false` without suppressing database or cache errors.
