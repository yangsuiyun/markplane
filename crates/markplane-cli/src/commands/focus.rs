use chrono::Local;
use colored::Colorize;
use markplane_core::{
    Priority, Project, QueryFilter, StatusCategory, WorkMode, find_blocked_items, Horizon, MarkplaneDocument, Task,
};

pub fn run() -> anyhow::Result<()> {
    let project = Project::from_current_dir()?;
    let config = project.load_config()?;
    let workflow = &config.workflows.task;
    let items = project.list_tasks(&QueryFilter::default())?;
    let today = Local::now().date_naive();

    // Build status sets
    let completed_statuses: std::collections::HashSet<&str> = workflow
        .statuses_in(StatusCategory::Completed)
        .iter()
        .map(|s| s.as_str())
        .collect();
    let cancelled_statuses: std::collections::HashSet<&str> = workflow
        .statuses_in(StatusCategory::Cancelled)
        .iter()
        .map(|s| s.as_str())
        .collect();
    let closed_statuses: std::collections::HashSet<&str> = completed_statuses
        .iter()
        .chain(cancelled_statuses.iter())
        .copied()
        .collect();

    let done_ids: std::collections::HashSet<&str> = items
        .iter()
        .filter(|i| completed_statuses.contains(i.frontmatter.status.as_str()))
        .map(|i| i.frontmatter.id.as_str())
        .collect();

    // Filter active items only
    let active_items: Vec<&MarkplaneDocument<Task>> = items
        .iter()
        .filter(|i| !closed_statuses.contains(i.frontmatter.status.as_str()))
        .collect();

    println!("{}", format!("🎯  {} — Today's Focus", config.project.name).bold());
    println!("{}", "═".repeat(50));
    println!();

    // 1. Due Today
    let due_today: Vec<_> = active_items
        .iter()
        .filter(|i| {
            if let Some(due_at) = &i.frontmatter.due_at {
                *due_at <= today
            } else {
                false
            }
        })
        .collect();

    if !due_today.is_empty() {
        println!("{}", "📅 Due Today".bold().red());
        for item in &due_today {
            print_task_line(&item.frontmatter, &done_ids);
        }
        println!();
    }

    // 2. Due This Week (next 7 days, excluding today)
    let week_end = today + chrono::Duration::days(7);
    let due_this_week: Vec<_> = active_items
        .iter()
        .filter(|i| {
            if let Some(due_at) = &i.frontmatter.due_at {
                *due_at > today && *due_at <= week_end
            } else {
                false
            }
        })
        .collect();

    if !due_this_week.is_empty() {
        println!("{}", "📆 Due This Week".bold().yellow());
        for item in &due_this_week {
            let fm = &item.frontmatter;
            let days_left = fm.due_at.unwrap().signed_duration_since(today).num_days();
            let days_str = if days_left == 1 {
                "tomorrow".yellow().to_string()
            } else {
                format!("{} days", days_left).yellow().to_string()
            };
            print!("  {} ", fm.id);
            print_task_basic(fm);
            println!(" — due {}", days_str);
        }
        println!();
    }

    // 3. Waiting for AI / Run (mode is ai-runnable or automated, or has latest_run_id)
    let waiting_ai: Vec<_> = active_items
        .iter()
        .filter(|i| {
            matches!(
                i.frontmatter.mode,
                Some(WorkMode::AiRunnable) | Some(WorkMode::Automated)
            ) || i.frontmatter.latest_run_id.is_some()
        })
        .collect();

    if !waiting_ai.is_empty() {
        println!("{}", "🤖 Waiting for AI / Run".bold().cyan());
        for item in &waiting_ai {
            let fm = &item.frontmatter;
            let mode_str = match &fm.mode {
                Some(WorkMode::AiRunnable) => "ai-runnable".cyan(),
                Some(WorkMode::Automated) => "automated".cyan(),
                Some(WorkMode::AiAssisted) => "ai-assisted".cyan(),
                Some(WorkMode::HumanOnly) => "human-only".cyan(),
                None => "has-run".cyan(),
            };
            print!("  {} [{}] ", fm.id, mode_str);
            print_task_basic(fm);
            if let Some(run_id) = &fm.latest_run_id {
                println!(" (run: {})", run_id);
            } else {
                println!();
            }
        }
        println!();
    }

    // 4. Short horizon items (minutes/hours)
    let short_horizon: Vec<_> = active_items
        .iter()
        .filter(|i| {
            matches!(
                i.frontmatter.horizon,
                Some(Horizon::Minutes) | Some(Horizon::Hours)
            )
        })
        .collect();

    if !short_horizon.is_empty() {
        println!("{}", "⚡ Short Horizon (Minutes/Hours)".bold().magenta());
        for item in &short_horizon {
            let fm = &item.frontmatter;
            let horizon_str = match &fm.horizon {
                Some(Horizon::Minutes) => "min".magenta(),
                Some(Horizon::Hours) => "hrs".magenta(),
                _ => "".magenta(),
            };
            print!("  {} [{}] ", fm.id, horizon_str);
            print_task_basic(fm);
            println!();
        }
        println!();
    }

    // 5. Blocked items
    let blocked = find_blocked_items(&items, workflow);
    if !blocked.is_empty() {
        println!("{}", "🚫 Blocked".bold().red());
        for item in &blocked {
            let fm = &item.frontmatter;
            let blockers: Vec<&str> = fm
                .depends_on
                .iter()
                .filter(|dep| !done_ids.contains(dep.as_str()))
                .map(|s| s.as_str())
                .collect();
            print!("  {} ", fm.id.red());
            print_task_basic(fm);
            println!(" — blocked by {}", blockers.join(", ").red());
        }
        println!();
    }

    // 6. In Progress (regular active items)
    let active_statuses: std::collections::HashSet<&str> = workflow
        .statuses_in(StatusCategory::Active)
        .iter()
        .map(|s| s.as_str())
        .collect();

    // Build blocked IDs set
    let blocked_ids: std::collections::HashSet<&str> = blocked
        .iter()
        .map(|i| i.frontmatter.id.as_str())
        .collect();

    let in_progress: Vec<_> = active_items
        .iter()
        .filter(|i| {
            active_statuses.contains(i.frontmatter.status.as_str())
                && !blocked_ids.contains(i.frontmatter.id.as_str())
        })
        .collect();

    if !in_progress.is_empty() {
        println!("{}", "🔄 In Progress".bold().blue());
        for item in &in_progress {
            print_task_line(&item.frontmatter, &done_ids);
        }
        println!();
    }

    // Summary
    println!("{}", "─".repeat(50));
    let open = active_items.len();
    let critical = active_items
        .iter()
        .filter(|i| i.frontmatter.priority == Priority::Critical)
        .count();
    let due_urgent = due_today.len();
    let blocked_count = blocked.len();

    println!(
        "{} open | {} due today | {} blocked | {} critical",
        open.to_string().bold(),
        due_urgent.to_string().red().bold(),
        blocked_count.to_string().red(),
        critical.to_string().red().bold()
    );

    Ok(())
}

fn print_task_basic(fm: &Task) {
    print!("{} [{}]", fm.title, fm.priority);
    if let Some(next_action) = &fm.next_action {
        print!(" → {}", next_action.green());
    }
}

fn print_task_line(fm: &Task, _done_ids: &std::collections::HashSet<&str>) {
    print!("  {} [{}]", fm.id, fm.priority);
    print_task_basic(fm);
    println!();
}
