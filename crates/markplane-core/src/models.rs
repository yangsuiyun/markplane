use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use rand::RngExt;

use crate::error::{MarkplaneError, Result};

// ── ID System ──────────────────────────────────────────────────────────────

/// Alphabet for random ID suffixes: a-z minus o,l + 2-9 (32 chars, no ambiguous chars).
pub const RANDOM_ID_ALPHABET: &[u8] = b"abcdefghijkmnpqrstuvwxyz23456789";

/// Length of the random suffix in generated IDs.
pub const RANDOM_ID_LENGTH: usize = 5;

/// Prefix for Markplane item IDs.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum IdPrefix {
    Epic,
    Task,
    Plan,
    Note,
    Run,
    Playbook,
}

impl IdPrefix {
    /// The uppercase prefix string used in IDs (e.g. "EPIC").
    pub fn as_str(&self) -> &'static str {
        match self {
            IdPrefix::Epic => "EPIC",
            IdPrefix::Task => "TASK",
            IdPrefix::Plan => "PLAN",
            IdPrefix::Note => "NOTE",
            IdPrefix::Run => "RUN",
            IdPrefix::Playbook => "PLAYBOOK",
        }
    }

    /// The directory name where items of this type live.
    pub fn directory(&self) -> &'static str {
        match self {
            IdPrefix::Epic => "roadmap",
            IdPrefix::Task => "backlog",
            IdPrefix::Plan => "plans",
            IdPrefix::Note => "notes",
            IdPrefix::Run => "runs",
            IdPrefix::Playbook => "playbooks",
        }
    }

    /// Parse a prefix from a string like "EPIC", "TASK", etc.
    pub fn parse(s: &str) -> Result<Self> {
        match s.to_uppercase().as_str() {
            "EPIC" => Ok(IdPrefix::Epic),
            "TASK" => Ok(IdPrefix::Task),
            "PLAN" => Ok(IdPrefix::Plan),
            "NOTE" => Ok(IdPrefix::Note),
            "RUN" => Ok(IdPrefix::Run),
            "PLAYBOOK" => Ok(IdPrefix::Playbook),
            _ => Err(MarkplaneError::InvalidId(format!("Unknown prefix: {}", s))),
        }
    }
}

impl fmt::Display for IdPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Parse an item ID string like "TASK-k7x9m" into its prefix and suffix.
pub fn parse_id(id: &str) -> Result<(IdPrefix, &str)> {
    let parts: Vec<&str> = id.splitn(2, '-').collect();
    if parts.len() != 2 {
        return Err(MarkplaneError::InvalidId(format!(
            "Expected format PREFIX-SUFFIX, got: {}",
            id
        )));
    }
    let prefix = IdPrefix::parse(parts[0])?;
    let suffix = parts[1];
    if suffix.is_empty() {
        return Err(MarkplaneError::InvalidId(format!(
            "Empty suffix in ID: {}",
            id
        )));
    }
    // Validate suffix: all chars must be alphanumeric
    if !suffix.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(MarkplaneError::InvalidId(format!(
            "Invalid suffix in ID: {}",
            id
        )));
    }
    Ok((prefix, suffix))
}

/// Generate a random ID like "TASK-k7x9m" using the random alphabet.
pub fn generate_random_id(prefix: &IdPrefix) -> String {
    let mut rng = rand::rng();
    let suffix: String = (0..RANDOM_ID_LENGTH)
        .map(|_| {
            let idx = rng.random_range(0..RANDOM_ID_ALPHABET.len());
            RANDOM_ID_ALPHABET[idx] as char
        })
        .collect();
    format!("{}-{}", prefix.as_str(), suffix)
}

// ── Status Enums ───────────────────────────────────────────────────────────

/// Fixed status categories that system logic operates on.
/// User-configurable status strings map to these categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StatusCategory {
    Draft,
    Backlog,
    Planned,
    Active,
    Completed,
    Cancelled,
}

impl StatusCategory {
    /// All categories in display order.
    pub const ALL: &[StatusCategory] = &[
        StatusCategory::Draft,
        StatusCategory::Backlog,
        StatusCategory::Planned,
        StatusCategory::Active,
        StatusCategory::Completed,
        StatusCategory::Cancelled,
    ];

    /// Whether this category represents a closed/terminal state.
    pub fn is_closed(self) -> bool {
        matches!(self, StatusCategory::Completed | StatusCategory::Cancelled)
    }

    /// Whether this category represents an open/active state.
    pub fn is_open(self) -> bool {
        !self.is_closed()
    }
}

impl fmt::Display for StatusCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StatusCategory::Draft => write!(f, "draft"),
            StatusCategory::Backlog => write!(f, "backlog"),
            StatusCategory::Planned => write!(f, "planned"),
            StatusCategory::Active => write!(f, "active"),
            StatusCategory::Completed => write!(f, "completed"),
            StatusCategory::Cancelled => write!(f, "cancelled"),
        }
    }
}

impl FromStr for StatusCategory {
    type Err = MarkplaneError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "draft" => Ok(StatusCategory::Draft),
            "backlog" => Ok(StatusCategory::Backlog),
            "planned" => Ok(StatusCategory::Planned),
            "active" => Ok(StatusCategory::Active),
            "completed" => Ok(StatusCategory::Completed),
            "cancelled" => Ok(StatusCategory::Cancelled),
            _ => Err(MarkplaneError::InvalidStatus(s.into())),
        }
    }
}

