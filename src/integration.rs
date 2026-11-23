use crate::{Error, PermissionRegistrar, Result, Subject};
use serde_json::Value;
use spatie_laravel_contracts::{
    Command, CommandOutput, Gate, Principal, Runtime, ServiceProvider,
    http::{ConditionalDirective, Middleware, Request, Response},
    instance, resolve,
};
use std::sync::Arc;

fn framework(error: Error) -> spatie_laravel_contracts::Error {
    spatie_laravel_contracts::Error::Backend(error.to_string())
}

pub type Before = Arc<dyn Fn(&Subject, &str, &Value) -> Result<Option<bool>> + Send + Sync>;
pub type After =
    Arc<dyn Fn(&Subject, &str, &Value, Option<bool>) -> Result<Option<bool>> + Send + Sync>;

/// Permission checks run before the application's policy gate. A `before` callback
/// may allow a super administrator or explicitly deny an ability. An `after`
/// callback fills an undecided result without overriding an explicit decision.
pub struct PermissionGate {
    registrar: Arc<PermissionRegistrar>,
    model_type: String,
    before: Option<Before>,
    after: Option<After>,
    policies: Option<Box<dyn Gate + Send + Sync>>,
}

impl PermissionGate {
    pub fn new(registrar: Arc<PermissionRegistrar>, model_type: &str) -> Self {
        Self {
            registrar,
            model_type: model_type.into(),
            before: None,
            after: None,
            policies: None,
        }
    }
    pub fn before(mut self, before: Before) -> Self {
        self.before = Some(before);
        self
    }
    pub fn after(mut self, after: After) -> Self {
        self.after = Some(after);
        self
    }
    pub fn policies(mut self, policies: impl Gate + Send + Sync + 'static) -> Self {
        self.policies = Some(Box::new(policies));
        self
    }
    pub fn can(&self, subject: &Subject, ability: &str, resource: &Value) -> Result<bool> {
        Ok(self.raw(subject, ability, resource)?.unwrap_or(false))
    }
    pub fn can_guest(&self, ability: &str, resource: &Value) -> Result<bool> {
        Ok(match &self.policies {
            Some(policies) => policies.raw_guest(ability, resource)?.unwrap_or(false),
            None => false,
        })
    }
    pub fn raw(&self, subject: &Subject, ability: &str, resource: &Value) -> Result<Option<bool>> {
        let mut result = match &self.before {
            Some(before) => before(subject, ability, resource)?,
            None => None,
        };
        if result.is_none()
            && self.registrar.config.register_permission_check_method
            && self
                .registrar
                .user(subject.clone())?
                .check_permission_to(ability)?
        {
            result = Some(true);
        }
        if result.is_none()
            && let Some(policies) = &self.policies
        {
            result = policies.raw(
                &Principal {
                    id: subject.id.clone(),
                    guard: subject.guard.clone(),
                    tenant: subject.team_id.clone(),
                },
                ability,
                resource,
            )?;
        }
        if let Some(after) = &self.after {
            result = result.or(after(subject, ability, resource, result)?);
        }
        Ok(result)
    }
}

impl Gate for PermissionGate {
    fn raw_guest(
        &self,
        ability: &str,
        resource: &Value,
    ) -> spatie_laravel_contracts::Result<Option<bool>> {
        match &self.policies {
            Some(policies) => policies.raw_guest(ability, resource),
            None => Ok(None),
        }
    }
    fn allows(
        &self,
        principal: &Principal,
        ability: &str,
        resource: &Value,
    ) -> spatie_laravel_contracts::Result<bool> {
        Ok(Gate::raw(self, principal, ability, resource)?.unwrap_or(false))
    }

