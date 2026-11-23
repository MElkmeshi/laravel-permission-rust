use serde_json::{Value, json};
use spatie_laravel_contracts::{
    Gate, Principal, Result, Runtime, ServiceProvider,
    http::{Request, Response},
    instance, resolve,
    routing::{Route, RouteGroup, Router},
    templates::{TemplateContext, Templates},
};
use spatie_laravel_standin::{Application, adapters::MemoryCache, database::SqliteDatabase};
use spatie_permission::{
    ApplicationGate, PermissionConfig, PermissionRegistrar, PermissionRouteExt,
    PermissionServiceProvider, Subject, controller,
};
use std::sync::Arc;

#[test]
fn provider_diagnostics_and_operation_termination_follow_configuration() {
    use spatie_laravel_contracts::{
        Cache,
        lifecycle::{About, Lifecycle},
    };
    for reset in [false, true] {
        let cache = Arc::new(MemoryCache::default());
        let registrar = PermissionRegistrar::new(
            SqliteDatabase::memory().unwrap(),
            cache.clone(),
            PermissionConfig {
                register_octane_reset_listener: reset,
                ..PermissionConfig::default()
            },
        )
        .unwrap();
        registrar.migrate().unwrap();
        registrar.create_role("writer", "web", None).unwrap();
        let mut app = Application::default();
        instance(app.container_mut(), registrar).unwrap();
        PermissionServiceProvider.register(&mut app).unwrap();
        PermissionServiceProvider.boot(&mut app).unwrap();
        let about = resolve::<About>(app.container())
            .unwrap()
            .sections()
            .unwrap();
        assert_eq!(
            about["Spatie Permissions"]["Features Enabled"],
            if reset { "Octane-Listener" } else { "Default" }
        );
        let output = app.run("permission:show", &[]).unwrap();
        assert!(output.stdout.contains("writer"));
        assert_eq!(
            cache.get("spatie.permission.cache").unwrap().is_none(),
            reset
        );
        resolve::<Lifecycle>(app.container())
            .unwrap()
            .terminate()
            .unwrap();
    }
}

struct ArticleController;
#[controller]
#[middleware("role:manager", except("show"))]
impl ArticleController {
    #[authorize("publish articles")]
    fn store(_: &Request) -> Result<Response> {
        Ok(Response {
            status: 201,
            body: "created".into(),
        })
    }
    fn show(_: &Request) -> Result<Response> {
        Ok(Response {
            status: 200,
            body: "public".into(),
        })
    }
}

fn application() -> (Application, Arc<PermissionRegistrar>) {
    let registrar = PermissionRegistrar::new(
        SqliteDatabase::memory().unwrap(),
        Arc::new(MemoryCache::default()),
        PermissionConfig::default(),
    )
    .unwrap();
    registrar.migrate().unwrap();
    let mut app = Application::default();
    instance(app.container_mut(), registrar).unwrap();
    let registrar = resolve::<PermissionRegistrar>(app.container()).unwrap();
    (app, registrar)
}

