use crate::{Error, Identifier, Registrar, Result, Subject, UserHandle};
use spatie_laravel_contracts::http::Authenticatable;

impl<'db> Registrar<'db> {
    pub fn for_model<M: Authenticatable>(&self, model: &M) -> Result<UserHandle<'_, 'db>> {
        let key = model
            .key()
            .ok_or_else(|| Error::Invalid("authentication model is not persisted".into()))?;
        let guards = model
            .guard_names()
            .or_else(|| model.guard_name_property())
            .unwrap_or_else(|| {
                self.config
                    .guards
                    .iter()
                    .filter(|guard| guard.model_type == M::MODEL_TYPE)
                    .map(|guard| guard.name.clone())
                    .collect()
            });
        let guards = if guards.is_empty() {
            vec![self.config.default_guard.clone()]
        } else {
            guards
        };
        let default = model.default_guard_name().unwrap_or_else(|| {
            if guards.contains(&self.config.default_guard) {
                self.config.default_guard.clone()
            } else {
                guards[0].clone()
            }
        });
        if !guards.contains(&default) || guards.iter().any(|guard| guard.trim().is_empty()) {
            return Err(Error::Invalid(
                "default guard must belong to the model's nonempty guards".into(),
            ));
        }
        let mut user = self.user(Subject::new(M::MODEL_TYPE, key, &default))?;
        user.guards = guards;
        Ok(user)
    }
}

impl<'a, 'db> UserHandle<'a, 'db> {
    pub fn for_guard(&self, guard: &str) -> Result<UserHandle<'a, 'db>> {
        if !self.guards.iter().any(|allowed| allowed == guard) {
            return Err(Error::GuardDoesNotMatch {
                given: guard.into(),
                expected: self.guards.join(", "),
            });
        }
        let mut subject = self.subject.clone();
        subject.guard = guard.into();
        Ok(UserHandle {
            registrar: self.registrar,
            subject,
            guards: self.guards.clone(),
        })
    }

    pub fn for_team(&self, team: impl ToString) -> Result<UserHandle<'a, 'db>> {
        let subject = self.subject.clone().for_team(team);
        self.registrar.team(subject.team_id.as_deref())?;
        Ok(UserHandle {
            registrar: self.registrar,
            subject,
            guards: self.guards.clone(),
        })
    }

    pub fn has_permission_to_on(
        &self,
        permission: impl Into<Identifier>,
        guard: &str,
    ) -> Result<bool> {
        self.for_guard(guard)?.has_permission_to(permission)
    }
}
