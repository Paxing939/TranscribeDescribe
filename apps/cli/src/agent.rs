//! Summary by a coding agent CLI (Claude Code, Cursor) in the call folder (D-012).
//!
//! The task goes into a file in the call folder and the agent gets a one-line prompt pointing at it:
//! no multi-line arguments, which `.cmd` launchers (cursor-agent) cannot take safely.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result, bail};
use callscribe_core::config::{Agent, Summarizer};

pub const TASK_FILE: &str = ".callscribe-task.md";

pub fn display_name(s: Summarizer) -> &'static str {
    match s {
        Summarizer::Llm => "LLM",
        Summarizer::Claude => "Claude Code",
        Summarizer::Cursor => "Cursor",
    }
}

/// Find the agent executable: a full path, PATH (with .exe/.cmd/.bat), then the usual install folders.
pub fn resolve(command: &str) -> Option<PathBuf> {
    let p = Path::new(command);
    if p.components().count() > 1 {
        return p.is_file().then(|| p.to_path_buf());
    }
    let exts = ["", ".exe", ".cmd", ".bat"];
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|v| std::env::split_paths(&v).collect())
        .unwrap_or_default();
    if let Some(h) = std::env::var_os("USERPROFILE") {
        dirs.push(Path::new(&h).join(".local").join("bin"));
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(Path::new(&l).join("cursor-agent"));
    }
    if let Some(a) = std::env::var_os("APPDATA") {
        dirs.push(Path::new(&a).join("npm"));
    }
    for d in dirs {
        for e in exts {
            let f = d.join(format!("{command}{e}"));
            // On Windows an extensionless file next to an npm `.cmd` launcher is a shell script, not an executable.
            if f.is_file() && (cfg!(not(windows)) || !e.is_empty()) {
                return Some(f);
            }
        }
    }
    None
}

/// Run the agent in `dir` with `task` and return the title from the first `# ` line of `summary.md`.
pub fn summarize(cfg: &Agent, which: Summarizer, dir: &Path, task: &str, log_dir: &Path) -> Result<Option<String>> {
    let (command, args) = cfg.command(which).context("не агент")?;
    let name = display_name(which);
    let exe = resolve(command).with_context(|| {
        format!("{name}: команда «{command}» не найдена — установи CLI или укажи полный путь в [agent] конфига")
    })?;
    let summary = dir.join("summary.md");
    let before = std::fs::metadata(&summary).and_then(|m| m.modified()).ok();
    let task_path = dir.join(TASK_FILE);
    callscribe_core::pipeline::meta::write_text_atomic(&task_path, task)?;

    std::fs::create_dir_all(log_dir)?;
    let out = std::fs::File::create(log_dir.join("agent.out.txt"))?;
    let err = std::fs::File::create(log_dir.join("agent.err.txt"))?;
    let mut cmd = Command::new(&exe);
    cmd.args(args)
        .arg(format!(
            "Выполни задачу из файла {TASK_FILE} в текущей папке (папка звонка). Кроме summary.md ничего не меняй."
        ))
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    tracing::info!("саммари через {name}: {}", exe.display());
    let started = SystemTime::now();
    let mut child = cmd.spawn().with_context(|| format!("запуск {}", exe.display()))?;
    let deadline = Instant::now() + Duration::from_secs_f64(cfg.timeout_min.max(1.0) * 60.0);
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&task_path);
            bail!("{name} не уложился в {} мин", cfg.timeout_min);
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    let _ = std::fs::remove_file(&task_path);

    let written = std::fs::metadata(&summary)
        .and_then(|m| m.modified())
        .is_ok_and(|t| t >= started && Some(t) != before);
    if !written {
        let tail = |f: &str| {
            std::fs::read_to_string(log_dir.join(f))
                .unwrap_or_default()
                .lines()
                .filter(|l| !l.trim().is_empty())
                .last()
                .unwrap_or("")
                .to_string()
        };
        let reason = [tail("agent.err.txt"), tail("agent.out.txt")]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or_default();
        bail!("{name} не записал summary.md (код {}): {reason}", status.code().unwrap_or(-1));
    }
    let md = std::fs::read_to_string(&summary)?;
    Ok(title_of(&md))
}

/// First `# ` heading of the summary.
pub fn title_of(md: &str) -> Option<String> {
    md.lines()
        .map(str::trim)
        .find_map(|l| l.strip_prefix("# "))
        .map(|t| t.trim().trim_matches(['«', '»', '"']).to_string())
        .filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_from_heading() {
        assert_eq!(title_of("\n# Планинг по SAS\n\ntext").as_deref(), Some("Планинг по SAS"));
        assert_eq!(title_of("## Кратко\n"), None);
    }
}
