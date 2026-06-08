use chrono::Utc;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code)]
pub enum SourceKind {
    CodexCli,
    #[serde(rename = "chatgpt")]
    ChatGpt,
    Cron,
    Manual,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
pub enum FollowUpState {
    Inbox,
    Pinned,
    Snoozed,
    Done,
    Archived,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyMode {
    #[default]
    Off,
    HidePaths,
    BlurTitles,
    PrivateSummary,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
pub enum SensitivityLevel {
    Normal,
    Private,
    Secret,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
pub enum IngestionStatus {
    Received,
    Deduped,
    Invalid,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
pub enum ArtifactKind {
    File,
    Directory,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistItem {
    pub id: String,
    pub text: String,
    pub completed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactRef {
    pub id: String,
    pub path: String,
    pub kind: ArtifactKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UrlRef {
    pub id: String,
    pub url: String,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowUpContextCapsule {
    pub id: String,
    pub source: SourceKind,
    pub source_thread_id: Option<String>,
    pub project_path: Option<String>,
    pub title: String,
    pub summary: String,
    pub last_agent_action: String,
    pub waiting_on: String,
    pub items: Vec<ChecklistItem>,
    pub artifact_paths: Vec<ArtifactRef>,
    pub urls: Vec<UrlRef>,
    pub resume_prompt: String,
    pub sensitivity_level: SensitivityLevel,
    pub ingestion_status: IngestionStatus,
    pub dedupe_key: Option<String>,
    pub status: FollowUpState,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowUpViewModel {
    pub id: String,
    pub source: SourceKind,
    pub source_thread_id: Option<String>,
    pub project_path: Option<String>,
    pub title: String,
    pub summary: String,
    pub last_agent_action: String,
    pub waiting_on: String,
    pub items: Vec<ChecklistItem>,
    pub artifact_paths: Vec<ArtifactRef>,
    pub urls: Vec<UrlRef>,
    pub resume_prompt: String,
    pub sensitivity_level: SensitivityLevel,
    pub ingestion_status: IngestionStatus,
    pub dedupe_key: Option<String>,
    pub status: FollowUpState,
    pub created_at: String,
    pub updated_at: String,
    pub privacy_mode: PrivacyMode,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualFollowUpInput {
    pub title: String,
    pub waiting_on: String,
    pub summary: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestionDropPayload {
    pub source: Option<SourceKind>,
    pub source_thread_id: Option<String>,
    pub project_path: Option<String>,
    pub title: String,
    pub summary: Option<String>,
    pub last_agent_action: Option<String>,
    pub waiting_on: String,
    pub items: Option<Vec<String>>,
    pub artifact_paths: Option<Vec<String>>,
    pub urls: Option<Vec<IngestionUrlInput>>,
    pub resume_prompt: Option<String>,
    pub sensitivity_level: Option<SensitivityLevel>,
    pub dedupe_key: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestionUrlInput {
    pub url: String,
    pub label: Option<String>,
}

impl FollowUpContextCapsule {
    pub fn manual(input: ManualFollowUpInput) -> Self {
        let now = Utc::now().to_rfc3339();
        let id = format!("manual-{}", Utc::now().timestamp_millis());
        let summary = input
            .summary
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "Manual follow-up captured from the desktop card.".into());

        Self {
            id: id.clone(),
            source: SourceKind::Manual,
            source_thread_id: None,
            project_path: None,
            title: input.title,
            summary,
            last_agent_action: "Captured manually".into(),
            waiting_on: input.waiting_on,
            items: vec![ChecklistItem {
                id: format!("{id}-item-1"),
                text: "Decide the next action".into(),
                completed: false,
            }],
            artifact_paths: Vec::new(),
            urls: Vec::new(),
            resume_prompt: "请基于这个 follow-up 继续推进，并优先确认下一步动作。".into(),
            sensitivity_level: SensitivityLevel::Normal,
            ingestion_status: IngestionStatus::Received,
            dedupe_key: None,
            status: FollowUpState::Inbox,
            created_at: now.clone(),
            updated_at: now,
        }
    }

    pub fn from_ingestion_drop(input: IngestionDropPayload, id_seed: &str) -> Result<Self, String> {
        let now = Utc::now().to_rfc3339();
        let id = format!(
            "ingest-{}-{}",
            Utc::now().timestamp_millis(),
            sanitize_id_fragment(id_seed)
        );
        let title = required_text(&input.title, "title")?;
        let waiting_on = required_text(&input.waiting_on, "waitingOn")?;
        let summary = optional_text(input.summary)
            .unwrap_or_else(|| "Imported from AgenTrail file drop ingestion.".into());
        let last_agent_action =
            optional_text(input.last_agent_action).unwrap_or_else(|| "Imported follow-up".into());
        let resume_prompt = optional_text(input.resume_prompt)
            .unwrap_or_else(|| "请基于这个 follow-up 继续推进，并优先确认下一步动作。".into());

        let items = input
            .items
            .unwrap_or_else(|| vec!["Review imported agent follow-up".into()])
            .into_iter()
            .enumerate()
            .map(|(index, text)| {
                Ok(ChecklistItem {
                    id: format!("{id}-item-{}", index + 1),
                    text: required_text(&text, "items")?,
                    completed: false,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;

        let artifact_paths = input
            .artifact_paths
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(index, path)| {
                let path = required_text(&path, "artifactPaths")?;
                if path.contains('\0') {
                    return Err("artifactPaths cannot contain NUL bytes".into());
                }

                Ok(ArtifactRef {
                    id: format!("{id}-artifact-{}", index + 1),
                    path,
                    kind: ArtifactKind::File,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;

        let urls = input
            .urls
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(index, input)| {
                let url = required_text(&input.url, "urls")?;
                if !is_allowed_url(&url) {
                    return Err("urls must start with http:// or https://".into());
                }

                Ok(UrlRef {
                    id: format!("{id}-url-{}", index + 1),
                    url,
                    label: input.label.and_then(|label| optional_text(Some(label))),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;

        Ok(Self {
            id,
            source: input.source.unwrap_or(SourceKind::CodexCli),
            source_thread_id: input
                .source_thread_id
                .and_then(|value| optional_text(Some(value))),
            project_path: input
                .project_path
                .and_then(|value| optional_text(Some(value))),
            title,
            summary,
            last_agent_action,
            waiting_on,
            items,
            artifact_paths,
            urls,
            resume_prompt,
            sensitivity_level: input.sensitivity_level.unwrap_or(SensitivityLevel::Normal),
            ingestion_status: IngestionStatus::Received,
            dedupe_key: input
                .dedupe_key
                .and_then(|value| optional_text(Some(value))),
            status: FollowUpState::Inbox,
            created_at: now.clone(),
            updated_at: now,
        })
    }
}

fn optional_text(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn required_text(value: &str, field: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        Err(format!("{field} cannot be empty"))
    } else {
        Ok(value.into())
    }
}

fn is_allowed_url(value: &str) -> bool {
    value.starts_with("http://") || value.starts_with("https://")
}

fn sanitize_id_fragment(value: &str) -> String {
    let sanitized: String = value
        .chars()
        .filter(|char| char.is_ascii_alphanumeric() || *char == '-' || *char == '_')
        .take(48)
        .collect();

    if sanitized.is_empty() {
        "drop".into()
    } else {
        sanitized
    }
}

impl FollowUpViewModel {
    pub fn from_capsule(capsule: &FollowUpContextCapsule, requested_mode: PrivacyMode) -> Self {
        let effective_mode = requested_mode.max(capsule.sensitivity_level.minimum_privacy_mode());
        let mut view = Self {
            id: capsule.id.clone(),
            source: capsule.source.clone(),
            source_thread_id: capsule.source_thread_id.clone(),
            project_path: capsule.project_path.clone(),
            title: capsule.title.clone(),
            summary: capsule.summary.clone(),
            last_agent_action: capsule.last_agent_action.clone(),
            waiting_on: capsule.waiting_on.clone(),
            items: capsule.items.clone(),
            artifact_paths: capsule.artifact_paths.clone(),
            urls: capsule.urls.clone(),
            resume_prompt: capsule.resume_prompt.clone(),
            sensitivity_level: capsule.sensitivity_level.clone(),
            ingestion_status: capsule.ingestion_status.clone(),
            dedupe_key: capsule.dedupe_key.clone(),
            status: capsule.status.clone(),
            created_at: capsule.created_at.clone(),
            updated_at: capsule.updated_at.clone(),
            privacy_mode: effective_mode,
        };

        match effective_mode {
            PrivacyMode::Off => {}
            PrivacyMode::HidePaths => view.hide_paths(),
            PrivacyMode::BlurTitles => view.blur_details(),
            PrivacyMode::PrivateSummary => view.private_summary(),
        }

        view
    }

    fn hide_paths(&mut self) {
        self.source_thread_id = None;
        self.project_path = None;
        self.dedupe_key = None;
        self.title = redact_local_paths(&self.title);
        self.summary = redact_local_paths(&self.summary);
        self.last_agent_action = redact_local_paths(&self.last_agent_action);
        self.waiting_on = redact_local_paths(&self.waiting_on);
        self.resume_prompt = redact_local_paths(&self.resume_prompt);
        self.items = self
            .items
            .iter()
            .map(|item| ChecklistItem {
                id: item.id.clone(),
                text: redact_local_paths(&item.text),
                completed: item.completed,
            })
            .collect();
        self.artifact_paths = self
            .artifact_paths
            .iter()
            .map(|artifact| ArtifactRef {
                id: artifact.id.clone(),
                path: match artifact.kind {
                    ArtifactKind::File => "Hidden file".into(),
                    ArtifactKind::Directory => "Hidden directory".into(),
                },
                kind: artifact.kind.clone(),
            })
            .collect();
        self.urls = self
            .urls
            .iter()
            .map(|url| UrlRef {
                id: url.id.clone(),
                url: url.url.clone(),
                label: url.label.as_ref().map(|label| redact_local_paths(label)),
            })
            .collect();
    }

    fn blur_details(&mut self) {
        self.hide_paths();
        self.title = "Private follow-up".into();
        self.summary = "Details hidden by AgenTrail privacy mode.".into();
        self.last_agent_action = "Hidden while privacy mode is on".into();
        self.waiting_on = "Waiting on you · private".into();
        self.items = self
            .items
            .iter()
            .map(|item| ChecklistItem {
                id: item.id.clone(),
                text: "Hidden checklist item".into(),
                completed: item.completed,
            })
            .collect();
        self.resume_prompt = "Disable privacy mode to resume with full context.".into();
        self.urls = Vec::new();
    }

    fn private_summary(&mut self) {
        self.blur_details();
        self.title = "AgenTrail follow-up".into();
        self.summary = "This follow-up is hidden while fully private mode is enabled.".into();
        self.last_agent_action = "Hidden".into();
        self.waiting_on = "Private summary · details hidden".into();
        self.items = Vec::new();
        self.artifact_paths = Vec::new();
        self.urls = Vec::new();
        self.resume_prompt = "Privacy mode is hiding resume context.".into();
    }
}

impl PrivacyMode {
    fn rank(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::HidePaths => 1,
            Self::BlurTitles => 2,
            Self::PrivateSummary => 3,
        }
    }

    fn max(self, other: Self) -> Self {
        if self.rank() >= other.rank() {
            self
        } else {
            other
        }
    }
}

impl SensitivityLevel {
    fn minimum_privacy_mode(&self) -> PrivacyMode {
        match self {
            Self::Normal => PrivacyMode::Off,
            Self::Private => PrivacyMode::HidePaths,
            Self::Secret => PrivacyMode::BlurTitles,
        }
    }
}

fn redact_local_paths(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut index = 0;

    while index < value.len() {
        let rest = &value[index..];
        let Some(char) = rest.chars().next() else {
            break;
        };

        if starts_local_path(value, index) {
            output.push_str("Hidden path");
            index = local_path_end(value, index);
            continue;
        }

        output.push(char);
        index += char.len_utf8();
    }

    output
}

fn starts_local_path(value: &str, index: usize) -> bool {
    let rest = &value[index..];
    if rest.starts_with("~/")
        || rest.starts_with("/Users/")
        || rest.starts_with("/Volumes/")
        || rest.starts_with("/home/")
        || rest.starts_with("/private/")
        || rest.starts_with("/tmp/")
        || rest.starts_with("/var/")
    {
        return true;
    }

    let bytes = value.as_bytes();
    index + 2 < bytes.len()
        && bytes[index].is_ascii_alphabetic()
        && bytes[index + 1] == b':'
        && matches!(bytes[index + 2], b'/' | b'\\')
}

fn local_path_end(value: &str, start: usize) -> usize {
    for (offset, char) in value[start..].char_indices().skip(1) {
        if char.is_whitespace()
            || matches!(
                char,
                ',' | ';' | ')' | ']' | '}' | '"' | '\'' | '`' | '，' | '。' | '、'
            )
        {
            return start + offset;
        }
    }

    value.len()
}

pub fn seed_followups() -> Vec<FollowUpContextCapsule> {
    vec![
        FollowUpContextCapsule {
            id: "followup-readme-deploy".into(),
            source: SourceKind::CodexCli,
            source_thread_id: Some("codex-thread-2026-06-08-001".into()),
            project_path: Some("/Users/example/project".into()),
            title: "补完 README 和部署说明".into(),
            summary: "Codex 已生成项目说明初稿，还需要用户确认部署环境变量、启动命令和本地 API token 写法。".into(),
            last_agent_action: "生成 README 初稿和部署章节骨架".into(),
            waiting_on: "Waiting on you · token 配置确认".into(),
            items: vec![
                ChecklistItem {
                    id: "check-readme-structure".into(),
                    text: "检查 README 安装步骤".into(),
                    completed: true,
                },
                ChecklistItem {
                    id: "check-api-token-docs".into(),
                    text: "补充本地 API token 配置".into(),
                    completed: false,
                },
                ChecklistItem {
                    id: "check-tauri-package".into(),
                    text: "补充 Tauri 打包步骤".into(),
                    completed: false,
                },
            ],
            artifact_paths: vec![ArtifactRef {
                id: "artifact-readme".into(),
                path: "README.md".into(),
                kind: ArtifactKind::File,
            }],
            urls: Vec::new(),
            resume_prompt: "请基于这个 follow-up 继续补完 README 部署说明，优先处理未勾选项。".into(),
            sensitivity_level: SensitivityLevel::Normal,
            ingestion_status: IngestionStatus::Received,
            dedupe_key: Some("example-project-readme-deploy".into()),
            status: FollowUpState::Inbox,
            created_at: "2026-06-08T10:24:00+08:00".into(),
            updated_at: "2026-06-08T10:26:00+08:00".into(),
        },
        FollowUpContextCapsule {
            id: "followup-test-review".into(),
            source: SourceKind::CodexCli,
            source_thread_id: Some("codex-thread-2026-06-08-002".into()),
            project_path: Some("/Users/example/project".into()),
            title: "复查生成的测试用例".into(),
            summary: "测试已生成，但覆盖意图需要人工确认，避免只验证表面行为。".into(),
            last_agent_action: "新增单元测试草稿".into(),
            waiting_on: "Review needed · 需要人工确认".into(),
            items: vec![ChecklistItem {
                id: "check-test-intent".into(),
                text: "确认测试表达业务意图".into(),
                completed: false,
            }],
            artifact_paths: Vec::new(),
            urls: Vec::new(),
            resume_prompt: "请检查测试是否覆盖真实意图，并指出缺失的边界条件。".into(),
            sensitivity_level: SensitivityLevel::Private,
            ingestion_status: IngestionStatus::Received,
            dedupe_key: Some("example-project-test-review".into()),
            status: FollowUpState::Pinned,
            created_at: "2026-06-08T10:30:00+08:00".into(),
            updated_at: "2026-06-08T10:30:00+08:00".into(),
        },
        FollowUpContextCapsule {
            id: "followup-learning-cs336".into(),
            source: SourceKind::Cron,
            source_thread_id: None,
            project_path: None,
            title: "看完 CS336 Lecture 1".into(),
            summary: "每日学习收集器新增课程跟进，等待用户选择是否继续。".into(),
            last_agent_action: "整理课程链接和摘要".into(),
            waiting_on: "Learning added · cron 收集".into(),
            items: vec![ChecklistItem {
                id: "check-watch-lecture".into(),
                text: "看完 Lecture 1 并记录问题".into(),
                completed: false,
            }],
            artifact_paths: Vec::new(),
            urls: vec![UrlRef {
                id: "url-cs336".into(),
                url: "https://stanford-cs336.github.io/spring2025/".into(),
                label: Some("CS336 course site".into()),
            }],
            resume_prompt: "请基于这条学习 follow-up 生成 30 分钟学习计划。".into(),
            sensitivity_level: SensitivityLevel::Normal,
            ingestion_status: IngestionStatus::Received,
            dedupe_key: Some("learning-cs336-lecture-1".into()),
            status: FollowUpState::Snoozed,
            created_at: "2026-06-08T08:10:00+08:00".into(),
            updated_at: "2026-06-08T08:10:00+08:00".into(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_followups_should_match_prd_contract() {
        let followups = seed_followups();
        let first = &followups[0];

        assert_eq!(followups.len(), 3);
        assert_eq!(first.source, SourceKind::CodexCli);
        assert_eq!(first.status, FollowUpState::Inbox);
        assert_eq!(first.sensitivity_level, SensitivityLevel::Normal);
        assert_eq!(first.ingestion_status, IngestionStatus::Received);
        assert_eq!(first.artifact_paths[0].path, "README.md");
        assert!(first.resume_prompt.contains("follow-up"));
    }

    #[test]
    fn view_model_should_hide_paths_for_private_followups_even_when_privacy_is_off() {
        let followup = seed_followups()
            .into_iter()
            .find(|followup| followup.sensitivity_level == SensitivityLevel::Private)
            .expect("private follow-up");

        let view = FollowUpViewModel::from_capsule(&followup, PrivacyMode::Off);

        assert_eq!(view.privacy_mode, PrivacyMode::HidePaths);
        assert_eq!(view.project_path, None);
        assert_eq!(view.source_thread_id, None);
        assert_eq!(view.title, followup.title);
    }

    #[test]
    fn view_model_should_redact_local_paths_from_text_when_paths_are_hidden() {
        let mut followup = seed_followups().remove(0);
        followup.title = "Open /Users/example/project/README.md".into();
        followup.summary = "Generated at /Volumes/work/client-a/report.md".into();
        followup.last_agent_action = "Updated ~/agentrail/private-notes.md".into();
        followup.waiting_on = "Review C:\\Users\\example\\project\\main.rs".into();
        followup.resume_prompt = "Continue from /tmp/agentrail/project".into();
        followup.items = vec![ChecklistItem {
            id: "path-item".into(),
            text: "Check /Users/example/project/src/lib.rs".into(),
            completed: false,
        }];
        followup.urls = vec![UrlRef {
            id: "url-with-path-label".into(),
            url: "https://example.com/report".into(),
            label: Some("Report from /Users/example/project/report.md".into()),
        }];

        let view = FollowUpViewModel::from_capsule(&followup, PrivacyMode::HidePaths);

        assert!(!view.title.contains("/Users/"));
        assert!(!view.summary.contains("/Volumes/"));
        assert!(!view.last_agent_action.contains("~/"));
        assert!(!view.waiting_on.contains("C:\\"));
        assert!(!view.resume_prompt.contains("/tmp/"));
        assert!(!view.items[0].text.contains("/Users/"));
        assert!(!view.urls[0]
            .label
            .as_ref()
            .expect("url label")
            .contains("/Users/"));
        assert_eq!(view.title, "Open Hidden path");
        assert_eq!(view.urls[0].url, "https://example.com/report");
    }

    #[test]
    fn view_model_should_remove_context_in_fully_private_mode() {
        let followup = seed_followups().remove(0);
        let view = FollowUpViewModel::from_capsule(&followup, PrivacyMode::PrivateSummary);

        assert_eq!(view.title, "AgenTrail follow-up");
        assert!(view.items.is_empty());
        assert!(view.artifact_paths.is_empty());
        assert_eq!(view.project_path, None);
    }

    #[test]
    fn ingestion_drop_should_create_context_capsule() {
        let followup = FollowUpContextCapsule::from_ingestion_drop(
            IngestionDropPayload {
                source: Some(SourceKind::Cron),
                source_thread_id: Some("cron-learning".into()),
                project_path: Some("/tmp/example".into()),
                title: "Review learning summary".into(),
                summary: None,
                last_agent_action: Some("Collected links".into()),
                waiting_on: "Waiting on you · read summary".into(),
                items: Some(vec!["Read the summary".into()]),
                artifact_paths: Some(vec!["notes.md".into()]),
                urls: Some(vec![IngestionUrlInput {
                    url: "https://example.com".into(),
                    label: Some("Example".into()),
                }]),
                resume_prompt: None,
                sensitivity_level: Some(SensitivityLevel::Private),
                dedupe_key: Some("learning-summary".into()),
            },
            "learning-summary",
        )
        .expect("ingestion follow-up");

        assert_eq!(followup.source, SourceKind::Cron);
        assert_eq!(followup.items[0].text, "Read the summary");
        assert_eq!(followup.artifact_paths[0].path, "notes.md");
        assert_eq!(followup.sensitivity_level, SensitivityLevel::Private);
    }

    #[test]
    fn ingestion_drop_should_reject_unknown_url_schemes() {
        let error = FollowUpContextCapsule::from_ingestion_drop(
            IngestionDropPayload {
                source: None,
                source_thread_id: None,
                project_path: None,
                title: "Bad URL".into(),
                summary: None,
                last_agent_action: None,
                waiting_on: "Waiting".into(),
                items: None,
                artifact_paths: None,
                urls: Some(vec![IngestionUrlInput {
                    url: "file:///tmp/private".into(),
                    label: None,
                }]),
                resume_prompt: None,
                sensitivity_level: None,
                dedupe_key: None,
            },
            "bad-url",
        )
        .expect_err("rejected url");

        assert!(error.contains("http:// or https://"));
    }
}