    fn raw(
        &self,
        principal: &Principal,
        ability: &str,
        resource: &Value,
    ) -> spatie_laravel_contracts::Result<Option<bool>> {
        self.raw(
            &Subject {
                model_type: self.model_type.clone(),
                id: principal.id.clone(),
                guard: principal.guard.clone(),
                team_id: principal.tenant.clone(),
            },
            ability,
            resource,
        )
        .map_err(framework)
    }
}

#[derive(Clone, Copy)]
pub enum MiddlewareKind {
    Role,
    Permission,
    RoleOrPermission,
}

pub struct PermissionMiddleware {
    registrar: Arc<PermissionRegistrar>,
    gate: Arc<PermissionGate>,
    pub kind: MiddlewareKind,
    pub names: Vec<String>,
    pub guard: String,
    explicit_guard: bool,
}

impl PermissionMiddleware {
    pub fn using(
        registrar: Arc<PermissionRegistrar>,
        gate: Arc<PermissionGate>,
        kind: MiddlewareKind,
        names: &str,
        guard: Option<&str>,
    ) -> Result<Self> {
        let names: Vec<_> = names.split('|').map(str::to_owned).collect();
        if names.iter().any(|name| name.is_empty()) {
            return Err(Error::Invalid("middleware requires nonempty names".into()));
        }
        let explicit_guard = guard.is_some();
        let guard = guard.unwrap_or(&registrar.config.default_guard).into();
        Ok(Self {
            registrar,
            gate,
            kind,
            names,
            guard,
            explicit_guard,
        })
    }
    pub fn authorize(&self, request: &Request) -> Result<()> {
        let guard = if self.explicit_guard {
            &self.guard
        } else {
            request.auth.default_guard(&self.guard)
        };
        let authenticated = request
            .auth
            .user(guard)
            .or_else(|| {
                self.registrar
                    .config
                    .use_passport_client_credentials
                    .then(|| request.auth.client(guard))
                    .flatten()
            })
            .ok_or(Error::NotLoggedIn)?;
        let subject = Subject {
            model_type: authenticated.model_type.clone(),
            id: authenticated.principal.id.clone(),
            guard: guard.into(),
            team_id: authenticated.principal.tenant.clone(),
        };
        if !matches!(self.kind, MiddlewareKind::Permission)
            && self
                .registrar
                .user(subject.clone())?
                .has_any_role(self.names.iter().cloned())?
        {
            return Ok(());
        }
        if !matches!(self.kind, MiddlewareKind::Role) {
            for name in &self.names {
                if self.gate.can(&subject, name, &Value::Null)? {
                    return Ok(());
                }
            }
        }
        Err(Error::Unauthorized)
    }
}

impl Middleware for PermissionMiddleware {
    fn handle(
        &self,
        request: &Request,
        next: &dyn Fn(&Request) -> spatie_laravel_contracts::Result<Response>,
    ) -> spatie_laravel_contracts::Result<Response> {
        match self.authorize(request) {
            Ok(()) => next(request),
            Err(Error::NotLoggedIn | Error::Unauthorized) => Ok(Response {
                status: 403,
                body: "User does not have the right roles or permissions.".into(),
            }),
            Err(error) => Err(framework(error)),
        }
    }
}

#[derive(Clone, Copy)]
pub enum Directive {
    Role,
    HasRole,
    HasAnyRole,
    HasAllRoles,
    HasExactRoles,
    UnlessRole,
    HasPermission,
    Can,
    Cannot,
    CanAny,
    Guest,
}

pub struct PermissionDirective {
    pub directive: Directive,
    pub registrar: Arc<PermissionRegistrar>,
    pub gate: Arc<PermissionGate>,
    pub guard: String,
}

