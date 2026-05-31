use chrono::NaiveDate;
use markplane_core::{Effort, Patch, Priority, Project, TaskUpdate};

use super::parse_comma_list;

#[allow(clippy::too_many_arguments)]
pub fn run(
    title: String,
    item_type: Option<String>,
    priority: String,
    effort: String,
    epic: Option<String>,
    tags: Option<String>,
    template: Option<String>,
    horizon: Option<String>,
    mode: Option<String>,
    due: Option<String>,
    next_action: Option<String>,
) -> anyhow::Result<()> {
    let project = Project::from_current_dir()?;
    let config = project.load_config()?;
    let item_type = item_type.as_deref().unwrap_or(config.default_task_type());

    let priority: Priority = priority.parse()?;
    let effort: Effort = effort.parse()?;
    let tags = tags.map(|t| parse_comma_list(&t)).unwrap_or_default();

    let item = project.create_task(
        &title,
        item_type,
        priority,
        effort,
        epic,
        tags,
        template.as_deref(),
    )?;

    // Apply optional Personal Work OS fields
    if horizon.is_some() || mode.is_some() || due.is_some() || next_action.is_some() {
        let horizon_patch = match horizon {
            Some(ref h) => Patch::Set(h.clone()),
            None => Patch::Unchanged,
        };
        let mode_patch = match mode {
            Some(ref m) => Patch::Set(m.clone()),
            None => Patch::Unchanged,
        };
        let due_patch = match due {
            Some(ref d) => Patch::Set(
                d.parse::<NaiveDate>()
                    .map_err(|e| anyhow::anyhow!("Invalid date for --due: {} (expected YYYY-MM-DD)", e))?,
            ),
            None => Patch::Unchanged,
        };
        let next_action_patch = match next_action {
            Some(ref n) => Patch::Set(n.clone()),
            None => Patch::Unchanged,
        };

        let update = TaskUpdate {
            horizon: horizon_patch,
            mode: mode_patch,
            due_at: due_patch,
            next_action: next_action_patch,
            playbook_id: Patch::Unchanged,
            ..Default::default()
        };
        project.update_task(&item.id, &update)?;
    }

    println!("Created {} — {}", item.id, item.title);

    Ok(())
}
