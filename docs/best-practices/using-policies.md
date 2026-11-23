---
title: Model Policies
weight: 2
---

The best way to incorporate access control for application features is with model policies.

Using Policies allows you to simplify things by abstracting your "control" rules into one place, where your application logic can be combined with your permission rules.

Jeffrey Way explains the concept simply in the [Laravel 6 Authorization Filters](https://laracasts.com/series/laravel-6-from-scratch/episodes/51) and [policies](https://laracasts.com/series/laravel-6-from-scratch/episodes/63) videos and in other related lessons in that chapter. He also mentions how to set up a super-admin, both in a model policy and globally in your application.

Here's a partial example of a PostPolicy which could control access to Post model records:

```rust
use spatie_permission::{PermissionGate, Subject, Result};
use serde_json::Value;

struct Post { published: bool, user_id: String }
struct PostPolicy<'a> { gate: &'a PermissionGate }

impl PostPolicy<'_> {
    fn view(&self, user: Option<&Subject>, post: &Post) -> Result<bool> {
        if post.published { return Ok(true); }
        let Some(user) = user else { return Ok(false); };
        if self.gate.can(user, "view unpublished posts", &Value::Null)? { return Ok(true); }
        Ok(user.id == post.user_id)
    }

    fn create(&self, user: &Subject) -> Result<bool> {
        self.gate.can(user, "create posts", &Value::Null)
    }

    fn update(&self, user: &Subject, post: &Post) -> Result<bool> {
        if self.gate.can(user, "edit all posts", &Value::Null)? { return Ok(true); }
        if self.gate.can(user, "edit own posts", &Value::Null)? { return Ok(user.id == post.user_id); }
        Ok(false)
    }

    fn delete(&self, user: &Subject, post: &Post) -> Result<bool> {
        if self.gate.can(user, "delete any post", &Value::Null)? { return Ok(true); }
        if self.gate.can(user, "delete own posts", &Value::Null)? { return Ok(user.id == post.user_id); }
        Ok(false)
    }
}
```

Call these methods from your controller or a framework `Gate` adapter. The adapter passed to `PermissionGate::policies` receives the principal and resource. Keep permission-name checks separate from policy ability names so the fallback does not recursively call itself.