impl ConditionalDirective for PermissionDirective {
    fn evaluate_values(
        &self,
        request: &Request,
        arguments: &[Value],
    ) -> spatie_laravel_contracts::Result<bool> {
        let guard = arguments
            .get(1)
            .and_then(Value::as_str)
            .unwrap_or_else(|| request.auth.default_guard(&self.guard));
        let mut names = Vec::new();
        if let Some(first) = arguments.first() {
            let entries = match first {
                Value::Array(entries) => entries.as_slice(),
                _ => std::slice::from_ref(first),
            };
            for entry in entries {
                let name = entry.as_str().ok_or_else(|| {
                    spatie_laravel_contracts::Error::Invalid(
                        "directive expects permission or role names".into(),
                    )
                })?;
                if matches!(
                    self.directive,
                    Directive::Role
                        | Directive::HasRole
                        | Directive::HasAnyRole
                        | Directive::HasAllRoles
                        | Directive::HasExactRoles
                        | Directive::UnlessRole
                ) {
                    names.extend(name.split('|').map(str::to_owned));
                } else {
                    names.push(name.into());
                }
            }
        }
        if matches!(
            self.directive,
            Directive::Can | Directive::Cannot | Directive::CanAny
        ) {
            if !matches!(self.directive, Directive::CanAny) && names.len() != 1 {
                return Err(spatie_laravel_contracts::Error::Invalid(
                    "can/cannot expects one ability".into(),
                ));
            }
            let resource = arguments
                .get(1)
                .filter(|argument| !argument.is_string())
                .unwrap_or(&Value::Null);
            let mut allowed = false;
            for name in &names {
                let can = match request.auth.user(guard) {
                    Some(user) => self.gate.can(
                        &Subject {
                            model_type: user.model_type.clone(),
                            id: user.principal.id.clone(),
                            guard: guard.into(),
                            team_id: user.principal.tenant.clone(),
                        },
                        name,
                        resource,
                    ),
                    None => self.gate.can_guest(name, resource),
                }
                .map_err(framework)?;
                if can {
                    allowed = true;
                    break;
                }
            }
            return Ok(if matches!(self.directive, Directive::Cannot) {
                !allowed
            } else {
                allowed
            });
        }
        let directive = Self {
            directive: self.directive,
            registrar: self.registrar.clone(),
            gate: self.gate.clone(),
            guard: guard.into(),
        };
        directive.evaluate(request, &names)
    }

    fn evaluate(
        &self,
        request: &Request,
        arguments: &[String],
    ) -> spatie_laravel_contracts::Result<bool> {
        if matches!(self.directive, Directive::Guest) {
            let guard = arguments.first().map(String::as_str).unwrap_or(&self.guard);
            return Ok(request.auth.user(guard).is_none());
        }
        let Some(authenticated) = request.auth.user(&self.guard) else {
            let allowed = match self.directive {
                Directive::Can | Directive::Cannot | Directive::CanAny => {
                    let mut allowed = false;
                    for ability in arguments {
                        if self
                            .gate
                            .can_guest(ability, &Value::Null)
                            .map_err(framework)?
                        {
                            allowed = true;
                            break;
                        }
                    }
                    allowed
                }
                _ => false,
            };
            return Ok(
                if matches!(self.directive, Directive::Cannot | Directive::UnlessRole) {
                    !allowed
                } else {
                    allowed
                },
            );
        };
        let subject = Subject {
            model_type: authenticated.model_type.clone(),
            id: authenticated.principal.id.clone(),
            guard: self.guard.clone(),
            team_id: authenticated.principal.tenant.clone(),
        };
        let check = || -> Result<bool> {
            let user = self.registrar.user(subject.clone())?;
            match self.directive {
                Directive::Guest => unreachable!("guest handled before user lookup"),
                Directive::Role | Directive::HasRole | Directive::HasAnyRole => {
                    user.has_any_role(arguments.iter().cloned())
                }
                Directive::UnlessRole => Ok(!user.has_any_role(arguments.iter().cloned())?),
                Directive::HasAllRoles => user.has_all_roles(arguments.iter().cloned()),
                Directive::HasExactRoles => user.has_exact_roles(arguments.iter().cloned()),
                Directive::HasPermission => {
                    if arguments.len() != 1 {
                        return Err(Error::Invalid(
                            "haspermission expects one permission".into(),
                        ));
                    }
                    user.check_permission_to(arguments[0].clone())
                }
                Directive::Can | Directive::Cannot => {
                    if arguments.len() != 1 {
                        return Err(Error::Invalid("can/cannot expects one ability".into()));
                    }
                    let allowed = self.gate.can(&subject, &arguments[0], &Value::Null)?;
                    Ok(if matches!(self.directive, Directive::Cannot) {
                        !allowed
                    } else {
                        allowed
                    })
                }
                Directive::CanAny => {
                    for argument in arguments {
                        if self.gate.can(&subject, argument, &Value::Null)? {
                            return Ok(true);
                        }
                    }
                    Ok(false)
                }
            }
        };
        check().map_err(framework)
    }
}

