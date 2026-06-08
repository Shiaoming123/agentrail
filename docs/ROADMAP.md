# Codex Companion Card Roadmap

## 1. Roadmap Summary

Codex Companion Card 的路线围绕一个核心目标展开：

> 先验证“AI agent follow-up 桌面 companion”是否真的能减少用户遗忘和上下文丢失，再扩展同步、生态和原生 widget 能力。

第一版坚持轻量、local-first、card-first、agent-ingestion-first。不先做完整 todo app，不先做云同步，不先做团队版，不先做原生 WidgetKit 或 Windows Widgets。

产品应同时形成一层桌面 companion layer：

- 桌面卡片：扫读、轻操作、恢复上下文。
- 托盘/菜单栏：常驻状态、恢复入口、隐私和接入控制。
- 全局快捷键：随时唤起、捕获和继续。
- Rust local engine：可信本地数据、状态机、系统能力和安全边界。

## 2. Phase 0: Product and Visual Prototype

目标：确认产品形态、视觉风格和核心交互。

预计周期：1 周。

交付物：

- PRD 文档。
- Roadmap 文档。
- Apple Calm 风格静态原型。
- 4 张核心设计图：
  - 桌面小卡片。
  - 展开详情。
  - 设置和 API 接入。
  - 视觉风格板。

当前原型资产路径：

- `design/prototype.html`
- `design/screens/00-full-prototype.png`
- `design/screens/01-desktop-card.png`
- `design/screens/02-expanded-detail.png`
- `design/screens/03-settings-api.png`
- `design/screens/04-style-board.png`

验收标准：

- 用户能在 30 秒内理解产品不是传统 todo，而是 AI follow-up card。
- 桌面小卡片看起来适合常驻，不显得吵闹。
- 桌面小卡片首屏能体现来源、等待原因、产物或继续上下文。
- 展开详情能清楚展示 checklist、来源、文件、resume prompt 和继续操作。
- 设置图能体现接入健康、隐私、快捷键和本地 API 状态。
- 原型不包含复杂 dashboard、日历、团队协作等非 MVP 功能。

风险：

- 如果视觉太像普通 todo，会削弱差异化。
- 如果卡片太小，无法表达 agent context。
- 如果卡片太大，会变成 dashboard。

## 3. Phase 1: Tauri Companion MVP

目标：做出可本地运行、能接收最小 agent follow-up 的桌面 companion。

预计周期：2-3 周。

核心能力：

- Tauri v2 桌面 app。
- Rust local engine。
- 无边框小窗口。
- 可拖拽、可贴边、记住位置。
- 托盘/菜单栏入口。
- 全局快捷键显示/隐藏。
- SQLite 本地存储。
- Follow-up Context Capsule 基础模型。
- follow-up CRUD。
- checklist 勾选。
- 归档和暂缓。
- 隐私模式基础版。
- 最小 ingestion 路径：本地 API、CLI command 或 file drop 三选一。
- 打开文件、打开目录、打开 URL。

建议技术栈：

- Tauri v2。
- Rust backend。
- React 或 Svelte frontend。
- SQLite。
- Tauri IPC commands。
- `tauri-plugin-global-shortcut`。
- `tauri-plugin-opener`。

Rust core 边界：

- 负责 SQLite schema、migration、事务、查询和状态转换。
- 负责 follow-up、checklist、source、artifact、settings 模型。
- 负责隐私安全 view model，前端不直接裁剪敏感字段。
- 负责打开 artifact 前的路径/URL 校验。
- 负责托盘、快捷键、窗口位置等系统能力。

验收标准：

- 启动 app 后桌面出现小卡片。
- 用户可以通过最小 ingestion 路径新增一条 agent follow-up。
- 桌面卡片每行能显示来源和等待原因。
- 用户可以勾选 checklist。
- 用户可以展开详情并看到 resume prompt。
- 用户可以打开一个本地文件或 URL。
- 用户可以从托盘隐藏和恢复卡片。
- 用户可以通过快捷键显示/隐藏卡片。
- 用户可以开启隐私模式，桌面卡片不泄露项目名、路径或 prompt。
- 重启后数据和窗口位置仍保留。

暂不做：

- 完整本地 HTTP API 状态面板。
- Codex session 自动扫描。
- 云同步。
- 多设备。
- 原生 WidgetKit。
- 智能排序和多卡片实例。

## 4. Phase 2: Ingestion and Source Health

目标：让 Codex、cron 和脚本可以稳定、可解释地把 follow-up 写入卡片。

预计周期：2 周。

核心能力：

- 完整本地 HTTP API。
- 本地 token 鉴权。
- payload schema 校验。
- payload size 限制。
- 去重键 `dedupe_key`。
- API 状态面板。
- Source health：Ready、Paused、Error、last write、failed reason。
- curl 示例。
- Codex prompt 模板。
- cron 写入示例。
- Codex session 只读扫描实验。

推荐接口：

```http
POST /api/followups
GET /api/followups?status=inbox
PATCH /api/followups/{id}
POST /api/lists
GET /api/ingestion/status
```

安全默认值：

- 绑定 `127.0.0.1`。
- 不裸开固定端口，优先随机端口或可配置端口。
- token 必填。
- 限制请求体大小。
- URL scheme 白名单。
- 打开本地 artifact 时只允许已登记路径。
- 记录最近写入来源、时间、失败原因和去重结果。
- HTTP handlers 和 Tauri IPC commands 调同一组 Rust service，避免两套业务逻辑。

