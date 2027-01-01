//! shell 集成诊断（M4-04）：解释「mise 装的工具为什么找得到 / 找不到」，并给出证据。
//!
//! 边界：
//! - **只解释，不修**：不调用 `mise activate`、**不写任何 shell profile**
//!   （`.bashrc`、`~/.zshrc`、`Microsoft.PowerShell_profile.ps1` 等），界面也不提供
//!   「帮我改」按钮。手动修复说明只以文本形式展示命令（同 ADR-0013 的复制契约，
//!   区别是这里连复制都不需要——命令由用户自己确认后再执行）。
//! - **只读**：只读一次 `mise doctor --json`，不联网、不起额外进程。
//! - **保守**：只依据观察到的事实下结论；字段缺失或 `shims_on_path` 与 `paths`
//!   互相矛盾时给 [`ShellMode::Unknown`]，不猜「大概是激活了」。
//!
//! 判定顺序（固定）：
//! 1. `activated = true` → [`ShellMode::Activated`]（shell 钩子生效，与 shims 无关）；
//! 2. `activated = false` 且 shims 目录在 PATH → [`ShellMode::ShimsOnly`]；
//! 3. `activated = false` 且 shims 不在 PATH → [`ShellMode::Neither`]
//!    （mise 装出来的工具命令可能直接找不到）；
//! 4. 其余（`activated` 缺失、shims 状态无法确定、两者矛盾）→ [`ShellMode::Unknown`]。
//!
//! 为什么不用 [`crate::install_method::Evidence`]：那套证据的语义是「安装方式从哪来」
//! （路径 / doctor 字段 / 自更新），套到 shell 上会把 `activated` 硬塞进 `doctor`，
//! 前端无法按来源分组。这里新建 `ShellEvidenceKind`，结构体保持同样的
//! 「来源 + 观察值」形状（ADR-0022 的写法，ADR-0027 记录取舍）。

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;

/// shell 集成模式：四态，`Unknown` 是独立出口，不并进其它三态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShellMode {
    /// `doctor.activated = true`：shell 钩子生效。
    Activated,
    /// 未激活，但 shims 目录在 PATH 上。
    ShimsOnly,
    /// 两者都没有：mise 装的工具命令可能找不到。
    Neither,
    /// 观察不足以定案（字段缺失或互相矛盾）。
    Unknown,
}

impl ShellMode {
    /// 证据文案里使用的名字；界面标签仍由前端 `viewModel.ts` 决定。
    pub fn label(self) -> &'static str {
        match self {
            ShellMode::Activated => "activate 已启用",
            ShellMode::ShimsOnly => "仅 shims",
            ShellMode::Neither => "两者都没有",
            ShellMode::Unknown => "无法判定",
        }
    }
}

/// 证据来源。四类各自可解释，界面按此分组。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShellEvidenceKind {
    /// `doctor.activated`。
    Activated,
    /// `doctor.shims_on_path`。
    ShimsOnPath,
    /// `doctor.paths` 与 `doctor.dirs.shims` 的对照。
    ShimsPath,
    /// `doctor.shell.name`。
    ShellName,
    /// shell 启动脚本（`~/.zshrc` 等）里的 `mise activate` 行（只读扫描）。
    Profile,
}

/// shell 启动脚本里找到的 `mise activate` 钩子（只读扫描结果，不执行脚本）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellProfileHook {
    /// 展示用路径：家目录显示成 `~`。
    pub file: String,
    /// 1-based 行号。
    pub line: usize,
    /// 去掉首尾空白后的原始行。
    pub command: String,
}

/// 一条证据：来源 + 观察到的具体事实。
///
/// `detail` 只陈述观察到什么，不给修复建议；「该怎么改 profile」属于界面文案
/// （`viewModel.ts`），核心层不写命令、不执行命令。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellEvidence {
    pub kind: ShellEvidenceKind,
    pub detail: String,
}

impl ShellEvidence {
    fn new(kind: ShellEvidenceKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }
}

/// 诊断结果：shell 名（若能识别）+ 模式 + 证据链。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellIntegrationReport {
    /// `doctor.shell.name` 的有效值；`(unknown)` / 空 / 缺失都为 `None`。
    pub shell: Option<String>,
    pub mode: ShellMode,
    /// 顺序固定：activate 状态 → shims 字段 → paths 对照 → shell 名（→ 冲突说明）。
    pub evidence: Vec<ShellEvidence>,
}

/// 纯函数输入：全部来自 `mise doctor --json`，因此可以完全离线单测。
#[derive(Debug, Clone, Copy)]
pub struct ShellFacts<'a> {
    pub shell_name: Option<&'a str>,
    /// `doctor.activated`；**字段缺失时必须是 `None`**，不能用 `false` 冒充「观察到未激活」。
    pub activated: Option<bool>,
    /// `doctor.shims_on_path`；同上，缺失即 `None`。
    pub shims_on_path: Option<bool>,
    /// `doctor.dirs.shims`。
    pub shims_dir: Option<&'a str>,
    /// `doctor.paths`。
    pub paths: &'a [String],
    /// 用户 shell 启动脚本里的 `mise activate` 钩子（只读扫描，可选）。
    pub profile_hook: Option<&'a ShellProfileHook>,
}