/// Mapping from status categories to user-facing status strings.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TaskWorkflow(pub BTreeMap<StatusCategory, Vec<String>>);

impl TaskWorkflow {
    /// Look up which category a status string belongs to.
    pub fn category_of(&self, status: &str) -> Option<StatusCategory> {
        for (cat, statuses) in &self.0 {
            if statuses.iter().any(|s| s == status) {
                return Some(*cat);
            }
        }
        None
    }

    /// All status strings in category order.
    pub fn all_statuses(&self) -> Vec<&str> {
        let mut result = Vec::new();
        for cat in StatusCategory::ALL {
            if let Some(statuses) = self.0.get(cat) {
                for s in statuses {
                    result.push(s.as_str());
                }
            }
        }
        result
    }

    /// The default status (first status in the earliest category).
    pub fn default_status(&self) -> &str {
        for cat in StatusCategory::ALL {
            if let Some(first) = self.0.get(cat).and_then(|s| s.first()) {
                return first.as_str();
            }
        }
        "draft"
    }

    /// Get the statuses for a given category.
    pub fn statuses_in(&self, cat: StatusCategory) -> &[String] {
        self.0.get(&cat).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// Check whether a status string is valid in this workflow.
    pub fn contains(&self, status: &str) -> bool {
        self.category_of(status).is_some()
    }
}

impl Default for TaskWorkflow {
    fn default() -> Self {
        default_task_workflow()
    }
}

/// The default task workflow matching the original 6 hardcoded statuses.
pub fn default_task_workflow() -> TaskWorkflow {
    let mut map = BTreeMap::new();
    map.insert(StatusCategory::Draft, vec!["draft".into()]);
    map.insert(StatusCategory::Backlog, vec!["backlog".into()]);
    map.insert(StatusCategory::Planned, vec!["planned".into()]);
    map.insert(StatusCategory::Active, vec!["in-progress".into()]);
    map.insert(StatusCategory::Completed, vec!["done".into()]);
    map.insert(StatusCategory::Cancelled, vec!["cancelled".into()]);
    TaskWorkflow(map)
}

/// Workflow configuration section in config.yaml.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WorkflowConfig {
    #[serde(default = "default_task_workflow")]
    pub task: TaskWorkflow,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EpicStatus {
    Now,
    Next,
    Later,
    Done,
}

impl fmt::Display for EpicStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EpicStatus::Now => write!(f, "now"),
            EpicStatus::Next => write!(f, "next"),
            EpicStatus::Later => write!(f, "later"),
            EpicStatus::Done => write!(f, "done"),
        }
    }
}

impl FromStr for EpicStatus {
    type Err = MarkplaneError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "now" => Ok(EpicStatus::Now),
            "next" => Ok(EpicStatus::Next),
            "later" => Ok(EpicStatus::Later),
            "done" => Ok(EpicStatus::Done),
            _ => Err(MarkplaneError::InvalidStatus(s.into())),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlanStatus {
    Draft,
    Approved,
    InProgress,
    Done,
}

impl fmt::Display for PlanStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlanStatus::Draft => write!(f, "draft"),
            PlanStatus::Approved => write!(f, "approved"),
            PlanStatus::InProgress => write!(f, "in-progress"),
            PlanStatus::Done => write!(f, "done"),
        }
    }
}

impl FromStr for PlanStatus {
    type Err = MarkplaneError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "draft" => Ok(PlanStatus::Draft),
            "approved" => Ok(PlanStatus::Approved),
            "in-progress" => Ok(PlanStatus::InProgress),
            "done" => Ok(PlanStatus::Done),
            _ => Err(MarkplaneError::InvalidStatus(s.into())),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoteStatus {
    Draft,
    Active,
    Archived,
}

impl fmt::Display for NoteStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoteStatus::Draft => write!(f, "draft"),
            NoteStatus::Active => write!(f, "active"),
            NoteStatus::Archived => write!(f, "archived"),
        }
    }
}

impl FromStr for NoteStatus {
    type Err = MarkplaneError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "draft" => Ok(NoteStatus::Draft),
            "active" => Ok(NoteStatus::Active),
            "archived" => Ok(NoteStatus::Archived),
            _ => Err(MarkplaneError::InvalidStatus(s.into())),
        }
    }
}

// ── Classification Types ──────────────────────────────────────────────────

/// Default task types when not configured.
pub fn default_task_types() -> Vec<String> {
    vec![
        "feature".into(),
        "bug".into(),
        "enhancement".into(),
        "chore".into(),
        "research".into(),
        "spike".into(),
    ]
}

/// Default note types when not configured.
pub fn default_note_types() -> Vec<String> {
    vec![
        "research".into(),
        "analysis".into(),
        "idea".into(),
        "decision".into(),
        "meeting".into(),
    ]
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Priority {
    Critical,
    High,
    Medium,
    Low,
    Someday,
}

impl fmt::Display for Priority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Priority::Critical => write!(f, "critical"),
            Priority::High => write!(f, "high"),
            Priority::Medium => write!(f, "medium"),
            Priority::Low => write!(f, "low"),
            Priority::Someday => write!(f, "someday"),
        }
    }
}

