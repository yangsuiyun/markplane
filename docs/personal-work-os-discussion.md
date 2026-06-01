# 个人工作操作系统（Personal Work OS）产品方案讨论

> 讨论时间：2026年5月
> 背景：日常需求量大、周期差异大（分钟级～数周）、人机分工混杂；易遗忘任务状态、与 AI 协作断档、重复劳动；需要在多台机器执行但保持统一视图。

---

## 一、问题本质

这不是「缺一个待办 App」，而是缺少 **个人/小团队的「工作操作系统」**，需要同时管理：

| 维度 | 说明 |
|------|------|
| 需求流入 | 飞书、口头、邮件、自发想法等来源杂乱 |
| 任务生命周期 | 分钟级快办 vs 数周长期项目，SLA 不同 |
| 人机分工 | 纯人工 / AI 辅助 / AI 可独立 / 已自动化 |
| 跨机执行 | 本机、堡垒机、GPU 集群、Cursor 会话等 |
| 能力沉淀 | 从「做一次」到「教会 AI」再到「自动跑」 |

### 1.1 痛点对照

| 痛点 | 表面需求 | 深层需求 |
|------|----------|----------|
| 需求杂、时长差大 | 一张清单 | **分级队列**（秒级 / 天级 / 周级）+ 不同 SLA |
| 忘了状态 | 提醒到期 | **单一真相源**，与 AI 会话、飞书、机器执行状态 **自动同步** |
| 和 AI 协作一件事 | 聊天记录 | **任务级上下文**（目标、约束、已做步骤、产物），换会话不丢 |
| 重复劳动 | 模板 | **可教会的 Playbook**：人工 → AI 半自动 → 触发/定时全自动 |
| 多机器干活 | 远程操作 | **统一指挥台**：在哪台机跑、进度、日志、产物，一处可见 |

### 1.2 现有工具的缺口

| 工具/系统 | 擅长 | 不足 |
|-----------|------|------|
| 飞书多维表 / Cybertron 任务清单 | 记录、协作、字段规范（优先级、阶段、下一步、截止时间） | 不主动在机器上执行；与 Cursor/CLI 会话绑定弱 |
| Cursor / Agent | 单次协作、编码与推理 | 无全局优先级与到期视图；会话结束上下文易断 |
| Jira / Linear 等 | 团队工程流程 | 对个人「需求洪水 + AI 可自动化」过重 |
| 纯待办（Todoist 等） | 提醒与清单 | 无 Run 级可观测性、无 Playbook、无多节点执行 |

**结论**：适合的产品形态是 **Personal Work OS（个人工作操作系统）**，而非又一个 Todo 或纯项目管理工具。

---

## 二、产品定位

### 2.1 一句话定义

> **人机协作的任务中枢** —— 所有需求先进 Inbox，系统辅助分诊（人 / AI / 混合），在任意机器上执行，控制台始终呈现「我现在该干什么、什么快到期、什么可交给 AI」。

### 2.2 与传统 PM 工具的差异

| 能力 | Personal Work OS | 传统 PM |
|------|------------------|---------|
| 执行模式 | 任务自带 `execution_mode`（人 / AI 辅助 / AI 可跑 / 已自动化） | 通常只有负责人 |
| 知识沉淀 | 任务关联 `playbook_id`（可版本化 SOP） | 多为自由文本描述 |
| 执行记录 | **Run**（一次执行）与 **Task**（工作项）分离，可多轮追溯 | 多为状态字段变更 |
| 多机 | Worker 注册能力，统一视图看 Run | 一般不涉及 |

### 2.3 与现有信息面的分工

| 层级 | 角色 |
|------|------|
| 飞书 / 语雀 / 文档 | **人与组织的信息面**（协作、通知、知识库） |
| Personal Work OS | **你与 AI、多台机器的执行面**（分诊、执行、自动化成熟度） |

