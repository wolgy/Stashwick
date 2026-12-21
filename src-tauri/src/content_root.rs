//! A file's content root, as IntelliJ IDEA's Copy Path From Content Root uses it.

use std::collections::HashMap;
use std::path::Path;

/// Files that make their folder a module (Maven, Gradle, sbt, Ant, npm, Cargo, Go, Python, PHP,
/// Ruby, Elixir, Dart, .NET, Swift).
const MODULE_FILES: &[&str] = &[
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "build.sbt",
    "build.xml",
    "package.json",
    "Cargo.toml",
    "go.mod",
    "pyproject.toml",
    "setup.py",
    "composer.json",
    "Gemfile",
    "mix.exs",
    "pubspec.yaml",
    "Package.swift",
];

/// Folders in `src/<set>/` that IDEA marks as source or resource roots (as `CODE_DIRS` and
/// `RESOURCE_DIRS` in sourceRoots.ts).
const SOURCE_DIRS: &[&str] = &["java", "kotlin", "scala", "groovy", "resources", "res", "assets", "proto", "antlr"];

/// Whether folder `dir` has a module file or an IDEA / .NET project file (`*.iml`, `*.csproj`).
fn has_module_file(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            MODULE_FILES.contains(&name.as_ref()) || name.ends_with(".iml") || name.ends_with(".csproj")
        })
    })
}

/// The content root of `path` (relative to the repository `root`, with `/`): the closest folder
/// above it, at most `root`, that is a module or holds the file's `src/<set>/<dir>` source root.
/// The second is a module without a build file of its own, such as a Gradle subproject set up from
/// the root project.
///
/// The result is relative to `root` with `/`, '' for the root itself. A `src` folder and the
/// folders in it don't count: a `package.json` in `src/main/resources/static` is a module's
/// resources, not a module. Read from the working tree; a file that no longer exists is fine (its
/// folders are looked at). `modules` remembers which folders are modules, as many files share
/// their folders.
pub fn content_root(root: &Path, path: &str, modules: &mut HashMap<String, bool>) -> String {
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    // the file is below `src/<set>/<dir>/` of folder `parts[..n]`
    let holds_source_root = |n: usize| n + 3 < parts.len() && parts[n] == "src" && SOURCE_DIRS.contains(&parts[n + 2]);
    // a folder (a nested repository, an untracked folder) can be a module itself
    let end = if root.join(path).is_dir() { parts.len() } else { parts.len().saturating_sub(1) };
    // the folders above the file, closest first
    for n in (1..=end).rev() {
        if parts[..n].contains(&"src") {
            continue;
        }
        let dir = parts[..n].join("/");
        if holds_source_root(n) {
            return dir;
        }
        let is_module = *modules.entry(dir.clone()).or_insert_with(|| has_module_file(&root.join(&dir)));
        if is_module {
            return dir;
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_root_is_the_closest_module_folder() {
        let d = std::env::temp_dir().join(format!("stashwick-test-roots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for f in [
            "pom.xml",
            "svc/pom.xml",
            "svc/src/main/A.java",
            "web/app.iml",
            "web/src/b.ts",
            "docs/x.md",
            "svc/src/main/resources/static/package.json",
            "svc/src/main/resources/static/app.js",
            "lib/core/src/main/java/C.java",
            "lib/core/src/build.xml",
        ] {
            let f = d.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, "").unwrap();
        }
        let mut modules = HashMap::new();
        let mut r = |p: &str| content_root(&d, p, &mut modules);
        assert_eq!(r("svc/src/main/A.java"), "svc");
        assert_eq!(r("svc/pom.xml"), "svc");
        assert_eq!(r("svc/src/gone/Deleted.java"), "svc");
        assert_eq!(r("web/src/b.ts"), "web");
        assert_eq!(r("docs/x.md"), "");
        assert_eq!(r("svc/src/main/resources/static/app.js"), "svc");
        assert_eq!(r("pom.xml"), "");
        assert_eq!(r("lib/core/src/main/java/C.java"), "lib/core"); // no build file of its own
        assert_eq!(r("lib/src/lib/x.ts"), ""); // not a source root layout
        assert_eq!(r("svc/"), "svc"); // a module folder is its own content root
        assert_eq!(r("docs"), "");
        let _ = std::fs::remove_dir_all(&d);
    }
}