/// `paths` 与 shims 目录的对照结果；`None` 表示无法对照（缺目录或缺列表）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PathCheck {
    NoShimsDir,
    NoPaths,
    Found(usize),
    Missing,
}

/// 纯函数检测：只看 `mise doctor --json` 的事实，不执行任何命令。
pub fn detect(facts: ShellFacts<'_>) -> ShellIntegrationReport {
    let shell = normalize_shell(facts.shell_name);
    let mut evidence = Vec::new();

    // 1) activate 状态：doctor 看到的是运行 mise 的那个进程（GUI 应用从启动器
    //    继承环境，不读 shell 启动脚本），因此它报 false 只代表本应用进程。
    match facts.activated {
        Some(true) => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::Activated,
            "activated = true：doctor 观察到 mise 的 shell 钩子已经生效",
        )),
        Some(false) => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::Activated,
            if facts.profile_hook.is_some() {
                "activated = false：本应用进程没有继承终端里的 mise shell 钩子"
            } else {
                "activated = false：doctor 没有检测到 mise 的 shell 钩子"
            },
        )),
        None => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::Activated,
            "doctor 没有报告 activated 字段，无法判断 shell 钩子是否生效",
        )),
    }

    // 1.5) shell 启动脚本里的 activate 钩子：GUI 启动的应用进程不读 profile，
    //      但用户的终端会读；只读扫描文件，不执行任何脚本。
    if let Some(hook) = facts.profile_hook {
        evidence.push(ShellEvidence::new(
            ShellEvidenceKind::Profile,
            format!(
                "shell 启动脚本 {} 第 {} 行包含 mise activate：打开终端会启用 mise（本应用进程不读取 shell 启动脚本）",
                hook.file, hook.line
            ),
        ));
    }

    // 2) shims_on_path 字段。
    match facts.shims_on_path {
        Some(true) => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::ShimsOnPath,
            "shims_on_path = true：doctor 认为 shims 目录在 PATH 里",
        )),
        Some(false) => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::ShimsOnPath,
            "shims_on_path = false：doctor 认为 shims 目录不在 PATH 里",
        )),
        None => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::ShimsOnPath,
            "doctor 没有报告 shims_on_path 字段",
        )),
    }

    // 3) paths 对照：用 PATH 快照核对 shims_on_path，能发现「字段与事实不一致」。
    let path_check = check_shims_path(facts.shims_dir, facts.paths);
    match (path_check, facts.shims_dir) {
        (PathCheck::NoShimsDir, _) => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::ShimsPath,
            "doctor 没有报告 shims 目录（dirs.shims），无法与 paths 对照",
        )),
        (PathCheck::NoPaths, _) => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::ShimsPath,
            "doctor 没有报告 paths 列表，无法与 shims 目录对照",
        )),
        (PathCheck::Found(index), Some(dir)) => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::ShimsPath,
            format!("doctor 的 paths 第 {} 项就是 shims 目录：{dir}", index + 1),
        )),
        (PathCheck::Missing, Some(dir)) => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::ShimsPath,
            format!("doctor 的 paths 里没有 shims 目录：{dir}"),
        )),
        (PathCheck::Found(_) | PathCheck::Missing, None) => {}
    }

    // 4) shell 名：只用于解释，不参与模式判定（未激活时 mise 报 `(unknown)`）。
    match (facts.shell_name, &shell) {
        (None, _) => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::ShellName,
            "doctor 没有报告 shell 名（/shell/name）",
        )),
        (Some(raw), None) => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::ShellName,
            format!("doctor 报告的 shell 名是 {raw}，按「未识别」处理"),
        )),
        (Some(_), Some(name)) => evidence.push(ShellEvidence::new(
            ShellEvidenceKind::ShellName,
            format!("doctor 报告的 shell 名是 {name}"),
        )),
    }

    // 5) 结论：字段缺失或互相矛盾时不下结论。
    let effective_shims = match (facts.shims_on_path, path_check) {
        (Some(value), _) => Some(value),
        // 字段缺失但 paths 里确实有 shims 目录：这本身就是观察到的证据。
        (None, PathCheck::Found(_)) => Some(true),
        (None, _) => None,
    };
    let conflict = match (facts.shims_on_path, path_check) {
        (Some(value), PathCheck::Found(_)) => !value,
        (Some(value), PathCheck::Missing) => value,
        _ => false,
    };
    if conflict {
        let claimed = if facts.shims_on_path == Some(true) {
            "true"
        } else {
            "false"
        };
        evidence.push(ShellEvidence::new(
            ShellEvidenceKind::ShimsPath,
            format!(
                "证据冲突：shims_on_path = {claimed}，与 paths 的对照结果不一致，因此不判定 shims 状态"
            ),
        ));
    }

    let profile_hook_present = facts.profile_hook.is_some();
    let mode = if facts.activated == Some(true) {
        ShellMode::Activated
    } else if profile_hook_present {
        // 终端启动脚本里有 activate：用户的终端会启用钩子并把 shims 放进 PATH，
        // 不与本应用进程的 PATH 快照混为一谈。
        ShellMode::Activated
    } else {
        match (facts.activated, effective_shims) {
            // 冲突只影响依赖 shims 的结论；ShellMode::Activated 由 activated 独立支撑。
            (Some(false), Some(_)) if conflict => ShellMode::Unknown,
            (Some(false), Some(true)) => ShellMode::ShimsOnly,
            (Some(false), Some(false)) => ShellMode::Neither,
            _ => ShellMode::Unknown,
        }
    };

    ShellIntegrationReport {
        shell,
        mode,
        evidence,
    }
}