impl FromStr for Priority {
    type Err = MarkplaneError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "critical" => Ok(Priority::Critical),
            "high" => Ok(Priority::High),
            "medium" => Ok(Priority::Medium),
            "low" => Ok(Priority::Low),
            "someday" => Ok(Priority::Someday),
            _ => Err(MarkplaneError::Config(format!("Unknown priority: {}", s))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Effort {
    Xs,
    Small,
    Medium,
    Large,
    Xl,
}

impl fmt::Display for Effort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Effort::Xs => write!(f, "xs"),
            Effort::Small => write!(f, "small"),
            Effort::Medium => write!(f, "medium"),
            Effort::Large => write!(f, "large"),
            Effort::Xl => write!(f, "xl"),
        }
    }
}

impl FromStr for Effort {
    type Err = MarkplaneError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "xs" => Ok(Effort::Xs),
            "small" => Ok(Effort::Small),
            "medium" => Ok(Effort::Medium),
            "large" => Ok(Effort::Large),
            "xl" => Ok(Effort::Xl),
            _ => Err(MarkplaneError::Config(format!(
                "Unknown effort size: {}",
                s
            ))),
        }
    }
}

/// Task horizon: time scale for completion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Horizon {
    Minutes,
    Hours,
    Days,
    Weeks,
}

impl fmt::Display for Horizon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Horizon::Minutes => write!(f, "minutes"),
            Horizon::Hours => write!(f, "hours"),
            Horizon::Days => write!(f, "days"),
            Horizon::Weeks => write!(f, "weeks"),
        }
    }
}

impl FromStr for Horizon {
    type Err = MarkplaneError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "minutes" | "minute" | "min" => Ok(Horizon::Minutes),
            "hours" | "hour" | "h" => Ok(Horizon::Hours),
            "days" | "day" | "d" => Ok(Horizon::Days),
            "weeks" | "week" | "w" => Ok(Horizon::Weeks),
            _ => Err(MarkplaneError::Config(format!("Unknown horizon: {}", s))),
        }
    }
}

/// Work mode: human/AI collaboration style
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkMode {
    HumanOnly,
    AiAssisted,
    AiRunnable,
    Automated,
}

impl fmt::Display for WorkMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WorkMode::HumanOnly => write!(f, "human-only"),
            WorkMode::AiAssisted => write!(f, "ai-assisted"),
            WorkMode::AiRunnable => write!(f, "ai-runnable"),
            WorkMode::Automated => write!(f, "automated"),
        }
    }
}

impl FromStr for WorkMode {
    type Err = MarkplaneError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "human-only" | "human" | "h" => Ok(WorkMode::HumanOnly),
            "ai-assisted" | "ai-assist" => Ok(WorkMode::AiAssisted),
            "ai-runnable" | "ai" => Ok(WorkMode::AiRunnable),
            "automated" | "auto" | "a" => Ok(WorkMode::Automated),
            _ => Err(MarkplaneError::Config(format!("Unknown work mode: {}", s))),
        }
    }
}

impl WorkMode {
    /// Whether an AI executor may autonomously pick up a task in this mode.
    ///
    /// Only `ai-runnable` and `automated` tasks are eligible; `human-only` and
    /// `ai-assisted` always require a human in the loop.
    pub fn allows_ai_pickup(&self) -> bool {
        matches!(self, WorkMode::AiRunnable | WorkMode::Automated)
    }
}

/// Run status: execution state
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunStatus {
    Pending,
    Running,
    Success,
    Failed,
    Cancelled,
}

impl fmt::Display for RunStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunStatus::Pending => write!(f, "pending"),
            RunStatus::Running => write!(f, "running"),
            RunStatus::Success => write!(f, "success"),
            RunStatus::Failed => write!(f, "failed"),
            RunStatus::Cancelled => write!(f, "cancelled"),
        }
    }
}

impl FromStr for RunStatus {
    type Err = MarkplaneError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "pending" => Ok(RunStatus::Pending),
            "running" => Ok(RunStatus::Running),
            "success" => Ok(RunStatus::Success),
            "failed" => Ok(RunStatus::Failed),
            "cancelled" => Ok(RunStatus::Cancelled),
            _ => Err(MarkplaneError::Config(format!("Unknown run status: {}", s))),
        }
    }
}

/// Run executor type
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunExecutor {
    Human,
    Ai,
    Script,
    Cron,
}

impl fmt::Display for RunExecutor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunExecutor::Human => write!(f, "human"),
            RunExecutor::Ai => write!(f, "ai"),
            RunExecutor::Script => write!(f, "script"),
            RunExecutor::Cron => write!(f, "cron"),
        }
    }
}

impl FromStr for RunExecutor {
    type Err = MarkplaneError;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "human" => Ok(RunExecutor::Human),
            "ai" => Ok(RunExecutor::Ai),
            "script" => Ok(RunExecutor::Script),
            "cron" => Ok(RunExecutor::Cron),
            _ => Err(MarkplaneError::Config(format!("Unknown executor: {}", s))),
        }
    }
}

/// Automation level for playbooks
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AutomationLevel {
    L0,  // Manual, no documentation
    L1,  // Documented, AI can read
    L2,  // AI semi-auto, dry-run support
    L3,  // Fully automated, cron/event trigger
}

impl fmt::Display for AutomationLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AutomationLevel::L0 => write!(f, "l0"),
            AutomationLevel::L1 => write!(f, "l1"),
            AutomationLevel::L2 => write!(f, "l2"),
            AutomationLevel::L3 => write!(f, "l3"),
        }
    }
}

impl FromStr for AutomationLevel {
    type Err = MarkplaneError;

