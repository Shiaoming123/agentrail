# Codex Companion Card PRD

## 1. Product Summary

Codex Companion Card 是一个贴在桌面上的 AI Agent follow-up 卡片。它不是传统待办软件，也不是 Codex Desktop 的竞品，而是一个低学习成本的桌面入口：把 Codex、ChatGPT、cron、automation 留下的下一步动作、checklist、文件产物和等待用户判断的事项，收口成几张可以扫读和轻操作的小卡片。

它的产品形态不是单一 widget，而是一层桌面 companion layer：桌面卡片负责扫读和轻操作，托盘/菜单栏负责常驻状态和恢复入口，全局快捷键负责快速唤起，设置页负责本地接入、隐私和健康状态。

一句话定位：

> AI 做完事以后，自动在桌面留下一张可执行的小卡片。

第一版产品名暂用 `Codex Companion Card`。备选命名包括 `Agent Card`、`Codex Inbox Card`、`Agent Follow-up Card`。

## 2. Problem

AI agent 正在从“回答问题”变成“执行任务”。用户让 Codex 或 ChatGPT 做项目、整理学习计划、收集资料、生成报告以后，常见结果不是一个单一答案，而是一串后续动作：

- 需要用户确认的下一步。
- 需要补做的 checklist。
- 生成的文件、链接、报告、代码产物。
- 等待用户回来继续推进的 thread。
- cron 或 automation 每天自动留下的新内容。

这些 follow-up 往往散落在 Codex session、ChatGPT 对话、终端输出、文件夹、浏览器标签和个人 todo 工具中。用户真正的痛点不是“缺一个 todo app”，而是：

> AI 帮我做了很多事，但我第二天不知道该接着处理哪一个。

## 3. Audience

### Primary Users

- 高频使用 Codex CLI、Codex App、ChatGPT、Claude Code 等 AI coding/agent 工具的个人开发者。
- 用 AI 做学习计划、资料收集、项目推进、代码审查、内容生产的人。
- 有 cron、automation、定时采集、自动总结工作流的人。

### Early Adopter Profile

- 桌面工作时间长，习惯常驻工具。
- 对复杂项目管理软件有抗拒，希望像便签一样轻量。
- 愿意通过 curl、CLI、prompt 模板把 AI 输出接进本地工具。
- 关注隐私，不希望所有 agent 内容进入第三方云端。

## 4. Product Positioning

### What It Is

- AI agent 产物的桌面卡片。
- 个人 AI 工作流的 follow-up inbox。
- Codex / ChatGPT 的轻量 companion。
- 一个可以扫读、勾选、暂缓、打开文件和继续交给 AI 的桌面小工具。

### What It Is Not

- 不是完整 GTD 系统。
- 不是 Todoist、Things、滴答清单的替代品。
- 不是团队项目管理工具。
- 不是 Codex Desktop 或 ChatGPT 的替代品。
- 第一版不是原生 macOS WidgetKit 或 Windows Widgets。

## 5. Design Principles

1. **Glanceable first**  
   卡片应该 3 秒内让用户知道“AI 留下了什么下一步”。

2. **One clear action**  
   每条卡片只突出一个主操作，例如完成、打开、暂缓、继续交给 Codex。

3. **Desktop calm**  
   常驻桌面但不抢注意力。视觉接近 Apple 系统小组件：浅色、柔和、低对比、轻阴影。

4. **Context over task text**  
   相比普通 todo，必须保留来源 thread、项目、文件、链接和原始 intent。

5. **Local first**  
   第一版以本地 SQLite 和本地 API 为主，不强依赖云同步。

6. **Adapters, not lock-in**  
   Codex 是首要来源，但数据模型应支持 ChatGPT、cron、Obsidian、Notion、Linear 等后续适配。

7. **Privacy by default**  
   桌面可见内容默认避免泄露敏感 prompt、代码、客户名和密钥。提供隐私模式。

8. **System entry layer**  
   产品必须同时考虑桌面卡片、托盘/菜单栏、全局快捷键、通知和本地接入健康。不要把主应用缩小成卡片，也不要把系统入口藏成高级设置。

## 6. Core Scenarios

### Scenario A: Codex Leaves Project Follow-ups