pub struct PermissionServiceProvider;

impl ServiceProvider for PermissionServiceProvider {
    /// Bind a configured registrar instance before registering this provider.
    fn register(&self, runtime: &mut dyn Runtime) -> spatie_laravel_contracts::Result<()> {
        let registrar = resolve::<PermissionRegistrar>(runtime.container())?;
        runtime
            .config_mut()
            .defaults("permission", serde_json::to_value(registrar.config())?)?;
        for name in [
            "permission:create-permission",
            "permission:create-role",
            "permission:assign-role",
            "permission:cache-reset",
            "permission:show",
            "permission:setup-teams",
        ] {
            runtime
                .commands_mut()
                .register(Arc::new(PermissionCommand(name)))?;
        }
        Ok(())
    }
    fn boot(&self, runtime: &mut dyn Runtime) -> spatie_laravel_contracts::Result<()> {
        let registrar = resolve::<PermissionRegistrar>(runtime.container())?;
        if !runtime
            .container()
            .contains(std::any::TypeId::of::<PermissionGate>())
        {
            let mut gate = PermissionGate::new(registrar.clone(), "User");
            if runtime
                .container()
                .contains(std::any::TypeId::of::<crate::ApplicationGate>())
            {
                gate = gate
                    .policies((*resolve::<crate::ApplicationGate>(runtime.container())?).clone());
            }
            instance(runtime.container_mut(), gate)?;
        }
        crate::web::register(runtime, registrar)
    }
}

struct PermissionCommand(&'static str);

impl Command for PermissionCommand {
    fn name(&self) -> &'static str {
        self.0
    }
    fn run(
        &self,
        runtime: &dyn Runtime,
        arguments: &[String],
    ) -> spatie_laravel_contracts::Result<CommandOutput> {
        let registrar = resolve::<PermissionRegistrar>(runtime.container())?;
        let output = run_command(&registrar, self.0, arguments);
        Ok(match output {
            Ok(stdout) => CommandOutput {
                exit_code: 0,
                stdout,
            },
            Err(error) => CommandOutput {
                exit_code: 1,
                stdout: format!("{error}\n"),
            },
        })
    }
}

