use serde_json::{Value, json};
use spatie_laravel_contracts::{
    Cache, Clock, Event, Events, Principal, Runtime, ServiceProvider,
    database::Database,
    http::{ConditionalDirective, Middleware, Request, Response},
    instance, resolve,
};
use spatie_laravel_standin::{
    Application,
    adapters::{LocalEvents, LocalGate, MemoryCache},
    database::SqliteDatabase,
};
use spatie_permission::{
    Directive, Error, Identifier, MiddlewareKind, PermissionConfig, PermissionDirective,
    PermissionGate, PermissionMiddleware, PermissionRegistrar, PermissionServiceProvider, Subject,
    Wildcard, WildcardPermission,
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

fn registrar(config: PermissionConfig) -> PermissionRegistrar {
    let registrar = PermissionRegistrar::new(
        SqliteDatabase::memory().unwrap(),
        Arc::new(MemoryCache::default()),
        config,
    )
    .unwrap();
    registrar.migrate().unwrap();
    registrar
}

fn subject(id: &str) -> Subject {
    Subject::new("User", id, "web")
}

struct DemoUsers;
impl spatie_laravel_contracts::http::UserProvider for DemoUsers {
    fn find(
        &self,
        model_type: &str,
        id: &str,
        guard: &str,
    ) -> spatie_laravel_contracts::Result<Option<spatie_laravel_contracts::http::Authenticated>>
    {
        Ok(
            (model_type == "User" && id == "7" && guard == "web").then(|| {
                spatie_laravel_contracts::http::Authenticated {
                    model_type: model_type.into(),
                    principal: Principal {
                        id: id.into(),
                        guard: guard.into(),
                        tenant: None,
                    },
                }
            }),
        )
    }
}

#[test]
fn roles_inherit_permissions_without_turning_them_into_direct_permissions() {
    let registrar = registrar(PermissionConfig::default());
    let role = registrar.create_role("writer", "web", None).unwrap();
    let edit = registrar.create_permission("edit articles", "web").unwrap();
    registrar
        .create_permission("delete articles", "web")
        .unwrap();
    registrar
        .role(&role)
        .unwrap()
        .give_permission_to(&edit)
        .unwrap();
    let user = registrar.user(subject("42")).unwrap();
    user.assign_role("writer")
        .unwrap()
        .give_permission_to("delete articles")
        .unwrap();
    assert!(user.has_permission_to("edit articles").unwrap());
    assert!(!user.has_direct_permission("edit articles").unwrap());
    assert!(user.has_permission_via_role("edit articles").unwrap());
    assert!(user.has_direct_permission("delete articles").unwrap());
    assert_eq!(user.get_all_permissions().unwrap().len(), 2);
    user.give_permission_to("edit articles").unwrap();
    assert_eq!(user.get_all_permissions().unwrap().len(), 2);
    user.revoke_permission_to("edit articles").unwrap();
    assert!(user.has_permission_to("edit articles").unwrap());
    registrar
        .role(&role)
        .unwrap()
        .revoke_permission_to("edit articles")
        .unwrap();
    assert!(!user.has_permission_to("edit articles").unwrap());
    assert!(user.has_permission_to("delete articles").unwrap());
}

#[test]
fn role_sets_are_idempotent_and_failed_sync_preserves_assignments() {
    let registrar = registrar(PermissionConfig::default());
    for name in ["writer", "admin", "reader"] {
        registrar.create_role(name, "web", None).unwrap();
    }
    let user = registrar.user(subject("1")).unwrap();
    user.assign_roles(["writer", "admin", "writer"]).unwrap();
    assert_eq!(user.get_role_names().unwrap(), ["writer", "admin"]);
    assert!(user.has_all_roles(["writer", "admin"]).unwrap());
    assert!(user.has_any_role(["missing", "admin"]).unwrap());
    assert!(user.has_exact_roles(["admin", "writer", "writer"]).unwrap());
    assert!(!user.has_exact_roles(["writer"]).unwrap());
    assert!(user.sync_roles(["reader", "missing"]).is_err());
    assert!(user.has_exact_roles(["writer", "admin"]).unwrap());
    user.sync_roles(["reader"]).unwrap();
    assert!(user.has_exact_roles(["reader"]).unwrap());
    user.sync_roles(Vec::<Identifier>::new()).unwrap();
    assert!(user.roles().unwrap().is_empty());
}

#[test]
fn permission_sets_validate_every_input_before_removing_anything() {
    let registrar = registrar(PermissionConfig::default());
    for name in ["read", "write", "delete"] {
        registrar.create_permission(name, "web").unwrap();
    }
    let user = registrar.user(subject("1")).unwrap();
    user.give_permissions_to(["read", "write"]).unwrap();
    assert!(user.sync_permissions(["delete", "unknown"]).is_err());
    assert!(user.has_all_permissions(["read", "write"]).unwrap());
    assert!(!user.has_permission_to("delete").unwrap());
    assert!(matches!(
        user.has_permission_to("unknown"),
        Err(Error::PermissionDoesNotExist(..))
    ));
    assert!(!user.check_permission_to("unknown").unwrap());
    assert!(!user.has_all_permissions(["read", "unknown"]).unwrap());
    assert!(user.has_any_permission(["unknown", "write"]).unwrap());
    user.sync_permissions(["delete"]).unwrap();
    assert!(!user.has_permission_to("read").unwrap());
    assert!(user.has_permission_to("delete").unwrap());
}

#[test]
fn guards_and_polymorphic_model_types_do_not_share_assignments() {
    let registrar = registrar(PermissionConfig::default());
    let api_permission = registrar.create_permission("publish", "api").unwrap();
    let web_permission = registrar.create_permission("publish", "web").unwrap();
    let api_role = registrar.create_role("writer", "api", None).unwrap();
    registrar.create_role("writer", "web", None).unwrap();
    let web = registrar.user(subject("5")).unwrap();
    let api = registrar.user(Subject::new("User", "5", "api")).unwrap();
    let other = registrar.user(Subject::new("Client", "5", "web")).unwrap();
    assert!(matches!(
        web.give_permission_to(&api_permission),
        Err(Error::GuardDoesNotMatch { .. })
    ));
    assert!(matches!(
        web.assign_role(&api_role),
        Err(Error::GuardDoesNotMatch { .. })
    ));
    web.give_permission_to(&web_permission)
        .unwrap()
        .assign_role("writer")
        .unwrap();
    assert!(web.has_permission_to("publish").unwrap());
    assert!(!api.has_permission_to("publish").unwrap());
    assert!(!other.has_permission_to("publish").unwrap());
    assert!(!api.has_role("writer").unwrap());
    assert!(!other.has_role("writer").unwrap());
}

#[test]
fn numeric_names_are_not_ids_and_unpersisted_or_forged_models_do_not_grant_access() {
    let registrar = registrar(PermissionConfig::default());
    let permission = registrar.create_permission("999", "web").unwrap();
    let user = registrar.user(subject("1")).unwrap();
    user.give_permission_to("999").unwrap();
    assert!(user.has_permission_to(permission.id.unwrap()).unwrap());
    assert!(user.has_permission_to("999").unwrap());
    assert!(user.has_permission_to(999_i64).is_err());
    let mut forged = permission.clone();
    forged.id = None;
    assert!(user.give_permission_to(&forged).is_err());
    forged.id = Some(999.into());
    assert!(user.give_permission_to(&forged).is_err());
}

#[test]
fn teams_scope_global_roles_and_direct_permissions_and_sync_only_the_current_team() {
    let registrar = registrar(PermissionConfig {
        teams: true,
        ..PermissionConfig::default()
    });
    let global = registrar.create_role("admin", "web", None).unwrap();
    let writer_a = registrar.create_role("writer", "web", Some("A")).unwrap();
    let writer_b = registrar.create_role("writer", "web", Some("B")).unwrap();
    registrar.create_permission("edit", "web").unwrap();
    registrar.create_permission("delete", "web").unwrap();
    registrar
        .role(&writer_a)
        .unwrap()
        .give_permission_to("edit")
        .unwrap();
    registrar
        .role(&writer_b)
        .unwrap()
        .give_permission_to("delete")
        .unwrap();
    let team_a = registrar.user(subject("1").for_team("A")).unwrap();
    let team_b = registrar.user(subject("1").for_team("B")).unwrap();
    team_a
        .assign_roles([&global, &writer_a])
        .unwrap()
        .give_permission_to("delete")
        .unwrap();
    assert!(team_a.has_all_permissions(["edit", "delete"]).unwrap());
    assert!(!team_b.has_any_permission(["edit", "delete"]).unwrap());
    assert!(team_b.assign_role(&writer_a).is_err());
    team_b.assign_roles([&global, &writer_b]).unwrap();
    team_a.sync_roles(Vec::<Identifier>::new()).unwrap();
    team_a.sync_permissions(Vec::<Identifier>::new()).unwrap();
    assert!(team_b.has_exact_roles([&global, &writer_b]).unwrap());
    assert!(team_b.has_permission_to("delete").unwrap());
    assert!(!team_b.has_permission_to("edit").unwrap());
    assert!(
        !registrar
            .user(subject("1"))
            .unwrap()
            .has_role(&global)
            .unwrap()
    );
}

#[test]
fn disabled_teams_reject_context_instead_of_silently_authorizing_another_team() {
    let registrar = registrar(PermissionConfig::default());
    assert!(matches!(
        registrar.user(subject("1").for_team("A")),
        Err(Error::TeamsNotEnabled)
    ));
    assert!(matches!(
        registrar.create_role("writer", "web", Some("A")),
        Err(Error::TeamsNotEnabled)
    ));
}

#[test]
fn wildcard_matching_follows_php_parts_subparts_and_all_not_any() {
    let wildcard = WildcardPermission;
    for (assigned, requested, expected) in [
        ("posts", "posts.edit.1", true),
        ("posts.*", "posts", false),
        ("posts.*", "posts.edit.1", true),
        ("posts.edit", "posts.*", false),
        ("posts,users.create,update,view", "users.update.1", true),
        ("posts,users.create,update,view", "users.delete", false),
        ("posts.*.1,4,6", "posts.edit.4", true),
        ("posts.*.1,4,6", "posts.edit.2", false),
        ("posts.*.1,4,6", "posts.edit.*", false),
        ("posts.*.1,4,6", "posts.edit.1,4,6", false),
        ("posts.*.1,4,6", "posts.edit.6,4,1", false),
        ("*", "anything.at.any.depth", true),
        ("posts", "Posts.edit", false),
    ] {
        assert_eq!(
            wildcard.implies(assigned, requested).unwrap(),
            expected,
            "{assigned} -> {requested}"
        );
    }
    for malformed in ["", ".posts", "posts..edit", "posts,", "posts. "] {
        assert!(wildcard.validate(malformed).is_err());
    }
    let registrar = registrar(PermissionConfig {
        enable_wildcard_permission: true,
        ..PermissionConfig::default()
    });
    registrar.create_role(".owner", "web", None).unwrap();
    let role = registrar.create_role("writer", "web", None).unwrap();
    registrar.create_permission("posts.*.1,4,6", "web").unwrap();
    registrar
        .role(&role)
        .unwrap()
        .give_permission_to("posts.*.1,4,6")
        .unwrap();
    let user = registrar.user(subject("1")).unwrap();
    user.assign_role(&role).unwrap();
    assert!(user.has_permission_to("posts.update.4").unwrap());
    assert!(!user.has_permission_to("posts.update.3").unwrap());
    assert!(!user.has_permission_to("posts.*").unwrap());
    assert!(!user.has_permission_to("users.update.4").unwrap());
}

#[test]
fn deletion_removes_pivots_and_revokes_cached_role_permissions() {
    let registrar = registrar(PermissionConfig::default());
    let role = registrar.create_role("writer", "web", None).unwrap();
    let permission = registrar.create_permission("edit", "web").unwrap();
    let user = registrar.user(subject("1")).unwrap();
    registrar
        .role(&role)
        .unwrap()
        .give_permission_to(&permission)
        .unwrap();
    user.assign_role(&role).unwrap();
    assert!(user.has_permission_to(&permission).unwrap());
    let role_handle = registrar.role(&role).unwrap();
    registrar.delete_role(&role).unwrap();
    assert!(role_handle.sync_models(&[], None).is_err());
    assert!(!user.has_permission_to(&permission).unwrap());
    user.give_permission_to(&permission).unwrap();
    registrar.delete_permission(&permission).unwrap();
    assert!(!user.check_permission_to("edit").unwrap());
    assert!(user.get_all_permissions().unwrap().is_empty());
}

#[test]
fn deleting_model_assignments_cleans_all_teams_without_affecting_other_morphs() {
    let registrar = registrar(PermissionConfig {
        teams: true,
        ..PermissionConfig::default()
    });
    registrar.create_role("writer", "web", None).unwrap();
    registrar.create_permission("edit", "web").unwrap();
    for team in ["A", "B"] {
        registrar
            .user(subject("1").for_team(team))
            .unwrap()
            .assign_role("writer")
            .unwrap()
            .give_permission_to("edit")
            .unwrap();
    }
    let other = registrar
        .user(Subject::new("Client", "1", "web").for_team("A"))
        .unwrap();
    other.assign_role("writer").unwrap();
    registrar.delete_model_assignments("User", "1").unwrap();
    for team in ["A", "B"] {
        let user = registrar.user(subject("1").for_team(team)).unwrap();
        assert!(!user.has_role("writer").unwrap());
        assert!(!user.has_permission_to("edit").unwrap());
    }
    assert!(other.has_role("writer").unwrap());
}

#[test]
fn role_inverse_assignment_and_scopes_preserve_other_teams() {
    let registrar = registrar(PermissionConfig {
        teams: true,
        ..PermissionConfig::default()
    });
    let role = registrar.create_role("writer", "web", None).unwrap();
    let role = registrar.role(&role).unwrap();
    let a = subject("1").for_team("A");
    let b = subject("2").for_team("A");
    let c = subject("1").for_team("B");
    role.assign_to_models(&[a.clone(), b.clone(), c.clone()])
        .unwrap();
    role.sync_models(std::slice::from_ref(&b), Some("A"))
        .unwrap();
    assert!(
        !registrar
            .user(a.clone())
            .unwrap()
            .has_role("writer")
            .unwrap()
    );
    assert!(
        registrar
            .user(c.clone())
            .unwrap()
            .has_role("writer")
            .unwrap()
    );
    assert_eq!(
        role.models("User", Some("A")).unwrap(),
        std::slice::from_ref(&b)
    );
    assert_eq!(
        registrar
            .scope_role(&[a.clone(), b.clone(), c.clone()], &["writer".into()], true)
            .unwrap(),
        [a]
    );
    role.remove_from_models(std::slice::from_ref(&c)).unwrap();
    assert!(!registrar.user(c).unwrap().has_role("writer").unwrap());
    assert!(registrar.user(b).unwrap().has_role("writer").unwrap());
}

#[test]
fn provider_commands_gate_middleware_and_directives_use_the_same_permissions() {
    let registrar = registrar(PermissionConfig::default()).with_user_provider(Arc::new(DemoUsers));
    let mut app = Application::default();
    instance(app.container_mut(), registrar).unwrap();
    PermissionServiceProvider.register(&mut app).unwrap();
    PermissionServiceProvider.boot(&mut app).unwrap();
    assert_eq!(app.commands().names().len(), 6);
    let run = |name: &str, args: &[&str]| {
        app.commands()
            .find(name)
            .unwrap()
            .run(
                &app,
                &args.iter().map(|value| (*value).into()).collect::<Vec<_>>(),
            )
            .unwrap()
    };
    assert_eq!(
        run(
            "permission:create-role",
            &["writer", "web", "edit articles|delete articles"]
        )
        .exit_code,
        0
    );
    assert_eq!(run("permission:assign-role", &["writer", "7"]).exit_code, 0);
    assert_eq!(
        run("permission:assign-role", &["new-role", "8"]).exit_code,
        1
    );
    assert!(
        resolve::<PermissionRegistrar>(app.container())
            .unwrap()
            .find_role("new-role", "web", None)
            .is_err()
    );
    assert_eq!(
        run("permission:create-permission", &["read articles"]).exit_code,
        0
    );
    let display = run("permission:show", &[]).stdout;
    assert!(display.contains("Guard: web"));
    assert!(display.contains("writer"));
    assert!(
        display
            .lines()
            .any(|line| line.contains("edit articles") && line.contains('✔'))
    );
    assert_eq!(
        run("permission:cache-reset", &[]).stdout,
        "Permission cache flushed.\n"
    );
    assert_eq!(run("permission:setup-teams", &[]).exit_code, 1);
    assert_eq!(run("permission:create-role", &[]).exit_code, 1);
    let registrar = resolve::<PermissionRegistrar>(app.container()).unwrap();
    let gate = resolve::<PermissionGate>(app.container()).unwrap();
    let mut request = Request::default();
    let middleware = PermissionMiddleware::using(
        registrar.clone(),
        gate.clone(),
        MiddlewareKind::Permission,
        "missing|edit articles",
        None,
    )
    .unwrap();
    let next = |_: &Request| {
        Ok(Response {
            status: 200,
            body: "article".into(),
        })
    };
    assert_eq!(middleware.handle(&request, &next).unwrap().status, 403);
    request.auth.login(
        "User",
        Principal {
            id: "7".into(),
            guard: "api".into(),
            tenant: None,
        },
    );
    assert_eq!(middleware.handle(&request, &next).unwrap().status, 403);
    request.auth.login(
        "User",
        Principal {
            id: "7".into(),
            guard: "web".into(),
            tenant: None,
        },
    );
    assert_eq!(middleware.handle(&request, &next).unwrap().body, "article");
    for (directive, names, expected) in [
        (Directive::Can, vec!["edit articles"], true),
        (Directive::Cannot, vec!["edit articles"], false),
        (Directive::HasPermission, vec!["edit articles"], true),
        (Directive::HasPermission, vec!["unknown"], false),
        (Directive::HasRole, vec!["writer"], true),
        (Directive::HasAllRoles, vec!["writer", "admin"], false),
        (Directive::HasExactRoles, vec!["writer"], true),
        (Directive::UnlessRole, vec!["writer"], false),
    ] {
        assert_eq!(
            PermissionDirective {
                directive,
                registrar: registrar.clone(),
                gate: gate.clone(),
                guard: "web".into()
            }
            .evaluate(
                &request,
                &names.iter().map(|name| (*name).into()).collect::<Vec<_>>()
            )
            .unwrap(),
            expected
        );
    }
    registrar
        .user(subject("7"))
        .unwrap()
        .remove_role("writer")
        .unwrap();
    assert_eq!(middleware.handle(&request, &next).unwrap().status, 403);
}

#[test]
fn commands_validate_arguments_and_show_guard_team_assignment_matrices() {
    let registrar = registrar(PermissionConfig {
        teams: true,
        enable_wildcard_permission: true,
        ..PermissionConfig::default()
    });
    let mut app = Application::default();
    instance(app.container_mut(), registrar).unwrap();
    PermissionServiceProvider.register(&mut app).unwrap();
    let run = |name: &str, args: &[&str]| {
        app.commands()
            .find(name)
            .unwrap()
            .run(
                &app,
                &args.iter().map(|value| (*value).into()).collect::<Vec<_>>(),
            )
            .unwrap()
    };
    assert_eq!(
        run(
            "permission:create-role",
            &[
                "writer",
                "web",
                "edit articles|articles.*",
                "--team-id",
                "23"
            ]
        )
        .exit_code,
        0
    );
    assert_eq!(
        run("permission:create-role", &["reader", "web", "--team-id=9"]).exit_code,
        0
    );
    assert_eq!(
        run(
            "permission:create-role",
            &["api_writer", "api", "api secret"]
        )
        .exit_code,
        0
    );
    assert_eq!(
        run("permission:create-permission", &["articles.edit"]).exit_code,
        0
    );
    for style in ["default", "borderless", "compact", "box"] {
        let display = run("permission:show", &["web", style]);
        assert_eq!(display.exit_code, 0);
        assert!(display.stdout.contains("writer (Team ID: 23)"));
        assert!(display.stdout.contains("reader (Team ID: 9)"));
        assert!(!display.stdout.contains("api_writer"));
        assert!(!display.stdout.contains("api secret"));
        let row = display
            .stdout
            .lines()
            .find(|line| line.contains("edit articles"))
            .unwrap();
        assert_eq!(row.matches('✔').count(), 1);
        assert_eq!(row.matches('·').count(), 1);
        let writer_first = display.stdout.find("writer (Team ID: 23)").unwrap()
            < display.stdout.find("reader (Team ID: 9)").unwrap();
        assert_eq!(
            row.find('✔').unwrap() < row.find('·').unwrap(),
            writer_first
        );
        let implied = display
            .stdout
            .lines()
            .find(|line| line.contains("articles.edit"))
            .unwrap();
        assert!(!implied.contains('✔'));
        assert_eq!(implied.matches('·').count(), 2);
    }
    assert_eq!(run("permission:show", &["web", "unknown"]).exit_code, 1);
    assert_eq!(
        run(
            "permission:create-role",
            &["invalid", "web", "read", "extra"]
        )
        .exit_code,
        1
    );
    assert!(
        resolve::<PermissionRegistrar>(app.container())
            .unwrap()
            .find_role("invalid", "web", None)
            .is_err()
    );
    assert_eq!(
        run("permission:create-permission", &["read", "--team-id=23"]).exit_code,
        1
    );
    assert_eq!(
        run("permission:create-role", &["invalid", "--team-id"]).exit_code,
        1
    );
    assert_eq!(run("permission:cache-reset", &["extra"]).exit_code, 1);
    assert_eq!(
        run("permission:create-role", &["-unsupported"]).exit_code,
        1
    );
    assert!(
        run("permission:show", &["--help"])
            .stdout
            .contains("[GUARD] [STYLE]")
    );
    assert_eq!(
        run("permission:create-role", &["--", "--literal-role"]).exit_code,
        0
    );
}

#[test]
fn gate_super_admin_and_policy_fallback_do_not_change_direct_permission_checks() {
    let registrar = Arc::new(registrar(PermissionConfig::default()));
    registrar.create_role("Super Admin", "web", None).unwrap();
    registrar
        .user(subject("1"))
        .unwrap()
        .assign_role("Super Admin")
        .unwrap();
    let owner = registrar.clone();
    let mut policies = LocalGate::default();
    policies
        .define(
            "view",
            Box::new(|principal, resource| Ok(resource["owner"] == principal.id)),
        )
        .unwrap();
    let gate = Arc::new(
        PermissionGate::new(registrar.clone(), "User")
            .before(Arc::new(move |subject, _, _| {
                Ok(if owner.user(subject.clone())?.has_role("Super Admin")? {
                    Some(true)
                } else {
                    None
                })
            }))
            .policies(policies),
    );
    assert!(gate.can(&subject("1"), "undefined", &Value::Null).unwrap());
    assert!(
        !registrar
            .user(subject("1"))
            .unwrap()
            .check_permission_to("undefined")
            .unwrap()
    );
    assert!(
        gate.can(&subject("2"), "view", &json!({"owner":"2"}))
            .unwrap()
    );
    assert!(
        !gate
            .can(&subject("2"), "view", &json!({"owner":"3"}))
            .unwrap()
    );
    let mut request = Request::default();
    request.auth.login(
        "User",
        Principal {
            id: "1".into(),
            guard: "web".into(),
            tenant: None,
        },
    );
    assert!(
        PermissionMiddleware::using(
            registrar,
            gate,
            MiddlewareKind::Permission,
            "undefined",
            None
        )
        .unwrap()
        .authorize(&request)
        .is_ok()
    );
}

#[test]
fn gate_after_fills_only_undecided_results_and_observes_explicit_decisions() {
    let registrar = Arc::new(registrar(PermissionConfig::default()));
    registrar.create_permission("edit articles", "web").unwrap();
    registrar
        .user(subject("1"))
        .unwrap()
        .give_permission_to("edit articles")
        .unwrap();
    let mut policies = LocalGate::default();
    policies
        .define("delete articles", Box::new(|_, _| Ok(false)))
        .unwrap();
    let gate = PermissionGate::new(registrar.clone(), "User")
        .policies(policies)
        .after(Arc::new(|_, ability, _, result| match ability {
            "edit articles" => {
                assert_eq!(result, Some(true));
                Ok(Some(false))
            }
            "delete articles" => {
                assert_eq!(result, Some(false));
                Ok(Some(true))
            }
            _ => {
                assert_eq!(result, None);
                Ok(Some(true))
            }
        }));
    assert!(
        gate.can(&subject("1"), "edit articles", &Value::Null)
            .unwrap()
    );
    assert!(
        !gate
            .can(&subject("1"), "delete articles", &Value::Null)
            .unwrap()
    );
    assert!(gate.can(&subject("1"), "undefined", &Value::Null).unwrap());
    let denied = PermissionGate::new(registrar.clone(), "User")
        .before(Arc::new(|_, _, _| Ok(Some(false))))
        .after(Arc::new(|_, _, _, result| {
            assert_eq!(result, Some(false));
            Ok(Some(true))
        }));
    assert!(
        !denied
            .can(&subject("1"), "edit articles", &Value::Null)
            .unwrap()
    );
    let undecided = PermissionGate::new(registrar, "User");
    assert_eq!(
        undecided
            .raw(&subject("1"), "undefined", &Value::Null)
            .unwrap(),
        None
    );
    assert!(
        !undecided
            .can(&subject("1"), "undefined", &Value::Null)
            .unwrap()
    );
}

#[test]
fn events_report_actual_changes_and_do_not_fire_for_duplicate_assignments() {
    let recorded = Arc::new(Mutex::new(Vec::<Event>::new()));
    let mut events = LocalEvents::default();
    for name in [
        "RoleAttachedEvent",
        "RoleDetachedEvent",
        "PermissionAttachedEvent",
        "PermissionDetachedEvent",
    ] {
        let recorded = recorded.clone();
        events.listen(
            name,
            Arc::new(move |event| {
                recorded.lock().unwrap().push(event.clone());
                Ok(())
            }),
        );
    }
    let registrar = registrar(PermissionConfig {
        events_enabled: true,
        ..PermissionConfig::default()
    })
    .with_events(Arc::new(events));
    registrar.create_role("writer", "web", None).unwrap();
    registrar.create_permission("edit", "web").unwrap();
    let user = registrar.user(subject("1")).unwrap();
    user.assign_role("writer")
        .unwrap()
        .assign_role("writer")
        .unwrap()
        .give_permission_to("edit")
        .unwrap()
        .remove_role("writer")
        .unwrap()
        .revoke_permission_to("edit")
        .unwrap();
    let role = registrar.find_role("writer", "web", None).unwrap();
    let role = registrar.role(&role).unwrap();
    role.assign_to_models(&[subject("2")]).unwrap();
    role.assign_to_models(&[subject("2")]).unwrap();
    role.sync_models(&[], None).unwrap();
    let events = recorded.lock().unwrap();
    assert_eq!(
        events
            .iter()
            .map(|event| event.name.as_str())
            .collect::<Vec<_>>(),
        [
            "RoleAttachedEvent",
            "PermissionAttachedEvent",
            "RoleDetachedEvent",
            "PermissionDetachedEvent",
            "RoleAttachedEvent",
            "RoleDetachedEvent"
        ]
    );
    assert_eq!(events[0].payload["model"]["id"], "1");
    assert_eq!(events[0].payload["ids"], json!([1]));
    assert_eq!(events[5].payload["model"]["id"], "2");
}

#[test]
fn sqlite_persistence_survives_reopening_and_custom_table_names() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("permission.sqlite");
    let mut config = PermissionConfig::default();
    config.table_names.roles = "application_roles".into();
    {
        let registrar = PermissionRegistrar::new(
            SqliteDatabase::open(&path).unwrap(),
            Arc::new(MemoryCache::default()),
            config.clone(),
        )
        .unwrap();
        registrar.migrate().unwrap();
        registrar.create_role("writer", "web", None).unwrap();
        registrar
            .user(subject("uuid-user"))
            .unwrap()
            .assign_role("writer")
            .unwrap();
    }
    let registrar = PermissionRegistrar::new(
        SqliteDatabase::open(path).unwrap(),
        Arc::new(MemoryCache::default()),
        config,
    )
    .unwrap();
    registrar.migrate().unwrap();
    assert!(
        registrar
            .user(subject("uuid-user"))
            .unwrap()
            .has_role("writer")
            .unwrap()
    );
}