用户让 Codex 完成一个代码任务。Codex 输出中包含 README、测试、部署等后续事项。工具收到这些内容后，在桌面卡片显示：

- 项目名。
- 3 个未完成 follow-up。
- 生成的文件路径。
- “打开项目”“继续交给 Codex”“归档”操作。

### Scenario B: Cron Adds Learning Items

每天晚上 cron 让 Codex 收集一篇文章或课程视频。完成后调用本地 API，新增到 `Learning Card`。用户第二天打开电脑，可以直接看到今日新增学习内容。

### Scenario C: User Expands Card to Resume Context

用户点击桌面卡片，展开详情。详情展示 checklist、来源、原始 prompt 摘要、生成文件、外部链接，并提供继续 prompt：

```text
请基于这个 follow-up 继续推进，并优先完成未勾选项。
```

### Scenario D: Privacy Mode

用户在公共场景或共享屏幕时打开隐私模式。桌面卡片只显示：

```text
Codex Companion
3 个 AI follow-up 待处理
```

具体标题、项目、文件名被隐藏。

## 7. Information Architecture

### Primary Surfaces

1. **Desktop Card**
   - 常驻或贴边。
   - 默认显示 3-5 条最重要 follow-up。
   - 支持完成、暂缓、打开、展开。

2. **Expanded Detail**
   - 展示单个 follow-up 的完整上下文。
   - 包含 checklist、来源、文件、链接、继续 prompt。

3. **Settings and Connection**
   - 配置数据源、本地 API、快捷键、隐私模式。
   - 显示 Codex / ChatGPT / cron / manual 的连接状态。

4. **Tray / Menu Bar**
   - 常驻显示接入和待处理状态。
   - 提供显示/隐藏卡片、隐私模式、暂停接收、最近写入状态、打开设置和退出。
   - 不承载复杂管理，只做可恢复、可信任的系统入口。

5. **Global Shortcut**
   - 默认用于显示/隐藏卡片。
   - 后续可扩展为唤出当前 follow-up、复制继续 prompt、快速捕获。
   - 快捷键注册失败时必须清晰提示，并允许用户重新绑定。

6. **History**
   - 第一版只保留归档列表入口，不做复杂统计。

### Core Object: Follow-up Context Capsule

`Follow-up Context Capsule` 是 V0 的核心数据单元。它不是普通 todo，而是 AI agent 留下的可恢复上下文。最低字段包括：

- `source`：来源类型，例如 `codex-cli`、`chatgpt`、`cron`、`manual`。
- `source_thread_id`：来源 thread、session 或 automation 的稳定标识，可为空。
- `project_path`：关联项目路径，可为空且受隐私模式保护。
- `title`：桌面可扫读标题。
- `summary`：短上下文摘要。
- `last_agent_action`：AI 刚完成了什么。
- `waiting_on`：当前等待用户判断、确认或补充的点。
- `items`：checklist。
- `artifact_paths`：生成文件、报告或目录路径。
- `urls`：外部链接。
- `resume_prompt`：继续交给 Codex/ChatGPT 的建议 prompt。
- `sensitivity_level`：`normal`、`private` 或 `secret`。
- `ingestion_status`：`received`、`deduped`、`invalid`、`failed`。
- `dedupe_key`：外部写入去重键，避免 cron 或 agent 重复留下相同卡片。

### Card Types

- `Inbox Card`：今日新增或未分类的 AI follow-up。
- `Project Card`：按项目聚合的 follow-up。
- `Waiting Card`：等待用户确认、审批或补充输入。
- `Artifact Card`：AI 生成文件、报告、网页、代码产物后的处理入口。
- `Learning Card`：学习计划、文章、视频、课程跟进。
- `Pinned Card`：用户手动钉在桌面的关键事项。

### Follow-up States

- `inbox`：新进入，未处理。
- `pinned`：固定在桌面。
- `snoozed`：暂缓到稍后。
- `done`：已完成。
- `archived`：归档，不再显示。

## 8. MVP Functional Requirements

### Desktop Card

- 卡片以小窗口形式显示，固定尺寸，支持拖拽。
- 记住上次位置。
- 支持贴边摆放。
- 显示最多 5 条 follow-up。
- 每行必须展示 context 信号：来源、项目/线程、等待原因、产物数量或继续入口之一。
- 默认弱化普通 checkbox，优先表达 `Waiting on you`、`Artifact ready`、`Review needed`、`Learning added` 等 follow-up 原因。
- 支持快速完成单条 item。
- 支持展开详情。
- 支持隐藏和从托盘恢复。