Cybertron 飞书 Base（`任务清单`、`需求收集`）可继续作为对外协作与轻量 intake；Personal Work OS 补足 **执行绑定** 与 **Run 级可观测性**。

---

## 三、核心对象模型

### 3.1 实体关系

```mermaid
erDiagram
    INBOX_ITEM ||--o| TASK : "晋升为"
    TASK ||--o{ RUN : "多次执行"
    TASK }o--o| PLAYBOOK : "可教会"
    PLAYBOOK ||--o{ STEP : "步骤"
    RUN }o--|| EXECUTOR : "人/Agent/脚本"
    EXECUTOR }o--|| NODE : "哪台机器"

    INBOX_ITEM {
        string source
        string raw_text
        datetime received_at
    }
    TASK {
        string title
        enum horizon
        enum mode
        date due_at
        enum status
    }
    RUN {
        enum state
        string logs_ref
        string artifact_ref
    }
    PLAYBOOK {
        int version
        float automation_level
    }
```

### 3.2 关键字段说明

| 概念 | 字段/枚举 | 作用 |
|------|-----------|------|
| **Horizon** | `minutes` / `hours` / `days` / `weeks` | 决定默认提醒、是否进入「今日焦点」 |
| **Mode** | `human_only` / `ai_assisted` / `ai_runnable` / `automated` | 人机分工与 UI 分栏（等待你 vs 等待 AI） |
| **Next action** | 单行可执行描述 | UI 第一屏；与 Cybertron「下一步」字段对齐 |
| **Automation maturity** | L0～L3 | 驱动「教会 AI」路线图（见 §5.2） |
| **Run** | 状态、日志、产物、执行器、节点 | 每次 Cursor 协作、远程脚本、k8s 操作均为一条 Run |
| **Playbook** | 版本、步骤、验收标准、所需能力 | 可复用 SOP，支持半自动与全自动 |

### 3.3 Task 与 Run 分离的价值

- **Task**：业务目标与优先级（「排查 model-next 慢节点」）
- **Run**：某次具体执行（「在 B300 集群跑 PyTorchJob 测试」）

解决「和 AI 干一件事但忘了进度」：查看 **Task + 最新 Run 时间线**，而非翻聊天记录。

---

## 四、架构：统一视图 + 多机执行

### 4.1 控制面 / 数据面分离

```
┌─────────────────────────────────────────────────────────┐
│  控制台（Web / 桌面 / 飞书机器人摘要）                      │
│  - Inbox / 今日 / 即将到期 / 等待人 / 等待AI / 阻塞        │
│  - 每个 Task 的 Runs 时间线 + 产物链接                    │
└───────────────────────────┬─────────────────────────────┘
                            │ API（任务、Playbook、派发 Run）
┌───────────────────────────┴─────────────────────────────┐
│  协调服务（轻量后端 + DB）                                  │
│  - 任务状态机、到期、权限、Playbook 版本                    │
└───────────┬───────────────────────────────┬───────────────┘
            │                               │
    ┌───────▼───────┐               ┌───────▼───────┐
    │ 本机 Worker   │               │ 远程 Node     │
    │ cursor-agent  │               │ SSH/k8s/CLI   │
    │ shell/playbook│               │ 同上          │
    └───────────────┘               └───────────────┘
```

### 4.2 Worker（节点 Agent）职责

每台机器安装轻量 Worker，仅负责：

1. **心跳 + 能力声明**：能否 `kubectl`、能否访问某集群、是否有 GPU 等
2. **拉取 Run**：执行分配给本节点的步骤（遵循 [Agent 友好 CLI 设计最佳实践](./Agent友好CLI设计最佳实践.md)）
3. **回写状态**：日志路径、产物 URL、成功/失败与 exit code

统一视图只读协调层，不依赖操作者记忆「这事是在 Mac 还是堡垒机上做的」。

### 4.3 与现有栈衔接

