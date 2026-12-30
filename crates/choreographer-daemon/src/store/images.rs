//! The numbers and names of images. Their files are not in the database.

use super::{Store, now, plan};
use crate::Result;
use choreographer_core::graph::{Edit, Reference, TaskId};
use choreographer_core::image::{Image, ImageId};
use choreographer_core::project::ProjectId;
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::HashSet;

impl Store {
    /// The same file with the same name keeps its number.
    pub fn add_image(&mut self, project: ProjectId, name: &str, file: &str) -> Result<Image> {
        let sql = "INSERT OR IGNORE INTO images (project_id, name, file, created_at)
                   VALUES (?1, ?2, ?3, ?4)";
        self.db
            .execute(sql, params![project.0, name, file, now()])?;
        let sql = "SELECT * FROM images WHERE project_id = ?1 AND name = ?2 AND file = ?3";
        let image = self
            .db
            .query_row(sql, params![project.0, name, file], read_image)?;
        Ok(image)
    }

    /// Adds images to a task for the user, and removes others. Returns what was done in words, or
    /// nothing if that changes nothing.
    pub fn change_images(
        &mut self,
        project: ProjectId,
        task: TaskId,
        add: &[Image],
        remove: &[ImageId],
    ) -> Result<Option<String>> {
        let (_, graph) = self.graph(project)?;
        let old = graph.task(task).map_or(&[][..], |task| &task.images);
        let is_known = |image: &&Image| !old.contains(image);
        let added: Vec<_> = add.iter().filter(is_known).cloned().collect();
        let (removed, mut images): (Vec<_>, Vec<_>) = old
            .iter()
            .cloned()
            .partition(|image| remove.contains(&image.id));
        images.extend(added.iter().cloned());
        let edit = Edit::SetImages {
            task: Reference::Id(task.0),
            images: images.iter().map(|image| image.id).collect(),
        };
        self.choose(project, edit, |graph| {
            let names = |images: &[Image]| {
                let names = images.iter().map(|image| image.name.as_str());
                names.collect::<Vec<_>>().join(", ")
            };
            let task = plan::name(graph, task);
            match (added.is_empty(), removed.is_empty()) {
                (false, true) => format!("attached {} to {task}", names(&added)),
                (true, false) => format!("removed {} from {task}", names(&removed)),
                _ => format!("changed the images of {task}"),
            }
        })
    }

    /// Forgets the images that no message, no idea, no task and no open proposal refers to.
    /// Returns the files of the others.
    pub fn forget_unused_images(&mut self, project: ProjectId) -> Result<HashSet<String>> {
        let transaction = self.db.transaction()?;
        let mut used = HashSet::new();
        {
            let sql = "SELECT json_extract(image.value, '$.id')
                       FROM messages m, json_each(m.images) image WHERE m.project_id = ?1
                       UNION
                       SELECT json_extract(image.value, '$.id')
                       FROM ideas i JOIN idea_messages m ON m.idea_id = i.id,
                           json_each(m.images) image
                       WHERE i.project_id = ?1
                       UNION
                       SELECT image.value FROM proposals p, json_each(p.edits) edit,
                           json_each(edit.value, '$.images') image
                       WHERE p.project_id = ?1 AND p.state = 'open'";
            let mut query = transaction.prepare(sql)?;
            let rows = query.query_map([project.0], |row| Ok(ImageId(row.get(0)?)))?;
            for id in rows {
                used.insert(id?);
            }
            let (_, graph) = plan::newest(&transaction, project)?;
            let images = graph.tasks.iter().flat_map(|task| &task.images);
            used.extend(images.map(|image| image.id));
        }
        let mut files = HashSet::new();
        let images: Vec<Image> = {
            let mut query = transaction.prepare("SELECT * FROM images WHERE project_id = ?1")?;
            let rows = query.query_map([project.0], read_image)?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for image in images {
            if used.contains(&image.id) {
                files.insert(image.file);
            } else {
                transaction.execute("DELETE FROM images WHERE id = ?1", [image.id.0])?;
            }
        }
        transaction.commit()?;
        Ok(files)
    }
}

pub(super) fn find(
    db: &Connection,
    project: ProjectId,
    id: ImageId,
) -> rusqlite::Result<Option<Image>> {
    let sql = "SELECT * FROM images WHERE project_id = ?1 AND id = ?2";
    db.query_row(sql, [project.0, id.0], read_image).optional()
}

fn read_image(row: &Row<'_>) -> rusqlite::Result<Image> {
    Ok(Image {
        id: ImageId(row.get("id")?),
        name: row.get("name")?,
        file: row.get("file")?,
    })
}