### Expanded Detail

- 展示标题、摘要、来源、项目路径、创建时间。
- 展示 checklist。
- 展示文件路径和 URL。
- 支持打开文件、打开目录、打开 URL。
- 支持复制继续 prompt。
- 支持标记完成、暂缓、归档。

### Local Data

- 使用 SQLite 保存本地数据。
- 第一版不写回 Codex session。
- Codex session 只读扫描作为增强能力，不作为唯一入口。
- Rust local engine 负责 SQLite schema、migration、事务、状态转换和隐私安全 view model。前端不直接操作数据库。

### Local API

- 提供外部程序写入 follow-up 的本地 API。
- 默认绑定 `127.0.0.1`。
- 使用 token 保护。
- V0 至少提供一种轻量 ingestion 路径，用于验证 agent follow-up 不是手动 todo。可选路径包括本地 API、CLI command 或 file drop。
- 完整 API 支持新增 list/follow-up、查询待处理、更新状态、查看接入健康状态。

示例 payload：

```json
{
  "source": "codex-cli",
  "source_thread_id": "codex-thread-2026-06-08-001",
  "project_path": "/Users/example/project",
  "title": "补完 README 和部署说明",
  "summary": "Codex 已生成初稿，还需要用户确认部署步骤。",
  "last_agent_action": "生成 README 初稿和部署章节骨架",
  "waiting_on": "确认部署环境变量和本地 API token 写法",
  "items": [
    { "text": "检查 README 安装步骤", "completed": false },
    { "text": "补充部署环境变量说明", "completed": false }
  ],
  "artifact_paths": ["README.md"],
  "urls": [],
  "resume_prompt": "请基于这个 follow-up 继续补完 README 部署说明，优先处理未勾选项。",
  "sensitivity_level": "normal",
  "dedupe_key": "example-project-readme-deploy"
}
```

### Settings

- 开关：桌面卡片显示。
- 开关：隐私模式。
- 快捷键：显示/隐藏卡片。
- 数据源状态：Codex、ChatGPT、cron、manual。
- 本地 API 状态：端口、token 是否已配置、最近写入时间、失败来源、最近错误、暂停接收状态。

### Privacy Levels

- `Normal`：显示标题、项目、来源和文件名。
- `Hide paths/projects`：隐藏项目名、绝对路径和客户/仓库敏感片段。
- `Blur titles`：桌面卡片标题模糊或泛化，详情页仍需用户主动展开。
- `Fully private`：桌面只显示 `Codex Companion` 和待处理数量，不显示 prompt、项目、路径、文件名。

隐私脱敏应由 Rust local engine 返回安全 view model，不能只依赖前端 CSS 隐藏。

## 9. Non-goals for V0

- 不做云同步。
- 不做团队协作。
- 不做完整任务管理系统。
- 不做日历视图、甘特图、番茄钟。
- 不做原生 WidgetKit 主交互。
- 不写回 ChatGPT 或 Codex 私有数据。
- 不做复杂 AI 自动分类，初期使用规则和用户配置。

## 10. Interaction Model

### Desktop Card Layout

- 顶部：产品名、agent follow-up 数量、接入健康状态。
- 中部：3-5 条 follow-up，每条突出等待原因或产物状态，而不是普通待办文本。
- 底部：快速捕获、隐私、展开、接入健康入口。
- V0 文案使用 `Last ingestion`，不使用 `Last sync`，避免误解为云同步。

### Follow-up Row

每行包含：

- 状态 checkbox。
- 标题。
- 来源标签。
- 小型上下文，例如项目名或时间。
- hover 时显示操作：打开、暂缓、归档。

### Expanded Detail

详情以桌面卡片旁的更大浮层呈现，而不是进入完整 dashboard。展开层应保持轻量：

- 左侧为 checklist。
- 右侧为 context rail：来源、文件、链接、继续 prompt。

### Settings

设置以 sheet 或独立小窗口呈现，避免打断主工作流。默认只展示必要配置。

### Tray / Menu Bar Menu

默认菜单项：