fn run_command(
    registrar: &PermissionRegistrar,
    name: &str,
    arguments: &[String],
) -> Result<String> {
    let (minimum, maximum, signature) = match name {
        "permission:create-permission" => (1, 2, "NAME [GUARD]"),
        "permission:create-role" => (1, 3, "NAME [GUARD] [PERMISSIONS] [--team-id=ID]"),
        "permission:assign-role" => (2, 4, "NAME USER_ID [GUARD] [MODEL_TYPE] [--team-id=ID]"),
        "permission:show" => (0, 2, "[GUARD] [STYLE]"),
        "permission:cache-reset" | "permission:setup-teams" => (0, 0, ""),
        _ => return Err(Error::Invalid(format!("unknown command {name}"))),
    };
    if arguments.len() == 1 && matches!(arguments[0].as_str(), "--help" | "-h") {
        return Ok(format!("Usage: {name} {signature}\n"));
    }
    let mut positional = Vec::new();
    let mut team = None;
    let mut arguments = arguments.iter().map(String::as_str);
    while let Some(argument) = arguments.next() {
        if argument == "--" {
            positional.extend(arguments);
            break;
        }
        if argument == "--team-id" || argument.starts_with("--team-id=") {
            if !matches!(name, "permission:create-role" | "permission:assign-role") {
                return Err(Error::Invalid(format!(
                    "unknown option --team-id for {name}"
                )));
            }
            team = Some(match argument.strip_prefix("--team-id=") {
                Some(value) => value,
                None => arguments
                    .next()
                    .ok_or_else(|| Error::Invalid("--team-id requires a value".into()))?,
            });
        } else if argument.starts_with('-') && argument != "-" {
            return Err(Error::Invalid(format!("unknown option {argument}")));
        } else {
            positional.push(argument);
        }
    }
    if !(minimum..=maximum).contains(&positional.len()) {
        return Err(Error::Invalid(format!("Usage: {name} {signature}")));
    }
    let argument = |index: usize| {
        positional
            .get(index)
            .copied()
            .ok_or_else(|| Error::Invalid(format!("missing argument {}", index + 1)))
    };
    let guard = |index: usize| {
        positional
            .get(index)
            .copied()
            .unwrap_or(&registrar.config.default_guard)
    };
    registrar.team(team)?;
    match name {
        "permission:cache-reset" => {
            registrar.forget_cached_permissions()?;
            Ok("Permission cache flushed.\n".into())
        }
        "permission:create-permission" => {
            let permission = registrar.find_or_create_permission(argument(0)?, guard(1))?;
            Ok(format!(
                "Permission `{}` created or already exists.\n",
                permission.name
            ))
        }
        "permission:create-role" => {
            let role = registrar.find_or_create_role(argument(0)?, guard(1), team)?;
            if let Some(names) = positional.get(2) {
                let permissions = names
                    .split('|')
                    .map(|name| registrar.find_or_create_permission(name.trim(), guard(1)))
                    .collect::<Result<Vec<_>>>()?;
                registrar
                    .role(&role)?
                    .give_permissions_to(permissions.iter())?;
            }
            Ok(format!("Role `{}` created or updated.\n", role.name))
        }
        "permission:assign-role" => {
            let provider = registrar.user_provider.as_ref().ok_or_else(|| {
                Error::Invalid(
                    "configure a UserProvider before assigning roles from commands".into(),
                )
            })?;
            let model_type = positional.get(3).copied().unwrap_or("User");
            let authenticated = provider
                .find(model_type, argument(1)?, guard(2))?
                .ok_or_else(|| {
                    Error::Invalid(format!("User with ID {} not found.", positional[1]))
                })?;
            if authenticated.model_type != model_type
                || authenticated.principal.id != argument(1)?
                || authenticated.principal.guard != guard(2)
            {
                return Err(Error::Invalid(
                    "user provider returned a different identity or guard".into(),
                ));
            }
            let mut subject = Subject::new(model_type, argument(1)?, guard(2));
            subject.team_id = team.map(str::to_owned);
            let role = registrar.find_or_create_role(argument(0)?, guard(2), team)?;
            registrar.user(subject)?.assign_role(&role)?;
            Ok(format!(
                "Role `{}` assigned to user ID {} successfully.\n",
                role.name,
                argument(1)?
            ))
        }
        "permission:setup-teams" => {
            if !registrar.config.teams {
                return Err(Error::TeamsNotEnabled);
            }
            let path = registrar.generate_team_migration("database/migrations")?;
            Ok(format!(
                "Migration created successfully: {}\n",
                path.display()
            ))
        }
        "permission:show" => {
            let style = positional.get(1).copied().unwrap_or("default");
            if !["default", "borderless", "compact", "box"].contains(&style) {
                return Err(Error::Invalid(format!("unknown table style {style}")));
            }
            let mut roles = registrar.roles()?;
            roles.sort_by(|left, right| {
                (&left.team_id, &left.name).cmp(&(&right.team_id, &right.name))
            });
            let mut permissions = registrar.permissions()?;
            permissions.sort_by(|left, right| left.name.cmp(&right.name));
            let guards = match positional.first() {
                Some(guard) => vec![(*guard).to_owned()],
                None => permissions
                    .iter()
                    .map(|permission| permission.guard_name.clone())
                    .chain(roles.iter().map(|role| role.guard_name.clone()))
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect(),
            };
            let mut output = String::new();
            for guard in guards {
                output.push_str(&format!("Guard: {guard}\n"));
                let roles: Vec<_> = roles
                    .iter()
                    .filter(|role| role.guard_name == guard)
                    .collect();
                let assignments = roles
                    .iter()
                    .map(|role| registrar.role(role)?.permissions())
                    .collect::<Result<Vec<_>>>()?;
                let mut headers = vec![String::new()];
                headers.extend(roles.iter().map(|role| {
                    if registrar.config.teams {
                        format!(
                            "{} (Team ID: {})",
                            role.name,
                            if role.team_id.is_empty() {
                                "NULL"
                            } else {
                                &role.team_id
                            }
                        )
                    } else {
                        role.name.clone()
                    }
                }));
                let mut body = Vec::new();
                for permission in permissions
                    .iter()
                    .filter(|permission| permission.guard_name == guard)
                {
                    let mut row = vec![permission.name.clone()];
                    for assigned in &assignments {
                        row.push(
                            if assigned.iter().any(|assigned| assigned.id == permission.id) {
                                "✔"
                            } else {
                                "·"
                            }
                            .into(),
                        );
                    }
                    body.push(row);
                }
                output.push_str(&permission_table(&headers, &body, style));
            }
            if output.is_empty() {
                output.push_str("No permissions found.\n");
            }
            Ok(output)
        }
        _ => Err(Error::Invalid(format!("unknown command {name}"))),
    }
}

