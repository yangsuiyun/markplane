use colored::Colorize;
use markplane_core::{MarkplaneDocument, Project, QueryFilter, Task, find_ai_ready_tasks};

/// List the tasks a given audience may pick up next.
///
/// `--for ai` returns the tasks an AI/cron executor may autonomously pick up
/// (the readiness boundary), ordered by urgency.
pub fn run(audience: String) -> anyhow::Result<()> {
    let project = Project::from_current_dir()?;
    let config = project.load_config()?;

    match audience.as_str() {
        "ai" => {
            let items = project.list_tasks(&QueryFilter::default())?;
            let ready = find_ai_ready_tasks(&items, &config.workflows.task);
            print_ready(&ready);
            Ok(())
        }
        other => anyhow::bail!("Unknown audience '{}'. Use: ai", other),
    }
}

fn print_ready(ready: &[&MarkplaneDocument<Task>]) {
    if ready.is_empty() {
        println!(
            "{}",
            "No AI-ready tasks. Mark a task ai-runnable/automated, give it a \
             next action, and clear its dependencies."
                .dimmed()
        );
        return;
    }

    println!("{}", "🤖 AI-ready tasks".bold().cyan());
    println!("{}", "─".repeat(60));
    for doc in ready {
        let fm = &doc.frontmatter;
        print!("  {} [{}]", fm.id.bold(), fm.priority);
        if let Some(h) = &fm.horizon {
            print!(" [{}]", h);
        }
        if let Some(d) = &fm.due_at {
            print!(" {}", format!("due {}", d).yellow());
        }
        print!(" {}", fm.title);
        if let Some(na) = &fm.next_action {
            print!(" → {}", na.green());
        }
        println!();
    }
    println!("{}", "─".repeat(60));
    println!("{} ready", ready.len().to_string().bold());
}