#[derive(Default)]
struct TestClock(AtomicU64);
impl Clock for TestClock {
    fn now(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.0.load(Ordering::SeqCst))
    }
}

#[test]
fn cache_expiry_and_explicit_reset_refresh_external_changes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("permission.sqlite");
    let clock = Arc::new(TestClock::default());
    let cache = Arc::new(MemoryCache::new(clock.clone()));
    let config = PermissionConfig {
        cache_expiration: std::time::Duration::from_secs(10),
        ..PermissionConfig::default()
    };
    let registrar =
        PermissionRegistrar::new(SqliteDatabase::open(&path).unwrap(), cache.clone(), config)
            .unwrap();
    registrar.migrate().unwrap();
    let permission = registrar.create_permission("edit", "web").unwrap();
    let user = registrar.user(subject("1")).unwrap();
    user.give_permission_to("edit").unwrap();
    assert!(user.has_permission_to("edit").unwrap());
    let mut external = SqliteDatabase::open(&path).unwrap();
    external
        .update_key(
            "permissions",
            permission.id.unwrap(),
            &serde_json::from_value(json!({"name":"write"})).unwrap(),
        )
        .unwrap();
    assert!(user.has_permission_to("edit").unwrap());
    clock.0.store(10, Ordering::SeqCst);
    assert!(!user.check_permission_to("edit").unwrap());
    assert!(user.has_permission_to("write").unwrap());
    external
        .update_key(
            "permissions",
            permission.id.unwrap(),
            &serde_json::from_value(json!({"name":"publish"})).unwrap(),
        )
        .unwrap();
    registrar.forget_cached_permissions().unwrap();
    assert!(cache.get("spatie.permission.cache").unwrap().is_none());
    assert!(user.has_permission_to("publish").unwrap());
}

