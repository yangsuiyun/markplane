use colored::Colorize;
use markplane_core::{
    MarkplaneDocument, Project, RunAuthorization, RunExecutor, RunStatus, Task, authorize_run,
};

#[allow(clippy::too_many_arguments)]
pub fn run(
    subcommand: String,
    task_id: Option<String>,
    run_id: Option<String>,
    executor: Option<String>,
    status: Option<String>,
    log: Option<String>,
    node: Option<String>,
    approve: bool,
) -> anyhow::Result<()> {
    let project = Project::from_current_dir()?;

    match subcommand.as_str() {
        "start" => {
            let task_id = task_id.ok_or_else(|| anyhow::anyhow!("--task is required"))?;
            let exec = executor
                .as_deref()
                .unwrap_or("human")
                .parse::<RunExecutor>()?;

            // Authorization gate: the task's work mode and the automation level
            // of its playbook decide whether this executor may run it.
            let task: MarkplaneDocument<Task> = project.read_item(&task_id)?;
            let mode = task.frontmatter.mode.clone();
            let playbook_id = task.frontmatter.playbook_id.clone();
            let level = match &playbook_id {
                Some(pb_id) => Some(project.get_playbook(pb_id)?.frontmatter.automation_level),
                None => None,
            };

            match authorize_run(mode, level, &exec) {
                RunAuthorization::Denied(reason) => {
                    anyhow::bail!("Run denied for {} (executor {}): {}", task_id, exec, reason);
                }
                RunAuthorization::RequiresApproval(reason) if !approve => {
                    anyhow::bail!(
                        "Run requires approval: {}. Re-run with --approve after dry-run review.",
                        reason
                    );
                }
                _ => {}
            }

            let run = project.create_run(&task_id, exec, node, playbook_id)?;

            println!(
                "{} {} for {} (executor: {})",
                "Started".green().bold(),
                run.id.bold(),
                run.task_id,
                run.executor
            );
        }
        "log" => {
            let run_id = run_id.ok_or_else(|| anyhow::anyhow!("--run is required"))?;
            let log_msg = log.unwrap_or_default();
            project.update_run(&run_id, None, Some(log_msg), None)?;
            println!("{}", "Log appended".cyan());
        }
        "complete" => {
            let run_id = run_id.ok_or_else(|| anyhow::anyhow!("--run is required"))?;
            let status_str = status.as_deref().unwrap_or("success");
            let run_status: RunStatus = status_str.parse()?;
            let exit_code = if run_status == RunStatus::Success {
                Some(0)
            } else {
                Some(1)
            };

            project.update_run(&run_id, Some(run_status), None, exit_code)?;
            println!("{}", format!("Run {} completed", run_id).green());
        }
        "list" => {
            let runs = project.list_runs()?;
            if runs.is_empty() {
                println!("No runs found");
                return Ok(());
            }

            println!("{}", "Recent Runs".bold());
            println!("{}", "─".repeat(70));
            for doc in runs.iter().take(20) {
                let fm = &doc.frontmatter;
                let status_color = match fm.status {
                    RunStatus::Success => "✓".green(),
                    RunStatus::Failed => "✗".red(),
                    RunStatus::Running => "●".yellow(),
                    RunStatus::Pending => "○".white(),
                    RunStatus::Cancelled => "◌".dimmed(),
                };
                println!(
                    "{} {} {} → {} [{}] {}",
                    status_color,
                    fm.id,
                    fm.task_id,
                    fm.executor,
                    fm.status,
                    fm.started_at.format("%Y-%m-%d %H:%M")
                );
            }
        }
        "show" => {
            let run_id = run_id.ok_or_else(|| anyhow::anyhow!("--run is required"))?;
            let doc = project.get_run(&run_id)?;
            let fm = &doc.frontmatter;

            println!("{}", fm.id.bold());
            println!("  Task:    {}", fm.task_id);
            println!("  Status:  {}", fm.status);
            println!("  Executor: {}", fm.executor);
            if let Some(ref n) = fm.node {
                println!("  Node:    {}", n);
            }
            println!("  Started: {}", fm.started_at);
            if let Some(ref f) = fm.finished_at {
                println!("  Finished: {}", f);
            }
            if let Some(code) = fm.exit_code {
                println!("  Exit:    {}", code);
            }

            if !fm.logs.is_empty() {
                println!();
                println!("{}", "─".repeat(50).dimmed());
                println!("{}", fm.logs.trim());
            }
        }
        _ => {
            anyhow::bail!("Unknown subcommand: {}. Use: start, log, complete, list, show", subcommand);
        }
    }

    Ok(())
}
