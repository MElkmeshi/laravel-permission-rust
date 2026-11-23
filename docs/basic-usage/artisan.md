---
title: Artisan Commands
weight: 10
---

## Creating roles and permissions with Artisan Commands

You can create a role or permission from the console with artisan commands. The local example hosts these commands against SQLite. Set `PERMISSION_DATABASE` to select the database file. Set `PERMISSION_TEAMS=1` to enable teams.

```bash
cargo run --example artisan -- permission:create-role writer
```

```bash
cargo run --example artisan -- permission:create-permission "edit articles"
```

When creating permissions/roles for specific guards you can specify the guard names as a second argument:

```bash
cargo run --example artisan -- permission:create-role writer web
```

```bash
cargo run --example artisan -- permission:create-permission "edit articles" web
```

When creating roles you can also create and link permissions at the same time:

```bash
cargo run --example artisan -- permission:create-role writer web "create articles|edit articles"
```

When creating roles with teams enabled you can set the team id by adding the `--team-id` parameter:

```bash
cargo run --example artisan -- permission:create-role --team-id=1 writer
cargo run --example artisan -- permission:create-role writer api --team-id=1
```

The provider also registers `permission:assign-role NAME USER_ID [GUARD] [MODEL_TYPE] [--team-id=ID]` and `permission:setup-teams`. Configure your application's framework `UserProvider` through `with_user_provider` before using the assignment command. It verifies that the user exists before creating or assigning a role. Without a provider it fails rather than creating an orphan assignment. The standalone example has no user table or provider. `setup-teams` generates a migration file in `database/migrations`; include the generated migration in your application's migration list and run it separately.

## Displaying roles and permissions in the console

There is also a `show` command to show a table of roles and permissions per guard:

```bash
cargo run --example artisan -- permission:show
```

Specify a guard and one of the `default`, `borderless`, `compact` or `box` styles as optional arguments. Permissions are rows and roles are columns. A check mark shows an assigned permission; a dot shows a missing assignment. With teams enabled, role columns include their team ID. Roles without permissions are shown too.

Commands accept `--help` for their usage signature and reject unsupported options or extra arguments. Both `--team-id=1` and `--team-id 1` are accepted. Use `--` before a name that starts with `-`.

## Resetting the Cache

When you use the built-in functions for manipulating roles and permissions, the cache is automatically reset for you, and relations are reloaded for the current handle.

See the [Cache](../advanced-usage/cache.md) section of these docs for detailed specifics.

If you need to manually reset the cache for this package, you may use the following artisan command:

```bash
cargo run --example artisan -- permission:cache-reset
```

The example uses an in-memory cache. In an application, run the registered command against the same cache adapter as its registrar. Again, it is more efficient to use the API provided by this package, instead of manually clearing the cache.
