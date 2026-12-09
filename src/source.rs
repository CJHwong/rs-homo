//! Resolves the command-line target into a local file or an scp-style remote file.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

/// A name further than this many edits from the typed one is not a suggestion.
const MAX_SUGGESTION_DISTANCE: usize = 2;

#[derive(Debug, PartialEq)]
pub enum Source {
    Local(String),
    Remote(RemoteFile),
}

/// `[user@]host:path`, the same form `scp` accepts.
#[derive(Debug, PartialEq)]
pub struct RemoteFile {
    pub host: String,
    pub path: String,
}

impl RemoteFile {
    pub fn display_name(&self) -> String {
        format!("{}:{}", self.host, self.path)
    }
}

/// A local file always wins, so `./a:b.md` stays local. Otherwise a colon
/// before the first slash marks a remote file, as in `scp`.
pub fn resolve(target: &str) -> Result<Source, String> {
    let local = Path::new(target);
    if local.is_file() {
        return Ok(Source::Local(target.to_string()));
    }
    if local.exists() {
        return Err(format!("homo: {target}: not a regular file"));
    }
    if let Some(remote) = parse_remote(target) {
        return Ok(Source::Remote(remote));
    }
    Err(not_found_message(target))
}

fn parse_remote(target: &str) -> Option<RemoteFile> {
    let (host, path) = target.split_once(':')?;
    if host.is_empty() || path.is_empty() || host.contains('/') {
        return None;
    }
    Some(RemoteFile {
        host: host.to_string(),
        path: path.to_string(),
    })
}

fn not_found_message(target: &str) -> String {
    match suggest_similar(target) {
        Some(suggestion) => format!("homo: {target}: no such file\nDid you mean: {suggestion}?"),
        None => format!("homo: {target}: no such file"),
    }
}

/// Picks the closest file name in the same directory, ignoring case.
fn suggest_similar(target: &str) -> Option<String> {
    let typed = Path::new(target);
    let wanted = typed.file_name()?.to_str()?.to_lowercase();
    let parent = typed.parent().filter(|dir| !dir.as_os_str().is_empty());
    let directory = parent.unwrap_or(Path::new("."));

    let (_, best_name) = fs::read_dir(directory)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .map(|name| (name_distance(&wanted, &name), name))
        .filter(|(distance, _)| *distance <= MAX_SUGGESTION_DISTANCE)
        .min()?;

    let suggestion = match parent {
        Some(dir) => dir.join(best_name).display().to_string(),
        None => best_name,
    };
    Some(suggestion)
}

/// Also counts `notes` against `notes.md` as an exact match: people drop the extension.
fn name_distance(wanted_lowercase: &str, candidate: &str) -> usize {
    let candidate = candidate.to_lowercase();
    let with_extension = format!("{wanted_lowercase}.md");
    edit_distance(wanted_lowercase, &candidate).min(edit_distance(&with_extension, &candidate))
}

/// Levenshtein distance over chars, one row at a time.
fn edit_distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (row, left_char) in left.chars().enumerate() {
        let mut current = vec![row + 1];
        for (column, right_char) in right.iter().enumerate() {
            let substitution = previous[column] + usize::from(left_char != *right_char);
            let deletion = previous[column + 1] + 1;
            let insertion = current[column] + 1;
            current.push(substitution.min(deletion).min(insertion));
        }
        previous = current;
    }
    previous[right.len()]
}

/// Runs `ssh host cat path` with the terminal attached, so password and
/// passphrase prompts reach the user and ssh prints its own errors.
pub fn fetch_remote(remote: &RemoteFile) -> Result<String, String> {
    let output = Command::new("ssh")
        .arg("--")
        .arg(&remote.host)
        .arg(format!("cat -- {}", quote_remote_path(&remote.path)))
        .stdin(Stdio::inherit())
        .stderr(Stdio::inherit())
        .stdout(Stdio::piped())
        .output()
        .map_err(|error| format!("homo: cannot run ssh: {error}"))?;

    let name = remote.display_name();
    if !output.status.success() {
        return Err(format!("homo: {name}: ssh failed ({})", output.status));
    }
    String::from_utf8(output.stdout).map_err(|_| format!("homo: {name}: not valid UTF-8"))
}

/// The remote shell must still expand a leading `~/`, like `scp` does.
fn quote_remote_path(path: &str) -> String {
    match path.strip_prefix("~/") {
        Some(rest) => format!("~/{}", shell_quote(rest)),
        None => shell_quote(path),
    }
}

fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote(host: &str, path: &str) -> Option<RemoteFile> {
        Some(RemoteFile {
            host: host.to_string(),
            path: path.to_string(),
        })
    }

    #[test]
    fn test_parse_remote_accepts_scp_forms() {
        assert_eq!(parse_remote("box:notes/a.md"), remote("box", "notes/a.md"));
        assert_eq!(
            parse_remote("me@box:/abs/a.md"),
            remote("me@box", "/abs/a.md")
        );
        assert_eq!(parse_remote("me@box:~/a.md"), remote("me@box", "~/a.md"));
    }

    #[test]
    fn test_parse_remote_rejects_local_forms() {
        assert_eq!(parse_remote("a.md"), None);
        assert_eq!(parse_remote("./a:b.md"), None);
        assert_eq!(parse_remote("/abs/a:b.md"), None);
        assert_eq!(parse_remote(":a.md"), None);
        assert_eq!(parse_remote("box:"), None);
    }

    #[test]
    fn test_existing_local_file_wins_over_remote_form() {
        assert_eq!(
            resolve("Cargo.toml"),
            Ok(Source::Local("Cargo.toml".to_string()))
        );
    }

    #[test]
    fn test_directory_is_rejected() {
        assert_eq!(
            resolve("src"),
            Err("homo: src: not a regular file".to_string())
        );
    }

    #[test]
    fn test_edit_distance() {
        assert_eq!(edit_distance("", "abc"), 3);
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("readme.md", "readme.md"), 0);
    }

    #[test]
    fn test_name_distance_ignores_case_and_missing_extension() {
        assert_eq!(name_distance("readme.mx", "README.md"), 1);
        assert_eq!(name_distance("readme", "README.md"), 0);
    }

    #[test]
    fn test_typo_suggests_the_close_file() {
        assert_eq!(
            resolve("READMEE.md"),
            Err("homo: READMEE.md: no such file\nDid you mean: README.md?".to_string())
        );
        assert_eq!(
            resolve("src/mian.rs"),
            Err("homo: src/mian.rs: no such file\nDid you mean: src/main.rs?".to_string())
        );
    }

    #[test]
    fn test_far_name_gets_no_suggestion() {
        assert_eq!(
            resolve("zzzzzzzz.md"),
            Err("homo: zzzzzzzz.md: no such file".to_string())
        );
    }

    #[test]
    fn test_quote_remote_path_keeps_home_expansion() {
        assert_eq!(quote_remote_path("~/my notes.md"), "~/'my notes.md'");
        assert_eq!(quote_remote_path("/a/it's.md"), r"'/a/it'\''s.md'");
    }
}
