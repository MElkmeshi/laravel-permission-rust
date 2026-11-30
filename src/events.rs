use crate::Subject;

/// A committed change to a user's role or direct-permission assignments.
/// Laravel defers listeners until the outer database transaction commits.
#[derive(Debug, Clone, laravel::event::Event)]
pub struct AssignmentChanged<K = i64> {
    pub subject: Subject,
    /// `role_id` or `permission_id`.
    pub relation: &'static str,
    pub attached: Vec<K>,
    pub detached: Vec<K>,
}
