use crate::{Error, GrantModel, Identifier, Registrar, Result, RoleModel, Subject};
use laravel::db::{self, col};
use laravel::model::Model;

/// Operations on a persisted role, using its native permission relation and user pivots.
#[derive(Debug)]
pub struct RoleAssignments<'a, R: RoleModel> {
    registrar: &'a Registrar<R>,
    role: R,
}

#[derive(db::FromRow)]
pub(crate) struct Assignment {
    pub model_type: String,
    pub model_id: String,
    pub guard_name: String,
    pub team_id: String,
}

impl Assignment {
    pub fn subject(self) -> Subject {
        Subject {
            model_type: self.model_type,
            id: self.model_id,
            guard: self.guard_name,
            team_id: (!self.team_id.is_empty()).then_some(self.team_id),
        }
    }
}

impl<R: RoleModel> Registrar<R> {
    pub async fn role(&self, role: &R) -> Result<RoleAssignments<'_, R>> {
        let persisted = R::query()
            .filter(R::META.key.eq(role.grant_key()))
            .first_or_fail()
            .await?;
        crate::registrar::guard_matches(persisted.grant_guard(), role.grant_guard())?;
        Ok(RoleAssignments {
            registrar: self,
            role: persisted,
        })
    }
}

impl<R: RoleModel> RoleAssignments<'_, R> {
    async fn persisted(&self) -> Result<R> {
        Ok(self.registrar.role(&self.role).await?.role)
    }

    pub async fn permissions(&self) -> Result<Vec<R::Permission>> {
        self.persisted()
            .await?
            .permission_relation()
            .query()
            .get()
            .await
    }

    pub async fn give_permission_to(
        &self,
        permission: impl Into<Identifier<R::Key>>,
    ) -> Result<()> {
        self.give_permissions_to([permission.into()]).await
    }

    pub async fn give_permissions_to(
        &self,
        permissions: impl IntoIterator<Item = impl Into<Identifier<R::Key>>>,
    ) -> Result<()> {
        let permissions: Vec<_> = permissions.into_iter().map(Into::into).collect();
        db::transaction(async |_| {
            let role = self.persisted().await?;
            for permission in permissions {
                let permission = self
                    .registrar
                    .find_permission(permission, role.grant_guard())
                    .await?;
                if !role
                    .permission_relation()
                    .query()
                    .filter(R::Permission::META.key.eq(permission.grant_key()))
                    .exists()
                    .await?
                {
                    role.permission_relation().attach(permission).await?;
                }
            }
            Ok(())
        })
        .await
    }

    pub async fn revoke_permission_to(
        &self,
        permission: impl Into<Identifier<R::Key>>,
    ) -> Result<()> {
        let role = self.persisted().await?;
        let permission = self
            .registrar
            .find_permission(permission, role.grant_guard())
            .await?;
        role.permission_relation().detach(permission).await?;
        Ok(())
    }

    pub async fn sync_permissions(
        &self,
        permissions: impl IntoIterator<Item = impl Into<Identifier<R::Key>>>,
    ) -> Result<()> {
        let permissions: Vec<_> = permissions.into_iter().map(Into::into).collect();
        db::transaction(async |_| {
            let role = self.persisted().await?;
            let mut models = Vec::new();
            for permission in permissions {
                models.push(
                    self.registrar
                        .find_permission(permission, role.grant_guard())
                        .await?,
                );
            }
            role.permission_relation().sync(models).await?;
            Ok(())
        })
        .await
    }

    fn assignments(&self, team: Option<&str>) -> Result<db::Builder> {
        Ok(db::table(R::MODEL_ROLES).filter(
            col("role_id").eq(self.role.grant_key())
                & col("guard_name").eq(self.role.grant_guard())
                & col("team_id").eq(self.registrar.team(team)?),
        ))
    }

    pub async fn models(&self, model_type: &str, team: Option<&str>) -> Result<Vec<Subject>> {
        self.persisted().await?;
        let assignments: Vec<Assignment> = self
            .assignments(team)?
            .filter(col("model_type").eq(model_type))
            .select(["model_type", "model_id", "guard_name", "team_id"])
            .order_by("model_id")
            .get()
            .await?;
        Ok(assignments.into_iter().map(Assignment::subject).collect())
    }

    pub async fn assign_to_model_ids(
        &self,
        ids: impl IntoIterator<Item = impl ToString>,
        model_type: &str,
        team: Option<&str>,
    ) -> Result<()> {
        let subjects: Vec<_> = ids
            .into_iter()
            .map(|id| {
                let mut subject = Subject::new(model_type, id, self.role.grant_guard());
                subject.team_id = team.map(str::to_owned);
                subject
            })
            .collect();
        self.assign_to_models(&subjects).await
    }

    pub async fn assign_to_models(&self, subjects: &[Subject]) -> Result<()> {
        db::transaction(async |_| {
            for subject in subjects {
                self.registrar
                    .user(subject.clone())?
                    .assign_role(self.role.identifier())
                    .await?;
            }
            Ok(())
        })
        .await
    }

    pub async fn remove_from_models(&self, subjects: &[Subject]) -> Result<()> {
        db::transaction(async |_| {
            for subject in subjects {
                self.registrar
                    .user(subject.clone())?
                    .remove_role(self.role.identifier())
                    .await?;
            }
            Ok(())
        })
        .await
    }

    /// Replace this role's assignments in one team, across all application morph types.
    /// Other roles, guards and teams are untouched. An empty list clears this team only.
    pub async fn sync_models(&self, subjects: &[Subject], team: Option<&str>) -> Result<()> {
        self.registrar.team(team)?;
        for subject in subjects {
            if subject.team_id.as_deref() != team {
                return Err(
                    Error::Invalid("sync models must belong to the selected team".into()).into(),
                );
            }
        }
        db::transaction(async |_| {
            self.assign_to_models(subjects).await?;
            let existing: Vec<Assignment> = self
                .assignments(team)?
                .select(["model_type", "model_id", "guard_name", "team_id"])
                .get()
                .await?;
            for assignment in existing {
                let subject = assignment.subject();
                if !subjects.iter().any(|desired| {
                    desired.model_type == subject.model_type && desired.id == subject.id
                }) {
                    self.registrar
                        .user(subject)?
                        .remove_role(self.role.identifier())
                        .await?;
                }
            }
            Ok(())
        })
        .await
    }
}