#[test]
fn registered_routes_groups_and_controller_attributes_enforce_guards_and_all_permissions() {
    let (mut app, registrar) = application();
    for guard in ["web", "admin"] {
        registrar.create_role("manager", guard, None).unwrap();
        registrar
            .create_permission("publish articles", guard)
            .unwrap();
        registrar.create_permission("edit articles", guard).unwrap();
    }
    registrar
        .user(Subject::new("User", 7, "admin"))
        .unwrap()
        .assign_role("manager")
        .unwrap()
        .give_permission_to("publish articles")
        .unwrap();
    PermissionServiceProvider.register(&mut app).unwrap();
    PermissionServiceProvider.boot(&mut app).unwrap();
    let router = resolve::<Router>(app.container()).unwrap();
    let ok = |_: &Request| {
        Ok(Response {
            status: 200,
            body: "ok".into(),
        })
    };
    RouteGroup::default()
        .middleware(["auth:admin"])
        .role("manager")
        .group(
            &router,
            [
                Route::get("/admin", ok).can_any(["publish articles", "edit articles"]),
                Route::get("/all", ok).can_all(["publish articles", "edit articles"]),
                Route::patch("/profile", ok).permission("publish articles"),
                Route::delete("/profile", ok).permission("edit articles"),
            ],
        )
        .unwrap();
    router
        .add(Route::get("/public", ok).can_all(Vec::<String>::new()))
        .unwrap();
    router
        .add(
            Route::get("/controller/store", ArticleController::store)
                .controller::<ArticleController>("store")
                .middleware(["auth:admin"]),
        )
        .unwrap();
    router
        .add(
            Route::get("/controller/show", ArticleController::show)
                .controller::<ArticleController>("show"),
        )
        .unwrap();
    router
        .priority(&["auth", "role", "permission", "can"])
        .unwrap();
    let mut request = Request::default();
    assert_eq!(
        router.dispatch("GET", "/admin", &request).unwrap().status,
        401
    );
    assert_eq!(
        router.dispatch("GET", "/public", &request).unwrap().status,
        200
    );
    request.auth.login(
        "User",
        Principal {
            id: "7".into(),
            guard: "admin".into(),
            tenant: None,
        },
    );
    assert_eq!(
        router.dispatch("GET", "/admin", &request).unwrap().status,
        200
    );
    assert_eq!(
        router.dispatch("GET", "/all", &request).unwrap().status,
        403
    );
    assert_eq!(
        router
            .dispatch("PATCH", "/profile", &request)
            .unwrap()
            .status,
        200
    );
    assert_eq!(
        router
            .dispatch("DELETE", "/profile", &request)
            .unwrap()
            .status,
        403
    );
    assert_eq!(
        router.dispatch("GET", "/profile", &request).unwrap().status,
        404
    );
    assert_eq!(
        router
            .dispatch("GET", "/controller/store", &request)
            .unwrap()
            .status,
        201
    );
    assert_eq!(
        router
            .dispatch("GET", "/controller/show", &Request::default())
            .unwrap()
            .status,
        200
    );
    registrar
        .user(Subject::new("User", 7, "admin"))
        .unwrap()
        .give_permission_to("edit articles")
        .unwrap();
    assert_eq!(
        router.dispatch("GET", "/all", &request).unwrap().status,
        200
    );
    assert_eq!(
        router
            .dispatch("DELETE", "/profile", &request)
            .unwrap()
            .status,
        200
    );
    assert_eq!(
        router.dispatch("GET", "/missing", &request).unwrap().status,
        404
    );
    assert!(request.auth.user("web").is_none());
}

struct Policies;
impl Gate for Policies {
    fn allows(&self, principal: &Principal, ability: &str, resource: &Value) -> Result<bool> {
        Ok(ability == "update" && resource["owner"] == principal.id)
    }
    fn raw_guest(&self, ability: &str, _: &Value) -> Result<Option<bool>> {
        Ok((ability == "view articles").then_some(true))
    }
}

#[test]
fn compiled_templates_evaluate_nested_roles_arrays_guards_guest_policies_and_resources() {
    let (mut app, registrar) = application();
    registrar.create_role("writer", "api", None).unwrap();
    registrar.create_permission("edit articles", "api").unwrap();
    let user = registrar.user(Subject::new("User", 7, "api")).unwrap();
    user.assign_role("writer")
        .unwrap()
        .give_permission_to("edit articles")
        .unwrap();
    instance(app.container_mut(), ApplicationGate(Arc::new(Policies))).unwrap();
    PermissionServiceProvider.register(&mut app).unwrap();
    PermissionServiceProvider.boot(&mut app).unwrap();
    let views = resolve::<Templates>(app.container()).unwrap();
    let source = "@role('writer', 'api')writer:@can('edit articles', 'api')edit@else denied@endcan@else guest@endrole|@hasanyrole($collectionOfRoles, 'api')roles@endhasanyrole|@guest guest@endguest|@can('view articles')public@endcan|@can('update', $post)owner@endcan";
    let template = views.compile(source).unwrap();
    let context = TemplateContext::from_iter([
        ("collectionOfRoles".into(), json!(["admin", "writer"])),
        ("post".into(), json!({"owner":"7"})),
    ]);
    assert_eq!(
        views
            .render(&template, &Request::default(), &context)
            .unwrap(),
        " guest|| guest|public|"
    );
    let mut request = Request::default();
    request.auth.login(
        "User",
        Principal {
            id: "7".into(),
            guard: "api".into(),
            tenant: None,
        },
    );
    request.auth.should_use("api");
    assert_eq!(
        views.render(&template, &request, &context).unwrap(),
        "writer:edit|roles|||owner"
    );
    assert!(views.compile("@role('writer')missing end").is_err());
    assert!(views.compile("@can('edit articles')@endrole").is_err());
    assert!(
        views
            .render(
                &views
                    .compile("@hasanyrole($missing)yes@endhasanyrole")
                    .unwrap(),
                &request,
                &context
            )
            .is_err()
    );
}
