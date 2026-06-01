# 个人工作 OS — 开发进度

> 配套文档：[产品方案](./personal-work-os-solution.md) · [方案讨论](./personal-work-os-discussion.md)
> 更新时间：2026-05-31 · 分支：`feat/ai-autonomy-gate`

把"让 AI 自动跑起来"拆成 6 条机器可判定的边界，逐条把"字段"升级为"被强制执行的闸门"。本文跟踪各边界的实现状态。

## 边界实现总览

| 边界 | 判定问题 | 状态 | 落点 |
|------|---------|------|------|
| **就绪** | 哪些 Task 此刻 AI 可领取 | ✅ 已实现 | `find_ai_ready_tasks` · `next --for ai` · MCP `markplane_next` |
| **权限/审批** | 能否无人值守执行 | ✅ 已实现 | `authorize_run`（`WorkMode × AutomationLevel` 矩阵）· `run start` 闸门 · `--approve` |
| **能力** | 这台机器能否跑该 playbook | ⬜ 推迟 | 需节点能力声明 + 匹配 `Playbook.capabilities` |
| **验收** | 怎么算成功 | ⬜ 推迟 | 需 Playbook 执行器跑 `verification` |
| **失败** | 失败炸到哪、怎么收 | ⬜ 推迟 | 需 Playbook 执行器跑 `rollback` + fail-fast |
| **交接** | 跑完留下什么 | 🟡 部分 | Run 记录 + `latest_run_id` 已有；执行产物/日志自动汇聚待执行器 |

## 已交付（本阶段）

### 1. 权限闸门 `authorize_run`
`markplane-core` 纯函数，按下表判定（仅对 `executor ∈ {ai, cron}` 生效；`human`/`script` 恒放行；无 playbook 按 L0）：

| mode \ level | 无 playbook / L0 | L1 | L2 | L3 |
|---|---|---|---|---|
| `human-only` | 拒绝 | 拒绝 | 拒绝 | 拒绝 |
| `ai-assisted` | 需审批 | 需审批 | 需审批 | 需审批 |
| `ai-runnable` | 放行 | 放行 | 需审批(dry-run) | 放行 |
| `automated` | 拒绝(无 SOP) | 拒绝 | 拒绝 | **放行(无人值守)** |

- 三态结果 `RunAuthorization::{Allowed, RequiresApproval, Denied}`。
- 关键约束：`mode` 是**人写**的边界，闸门只读不改——已移除"AI 运行时自动改 mode" 的副作用。
- `run start` 接入：`Denied` → fail-fast；`RequiresApproval` 且无 `--approve` → 报错提示先 dry-run。

### 2. 就绪查询 `find_ai_ready_tasks`
谓词：状态开放且非草稿（backlog/planned/active）∧ 依赖全部 done ∧ `next_action` 非空 ∧ `mode` 允许 AI 领取。排序：到期日升序（无期置后）→ horizon → 优先级。
出口：CLI `markplane next --for ai`、MCP `markplane_next`（结构化 JSON）。

### 提交记录（`feat/ai-autonomy-gate`）
| Commit | 内容 |
|---|---|
| `558766f` | Run/Playbook 实体与 run/playbook CLI 命令（基线） |
| `6f48fee` | PLAN-1 权限闸门矩阵 + 全 16 格测试 |
| `8cb165d` | PLAN-2 就绪查询 |
| `6b2fe51` | PLAN-3 `run start` 接入闸门 + `--approve` |
| `77036e7` | PLAN-4 `next --for ai` 命令 |
| `db527ee` | PLAN-5 `markplane_next` MCP 工具 |
| `5619012` | 测试断言修正 + clippy 清零 |

验证：`cargo build`/`test`(301+ 全绿)/`clippy`(零警告) 全过；闸门四态与两个查询出口经真实二进制端到端冒烟。

## 下一阶段（推迟项，按优先级）

1. **Playbook 执行器**（验收 + 失败边界）：真正跑 `steps` → 判 `verification` → 失败走 `rollback` + fail-fast。把 Run 从"台账"升级为"执行"。这是单机 L3 任务被 cron 端到端无人跑通的关键缺口。
2. **节点能力**（能力边界）：节点声明能力，领取前匹配 `Playbook.capabilities`，多机时启用。
3. **cron 调度** 与 MCP 对 run/playbook 的写操作暴露。