    fn from_str(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "l0" | "l0-manual" | "manual" => Ok(AutomationLevel::L0),
            "l1" | "l1-documented" | "documented" => Ok(AutomationLevel::L1),
            "l2" | "l2-semiauto" | "semiauto" => Ok(AutomationLevel::L2),
            "l3" | "l3-auto" | "auto" | "automated" => Ok(AutomationLevel::L3),
            _ => Err(MarkplaneError::Config(format!("Unknown automation level: {}", s))),
        }
    }
}

// ── Run Authorization Gate ──────────────────────────────────────────────────

/// Decision returned by the run authorization gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunAuthorization {
    /// Execution is permitted without human intervention.
    Allowed,
    /// Execution requires explicit human approval (e.g. dry-run review).
    RequiresApproval(String),
    /// Execution is forbidden for this work mode / automation level.
    Denied(String),
}

/// Authorize a run given the task's work mode, the automation level of its
/// playbook (`None` when no playbook is attached — treated as L0), and the
/// executor requesting the run.
///
/// The gate only constrains autonomous executors (`Ai`, `Cron`). Operator-driven
/// executors (`Human`, `Script`) are always allowed — a human is already in the
/// loop. The matrix encodes the automation boundary: `human-only` is never
/// AI-runnable, `ai-assisted` always needs approval, `ai-runnable` runs freely
/// except L2 (dry-run review first), and `automated` only runs unattended with
/// an L3 playbook.
pub fn authorize_run(
    mode: Option<WorkMode>,
    level: Option<AutomationLevel>,
    executor: &RunExecutor,
) -> RunAuthorization {
    // Operator-driven executors bypass the gate — a human is acting directly.
    if matches!(executor, RunExecutor::Human | RunExecutor::Script) {
        return RunAuthorization::Allowed;
    }

    let level = level.unwrap_or(AutomationLevel::L0);

    match mode {
        None => RunAuthorization::Denied(
            "task has no work mode set; AI may not pick up untriaged tasks".into(),
        ),
        Some(WorkMode::HumanOnly) => RunAuthorization::Denied("task is human-only".into()),
        Some(WorkMode::AiAssisted) => {
            RunAuthorization::RequiresApproval("ai-assisted tasks require human approval".into())
        }
        Some(WorkMode::AiRunnable) => match level {
            AutomationLevel::L2 => RunAuthorization::RequiresApproval(
                "L2 playbook requires dry-run review before execution".into(),
            ),
            _ => RunAuthorization::Allowed,
        },
        Some(WorkMode::Automated) => match level {
            AutomationLevel::L3 => RunAuthorization::Allowed,
            _ => RunAuthorization::Denied(
                "automated mode requires an L3 playbook for unattended execution".into(),
            ),
        },
    }
}

// ── Entity Structs ─────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub status: String,
    pub priority: Priority,
    #[serde(rename = "type")]
    pub item_type: String,
    pub effort: Effort,
    #[serde(default)]
    pub epic: Option<String>,
    #[serde(default)]
    pub plan: Option<String>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub blocks: Vec<String>,
    #[serde(default)]
    pub related: Vec<String>,
    #[serde(default)]
    pub assignee: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
    /// Time horizon for completion (minutes/hours/days/weeks)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horizon: Option<Horizon>,
    /// Human/AI collaboration mode
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<WorkMode>,
    /// Deadline for the task
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_at: Option<NaiveDate>,
    /// Single-line next action description
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_action: Option<String>,
    /// Associated playbook ID for repeatable tasks
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playbook_id: Option<String>,
    /// Latest run ID for tracking execution history
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_run_id: Option<String>,
    pub created: NaiveDate,
    pub updated: NaiveDate,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Epic {
    pub id: String,
    pub title: String,
    pub status: EpicStatus,
    pub priority: Priority,
    #[serde(default)]
    pub started: Option<NaiveDate>,
    #[serde(default)]
    pub target: Option<NaiveDate>,
    #[serde(default)]
    pub related: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub created: NaiveDate,
    pub updated: NaiveDate,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plan {
    pub id: String,
    pub title: String,
    pub status: PlanStatus,
    #[serde(default)]
    pub implements: Vec<String>,
    #[serde(default)]
    pub related: Vec<String>,
    pub created: NaiveDate,
    pub updated: NaiveDate,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub status: NoteStatus,
    #[serde(rename = "type")]
    pub note_type: String,
    #[serde(default)]
    pub related: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub created: NaiveDate,
    pub updated: NaiveDate,
}

/// Run: execution record for a task
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    /// Associated task ID
    pub task_id: String,
    /// Execution status
    pub status: RunStatus,
    /// Who/what executed
    pub executor: RunExecutor,
    /// Node/machine name (optional)
    #[serde(default)]
    pub node: Option<String>,
    /// When the run started
    pub started_at: chrono::DateTime<chrono::Local>,
    /// When the run finished (null if still running)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<chrono::DateTime<chrono::Local>>,
    /// Execution logs
    #[serde(default)]
    pub logs: String,
    /// List of artifact paths/URLs
    #[serde(default)]
    pub artifacts: Vec<String>,
    /// Exit code (null if still running or not applicable)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Associated playbook ID (if executed from a playbook)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playbook_id: Option<String>,
    pub created: NaiveDate,
}

