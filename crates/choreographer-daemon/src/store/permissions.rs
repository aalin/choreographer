//! What the user has decided about the permissions of connected agents.

use super::Store;
use crate::Result;
use choreographer_core::permission::Permission;
use choreographer_core::project::ProjectId;
use rusqlite::params;

impl Store {
    /// Each permission that the user has seen, and whether it is confirmed.
    pub fn permissions(&self, project: ProjectId) -> Result<Vec<(Permission, bool)>> {
        let sql = "SELECT permission, is_confirmed FROM permissions WHERE project_id = ?1";
        let mut query = self.db.prepare_cached(sql)?;
        let rows = query.query_map([project.0], |row| {
            Ok((row.get::<_, String>(0)?, row.get(1)?))
        })?;
        let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?.into_iter();
        let known = rows.filter_map(|(key, is_confirmed)| {
            Permission::from_key(&key).map(|permission| (permission, is_confirmed))
        });
        Ok(known.collect())
    }

    pub fn projects_with_permissions(&self) -> Result<Vec<ProjectId>> {
        let sql = "SELECT DISTINCT project_id FROM permissions";
        let mut query = self.db.prepare_cached(sql)?;
        let rows = query.query_map([], |row| row.get(0).map(ProjectId))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_permission(
        &mut self,
        project: ProjectId,
        permission: Permission,
        is_confirmed: bool,
    ) -> Result<()> {
        let sql = "INSERT INTO permissions (project_id, permission, is_confirmed)
            VALUES (?1, ?2, ?3)
            ON CONFLICT DO UPDATE SET is_confirmed = excluded.is_confirmed";
        let values = params![project.0, permission.key(), is_confirmed];
        self.db.execute(sql, values)?;
        Ok(())
    }

    pub fn forget_permission(&mut self, project: ProjectId, permission: Permission) -> Result<()> {
        let sql = "DELETE FROM permissions WHERE project_id = ?1 AND permission = ?2";
        self.db.execute(sql, params![project.0, permission.key()])?;
        Ok(())
    }
}