| 组件 | 衔接方式 |
|------|----------|
| Cybertron `任务清单` | SSOT 或双向同步（避免长期双写无规则） |
| Cybertron `需求收集` | 轻量 intake → 晋升为 Task |
| Cursor | 作为 Executor：Run 携带 `task_id` + playbook + 上下文包；会话结束 patch 任务 |
| Agent-friendly CLI | Worker 执行层统一契约（结构化输出、非交互、明确 exit code） |
| 远程集群（如东盟 B300） | 注册为 Node，Playbook 声明所需能力标签 |

---

## 五、产品能力分层

### 5.1 按优先级（P0 → P2）

#### P0 — 先解决「忘」和「乱」

1. **统一 Inbox**：各渠道需求先进 inbox，定时 **分诊**（时长、是否可 AI、截止日期）
2. **今日 / 本周视图**：按 `due_at` + `priority` + `blocked` 排序；区分 **等待你** vs **等待 AI/Run**
3. **到期与停滞告警**：快到期、超 N 天无更新、AI Run 失败 → 飞书/桌面推送

#### P1 — 解决「和 AI 协作断档」

4. **任务上下文包**：每 Task 一个目录或 JSON（`goal.md`、`constraints.md`、`links`、`last_run_summary`）；新 Cursor 会话一键加载
5. **Run 时间线**：每次协作/脚本一条记录，避免重复解释背景

#### P2 — 解决「重复劳动」与「教会 AI」

6. **Playbook 工作台**：任务完成后提示沉淀；Playbook = 步骤 + 工具/机器能力 + 验收标准 + 示例命令
7. **Automation level 升级路径**：L1 文档 → L2 AI 照着做 + dry-run → L3 一键/cron/事件触发

#### 可选增强

- **相似任务检测**：新需求匹配历史 Playbook，建议一键 rerun
- **Agent Swarm**：大任务拆子 Task，子 Run 在不同 Node 并行（参见 [Agent-Swarm 编排模式与落地实践](./Agent-Swarm编排模式与落地实践.md)）

### 5.2 Playbook 自动化成熟度（L0～L3）

| 级别 | 名称 | 特征 | 产品行为 |
|------|------|------|----------|
| L0 | 手工 | 无沉淀 | 仅 Task 记录 |
| L1 | 有文档 | 步骤写在 Playbook | AI 可读，人主导 |
| L2 | AI 半自动 | 有验收标准与示例命令 | 支持 `--dry-run`，人 approve |
| L3 | 全自动 | 触发器 + 无人值守边界清晰 | cron / 事件 / webhook 触发 Run |

「教会 AI」的产品流程：完成 Task → 提示生成 Playbook → 试运行 → 提升 automation level → 纳入定时或事件。

---

## 六、控制台信息架构（建议）

### 6.1 主视图

| 视图 | 内容 |
|------|------|
| **Inbox** | 未分诊项，批量标 horizon / mode / due |
| **今日焦点** | 今日必须推进 + 等待你的 next action |
| **即将到期** | 7 天内 due，按紧急度排序 |
| **等待 AI / Run** | 已派发、执行中、需重试 |
| **阻塞** | 依赖未满足、等外部、失败待处理 |

### 6.2 Task 卡片（最小信息集）

- 标题、优先级、状态、阶段
- Horizon、Mode、截止时间
- **下一步**（一行，可点击启动 Run 或打开 Cursor）
- 最新 Run 状态 + 链接（日志/产物/会话）
- Playbook 名称与 automation level

### 6.3 每日摘要（飞书机器人示例）

> 今日必须做 3 项 · 明天到期 2 项 · AI Run 失败 1 项 · Inbox 未处理 5 项

---

## 七、落地路径：自建 vs 演进 vs 拼装

| 路径 | 优点 | 缺点 | 适用 |
|------|------|------|------|
| **A. 强化 Cybertron + 飞书自动化** | 零前端、团队可见 | 难绑 Cursor/多机；Playbook 弱 | 短期只解决记录与提醒 |
| **B. 轻量控制台 + Worker** | 完全贴合人机协作流 | 需维护后端与 Node Agent | **推荐：务实主路径** |
| **C. 开源拼装**（Plane/Linear + n8n + bridge） | 上手快 | 对象模型可能缺 Run/Playbook | 验证想法 |
| **D. Cursor Automations / Harness Agent 作执行层** | 执行能力强 | 任务视图仍需自建 | 执行层可复用 |