/// Playbook: reusable SOP for automating tasks
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Playbook {
    pub id: String,
    pub title: String,
    /// Automation level: L0-L3
    pub automation_level: AutomationLevel,
    /// Version number
    pub version: u32,
    /// Previous version ID
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev_version: Option<String>,
    /// What changed in this version
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog: Option<String>,
    /// Required capabilities (e.g., docker, kubectl)
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// Execution steps
    #[serde(default)]
    pub steps: Vec<PlaybookStep>,
    /// Verification commands
    #[serde(default)]
    pub verification: Vec<String>,
    /// Rollback commands
    #[serde(default)]
    pub rollback: Vec<String>,
    pub created: NaiveDate,
    pub updated: NaiveDate,
}

/// A single step in a playbook
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlaybookStep {
    pub name: String,
    /// Command to execute
    pub command: String,
    /// Dry-run command (for L2 confirmation)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dry_run: Option<String>,
    /// Step dependencies (other step names that must complete first)
    #[serde(default)]
    pub requires: Vec<String>,
}

impl Playbook {
    /// Capabilities this playbook requires that are not in `available`.
    pub fn missing_capabilities(&self, available: &[String]) -> Vec<String> {
        self.capabilities
            .iter()
            .filter(|c| !available.iter().any(|a| a == *c))
            .cloned()
            .collect()
    }

    /// Return steps in dependency order — every step appears after the steps it
    /// `requires`. Uses Kahn's algorithm; returns an error on an unknown
    /// requirement or a dependency cycle.
    pub fn ordered_steps(&self) -> Result<Vec<&PlaybookStep>> {
        use std::collections::{HashMap, VecDeque};

        let name_to_idx: HashMap<&str, usize> = self
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name.as_str(), i))
            .collect();

        let n = self.steps.len();
        let mut indegree = vec![0usize; n];
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];

        for (i, step) in self.steps.iter().enumerate() {
            for req in &step.requires {
                let j = *name_to_idx.get(req.as_str()).ok_or_else(|| {
                    MarkplaneError::Config(format!(
                        "step '{}' requires unknown step '{}'",
                        step.name, req
                    ))
                })?;
                // `j` must run before `i`: edge j -> i.
                adj[j].push(i);
                indegree[i] += 1;
            }
        }

        // Seed with indegree-0 steps in declaration order for stable output.
        let mut queue: VecDeque<usize> = (0..n).filter(|&i| indegree[i] == 0).collect();
        let mut order: Vec<&PlaybookStep> = Vec::with_capacity(n);
        while let Some(i) = queue.pop_front() {
            order.push(&self.steps[i]);
            for &k in &adj[i] {
                indegree[k] -= 1;
                if indegree[k] == 0 {
                    queue.push_back(k);
                }
            }
        }

        if order.len() != n {
            return Err(MarkplaneError::Config(
                "playbook steps contain a dependency cycle".into(),
            ));
        }
        Ok(order)
    }
}

// ── Config ─────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    pub version: u32,
    pub project: ProjectInfo,
    pub context: ContextConfig,
    #[serde(default)]
    pub documentation_paths: Vec<String>,
    #[serde(default = "default_task_types")]
    pub task_types: Vec<String>,
    #[serde(default = "default_note_types")]
    pub note_types: Vec<String>,
    #[serde(default)]
    pub workflows: WorkflowConfig,
}

impl Config {
    /// Return the default task type (first in the configured list).
    pub fn default_task_type(&self) -> &str {
        self.task_types
            .first()
            .map(|s| s.as_str())
            .unwrap_or("feature")
    }

    /// Return the default note type (first in the configured list).
    pub fn default_note_type(&self) -> &str {
        self.note_types
            .first()
            .map(|s| s.as_str())
            .unwrap_or("research")
    }

    /// Look up the category of a task status string.
    pub fn task_category(&self, status: &str) -> Option<StatusCategory> {
        self.workflows.task.category_of(status)
    }

    /// Return the default task status string.
    pub fn default_task_status(&self) -> &str {
        self.workflows.task.default_status()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectInfo {
    pub name: String,
    pub description: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContextConfig {
    pub token_budget: u32,
    pub recent_days: u32,
    pub auto_generate: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version: 1,
            project: ProjectInfo {
                name: "My Project".to_string(),
                description: "Project description".to_string(),
            },
            context: ContextConfig {
                token_budget: 1000,
                recent_days: 7,
                auto_generate: true,
            },
            documentation_paths: Vec::new(),
            task_types: default_task_types(),
            note_types: default_note_types(),
            workflows: WorkflowConfig::default(),
        }
    }
}

// ── Document Wrapper ───────────────────────────────────────────────────────

/// Generic wrapper for any Markplane entity with its markdown body.
#[derive(Clone, Debug)]
pub struct MarkplaneDocument<T> {
    pub frontmatter: T,
    pub body: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_id_prefix_roundtrip() {
        assert_eq!(IdPrefix::parse("EPIC").unwrap(), IdPrefix::Epic);
        assert_eq!(IdPrefix::parse("task").unwrap(), IdPrefix::Task);
        assert_eq!(IdPrefix::Epic.as_str(), "EPIC");
        assert_eq!(IdPrefix::Task.as_str(), "TASK");
        assert_eq!(IdPrefix::Task.directory(), "backlog");
    }

    #[test]
    fn test_parse_id() {
        let (prefix, suffix) = parse_id("TASK-k7x9m").unwrap();
        assert_eq!(prefix, IdPrefix::Task);
        assert_eq!(suffix, "k7x9m");
    }