验收标准：

- 用户可以复制一条 curl 命令新增 follow-up。
- Codex prompt 中加入“完成后调用本地 API”可以成功写入。
- cron 可以写入学习卡片。
- API 未配置 token 时拒绝写入。
- 重复 payload 不会无限生成重复卡片。
- 设置页能显示 Ready、Paused、Error 和最近错误。
- Codex session 扫描只读，不修改任何 Codex 文件。

风险：

- localhost 不是安全边界，必须做 token、限制请求体和日志脱敏。
- Codex 私有 session 格式可能变化，扫描能力不能作为主入口。
- ChatGPT cloud 或 mobile 场景不一定能访问用户本机 localhost。

## 5. Phase 3: Dogfood and User Validation

目标：在加复杂桌面 polish 前，验证真实需求和使用频率。

预计周期：2-3 周。

测试用户：

- 5-10 个 Codex / ChatGPT / Claude Code 高频用户。
- 至少 2 个有 cron 或 automation 工作流的用户。
- 至少 2 个用 AI 做学习计划或资料收集的用户。

验证问题：

- 用户是否愿意让卡片常驻桌面。
- 卡片是否减少忘记 follow-up。
- 用户是否理解它不是普通 todo。
- 桌面首屏是否足以表达 agent context。
- 哪些来源最有价值：Codex、ChatGPT、cron、manual。
- 哪个操作最常用：完成、打开文件、继续交给 AI、暂缓。
- 用户是否信任隐私模式和本地接入。

成功标准：

- 70% 测试用户愿意继续使用一周。
- 50% 用户每天至少处理一次卡片。
- 80% 用户能说清产品定位。
- 至少 3 个用户愿意配置 Codex 或 cron 写入。
- 用户能在不打开详情的情况下判断至少一半 follow-up 的下一步。

## 6. Phase 4: Desktop Experience Polish

目标：让卡片真正适合长期常驻桌面。

预计周期：2-4 周。

核心能力：

- 多卡片实例。
- 卡片尺寸：small、medium、detail。
- 贴边吸附。
- 跨屏位置恢复。
- 隐私模式完整四档。
- snooze 到稍后。
- 来源过滤。
- 智能排序。
- 快捷键冲突提示。
- 浅色/深色系统自适应。

排序建议：

优先展示：

1. 等待用户确认。
2. 今天新增。
3. pinned。
4. 有文件产物。
5. 逾期或多次暂缓。

验收标准：

- 卡片在桌面常驻 1 天不明显打扰工作。
- 用户可以固定某个项目卡片。
- 用户可以隐藏敏感内容。
- 多显示器切换后卡片位置不混乱。
- 快捷键冲突时有清晰提示。

风险：

- macOS Stage Manager、全屏 Space、多屏行为需要实机测试。
- Windows 透明窗口、阴影、置顶行为可能需要平台特化。
- 卡片过多会失去“轻量”优势。

## 7. Phase 5: Ecosystem and Business Expansion

目标：在验证需求后扩展生态，而不是过早复杂化。

候选方向：

- ChatGPT App / MCP 入口。
- Obsidian、Notion、Linear、GitHub Issues 集成。
- 云同步。
- 多设备同步。
- 团队共享 Agent Inbox。
- 高级统计。
- 原生 WidgetKit 摘要卡。
- Windows Widgets Board 摘要卡。

商业化方向：

- 核心本地功能开源免费。
- 云同步和多设备作为付费功能。
- 团队版作为付费功能。
- 插件和集成市场作为长期方向。

进入条件：

- MVP 留存成立。
- 用户明确要求跨设备或团队协作。
- 本地 follow-up 数据规模和使用频率足够支撑统计。

## 8. Immediate Next Sprint

建议下一轮实施目标：

1. 搭建 Tauri v2 项目。
2. 实现 Rust SQLite core 和基础 schema。
3. 实现静态桌面卡片窗口。
4. 写入 5 条 seed follow-up context capsule。
5. 完成 checklist 勾选和展开详情。
6. 加入托盘显示/隐藏。
7. 加入全局快捷键显示/隐藏。
8. 加入隐私模式基础脱敏 view model。
9. 加入一个最小 ingestion 路径。
10. 验证 macOS 桌面常驻体验。

不建议下一轮做：

- 云同步。
- 完整 API 状态面板。
- 自动扫描 Codex session。
- 原生 WidgetKit。
- 团队版。
- 多卡片和智能排序。

## 9. Tracking Metrics

产品指标：

- 每日新增 follow-up 数。
- 每日处理 follow-up 数。
- 完成率。
- 归档率。
- 暂缓率。
- 卡片展开率。
- 文件/链接打开次数。
- 隐私模式使用率。

体验指标：

- 首次理解时间。
- 首次完成一条 follow-up 的时间。
- 用户是否愿意常驻桌面。
- 用户是否认为它减少上下文丢失。
- 用户是否能从桌面卡片首屏判断下一步。

技术指标：

- app 启动时间。
- 卡片渲染稳定性。
- ingestion 写入成功率。
- ingestion 失败原因分布。
- 重复写入拦截数。
- 快捷键注册成功率。
- 多屏恢复成功率。
- Rust core 状态转换测试通过率。
