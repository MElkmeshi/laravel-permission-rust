---
title: Wildcard permissions
weight: 6
---

When enabled, wildcard permissions offer you a flexible representation for a variety of permission schemes. 

The wildcard permissions implementation is inspired by the default permission implementation of 
 [Apache Shiro](https://shiro.apache.org/permissions.html). See the Shiro documentation for more examples and deeper explanation of the concepts.

## Enabling Wildcard Features

Wildcard permissions can be enabled in the permission config file:

```rust
let config = spatie_permission::PermissionConfig {
    enable_wildcard_permission: true,
    ..Default::default()
};
```

## Wildcard Syntax

A wildcard permission string is made of one or more parts separated by dots (.).

```rust
let permission = "posts.create.1";
```

The meaning of each part of the string depends on the application layer. 

> You can use as many parts as you like. So you are not limited to the three-tiered structure, even though 
this is the common use-case, representing `{resource}.{action}.{target}`.

> **NOTE: You must actually create the wildcarded permissions** (eg: `posts.create.1`) before you can assign them.

> **NOTE: You must create any wildcard permission patterns** (eg: `posts.create.*`) before you can assign them. With wildcard checks enabled, a requested name does not have to exist as a separate record. This matches the PHP implementation, despite the older wording of this page.

## Using Wildcards

> ALERT: The `*` means "ALL". It does **not** mean "ANY".

Each part can also contain wildcards (`*`). So let's say we assign the following permission to a user:

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar, user: &User<'_>) -> Result<()> {
registrar.create_permission("posts.*", "web")?;
user.give_permission_to("posts.*")?;
// is the same as
registrar.create_permission("posts", "web")?;
user.give_permission_to("posts")?;
# Ok(())
# }
```

Given the example above, everyone who is assigned to this permission will be allowed every action on posts. It is not necessary to use a 
wildcard on the last part of the string. This is automatically assumed.

```rust
# use spatie_permission::*;
# fn example(gate: &PermissionGate, user: &User<'_>) -> Result<()> {
// will be true
gate.can(user.subject(), "posts.create", &serde_json::Value::Null)?;
gate.can(user.subject(), "posts.edit", &serde_json::Value::Null)?;
gate.can(user.subject(), "posts.delete", &serde_json::Value::Null)?;
# Ok(())
# }
```
(The requested names need not be created when wildcard checks are enabled.)

## Meaning of the * Asterisk

The `*` means "ALL". It does **not** mean "ANY".

Thus `can('post.*')` will only pass if the user has been assigned `post.*` explicitly, and the `post.*` Permission has been created.


## Subparts

Besides the use of parts and wildcards, subparts can also be used. Subparts are divided with commas (,). This is a 
powerful feature that lets you create complex permission schemes.

```rust
# use spatie_permission::*;
# fn example(registrar: &PermissionRegistrar, user: &User<'_>) -> Result<()> {
// user can only do the actions create, update and view on both resources posts and users
registrar.create_permission("posts,users.create,update,view", "web")?;
user.give_permission_to("posts,users.create,update,view")?;

// user can do the actions create, update, view on any available resource
registrar.create_permission("*.create,update,view", "web")?;
user.give_permission_to("*.create,update,view")?;

// user can do any action on posts with ids 1, 4 and 6 
registrar.create_permission("posts.*.1,4,6", "web")?;
user.give_permission_to("posts.*.1,4,6")?;
# Ok(())
# }
```

> Remember: the meaning of each 'part' is determined by your application! So, you are free to use each part as you like. And you can use as many parts and subparts as you want.