    #[test]
    fn test_generate_random_id() {
        let id = generate_random_id(&IdPrefix::Task);
        assert!(id.starts_with("TASK-"));
        let (prefix, suffix) = parse_id(&id).unwrap();
        assert_eq!(prefix, IdPrefix::Task);
        assert_eq!(suffix.len(), RANDOM_ID_LENGTH);
        // All chars should be from the alphabet
        for c in suffix.bytes() {
            assert!(
                RANDOM_ID_ALPHABET.contains(&c),
                "Invalid char: {}",
                c as char
            );
        }
    }

    #[test]
    fn test_generate_random_id_uniqueness() {
        use std::collections::HashSet;
        let mut ids = HashSet::new();
        // 100 iterations keeps collision probability negligible (~0.015%)
        // with a 32^5 (~33.5M) keyspace. 1000 had ~1.5% flake rate.
        for _ in 0..100 {
            let id = generate_random_id(&IdPrefix::Task);
            assert!(ids.insert(id), "Duplicate ID generated");
        }
    }

    #[test]
    fn test_status_category_display() {
        assert_eq!(StatusCategory::Active.to_string(), "active");
        assert_eq!(StatusCategory::Draft.to_string(), "draft");
        assert_eq!(StatusCategory::Completed.to_string(), "completed");
    }

    #[test]
    fn test_status_category_is_closed() {
        assert!(StatusCategory::Completed.is_closed());
        assert!(StatusCategory::Cancelled.is_closed());
        assert!(!StatusCategory::Active.is_closed());
        assert!(!StatusCategory::Draft.is_closed());
        assert!(StatusCategory::Active.is_open());
    }

    #[test]
    fn test_task_workflow_category_of() {
        let wf = default_task_workflow();
        assert_eq!(wf.category_of("draft"), Some(StatusCategory::Draft));
        assert_eq!(wf.category_of("in-progress"), Some(StatusCategory::Active));
        assert_eq!(wf.category_of("done"), Some(StatusCategory::Completed));
        assert_eq!(wf.category_of("cancelled"), Some(StatusCategory::Cancelled));
        assert_eq!(wf.category_of("unknown"), None);
    }

    #[test]
    fn test_task_workflow_all_statuses() {
        let wf = default_task_workflow();
        let all = wf.all_statuses();
        assert_eq!(
            all,
            vec![
                "draft",
                "backlog",
                "planned",
                "in-progress",
                "done",
                "cancelled"
            ]
        );
    }

    #[test]
    fn test_task_workflow_default_status() {
        let wf = default_task_workflow();
        assert_eq!(wf.default_status(), "draft");
    }

    #[test]
    fn test_task_workflow_statuses_in() {
        let wf = default_task_workflow();
        assert_eq!(wf.statuses_in(StatusCategory::Active), &["in-progress"]);
        assert_eq!(wf.statuses_in(StatusCategory::Completed), &["done"]);
    }

    #[test]
    fn test_task_serde() {
        let yaml = r#"
id: TASK-042
title: "Add dark mode"
status: in-progress
priority: high
type: feature
effort: medium
epic: EPIC-003
plan: null
depends_on: [TASK-038]
blocks: [TASK-045]
related: []
assignee: daniel
tags: [ui, theming]
position: Zzj
created: 2026-01-15
updated: 2026-02-09
"#;
        let item: Task = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(item.id, "TASK-042");
        assert_eq!(item.status, "in-progress");
        assert_eq!(item.item_type, "feature");
        assert_eq!(item.tags, vec!["ui", "theming"]);
        assert_eq!(item.epic, Some("EPIC-003".to_string()));
        assert!(item.plan.is_none());
        assert_eq!(item.depends_on, vec!["TASK-038"]);

        // Round-trip
        let serialized = serde_yaml::to_string(&item).unwrap();
        let reparsed: Task = serde_yaml::from_str(&serialized).unwrap();
        assert_eq!(reparsed.id, item.id);
        assert_eq!(reparsed.status, item.status);
    }