- Show / Hide Card。
- Privacy Mode。
- Pause Ingestion。
- Last Ingestion Status。
- Open Settings。
- Quit。

菜单栏/托盘是可信恢复入口，不替代桌面卡片本体。

## 11. Visual Direction: Apple Calm

视觉关键词：

- 系统感。
- 温和透明。
- 低干扰。
- 轻阴影。
- 高留白。
- 小而清楚的状态色。

建议：

- 背景使用浅灰到冷白渐变。
- 卡片使用接近白色的半透明背景。
- 边框使用 1px 低透明度线。
- 主色为温和蓝色。
- 成功为绿色，等待为橙色，阻塞为红色。
- 字体使用系统字体：`-apple-system`, `BlinkMacSystemFont`, `Segoe UI`, `sans-serif`。

避免：

- 大面积紫蓝渐变。
- 强营销 hero。
- 卡片套卡片。
- 复杂 dashboard。
- 黑客风过重的 terminal UI。

## 12. Compatibility and Platform Notes

- V0 推荐 Tauri v2 + Rust + Web 前端。
- 用普通 Tauri 窗口模拟桌面卡片，而不是先做系统 widget。
- macOS 透明窗口可能涉及 private API，影响 Mac App Store 路线；第一版优先直接分发。
- Windows Widgets 不是桌面自由摆放小卡，而是 Widgets Board，且需要 Adaptive Cards；第一版不采用。
- WidgetKit 适合后期做摘要卡，不适合作为主交互容器。

### Rust Local Engine Boundary

Rust 应负责可信本地逻辑：

- SQLite schema、migration、事务、查询和状态机。
- Follow-up、checklist、card、source、artifact 模型。
- Tauri IPC commands 和后续本地 HTTP API handlers。
- token 校验、payload size 限制、URL/path 校验、artifact 打开、审计记录。
- 隐私安全 view model。
- 托盘、全局快捷键、窗口位置、打开文件/URL、自启动等系统集成。

Web 前端负责视觉和交互：

- 桌面卡片布局、动画、hover、展开详情、设置页。
- 当前选中卡片、展开面板、筛选器、草稿输入等临时 UI 状态。
- Apple Calm 风格迭代。

不要把云同步、团队协作、billing、复杂 AI 分类、原生 WidgetKit / Windows Widgets 主交互放进 MVP core。

## 13. Success Metrics

### Product Validation

- 5-10 个 AI agent 高频用户愿意让卡片常驻桌面。
- 用户每天至少处理一次卡片。
- 用户能在 30 秒内理解产品用途。
- 用户认为它减少了“忘记 AI 后续动作”的情况。

### MVP Usage Metrics

- 每日新增 follow-up 数。
- follow-up 完成率。
- 卡片展开率。
- 文件/链接跳转次数。
- 暂缓和归档次数。
- 隐私模式使用率。
- ingestion 成功率、失败原因和重复写入拦截数。
- 快捷键注册成功率。

## 14. References

- Apple Human Interface Guidelines: Widgets  
  https://developer.apple.com/design/human-interface-guidelines/widgets/
- Apple Support: Add and customize widgets on Mac  
  https://support.apple.com/guide/mac-help/add-and-customize-widgets-mchl52be5da5/mac
- TickTick Help: Widgets  
  https://help.ticktick.com/articles/7055780404896202752
- TickTick Help: Add Tasks  
  https://help.ticktick.com/articles/7055782422935240704
- Todoist Help: Apple widgets  
  https://get.todoist.help/hc/en-us/articles/206432029-Add-a-Todoist-widget-on-your-iOS-device
- Things Support: Widgets  
  https://culturedcode.com/things/support/articles/2803567/
- Tauri Window Config  
  https://tauri.app/reference/config/
- OpenAI Help: Using Codex with your ChatGPT plan  
  https://help.openai.com/en/articles/11369540-using-codex-with-chatgpt

## 15. Prototype Assets

- Static prototype: `design/prototype.html`
- Full board screenshot: `design/screens/00-full-prototype.png`
- Desktop card: `design/screens/01-desktop-card.png`
- Expanded detail: `design/screens/02-expanded-detail.png`
- Settings and API: `design/screens/03-settings-api.png`
- Style board: `design/screens/04-style-board.png`