#[test]
fn concurrent_assignments_are_serialized_without_duplicate_pivots() {
    let registrar = Arc::new(registrar(PermissionConfig::default()));
    registrar.create_role("writer", "web", None).unwrap();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            let registrar = registrar.clone();
            scope.spawn(move || {
                registrar
                    .user(subject("1"))
                    .unwrap()
                    .assign_role("writer")
                    .unwrap();
            });
        }
    });
    assert_eq!(
        registrar
            .user(subject("1"))
            .unwrap()
            .get_role_names()
            .unwrap(),
        ["writer"]
    );
}

#[test]
fn shared_cache_does_not_mix_databases_with_the_same_revision() {
    let cache = Arc::new(MemoryCache::default());
    let open = || {
        let registrar = PermissionRegistrar::new(
            SqliteDatabase::memory().unwrap(),
            cache.clone(),
            PermissionConfig::default(),
        )
        .unwrap();
        registrar.migrate().unwrap();
        registrar
    };
    let first = open();
    let second = open();
    first.create_permission("publish", "web").unwrap();
    second.create_permission("read", "web").unwrap();
    first
        .user(subject("1"))
        .unwrap()
        .give_permission_to("publish")
        .unwrap();
    second
        .user(subject("1"))
        .unwrap()
        .give_permission_to("read")
        .unwrap();

    for _ in 0..2 {
        assert!(
            first
                .user(subject("1"))
                .unwrap()
                .has_permission_to("publish")
                .unwrap()
        );
        let user = second.user(subject("1")).unwrap();
        assert!(!user.check_permission_to("publish").unwrap());
        assert!(user.has_permission_to("read").unwrap());
    }
}