fn permission_table(headers: &[String], rows: &[Vec<String>], style: &str) -> String {
    let widths: Vec<_> = (0..headers.len())
        .map(|column| {
            std::iter::once(headers)
                .chain(rows.iter().map(Vec::as_slice))
                .map(|row| row[column].chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    let (vertical, horizontal, top, middle, bottom) = match style {
        "box" => ("│", "─", ["┌", "┬", "┐"], ["├", "┼", "┤"], ["└", "┴", "┘"]),
        "borderless" => (" ", "-", [" ", " ", " "], [" ", " ", " "], [" ", " ", " "]),
        _ => ("|", "-", ["+", "+", "+"], ["+", "+", "+"], ["+", "+", "+"]),
    };
    let border = |ends: [&str; 3]| {
        format!(
            "{}{}{}\n",
            ends[0],
            widths
                .iter()
                .map(|width| horizontal.repeat(width + 2))
                .collect::<Vec<_>>()
                .join(ends[1]),
            ends[2]
        )
    };
    let mut output = String::new();
    if matches!(style, "default" | "box") {
        output.push_str(&border(top));
    }
    for (index, row) in std::iter::once(headers)
        .chain(rows.iter().map(Vec::as_slice))
        .enumerate()
    {
        if style == "compact" {
            output.push_str(&row.join(" "));
            output.push('\n');
            continue;
        }
        output.push_str(vertical);
        for (column, cell) in row.iter().enumerate() {
            output.push(' ');
            output.push_str(cell);
            output.push_str(&" ".repeat(widths[column] - cell.chars().count() + 1));
            output.push_str(vertical);
        }
        output.push('\n');
        if index == 0 {
            output.push_str(&border(middle));
        }
    }
    if matches!(style, "default" | "box") {
        output.push_str(&border(bottom));
    }
    output
}