    #[test]
    fn test_epic_serde() {
        let yaml = r#"
id: EPIC-003
title: "User Dashboard & Theming"
status: now
priority: high
started: 2026-01-01
target: null
related: []
tags: [frontend]
created: 2026-01-01
updated: 2026-02-09
"#;
        let epic: Epic = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(epic.id, "EPIC-003");
        assert_eq!(epic.status, EpicStatus::Now);
        assert!(epic.started.is_some());
        assert!(epic.target.is_none());
        assert_eq!(epic.created, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        assert_eq!(epic.updated, NaiveDate::from_ymd_opt(2026, 2, 9).unwrap());
    }

    #[test]
    fn test_plan_serde() {
        let yaml = r#"
id: PLAN-012
title: "Dark mode implementation"
status: in-progress
implements: [TASK-042, TASK-043]
related: []
created: 2026-02-01
updated: 2026-02-09
"#;
        let plan: Plan = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(plan.id, "PLAN-012");
        assert_eq!(plan.status, PlanStatus::InProgress);
        assert_eq!(plan.implements, vec!["TASK-042", "TASK-043"]);
    }

    #[test]
    fn test_note_serde() {
        let yaml = r#"
id: NOTE-007
title: "Caching strategies research"
status: active
type: research
related: [TASK-042, PLAN-012]
tags: [cache, performance]
created: 2026-02-05
updated: 2026-02-09
"#;
        let note: Note = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(note.id, "NOTE-007");
        assert_eq!(note.note_type, "research");
        assert_eq!(note.status, NoteStatus::Active);
    }

    #[test]
    fn test_config_default() {
        let config = Config::default();
        assert_eq!(config.version, 1);
        assert_eq!(config.context.token_budget, 1000);
        assert_eq!(config.default_task_status(), "draft");
        assert_eq!(
            config.task_category("in-progress"),
            Some(StatusCategory::Active)
        );
    }

    #[test]
    fn test_config_serde() {
        let config = Config::default();
        let yaml = serde_yaml::to_string(&config).unwrap();
        let reparsed: Config = serde_yaml::from_str(&yaml).unwrap();
        assert_eq!(reparsed.version, config.version);
        assert_eq!(reparsed.project.name, config.project.name);
    }

    // ── parse_id edge cases ──────────────────────────────────────────────

    #[test]
    fn test_parse_id_empty_string() {
        assert!(parse_id("").is_err());
    }

    #[test]
    fn test_parse_id_no_number() {
        assert!(parse_id("TASK-").is_err());
    }

    #[test]
    fn test_parse_id_no_prefix() {
        assert!(parse_id("-042").is_err());
    }

    #[test]
    fn test_parse_id_lowercase() {
        // IdPrefix::parse does to_uppercase, so lowercase should work
        let (prefix, suffix) = parse_id("task-042").unwrap();
        assert_eq!(prefix, IdPrefix::Task);
        assert_eq!(suffix, "042");
    }

    #[test]
    fn test_parse_id_no_separator() {
        assert!(parse_id("TASK042").is_err());
    }

    #[test]
    fn test_parse_id_invalid_prefix() {
        assert!(parse_id("INVALID-042").is_err());
    }

    #[test]
    fn test_parse_id_all_prefixes() {
        let cases = [
            ("EPIC-001", IdPrefix::Epic, "001"),
            ("TASK-042", IdPrefix::Task, "042"),
            ("PLAN-003", IdPrefix::Plan, "003"),
            ("NOTE-007", IdPrefix::Note, "007"),
            ("TASK-k7x9m", IdPrefix::Task, "k7x9m"),
        ];
        for (input, expected_prefix, expected_suffix) in cases {
            let (prefix, suffix) = parse_id(input).unwrap();
            assert_eq!(prefix, expected_prefix);
            assert_eq!(suffix, expected_suffix);
        }
    }

    // ── Status updates for all types ─────────────────────────────────────

    #[test]
    fn test_epic_status_from_str() {
        assert_eq!("now".parse::<EpicStatus>().unwrap(), EpicStatus::Now);
        assert_eq!("next".parse::<EpicStatus>().unwrap(), EpicStatus::Next);
        assert_eq!("later".parse::<EpicStatus>().unwrap(), EpicStatus::Later);
        assert_eq!("done".parse::<EpicStatus>().unwrap(), EpicStatus::Done);
        assert!("planned".parse::<EpicStatus>().is_err());
        assert!("active".parse::<EpicStatus>().is_err());
        assert!("invalid".parse::<EpicStatus>().is_err());
    }

    #[test]
    fn test_plan_status_from_str() {
        assert_eq!("draft".parse::<PlanStatus>().unwrap(), PlanStatus::Draft);
        assert_eq!(
            "approved".parse::<PlanStatus>().unwrap(),
            PlanStatus::Approved
        );
        assert_eq!(
            "in-progress".parse::<PlanStatus>().unwrap(),
            PlanStatus::InProgress
        );
        assert_eq!("done".parse::<PlanStatus>().unwrap(), PlanStatus::Done);
        assert!("invalid".parse::<PlanStatus>().is_err());
    }

    #[test]
    fn test_note_status_from_str() {
        assert_eq!("draft".parse::<NoteStatus>().unwrap(), NoteStatus::Draft);
        assert_eq!("active".parse::<NoteStatus>().unwrap(), NoteStatus::Active);
        assert_eq!(
            "archived".parse::<NoteStatus>().unwrap(),
            NoteStatus::Archived
        );
        assert!("invalid".parse::<NoteStatus>().is_err());
    }

    #[test]
    fn test_epic_status_display_roundtrip() {
        for status in [
            EpicStatus::Now,
            EpicStatus::Next,
            EpicStatus::Later,
            EpicStatus::Done,
        ] {
            let s = status.to_string();
            let parsed: EpicStatus = s.parse().unwrap();
            assert_eq!(parsed, status);
        }
    }

    #[test]
    fn test_plan_status_display_roundtrip() {
        for status in [
            PlanStatus::Draft,
            PlanStatus::Approved,
            PlanStatus::InProgress,
            PlanStatus::Done,
        ] {
            let s = status.to_string();
            let parsed: PlanStatus = s.parse().unwrap();
            assert_eq!(parsed, status);
        }
    }

    #[test]
    fn test_note_status_display_roundtrip() {
        for status in [NoteStatus::Draft, NoteStatus::Active, NoteStatus::Archived] {
            let s = status.to_string();
            let parsed: NoteStatus = s.parse().unwrap();
            assert_eq!(parsed, status);
        }
    }

    // ── Run authorization gate ───────────────────────────────────────────

    #[test]
    fn test_work_mode_allows_ai_pickup() {
        assert!(!WorkMode::HumanOnly.allows_ai_pickup());
        assert!(!WorkMode::AiAssisted.allows_ai_pickup());
        assert!(WorkMode::AiRunnable.allows_ai_pickup());
        assert!(WorkMode::Automated.allows_ai_pickup());
    }

    #[test]
    fn test_authorize_run_operator_executors_always_allowed() {
        // Human/Script executors bypass the gate regardless of mode/level.
        for exec in [RunExecutor::Human, RunExecutor::Script] {
            assert_eq!(
                authorize_run(Some(WorkMode::HumanOnly), None, &exec),
                RunAuthorization::Allowed
            );
            assert_eq!(
                authorize_run(None, Some(AutomationLevel::L0), &exec),
                RunAuthorization::Allowed
            );
        }
    }

    #[test]
    fn test_authorize_run_full_matrix_for_ai() {
        use AutomationLevel::*;
        use RunAuthorization::*;
        let levels = [None, Some(L0), Some(L1), Some(L2), Some(L3)];

        // human-only: always denied.
        for lvl in levels.iter().cloned() {
            assert!(matches!(
                authorize_run(Some(WorkMode::HumanOnly), lvl, &RunExecutor::Ai),
                Denied(_)
            ));
        }

        // ai-assisted: always requires approval.
        for lvl in levels.iter().cloned() {
            assert!(matches!(
                authorize_run(Some(WorkMode::AiAssisted), lvl, &RunExecutor::Ai),
                RequiresApproval(_)
            ));
        }

        // ai-runnable: L2 requires approval, everything else (incl. no playbook) allowed.
        assert_eq!(
            authorize_run(Some(WorkMode::AiRunnable), None, &RunExecutor::Ai),
            Allowed
        );
        assert_eq!(
            authorize_run(Some(WorkMode::AiRunnable), Some(L0), &RunExecutor::Ai),
            Allowed
        );
        assert_eq!(
            authorize_run(Some(WorkMode::AiRunnable), Some(L1), &RunExecutor::Ai),
            Allowed
        );
        assert!(matches!(
            authorize_run(Some(WorkMode::AiRunnable), Some(L2), &RunExecutor::Ai),
            RequiresApproval(_)
        ));
        assert_eq!(
            authorize_run(Some(WorkMode::AiRunnable), Some(L3), &RunExecutor::Ai),
            Allowed
        );

        // automated: only L3 allowed (unattended), everything else denied.
        for lvl in [None, Some(L0), Some(L1), Some(L2)] {
            assert!(matches!(
                authorize_run(Some(WorkMode::Automated), lvl, &RunExecutor::Ai),
                Denied(_)
            ));
        }
        assert_eq!(
            authorize_run(Some(WorkMode::Automated), Some(L3), &RunExecutor::Ai),
            Allowed
        );

        // mode unset: denied (no untriaged auto-pickup).
        assert!(matches!(
            authorize_run(None, Some(L3), &RunExecutor::Ai),
            Denied(_)
        ));
    }

    #[test]
    fn test_authorize_run_cron_matches_ai() {
        // Cron is also an autonomous executor subject to the gate.
        assert_eq!(
            authorize_run(Some(WorkMode::Automated), Some(AutomationLevel::L3), &RunExecutor::Cron),
            RunAuthorization::Allowed
        );
        assert!(matches!(
            authorize_run(Some(WorkMode::AiRunnable), Some(AutomationLevel::L2), &RunExecutor::Cron),
            RunAuthorization::RequiresApproval(_)
        ));
    }

    // ── Playbook ordering / capabilities ─────────────────────────────────

    fn step(name: &str, requires: &[&str]) -> PlaybookStep {
        PlaybookStep {
            name: name.to_string(),
            command: format!("echo {}", name),
            dry_run: None,
            requires: requires.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn playbook_with(steps: Vec<PlaybookStep>, capabilities: Vec<String>) -> Playbook {
        Playbook {
            id: "PLAYBOOK-test".into(),
            title: "Test".into(),
            automation_level: AutomationLevel::L1,
            version: 1,
            prev_version: None,
            changelog: None,
            capabilities,
            steps,
            verification: vec![],
            rollback: vec![],
            created: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            updated: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
        }
    }

    #[test]
    fn test_ordered_steps_respects_requires() {
        // Declared out of order: c requires b, b requires a.
        let pb = playbook_with(
            vec![step("c", &["b"]), step("a", &[]), step("b", &["a"])],
            vec![],
        );
        let order: Vec<&str> = pb
            .ordered_steps()
            .unwrap()
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(order, vec!["a", "b", "c"]);
    }

    #[test]
    fn test_ordered_steps_unknown_requirement() {
        let pb = playbook_with(vec![step("a", &["missing"])], vec![]);
        assert!(pb.ordered_steps().is_err());
    }

    #[test]
    fn test_ordered_steps_cycle() {
        let pb = playbook_with(vec![step("a", &["b"]), step("b", &["a"])], vec![]);
        assert!(pb.ordered_steps().is_err());
    }

    #[test]
    fn test_missing_capabilities() {
        let pb = playbook_with(vec![], vec!["docker".into(), "kubectl".into()]);
        assert_eq!(pb.missing_capabilities(&["docker".into()]), vec!["kubectl"]);
        assert!(
            pb.missing_capabilities(&["docker".into(), "kubectl".into(), "extra".into()])
                .is_empty()
        );
        assert_eq!(
            pb.missing_capabilities(&[]),
            vec!["docker".to_string(), "kubectl".to_string()]
        );
    }
}