#[test]
fn independent_registrars_notice_revocations_without_sharing_a_cache() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("permissions.sqlite");
    let open = || {
        PermissionRegistrar::new(
            SqliteDatabase::open(&path).unwrap(),
            Arc::new(MemoryCache::default()),
            PermissionConfig::default(),
        )
        .unwrap()
    };
    let writer = open();
    writer.migrate().unwrap();
    let role = writer.create_role("writer", "web", None).unwrap();
    writer.create_permission("edit", "web").unwrap();
    writer
        .role(&role)
        .unwrap()
        .give_permission_to("edit")
        .unwrap();
    writer
        .user(subject("1"))
        .unwrap()
        .assign_role(&role)
        .unwrap();
    let reader = open();
    let user = reader.user(subject("1")).unwrap();
    assert!(user.has_permission_to("edit").unwrap());
    writer
        .role(&role)
        .unwrap()
        .revoke_permission_to("edit")
        .unwrap();
    assert!(!user.has_permission_to("edit").unwrap());
    writer
        .role(&role)
        .unwrap()
        .give_permission_to("edit")
        .unwrap();
    assert!(user.has_permission_to("edit").unwrap());
}

#[test]
fn syncing_one_guard_preserves_other_guard_roles_and_direct_permissions() {
    let registrar = registrar(PermissionConfig::default());
    for guard in ["web", "api"] {
        registrar.create_role("writer", guard, None).unwrap();
        registrar.create_permission("edit", guard).unwrap();
        registrar
            .user(Subject::new("User", "1", guard))
            .unwrap()
            .assign_role("writer")
            .unwrap()
            .give_permission_to("edit")
            .unwrap();
    }
    let web = registrar.user(subject("1")).unwrap();
    web.sync_roles(Vec::<Identifier>::new())
        .unwrap()
        .sync_permissions(Vec::<Identifier>::new())
        .unwrap();
    assert!(!web.has_role("writer").unwrap());
    assert!(!web.has_permission_to("edit").unwrap());
    let api = registrar.user(Subject::new("User", "1", "api")).unwrap();
    assert!(api.has_role("writer").unwrap());
    assert!(api.has_permission_to("edit").unwrap());
}

