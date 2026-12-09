// Where a name from the page or the model may lead inside the chosen folder. Two checks,
// because either alone lets something through: the component filter refuses `..` and
// drive letters before they are joined, and resolving the result refuses a link or
// junction that points out of the folder after the join looked innocent.

use std::fs;
use std::path::{Component, Path, PathBuf};

// The name joined to the folder a component at a time, or nothing if any part climbs out
// or starts again from a root. A `.` names the folder it stands in and adds nothing.
fn joined(root: &Path, name: &str) -> Option<PathBuf> {
    let mut full = root.to_path_buf();
    for part in Path::new(name).components() {
        match part {
            Component::Normal(p) => full.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(full)
}

// The joined path resolved, if it still lies under the folder resolved.
fn resolved_within(root: &Path, full: &Path) -> Option<PathBuf> {
    let real = fs::canonicalize(full).ok()?;
    let base = fs::canonicalize(root).ok()?;
    real.starts_with(&base).then_some(real)
}

// A file inside the chosen folder, or nothing.
pub(crate) fn inside(root: &Path, path: &str) -> Option<PathBuf> {
    let full = joined(root, path)?;
    if !full.is_file() {
        return None;
    }
    resolved_within(root, &full)
}

// A project is named by its folder under the root, and the root itself by the empty
// string. A name that climbs out of the root cannot become a shell's cwd.
pub(crate) fn project_dir(root: &Path, key: &str) -> Option<PathBuf> {
    let full = joined(root, key)?;
    if !full.is_dir() {
        return None;
    }
    // The joined path, not the resolved one. Windows resolves to an extended-length
    // form, and a shell started there prints that whole prefix in its prompt.
    resolved_within(root, &full).map(|_| full)
}

// A repository's own workings, left out wherever they are found.
pub(crate) const VCS: &[&str] = &[".git", ".hg", ".svn"];

// Whether any part of a path is a repository's own workings. Windows drops trailing dots
// and spaces from a name, so `.git.` is `.git`.
fn in_workings(path: &Path) -> bool {
    path.components().any(|c| {
        let name = c.as_os_str().to_string_lossy();
        let name = name.trim_end_matches(['.', ' ']);
        VCS.iter().any(|v| name.eq_ignore_ascii_case(v))
    })
}

// A path the model named, checked the way a served file is: only plain names joined one
// at a time, nothing inside a repository's own workings, and once resolved — through any
// link or junction — still under the folder. A file that does not exist yet is checked by
// the nearest folder above it that does.
pub(crate) fn within(root: &Path, path: &str) -> Result<PathBuf, String> {
    let full = joined(root, path.trim_matches('/'))
        .ok_or_else(|| format!("`{path}` leaves the folder."))?;
    if in_workings(full.strip_prefix(root).unwrap_or(&full)) {
        return Err(format!("`{path}` is inside a repository's own workings."));
    }
    let base = fs::canonicalize(root).map_err(|e| e.to_string())?;
    // The nearest part that is there, link or not: a link that leads nowhere is still a
    // link, and writing through it would land wherever it points.
    let mut probe = full.clone();
    while fs::symlink_metadata(&probe).is_err() {
        if !probe.pop() {
            return Err(format!("`{path}` leaves the folder."));
        }
    }
    let real = fs::canonicalize(&probe).map_err(|_| format!("`{path}` leads nowhere."))?;
    let Ok(inner) = real.strip_prefix(&base) else {
        return Err(format!("`{path}` leaves the folder."));
    };
    // Resolved, a short name like `GIT~1` shows what it is.
    if in_workings(inner) {
        return Err(format!("`{path}` is inside a repository's own workings."));
    }
    Ok(full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_may_not_leave_the_folder() {
        let root = std::env::temp_dir().join("refdex-inside-test");
        let deep = root.join("one");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("a.md"), "x").unwrap();
        std::fs::write(std::env::temp_dir().join("refdex-outside.md"), "x").unwrap();

        assert!(inside(&root, "one/a.md").is_some());
        assert!(inside(&root, "../refdex-outside.md").is_none());
        assert!(inside(&root, "one/../../refdex-outside.md").is_none());
        assert!(inside(&root, "/one/a.md").is_none());
        assert!(inside(&root, "one/missing.md").is_none());
        assert!(inside(&root, "one").is_none());

        std::fs::remove_dir_all(&root).ok();
        std::fs::remove_file(std::env::temp_dir().join("refdex-outside.md")).ok();
    }

    #[test]
    fn a_project_is_a_folder_under_the_root_and_named_as_joined() {
        let root = std::env::temp_dir().join("refdex-project-test");
        std::fs::create_dir_all(root.join("one").join("two")).unwrap();
        std::fs::write(root.join("one").join("a.md"), "x").unwrap();

        assert_eq!(project_dir(&root, ""), Some(root.clone()));
        assert_eq!(
            project_dir(&root, "one/two"),
            Some(root.join("one").join("two"))
        );
        assert!(project_dir(&root, "one/a.md").is_none());
        assert!(project_dir(&root, "missing").is_none());
        assert!(project_dir(&root, "..").is_none());
        assert!(project_dir(&root, "one/../..").is_none());
        assert!(project_dir(&root, "/one").is_none());

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_tool_path_stays_in_the_folder_and_out_of_the_repository() {
        let root = std::env::temp_dir().join(format!("refdex-within-{}", std::process::id()));
        fs::create_dir_all(root.join("docs")).unwrap();
        assert!(within(&root, "docs/new/file.md").is_ok());
        assert!(within(&root, "").is_ok());
        assert!(within(&root, ".").is_ok());
        assert!(within(&root, "./docs").is_ok());
        assert!(within(&root, "../outside.md").is_err());
        assert!(within(&root, "docs/../../outside.md").is_err());
        assert!(within(&root, "C:/Windows/win.ini").is_err());
        assert!(within(&root, ".git/config").is_err());
        assert!(within(&root, "sub/.GIT/HEAD").is_err());
        assert!(within(&root, ".git./config").is_err());
        assert!(within(&root, ".git /config").is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