### 7.1 推荐组合（瘦版本）

| 层级 | 选型 |
|------|------|
| 数据层 | 飞书 `任务清单` **或** Postgres（二选一为主 SSOT，勿长期无同步双写） |
| 控制层 | 小 Web 或飞书仪表盘 + 机器人（分诊、到期、等待谁） |
| 执行层 | 本机 CLI + 远程 Worker，统一 Agent-friendly CLI 契约 |

**目标周期**：约 2～4 周可交付「比纯表格好用、比完整产品轻」的可用版本。

---

## 八、MVP 范围

### 8.1 第一版包含

1. Inbox → Task（horizon、mode、due、next action）
2. 三视图：**今日焦点** / **即将到期（7 天）** / **阻塞与等待**
3. 手动或半自动记录 Run（会话链接 + 状态 + 产物）
4. 本机 Worker + 一台远程 Node 注册能力，执行 Playbook 内预定义 shell 步骤
5. 飞书每日摘要

### 8.2 第一版刻意不做

- 复杂甘特、资源负荷图
- 全企业 RBAC 与审批流
- 通用低代码编排引擎
- 所有渠道自动抓取（可二期）

---

## 九、待拍板的产品决策

| # | 决策项 | 选项 | 影响 |
|---|--------|------|------|
| 1 | **SSOT** | 飞书表为主 vs 自建 DB 为主（飞书同步） | 同步复杂度、离线能力 |
| 2 | **执行默认入口** | Cursor 会话为主 vs CLI/定时任务为主 | Worker 与 UI 设计 |
| 3 | **需求入口策略** | 是否强制「一切先进 Inbox」 | 飞书 @、群消息是否自动抓取 |
| 4 | **自动化边界** | 哪些类任务允许无人值守 | 安全与 approve 流程 |

---

## 十、与 Cybertron 任务字段的对照

当前 Cybertron `任务清单` 字段可直接映射 Personal Work OS：

| Cybertron 字段 | Personal Work OS 映射 |
|----------------|----------------------|
| 任务标题 | Task.title |
| 优先级 P0/P1/P2 | Task.priority |
| 状态 / 阶段 | Task.status / Task.stage |
| 负责人 / 关注人 | Task.owner / watchers |
| 截止时间 | Task.due_at |
| 下一步 | Task.next_action |
| 主线 / 模块 | Task.tags 或 project |
| 来源章节 / 来源文档 | Task.provenance |

**缺口字段**（建议在 SSOT 中补充或扩展）：`horizon`、`mode`、`automation_level`、`playbook_id`、最新 `run_id`。

---

## 十一、小结

最适合需求的产品形态：

> **Personal Work OS = 任务中枢 + Playbook 沉淀 + 多节点执行 + 统一控制台**

已有 Cybertron 任务管理与 Agent/CLI 方法论；**主要缺口是执行绑定与 Run 级可观测性**，而非再建一张表。

### 后续可深入的方向

1. MVP 信息架构与交互稿（三主屏 + Task 卡片）
2. 与 Cybertron 同步策略（单向/双向、字段权威方）
3. Playbook L0→L3 的完整交互流程
4. 远程 Node 安全模型（命令白名单、approve、审计）

---

## 参考

- [Agent 友好 CLI 设计最佳实践](./Agent友好CLI设计最佳实践.md)
- [Agent-Swarm 编排模式与落地实践](./Agent-Swarm编排模式与落地实践.md)
- [Agent 平台技术调研](./Agent平台技术调研.md)
- Cybertron 飞书 Base：`任务清单` / `需求收集`（见 cybertron-task-manager skill）