#[test]
fn permission_inverse_sync_and_team_scopes_preserve_other_teams() {
    let registrar = registrar(PermissionConfig {
        teams: true,
        ..PermissionConfig::default()
    });
    let permission = registrar.create_permission("edit", "web").unwrap();
    let a = registrar.create_role("writer", "web", Some("A")).unwrap();
    let b = registrar.create_role("writer", "web", Some("B")).unwrap();
    registrar
        .permission(&permission, Some("A"))
        .unwrap()
        .assign_role(&a)
        .unwrap();
    registrar
        .permission(&permission, Some("B"))
        .unwrap()
        .assign_role(&b)
        .unwrap();
    let one = subject("1").for_team("A");
    let two = subject("2").for_team("B");
    registrar
        .user(one.clone())
        .unwrap()
        .assign_role(&a)
        .unwrap();
    registrar
        .user(two.clone())
        .unwrap()
        .assign_role(&b)
        .unwrap();
    assert_eq!(registrar.user(one.clone()).unwrap().teams().unwrap(), ["A"]);
    assert_eq!(
        registrar
            .scope_team(&[one.clone(), two.clone()], &["B"], false)
            .unwrap(),
        std::slice::from_ref(&two)
    );
    assert!(
        registrar
            .user(one.clone())
            .unwrap()
            .has_permission_to("edit")
            .unwrap()
    );
    registrar
        .permission(&permission, Some("A"))
        .unwrap()
        .sync_roles(Vec::<Identifier>::new())
        .unwrap();
    assert!(
        !registrar
            .user(one)
            .unwrap()
            .has_permission_to("edit")
            .unwrap()
    );
    assert!(
        registrar
            .user(two)
            .unwrap()
            .has_permission_to("edit")
            .unwrap()
    );
}

