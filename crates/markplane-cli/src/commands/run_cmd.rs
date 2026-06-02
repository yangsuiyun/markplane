use colored::Colorize;
use markplane_core::{
    MarkplaneDocument, Project, RunAuthorization, RunExecutor, RunStatus, Task, authorize_run,
};

use super::parse_comma_list;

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
    dry_run: bool,
    capabilities: Option<String>,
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
        "execute" => {
            let task_id = task_id.ok_or_else(|| anyhow::anyhow!("--task is required"))?;
            let exec = executor.as_deref().unwrap_or("cron").parse::<RunExecutor>()?;

            let task: MarkplaneDocument<Task> = project.read_item(&task_id)?;
            let playbook_id = task.frontmatter.playbook_id.clone().ok_or_else(|| {
                anyhow::anyhow!("task {} has no playbook_id to execute", task_id)
            })?;
            let pb = project.get_playbook(&playbook_id)?;
            let level = pb.frontmatter.automation_level.clone();

            // Authorization gate (dry-run previews are allowed without approval).
            match authorize_run(task.frontmatter.mode.clone(), Some(level.clone()), &exec) {
                RunAuthorization::Denied(reason) => {
                    anyhow::bail!("Run denied for {} (executor {}): {}", task_id, exec, reason);
                }
                RunAuthorization::RequiresApproval(reason) if !approve && !dry_run => {
                    anyhow::bail!(
                        "Run requires approval: {}. Re-run with --approve (or --dry-run to preview).",
                        reason
                    );
                }
                _ => {}
            }

            // Capability boundary: this node must provide every required capability.
            let caps: Vec<String> = capabilities.as_deref().map(parse_comma_list).unwrap_or_default();
            let missing = pb.frontmatter.missing_capabilities(&caps);
            if !missing.is_empty() && !dry_run {
                anyhow::bail!(
                    "Missing capabilities for {}: {}. Provide them with --capabilities.",
                    playbook_id,
                    missing.join(", ")
                );
            }

            let steps = pb.frontmatter.ordered_steps()?;

            if dry_run {
                println!("{}", format!("Dry run: {} ({})", pb.frontmatter.title, level).bold());
                for s in &steps {
                    let shown = s.dry_run.as_deref().unwrap_or(&s.command);
                    println!("  {} $ {}", s.name.bold(), shown.dimmed());
                }
                for v in &pb.frontmatter.verification {
                    println!("  {} $ {}", "verify".green(), v.dimmed());
                }
                return Ok(());
            }

            let run = project.create_run(&task_id, exec, node, Some(playbook_id.clone()))?;
            project.update_run(
                &run.id,
                Some(RunStatus::Running),
                Some(format!("Executing playbook {} ({})", playbook_id, level)),
                None,
            )?;
            println!(
                "{} {} executing {} ({} steps)",
                "▶".cyan(),
                run.id.bold(),
                playbook_id,
                steps.len()
            );

            // Run steps in dependency order; any failure rolls back and fails fast.
            for s in &steps {
                println!("  {} $ {}", s.name.bold(), s.command);
                let (code, out) = run_shell(&s.command);
                project.update_run(
                    &run.id,
                    None,
                    Some(format!("[step {}] $ {}\n{}", s.name, s.command, out.trim())),
                    None,
                )?;
                if code != 0 {
                    run_rollback(&project, &run.id, &pb.frontmatter.rollback);
                    project.update_run(
                        &run.id,
                        Some(RunStatus::Failed),
                        Some(format!("step '{}' failed with exit {}", s.name, code)),
                        Some(code),
                    )?;
                    anyhow::bail!("Run {} failed: step '{}' exited {}", run.id, s.name, code);
                }
            }

            // Verification: every check must pass, else roll back and fail.
            for v in &pb.frontmatter.verification {
                println!("  {} $ {}", "verify".green(), v);
                let (code, out) = run_shell(v);
                project.update_run(
                    &run.id,
                    None,
                    Some(format!("[verify] $ {}\n{}", v, out.trim())),
                    None,
                )?;
                if code != 0 {
                    run_rollback(&project, &run.id, &pb.frontmatter.rollback);
                    project.update_run(
                        &run.id,
                        Some(RunStatus::Failed),
                        Some(format!("verification failed: {} (exit {})", v, code)),
                        Some(code),
                    )?;
                    anyhow::bail!("Run {} failed verification: {}", run.id, v);
                }
            }

            project.update_run(
                &run.id,
                Some(RunStatus::Success),
                Some("All steps and verification passed".into()),
                Some(0),
            )?;
            println!("{} {} succeeded", "✓".green().bold(), run.id);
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
            anyhow::bail!(
                "Unknown subcommand: {}. Use: start, execute, log, complete, list, show",
                subcommand
            );
        }
    }

    Ok(())
}

/// Run a shell command, returning its exit code and combined stdout+stderr.
fn run_shell(command: &str) -> (i32, String) {
    match std::process::Command::new("sh")
        .arg("-c")
        .arg(command)
        .output()
    {
        Ok(o) => {
            let mut log = String::from_utf8_lossy(&o.stdout).into_owned();
            log.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.status.code().unwrap_or(-1), log)
        }
        Err(e) => (-1, format!("failed to spawn command: {e}")),
    }
}

/// Best-effort rollback: run each rollback command, appending output to the run
/// log. Rollback failures are recorded but do not mask the original failure.
fn run_rollback(project: &Project, run_id: &str, rollback: &[String]) {
    if rollback.is_empty() {
        return;
    }
    let _ = project.update_run(run_id, None, Some("--- rollback ---".into()), None);
    for cmd in rollback {
        println!("  {} $ {}", "rollback".red(), cmd);
        let (code, out) = run_shell(cmd);
        let _ = project.update_run(
            run_id,
            None,
            Some(format!("[rollback] $ {}\n{}\n(exit {})", cmd, out.trim(), code)),
            None,
        );
    }
}