/// 读取真实环境：跑一次 `mise doctor --json`，再交给 [`detect`]。
///
/// 只读、不联网（doctor 不访问远端），不做缓存；每次调用起一个 mise 进程（本机 ~0.4s）。
pub fn detect_current() -> Result<ShellIntegrationReport, Error> {
    let binary = crate::binary::resolve_binary()?;
    let text = crate::binary::run_json(&binary, &["doctor", "--json"])?;
    let doctor: Value = serde_json::from_str(&text).map_err(|error| Error::Json {
        context: "mise doctor --json".to_string(),
        message: error.to_string(),
    })?;
    let hook = find_profile_hook(doctor_shell_name(&doctor));
    Ok(detect_from_doctor_with_hook(&doctor, hook.as_ref()))
}

/// 从 doctor 的 JSON 取事实。字段一律按「有就用、没有就 `None`」处理，
/// 不用 `bool` 默认值把「没观察到」伪装成「观察到 false」。
pub fn detect_from_doctor(doctor: &Value) -> ShellIntegrationReport {
    detect_from_doctor_with_hook(doctor, None)
}

/// 与 [`detect_from_doctor`] 相同，但额外带入 shell 启动脚本扫描结果。
pub fn detect_from_doctor_with_hook(
    doctor: &Value,
    hook: Option<&ShellProfileHook>,
) -> ShellIntegrationReport {
    let paths: Vec<String> = doctor
        .pointer("/paths")
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    detect(ShellFacts {
        shell_name: doctor.pointer("/shell/name").and_then(Value::as_str),
        activated: doctor.pointer("/activated").and_then(Value::as_bool),
        shims_on_path: doctor.pointer("/shims_on_path").and_then(Value::as_bool),
        shims_dir: doctor.pointer("/dirs/shims").and_then(Value::as_str),
        paths: &paths,
        profile_hook: hook,
    })
}

fn doctor_shell_name(doctor: &Value) -> Option<&str> {
    doctor.pointer("/shell/name").and_then(Value::as_str)
}

/// 用 shell 启动脚本补齐 `MiseInfo` 的 shell 字段（只读）。
///
/// 从 Finder / 启动器打开的 GUI 应用不读 shell 启动脚本，`mise doctor` 看到的是
/// 应用进程的环境：`activated = false`、shims 也不在进程 PATH。若启动脚本里已有
/// 未注释的 `mise activate`，用户的终端启动时会启用 activate（并把 shims 放进
/// PATH），因此这里按「用户终端可用」改写两个字段，避免概览把已配置的终端显示成
/// 「未激活」并给出错误的 shims 待办。doctor 的原始观察仍作为诊断页证据保留。
pub fn resolve_shell_fields(info: &mut crate::MiseInfo) {
    if info.activated {
        return;
    }
    let hint = info.shell.as_deref();
    resolve_shell_fields_with_profile(
        info,
        find_profile_hook(hint).as_ref(),
        find_profile_shims_path(hint).as_ref(),
    );
}

/// 纯函数：按启动脚本扫描结果补齐 shell 字段（单测用，不碰真实环境）。
///
/// 有 activate 钩子 → activate + shims 都按可用处理；没有钩子但启动脚本把
/// shims 加进了 PATH → 仅补 `shims_on_path`（用户的终端走「仅 shims」模式，
/// `activated` 保持 false，与 doctor 的观察一致）。
fn resolve_shell_fields_with_profile(
    info: &mut crate::MiseInfo,
    hook: Option<&ShellProfileHook>,
    shims_path: Option<&ShellProfileHook>,
) {
    if let Some(hook) = hook {
        apply_shell_fields(info, Some(hook));
        return;
    }
    if shims_path.is_some() {
        info.shims_on_path = true;
    }
}

fn apply_shell_fields(info: &mut crate::MiseInfo, hook: Option<&ShellProfileHook>) {
    if info.activated || hook.is_none() {
        return;
    }
    info.activated = true;
    info.shims_on_path = true;
}

/// 只读扫描当前用户的 shell 启动脚本，找第一处未注释的 `mise activate`。
///
/// `shell_hint` 来自 doctor 的 shell 名（如 `/bin/zsh`）；缺失或 `(unknown)` 时
/// 回退到 `$SHELL`（launchd 启动的 GUI 应用也拿得到），仍识别不出时扫描全部常见 shell。
/// 不改任何文件、不执行任何脚本、不联网。
pub fn find_profile_hook(shell_hint: Option<&str>) -> Option<ShellProfileHook> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|value| !value.is_empty())?;
    let home = std::path::PathBuf::from(home);
    let hint = resolve_shell_hint(shell_hint).unwrap_or_default();
    find_profile_hook_in(&home, Some(hint.as_str()))
}

