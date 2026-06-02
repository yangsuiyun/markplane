# 个人工作 OS — 开发进度

> 配套文档：[产品方案](./personal-work-os-solution.md) · [方案讨论](./personal-work-os-discussion.md)
> 更新时间：2026-05-31 · 分支：`feat/ai-autonomy-gate`

把"让 AI 自动跑起来"拆成 6 条机器可判定的边界，逐条把"字段"升级为"被强制执行的闸门"。本文跟踪各边界的实现状态。

## 边界实现总览

| 边界 | 判定问题 | 状态 | 落点 |
|------|---------|------|------|
| **就绪** | 哪些 Task 此刻 AI 可领取 | ✅ 已实现 | `find_ai_ready_tasks` · `next --for ai` · MCP `markplane_next` |
| **权限/审批** | 能否无人值守执行 | ✅ 已实现 | `authorize_run`（`WorkMode × AutomationLevel` 矩阵）· `run start`/`run execute` 闸门 · `--approve` |
| **能力** | 这台机器能否跑该 playbook | ✅ 已实现 | `Playbook::missing_capabilities` · `run execute --capabilities` |
| **验收** | 怎么算成功 | ✅ 已实现 | `run execute` 跑 `verification`，任一非零即失败 |
| **失败** | 失败炸到哪、怎么收 | ✅ 已实现 | `run execute` 失败走 `rollback` + fail-fast，Run 记 exit code |
| **交接** | 跑完留下什么 | ✅ 已实现 | Run 全程记日志 + `latest_run_id` + exit code；产物字段预留 |

六条边界全部闭环。单机自治环已可端到端运行：

```
markplane next --for ai                              # 就绪：列出可领取任务
markplane run execute --task X --executor cron \     # 权限+能力闸门
  [--capabilities docker,kubectl] [--approve] [--dry-run]
  → 按 requires 拓扑序跑 steps → 跑 verification
  → 成功：Run=success；失败：rollback + Run=failed(exit≠0) + fail-fast
```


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

### 3. Playbook 执行器 `run execute`
`markplane run execute --task X` 端到端执行任务关联的 playbook：
1. **权限闸门**：`authorize_run`（dry-run 预览免审批）。
2. **能力闸门**：`Playbook::missing_capabilities`，缺能力即 fail-fast；`--capabilities` 提供本节点能力。
3. **步骤执行**：`Playbook::ordered_steps` 按 `requires` 拓扑序跑 `command`，逐条记日志。
4. **验收**：跑 `verification`，任一退出码非零即判失败。
5. **失败处理**：任一步骤/验收失败 → 跑 `rollback` → Run 标 failed + 记 exit code → fail-fast。
6. **辅助**：`--dry-run` 预览步骤；`update --playbook` 关联任务与 playbook；`init` 现建 runs/playbooks 目录。

### 提交记录（`feat/ai-autonomy-gate`）
| Commit | 内容 |
|---|---|
| `558766f` | Run/Playbook 实体与 run/playbook CLI 命令（基线） |
| `6f48fee` | 权限闸门矩阵 + 全 16 格测试 |
| `8cb165d` | 就绪查询 |
| `6b2fe51` | `run start` 接入闸门 + `--approve` |
| `77036e7` | `next --for ai` 命令 |
| `db527ee` | `markplane_next` MCP 工具 |
| `5619012` | 测试断言修正 + clippy 清零 |
| `bac4615` | Playbook 步骤拓扑排序 + 能力检查 |
| `2570a4e` | Playbook 执行器 `run execute` |

验证：`cargo build`/`test`（305 core + 72 CLI 集成，含执行器成功/拒绝/回滚三例）/`clippy`（零警告）全过；六条边界经真实二进制端到端冒烟。

## 剩余项（非阻塞，按需）

- **cron 调度**：无需额外代码——`run execute` 已非交互、可被 cron 直接调用且受闸门约束；用户在 crontab 配 `markplane run execute --task ... --executor cron` 即可。
- **MCP 暴露 `run execute` 写操作**：让 AI 会话内直接触发执行（当前 MCP 仅暴露只读 `markplane_next` 等）。涉及 LLM 触发 shell 执行的策略取舍，留作可选增强。
- **多机产物汇聚**：Run 的 `artifacts` 字段已预留，跨机自动上传/汇聚待接入。