#[test]
fn model_observers_invalidate_definitions_and_clean_deleted_user_assignments() {
    use spatie_laravel_contracts::database::Models;
    use spatie_permission::{Permission, Role};
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("permissions.sqlite");
    let registrar = Arc::new(
        PermissionRegistrar::new(
            SqliteDatabase::open(&path).unwrap(),
            Arc::new(MemoryCache::default()),
            PermissionConfig::default(),
        )
        .unwrap(),
    );
    registrar.migrate().unwrap();
    let mut permission = registrar.create_permission("edit", "web").unwrap();
    let role = registrar.create_role("writer", "web", None).unwrap();
    registrar
        .role(&role)
        .unwrap()
        .give_permission_to(&permission)
        .unwrap();
    let user = registrar.user(subject("1")).unwrap();
    user.assign_role(&role)
        .unwrap()
        .give_permission_to(&permission)
        .unwrap();
    assert!(user.has_permission_to("edit").unwrap());
    let mut events = LocalEvents::default();
    registrar.observe_permission_models(&mut events);
    registrar.observe_user_model(&mut events, "User", "users");
    let mut external = SqliteDatabase::open(&path).unwrap();
    permission.name = "publish".into();
    Models::<Permission>::new(&mut external, &events)
        .save(&mut permission)
        .unwrap();
    assert!(!user.check_permission_to("edit").unwrap());
    assert!(user.has_permission_to("publish").unwrap());
    Models::<Role>::new(&mut external, &events)
        .delete(&role)
        .unwrap();
    assert!(user.roles().unwrap().is_empty());
    assert!(user.has_direct_permission("publish").unwrap());
    events
        .dispatch(&Event {
            name: "model.users.deleted".into(),
            payload: json!({"id":1}),
        })
        .unwrap();
    assert!(user.get_all_permissions().unwrap().is_empty());
}