fn resolve_shell_hint(shell_hint: Option<&str>) -> Option<String> {
    let from_doctor = shell_hint
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .filter(|name| !name.eq_ignore_ascii_case("(unknown)"))
        .filter(|name| !name.eq_ignore_ascii_case("unknown"));
    if let Some(name) = from_doctor {
        return Some(name.to_string());
    }
    std::env::var("SHELL")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShellFamily {
    Zsh,
    Bash,
    Fish,
    Pwsh,
}

/// 指定 `home` 与 shell 名的扫描实现（单测用，不碰真实环境）。
pub fn find_profile_hook_in(
    home: &std::path::Path,
    shell_hint: Option<&str>,
) -> Option<ShellProfileHook> {
    scan_profiles(home, shell_hint, contains_mise_activate)
}

/// 只读扫描当前用户的 shell 启动脚本，找第一处把 mise shims 加进 PATH 的行。
///
/// 「仅 shims」用户不写 `mise activate`，而是直接
/// `export PATH="$HOME/.local/share/mise/shims:$PATH"`（fish 用 `fish_add_path`、
/// pwsh 改 `$env:PATH`）。GUI 进程的 PATH 不含 shims 时，这条证据能避免把
/// 已配置好的终端误报成「shims 不在 PATH」。
pub fn find_profile_shims_path(shell_hint: Option<&str>) -> Option<ShellProfileHook> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|value| !value.is_empty())?;
    let home = std::path::PathBuf::from(home);
    let hint = resolve_shell_hint(shell_hint).unwrap_or_default();
    find_profile_shims_path_in(&home, Some(hint.as_str()))
}

/// 指定 `home` 与 shell 名的 shims-PATH 扫描实现（单测用，不碰真实环境）。
pub fn find_profile_shims_path_in(
    home: &std::path::Path,
    shell_hint: Option<&str>,
) -> Option<ShellProfileHook> {
    scan_profiles(home, shell_hint, contains_shims_path)
}

/// 按 shell 提示遍历启动脚本，返回第一处命中 `matches` 的行。
fn scan_profiles(
    home: &std::path::Path,
    shell_hint: Option<&str>,
    matches: fn(&str) -> bool,
) -> Option<ShellProfileHook> {
    for family in profile_families(shell_hint) {
        for path in family_profile_files(home, family) {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            for (index, raw) in text.lines().enumerate() {
                let line = raw.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if matches(line) {
                    return Some(ShellProfileHook {
                        file: display_profile_path(&path, home),
                        line: index + 1,
                        command: line.to_string(),
                    });
                }
            }
        }
    }
    None
}

fn profile_families(shell_hint: Option<&str>) -> Vec<ShellFamily> {
    let name = shell_hint.unwrap_or_default().trim().to_lowercase();
    if !name.is_empty() {
        if name.contains("zsh") {
            return vec![ShellFamily::Zsh];
        }
        if name.contains("fish") {
            return vec![ShellFamily::Fish];
        }
        if name.contains("pwsh") || name.contains("powershell") {
            return vec![ShellFamily::Pwsh];
        }
        if name.contains("bash") || name == "sh" || name.ends_with("/sh") {
            return vec![ShellFamily::Bash];
        }
    }
    // 识别不出 shell 时按平台常见顺序扫描全部，证据会写明命中的文件与行号。
    if cfg!(windows) {
        vec![
            ShellFamily::Pwsh,
            ShellFamily::Bash,
            ShellFamily::Zsh,
            ShellFamily::Fish,
        ]
    } else {
        vec![
            ShellFamily::Zsh,
            ShellFamily::Bash,
            ShellFamily::Fish,
            ShellFamily::Pwsh,
        ]
    }
}

fn family_profile_files(home: &std::path::Path, family: ShellFamily) -> Vec<std::path::PathBuf> {
    match family {
        ShellFamily::Zsh => [".zshenv", ".zprofile", ".zshrc", ".zlogin"]
            .iter()
            .map(|name| home.join(name))
            .collect(),
        ShellFamily::Bash => [".bashrc", ".bash_profile", ".bash_login", ".profile"]
            .iter()
            .map(|name| home.join(name))
            .collect(),
        ShellFamily::Fish => vec![home.join(".config").join("fish").join("config.fish")],
        ShellFamily::Pwsh => {
            let documents = home.join("Documents");
            vec![
                documents
                    .join("PowerShell")
                    .join("Microsoft.PowerShell_profile.ps1"),
                documents.join("PowerShell").join("profile.ps1"),
                documents
                    .join("WindowsPowerShell")
                    .join("Microsoft.PowerShell_profile.ps1"),
                documents.join("WindowsPowerShell").join("profile.ps1"),
            ]
        }
    }
}

fn display_profile_path(path: &std::path::Path, home: &std::path::Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) => format!("~/{}", rest.to_string_lossy().replace('\\', "/")),
        Err(_) => path.display().to_string(),
    }
}

/// 找第一处未注释的 `mise activate` 行（1-based 行号 + 去首尾空白的原文）。
pub fn find_hook_in_text(text: &str) -> Option<(usize, String)> {
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if contains_mise_activate(line) {
            return Some((index + 1, line.to_string()));
        }
    }
    None
}

