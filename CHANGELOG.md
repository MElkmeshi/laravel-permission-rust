# Changelog

## Unreleased

- Isolate cached grants by a persisted database namespace as well as revision and configuration.
- Upgrade existing revision tables without changing grants; refresh older cached snapshots.

## 0.1.0

Initial v1 port with roles, permissions, guards, teams, wildcard permissions, caching, middleware and commands. Includes replacement models, configurable schemas, UUID/ULID keys, database scopes, shared transactions, route/controller/template integration and team-upgrade migrations. See [PARITY.md](PARITY.md) for framework additions and deliberate differences.
