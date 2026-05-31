use colored::Colorize;
use markplane_core::{AutomationLevel, PlaybookStep, Project};

pub fn run(
    subcommand: String,
    title: Option<String>,
    playbook_id: Option<String>,
    level: Option<String>,
    step: Option<String>,
    command: Option<String>,
) -> anyhow::Result<()> {
    let project = Project::from_current_dir()?;

    match subcommand.as_str() {
        "create" | "new" => {
            let title = title.ok_or_else(|| anyhow::anyhow!("--title is required"))?;
            let lvl = level
                .as_deref()
                .unwrap_or("l1")
                .parse::<AutomationLevel>()?;

            let playbook = project.create_playbook(
                &title,
                lvl,
                Vec::new(), // capabilities
                Vec::new(), // steps
                Vec::new(), // verification
                Vec::new(), // rollback
            )?;

            println!(
                "{} {} — {} [{}]",
                "Created".green().bold(),
                playbook.id.bold(),
                playbook.title,
                playbook.automation_level
            );
        }
        "list" => {
            let playbooks = project.list_playbooks()?;
            if playbooks.is_empty() {
                println!("No playbooks found");
                return Ok(());
            }

            println!("{}", "Playbooks".bold());
            println!("{}", "─".repeat(60));
            for doc in &playbooks {
                let fm = &doc.frontmatter;
                let level_color = match fm.automation_level {
                    AutomationLevel::L0 => "L0".white(),
                    AutomationLevel::L1 => "L1".green(),
                    AutomationLevel::L2 => "L2".yellow(),
                    AutomationLevel::L3 => "L3".cyan(),
                };
                println!(
                    "  {} [{}] {} — {} steps",
                    fm.id,
                    level_color,
                    fm.title,
                    fm.steps.len()
                );
            }
        }
        "show" => {
            let playbook_id = playbook_id.ok_or_else(|| anyhow::anyhow!("--id is required"))?;
            let doc = project.get_playbook(&playbook_id)?;
            let fm = &doc.frontmatter;

            println!("{}", fm.id.bold());
            println!("{}", fm.title.bold().white());
            println!();
            println!("  Level:    {}", fm.automation_level);
            println!("  Version:  {}", fm.version);
            println!("  Steps:    {}", fm.steps.len());
            println!("  Verified: {}", fm.verification.len());
            println!("  Rollback: {}", fm.rollback.len());

            if !fm.capabilities.is_empty() {
                println!("  Caps:     {}", fm.capabilities.join(", "));
            }

            if !fm.steps.is_empty() {
                println!();
                println!("{}", "Steps".bold().cyan());
                for (i, step) in fm.steps.iter().enumerate() {
                    println!("  {}. {}: {}", i + 1, step.name.bold(), step.command);
                    if let Some(ref dry_run) = step.dry_run {
                        println!("     dry-run: {}", dry_run.yellow());
                    }
                    if !step.requires.is_empty() {
                        println!("     requires: {}", step.requires.join(", "));
                    }
                }
            }

            if !fm.verification.is_empty() {
                println!();
                println!("{}", "Verification".bold().green());
                for cmd in &fm.verification {
                    println!("  • {}", cmd);
                }
            }

            if !fm.rollback.is_empty() {
                println!();
                println!("{}", "Rollback".bold().red());
                for cmd in &fm.rollback {
                    println!("  • {}", cmd);
                }
            }

            if !doc.body.trim().is_empty() {
                println!();
                println!("{}", "─".repeat(50).dimmed());
                println!("{}", doc.body.trim());
            }
        }
        "add-step" => {
            let playbook_id = playbook_id.ok_or_else(|| anyhow::anyhow!("--id is required"))?;
            let step_name = step.unwrap_or_else(|| "Step".to_string());
            let cmd = command.ok_or_else(|| anyhow::anyhow!("--command is required"))?;

            // Read existing playbook
            let mut doc = project.get_playbook(&playbook_id)?;
            let steps_count_before = doc.frontmatter.steps.len();

            // Add new step
            let new_step = PlaybookStep {
                name: step_name,
                command: cmd,
                dry_run: None,
                requires: Vec::new(),
            };
            doc.frontmatter.steps.push(new_step);
            doc.frontmatter.updated = chrono::Local::now().date_naive();

            // Write back
            project.write_item(&playbook_id, &doc)?;

            println!(
                "{} Added step to {} (now {} steps)",
                "✓".green(),
                playbook_id,
                steps_count_before + 1
            );
        }
        "promote" => {
            let playbook_id = playbook_id.ok_or_else(|| anyhow::anyhow!("--id is required"))?;
            let playbook = project.promote_playbook(&playbook_id, None)?;

            println!(
                "{} {} → {} (version {})",
                "Promoted".green().bold(),
                playbook.id.bold(),
                playbook.automation_level,
                playbook.version
            );
            if let Some(ref log) = playbook.changelog {
                println!("  {}", log.dimmed());
            }
        }
        _ => {
            anyhow::bail!(
                "Unknown subcommand: {}. Use: create, list, show, add-step, promote",
                subcommand
            );
        }
    }

    Ok(())
}