/// 行内是否出现 `mise activate`（允许绝对路径、`eval "$(...)"`、`| source` 等写法）。
fn contains_mise_activate(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut from = 0;
    while let Some(offset) = line[from..].find("mise") {
        let start = from + offset;
        let end = start + 4;
        let boundary_before = start == 0 || !is_word_byte(bytes[start - 1]);
        // 引号写法：`eval "$("$HOME/.local/bin/mise" activate zsh)"`——
        // mise 与 activate 之间隔着收引号（可能再带空格），不能因此漏判。
        let rest = line[end..].trim_start_matches([' ', '\t', '"', '\'', '`']);
        if boundary_before
            && rest.len() >= "activate".len()
            && rest.starts_with("activate")
            && rest["activate".len()..]
                .as_bytes()
                .first()
                .map_or(true, |byte| !is_word_byte(*byte))
        {
            return true;
        }
        from = end;
    }
    false
}

/// 行内是否把 mise 的 shims 目录加进了 PATH（「仅 shims」用户的典型写法）。
///
/// 三个词同时出现才算：`mise` + `shims` + `path`（大小写不敏感，覆盖
/// `export PATH=.../mise/shims`、`fish_add_path .../mise/shims`、
/// `$env:PATH = ...\\mise\\shims`）。缺 `path` 的行（如 `cd .../mise/shims`）
/// 不改变 PATH，不作为证据。
fn contains_shims_path(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains("mise") && lower.contains("shims") && lower.contains("path")
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')
}

fn check_shims_path(shims_dir: Option<&str>, paths: &[String]) -> PathCheck {
    let Some(dir) = shims_dir else {
        return PathCheck::NoShimsDir;
    };
    if paths.is_empty() {
        return PathCheck::NoPaths;
    }
    let target = normalize_path(dir);
    match paths
        .iter()
        .position(|entry| normalize_path(entry) == target)
    {
        Some(index) => PathCheck::Found(index),
        None => PathCheck::Missing,
    }
}

/// `(unknown)` / 空串都视为「没有 shell 名」；保留原始大小写给证据文案用。
fn normalize_shell(raw: Option<&str>) -> Option<String> {
    let value = raw?.trim();
    if value.is_empty() {
        return None;
    }
    let lower = value.to_lowercase();
    if lower == "(unknown)" || lower == "unknown" || lower == "n/a" {
        return None;
    }
    Some(value.to_string())
}