#[derive(Default)]
struct FailingCache {
    inner: MemoryCache,
    forgets: AtomicU64,
    fail_at: AtomicU64,
}

impl Cache for FailingCache {
    fn get(&self, key: &str) -> spatie_laravel_contracts::Result<Option<Value>> {
        self.inner.get(key)
    }
    fn put(
        &self,
        key: &str,
        value: Value,
        ttl: std::time::Duration,
    ) -> spatie_laravel_contracts::Result<()> {
        self.inner.put(key, value, ttl)
    }
    fn forget(&self, key: &str) -> spatie_laravel_contracts::Result<()> {
        let count = self.forgets.fetch_add(1, Ordering::SeqCst) + 1;
        if count == self.fail_at.load(Ordering::SeqCst) {
            return Err(spatie_laravel_contracts::Error::Backend(
                "cache unavailable".into(),
            ));
        }
        self.inner.forget(key)
    }
}

#[test]
fn committed_revocation_remains_revoked_when_post_commit_cache_invalidation_fails() {
    let cache = Arc::new(FailingCache::default());
    let registrar = PermissionRegistrar::new(
        SqliteDatabase::memory().unwrap(),
        cache.clone(),
        PermissionConfig::default(),
    )
    .unwrap();
    registrar.migrate().unwrap();
    let role = registrar.create_role("writer", "web", None).unwrap();
    registrar.create_permission("edit", "web").unwrap();
    registrar
        .role(&role)
        .unwrap()
        .give_permission_to("edit")
        .unwrap();
    let user = registrar.user(subject("1")).unwrap();
    user.assign_role(&role).unwrap();
    assert!(user.has_permission_to("edit").unwrap());
    cache
        .fail_at
        .store(cache.forgets.load(Ordering::SeqCst) + 2, Ordering::SeqCst);
    assert!(
        registrar
            .role(&role)
            .unwrap()
            .revoke_permission_to("edit")
            .is_err()
    );
    assert!(!user.has_permission_to("edit").unwrap());
    assert!(!user.has_permission_to("edit").unwrap());
}