/// 统一成小写 + 正斜杠并去掉尾部分隔符：Windows 的 `C:\a\shims` 与 `C:/a/shims` 视为同一目录。
fn normalize_path(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts<'a>(
        shell_name: Option<&'a str>,
        activated: Option<bool>,
        shims_on_path: Option<bool>,
        shims_dir: Option<&'a str>,
        paths: &'a [String],
    ) -> ShellFacts<'a> {
        ShellFacts {
            shell_name,
            activated,
            shims_on_path,
            shims_dir,
            paths,
            profile_hook: None,
        }
    }

    fn kinds(report: &ShellIntegrationReport) -> Vec<ShellEvidenceKind> {
        report.evidence.iter().map(|item| item.kind).collect()
    }

    fn details(report: &ShellIntegrationReport) -> String {
        report
            .evidence
            .iter()
            .map(|item| item.detail.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn activated_wins_even_without_shims() {
        let report = detect(facts(Some("pwsh"), Some(true), Some(false), None, &[]));
        assert_eq!(report.mode, ShellMode::Activated);
        assert_eq!(report.shell.as_deref(), Some("pwsh"));
        assert!(details(&report).contains("activated = true"));
    }

    #[test]
    fn shims_on_path_without_activation_is_shims_only() {
        let report = detect(facts(
            Some("bash"),
            Some(false),
            Some(true),
            Some("/home/dev/.local/share/mise/shims"),
            &[],
        ));
        assert_eq!(report.mode, ShellMode::ShimsOnly);
        assert!(details(&report).contains("shims_on_path = true"));
    }

    #[test]
    fn neither_when_activate_and_shims_are_both_absent() {
        let report = detect(facts(Some("zsh"), Some(false), Some(false), None, &[]));
        assert_eq!(report.mode, ShellMode::Neither);
        assert!(details(&report).contains("没有检测到 mise 的 shell 钩子"));
        assert!(details(&report).contains("shims_on_path = false"));
    }

    #[test]
    fn missing_shell_name_keeps_the_mode_conclusion() {
        let report = detect(facts(None, Some(false), Some(true), None, &[]));
        assert_eq!(report.shell, None);
        assert_eq!(report.mode, ShellMode::ShimsOnly);
        assert!(details(&report).contains("没有报告 shell 名"));
    }

    #[test]
    fn unknown_shell_name_is_reported_as_unknown_not_guessed() {
        let report = detect(facts(Some("(unknown)"), Some(false), Some(true), None, &[]));
        assert_eq!(report.shell, None);
        assert_eq!(report.mode, ShellMode::ShimsOnly);
        assert!(details(&report).contains("(unknown)"));
        assert!(details(&report).contains("按「未识别」处理"));
    }

    #[test]
    fn missing_activated_field_downgrades_to_unknown() {
        // 字段缺失与「观察到 false」不是一回事：不能据此说未激活。
        let report = detect(facts(Some("pwsh"), None, Some(true), None, &[]));
        assert_eq!(report.mode, ShellMode::Unknown);
        assert!(details(&report).contains("没有报告 activated 字段"));
    }

    #[test]
    fn missing_shims_field_downgrades_to_unknown_when_not_activated() {
        let report = detect(facts(Some("bash"), Some(false), None, None, &[]));
        assert_eq!(report.mode, ShellMode::Unknown);
        assert!(details(&report).contains("没有报告 shims_on_path 字段"));
    }

    #[test]
    fn shims_directory_on_path_implies_shims_only_when_the_flag_is_missing() {
        let shims = r"C:\Users\dev\AppData\Local\mise\shims".to_string();
        let paths = vec![
            r"C:\Windows\System32".to_string(),
            r"C:\Users\dev\AppData\Local\mise\shims".to_string(),
        ];
        let report = detect(facts(Some("pwsh"), Some(false), None, Some(&shims), &paths));
        assert_eq!(report.mode, ShellMode::ShimsOnly);
        assert!(details(&report).contains("paths 第 2 项就是 shims 目录"));
    }

    #[test]
    fn windows_paths_match_regardless_of_separator_case_and_trailing_slash() {
        let shims = r"E:\workspace\Env\Mise\data\shims";
        let paths = vec![
            "E:/workspace/Program Files/Git/cmd".to_string(),
            "E:/WORKSPACE/Env/Mise/data/shims/".to_string(),
            r"C:\Users\dev\AppData\Local\mise\bin".to_string(),
        ];
        let report = detect(facts(
            Some("pwsh"),
            Some(false),
            Some(true),
            Some(shims),
            &paths,
        ));
        assert_eq!(report.mode, ShellMode::ShimsOnly, "{:?}", report.evidence);
        assert!(details(&report).contains("paths 第 2 项就是 shims 目录"));
    }

    #[test]
    fn shims_flag_contradicting_paths_downgrades_to_unknown() {
        let shims = "/home/dev/.local/share/mise/shims";
        let paths = vec!["/usr/local/bin".to_string(), "/usr/bin".to_string()];
        let report = detect(facts(
            Some("bash"),
            Some(false),
            Some(true),
            Some(shims),
            &paths,
        ));
        assert_eq!(report.mode, ShellMode::Unknown);
        assert!(details(&report).contains("证据冲突"));
    }

    #[test]
    fn contradiction_does_not_downgrade_an_activated_shell() {
        let shims = "/home/dev/.local/share/mise/shims";
        let paths = vec!["/usr/local/bin".to_string()];
        let report = detect(facts(
            Some("zsh"),
            Some(true),
            Some(true),
            Some(shims),
            &paths,
        ));
        assert_eq!(report.mode, ShellMode::Activated);
        assert!(details(&report).contains("证据冲突"));
    }

    #[test]
    fn every_report_carries_the_four_evidence_kinds() {
        for (activated, shims) in [
            (Some(true), Some(true)),
            (Some(false), Some(false)),
            (None, None),
        ] {
            let shims_dir = "/home/dev/.local/share/mise/shims";
            let paths = vec![shims_dir.to_string()];
            let report = detect(facts(
                Some("bash"),
                activated,
                shims,
                Some(shims_dir),
                &paths,
            ));
            let kinds = kinds(&report);
            for expected in [
                ShellEvidenceKind::Activated,
                ShellEvidenceKind::ShimsOnPath,
                ShellEvidenceKind::ShimsPath,
                ShellEvidenceKind::ShellName,
            ] {
                assert!(
                    kinds.contains(&expected),
                    "{activated:?}/{shims:?} 缺少证据 {expected:?}：{kinds:?}"
                );
            }
        }
    }

    #[test]
    fn mode_labels_are_stable_for_evidence_text() {
        assert_eq!(ShellMode::Activated.label(), "activate 已启用");
        assert_eq!(ShellMode::ShimsOnly.label(), "仅 shims");
        assert_eq!(ShellMode::Neither.label(), "两者都没有");
        assert_eq!(ShellMode::Unknown.label(), "无法判定");
    }

    #[test]
    fn reads_the_doctor_json_shape_without_defaulting_missing_fields() {
        let doctor = serde_json::json!({
            "activated": false,
            "shims_on_path": true,
            "shell": { "name": "(unknown)" },
            "dirs": { "shims": "E:\\workspace\\Env\\Mise\\data\\shims" },
            "paths": [
                "C:\\WINDOWS\\system32",
                "E:/workspace/Env/Mise/data/shims"
            ]
        });
        let report = detect_from_doctor(&doctor);
        assert_eq!(report.mode, ShellMode::ShimsOnly);
        assert_eq!(report.shell, None);
        assert!(details(&report).contains("paths 第 2 项"));

        let minimal = serde_json::json!({});
        let report = detect_from_doctor(&minimal);
        assert_eq!(report.mode, ShellMode::Unknown);
        assert_eq!(report.shell, None);
        // 没有任何观察就别宣称「未激活」。
        assert!(!details(&report).contains("activated = false"));
    }

    #[test]
    fn empty_paths_list_is_reported_as_unverifiable_not_as_missing_shims() {
        let report = detect(facts(
            Some("pwsh"),
            Some(false),
            Some(true),
            Some(r"C:\mise\shims"),
            &[],
        ));
        assert_eq!(report.mode, ShellMode::ShimsOnly);
        assert!(details(&report).contains("没有报告 paths 列表"));
    }

    #[test]
    fn profile_hook_without_process_activation_concludes_activated() {
        let hook = ShellProfileHook {
            file: "~/.zshrc".to_string(),
            line: 96,
            command: "eval \"$(/usr/local/bin/mise activate zsh)\"".to_string(),
        };
        let report = detect(ShellFacts {
            shell_name: Some("/bin/zsh"),
            activated: Some(false),
            shims_on_path: Some(false),
            shims_dir: Some("/home/dev/.local/share/mise/shims"),
            paths: &["/usr/bin".to_string()],
            profile_hook: Some(&hook),
        });
        assert_eq!(report.mode, ShellMode::Activated);
        assert!(kinds(&report).contains(&ShellEvidenceKind::Profile));
        let text = details(&report);
        assert!(text.contains("本应用进程没有继承"));
        assert!(text.contains("~/.zshrc 第 96 行"));
        assert!(text.contains("打开终端会启用 mise"));
    }

    #[test]
    fn profile_hook_also_wins_over_shims_conflict() {
        let hook = ShellProfileHook {
            file: "~/.zshrc".to_string(),
            line: 1,
            command: "eval \"$(mise activate zsh)\"".to_string(),
        };
        let report = detect(ShellFacts {
            shell_name: Some("zsh"),
            activated: Some(false),
            shims_on_path: Some(true),
            shims_dir: Some("/home/dev/.local/share/mise/shims"),
            paths: &["/usr/bin".to_string()],
            profile_hook: Some(&hook),
        });
        assert_eq!(report.mode, ShellMode::Activated);
    }

    #[test]
    fn profile_hook_matches_uncommented_activation_lines_only() {
        assert_eq!(
            find_hook_in_text(
                "# eval \"$(mise activate zsh)\"\neval \"$(/usr/local/bin/mise activate zsh)\"\n"
            ),
            Some((
                2,
                "eval \"$(/usr/local/bin/mise activate zsh)\"".to_string()
            ))
        );
        assert_eq!(
            find_hook_in_text("mise activate fish | source"),
            Some((1, "mise activate fish | source".to_string()))
        );
        assert_eq!(
            find_hook_in_text("  mise   activate   pwsh  "),
            Some((1, "mise   activate   pwsh".to_string()))
        );
        assert_eq!(find_hook_in_text("# mise activate zsh\n"), None);
        assert_eq!(
            find_hook_in_text("mise install node@24\nmise activated\n"),
            None
        );
        assert_eq!(find_hook_in_text("echo \"not activated\"\n"), None);
    }

    #[test]
    fn profile_scan_follows_shell_hint_and_ignores_other_shells() {
        let home =
            std::env::temp_dir().join(format!("mise-ui-profile-scan-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(
            home.join(".zshrc"),
            "# mise 多版本\nif [ -x /usr/local/bin/mise ]; then\n    eval \"$(/usr/local/bin/mise activate zsh)\"\nfi\n",
        )
        .unwrap();
        std::fs::write(home.join(".bashrc"), "mise activate bash\n").unwrap();

        let zsh = find_profile_hook_in(&home, Some("/bin/zsh")).expect("zsh hook");
        assert_eq!(zsh.file, "~/.zshrc");
        assert_eq!(zsh.line, 3);
        assert!(zsh.command.contains("mise activate zsh"));

        let bash = find_profile_hook_in(&home, Some("bash")).expect("bash hook");
        assert_eq!(bash.file, "~/.bashrc");
        assert_eq!(bash.line, 1);

        // 指定 shell 时只扫该 shell 的启动文件，不拿别的 shell 的配置当结论。
        std::fs::remove_file(home.join(".bashrc")).unwrap();
        assert_eq!(find_profile_hook_in(&home, Some("bash")), None);

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn missing_shell_hint_scans_common_shells() {
        let home =
            std::env::temp_dir().join(format!("mise-ui-profile-fallback-{}", std::process::id()));
        std::fs::create_dir_all(home.join(".config").join("fish")).unwrap();
        std::fs::write(
            home.join(".config").join("fish").join("config.fish"),
            "mise activate fish | source\n",
        )
        .unwrap();
        let hook = find_profile_hook_in(&home, None).expect("fish hook");
        assert_eq!(hook.file, "~/.config/fish/config.fish");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn profile_hook_matches_activation_lines_with_quoted_mise_path() {
        // 常见写法：mise 路径带引号，activate 与 mise 之间隔着收引号。
        let quoted = r#"    eval "$("$HOME/.local/bin/mise" activate zsh)""#;
        assert_eq!(
            find_hook_in_text(quoted),
            Some((1, quoted.trim().to_string()))
        );
        assert_eq!(
            find_hook_in_text("eval \"$('mise' activate bash)\""),
            Some((1, "eval \"$('mise' activate bash)\"".to_string()))
        );
        assert_eq!(
            find_hook_in_text("eval \"$(`mise` activate fish)\""),
            Some((1, "eval \"$(`mise` activate fish)\"".to_string()))
        );
        // 引号补判不能把别的词误认成 activate。
        assert_eq!(find_hook_in_text("mise \"install\" node@24"), None);
    }

    #[test]
    fn contains_shims_path_requires_mise_shims_and_path_together() {
        assert!(contains_shims_path(
            "export PATH=\"$HOME/.local/share/mise/shims:$PATH\""
        ));
        assert!(contains_shims_path(
            "fish_add_path ~/.local/share/mise/shims"
        ));
        assert!(contains_shims_path(
            "$env:PATH = \"$env:PATH;$env:USERPROFILE\\AppData\\Local\\mise\\shims\""
        ));
        // 没有 PATH 的行不构成证据。
        assert!(!contains_shims_path("cd ~/.local/share/mise/shims"));
        assert!(!contains_shims_path("mise reshim"));
        assert!(!contains_shims_path("eval \"$(mise activate zsh)\""));
    }

    #[test]
    fn profile_scan_finds_shims_path_export_for_shims_only_users() {
        let home = std::env::temp_dir().join(format!("mise-ui-shims-path-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(
            home.join(".zshrc"),
            "# mise\nif [ -x \"$HOME/.local/bin/mise\" ]; then\n    export PATH=\"$HOME/.local/share/mise/shims:$PATH\"\n    eval \"$(:)\"\nfi\n",
        )
        .unwrap();
        let found = find_profile_shims_path_in(&home, Some("/bin/zsh")).expect("shims line");
        assert_eq!(found.file, "~/.zshrc");
        assert_eq!(found.line, 3);
        assert!(found.command.contains("mise/shims"));
        // 没有这类行时返回 None，不给误报留空间。
        std::fs::write(home.join(".zshrc"), "export EDITOR=vim\n").unwrap();
        assert_eq!(find_profile_shims_path_in(&home, Some("/bin/zsh")), None);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn resolve_shell_fields_marks_shims_only_when_profile_exports_shims_path() {
        let shims_line = ShellProfileHook {
            file: "~/.zshrc".to_string(),
            line: 53,
            command: "export PATH=\"$HOME/.local/share/mise/shims:$PATH\"".to_string(),
        };
        let mut info = minimal_gui_info();
        resolve_shell_fields_with_profile(&mut info, None, Some(&shims_line));
        // 仅 shims 模式：shims_on_path 补 true，activated 保持 doctor 观察到的 false。
        assert!(info.shims_on_path);
        assert!(!info.activated);
    }

    #[test]
    fn resolve_shell_fields_still_prefers_activate_hook_over_shims_line() {
        let hook = ShellProfileHook {
            file: "~/.zshrc".to_string(),
            line: 55,
            command: "eval \"$('$HOME/.local/bin/mise' activate zsh)\"".to_string(),
        };
        let shims_line = ShellProfileHook {
            file: "~/.zshrc".to_string(),
            line: 53,
            command: "export PATH=\"$HOME/.local/share/mise/shims:$PATH\"".to_string(),
        };
        let mut info = minimal_gui_info();
        resolve_shell_fields_with_profile(&mut info, Some(&hook), Some(&shims_line));
        assert!(info.activated);
        assert!(info.shims_on_path);
    }

    /// 构造 GUI 进程环境下的 MiseInfo（doctor 观察到未激活、shims 不在进程 PATH）。
    fn minimal_gui_info() -> crate::MiseInfo {
        crate::MiseInfo {
            binary_path: "/Users/dev/.local/bin/mise".to_string(),
            version: "2026.12.22 macos-x64".to_string(),
            platform: Some("macos-x64".to_string()),
            install_method: crate::InstallMethod::Standalone,
            self_update_available: false,
            data_dir: None,
            config_dir: None,
            cache_dir: None,
            shims_dir: None,
            shell: Some("/bin/zsh".to_string()),
            shims_on_path: false,
            activated: false,
            config_files: vec![],
            ignored_config_files: vec![],
            warnings: vec![],
        }
    }

    #[test]
    fn resolve_shell_fields_fills_info_when_terminal_is_configured() {
        let hook = ShellProfileHook {
            file: "~/.zshrc".to_string(),
            line: 96,
            command: "eval \"$(mise activate zsh)\"".to_string(),
        };
        let mut info = crate::MiseInfo {
            binary_path: "/usr/local/bin/mise".to_string(),
            version: "2026.12.19 macos-x64".to_string(),
            platform: Some("macos-x64".to_string()),
            install_method: crate::InstallMethod::Homebrew,
            self_update_available: false,
            data_dir: None,
            config_dir: None,
            cache_dir: None,
            shims_dir: None,
            shell: Some("/bin/zsh".to_string()),
            shims_on_path: false,
            activated: false,
            config_files: vec![],
            ignored_config_files: vec![],
            warnings: vec![],
        };
        apply_shell_fields(&mut info, Some(&hook));
        assert!(info.activated);
        assert!(info.shims_on_path);

        let mut not_configured = info.clone();
        not_configured.activated = false;
        not_configured.shims_on_path = false;
        apply_shell_fields(&mut not_configured, None);
        assert!(!not_configured.activated);
        assert!(!not_configured.shims_on_path);
    }
}
