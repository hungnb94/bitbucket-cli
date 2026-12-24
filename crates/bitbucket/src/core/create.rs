#[derive(Debug, Default)]
pub struct BranchFlags<'a> {
    pub source: Option<&'a str>,
    pub target: Option<&'a str>,
}

#[derive(Debug, PartialEq)]
pub struct Branches {
    pub source: String,
    pub target: String,
}

pub fn choose_branches(
    flags: BranchFlags,
    current_branch: impl FnOnce() -> Result<String, String>,
    default_target: impl FnOnce() -> Result<String, String>,
) -> Result<Branches, String> {
    let source = flag_or("--source", flags.source, current_branch)?;
    let target = flag_or("--target", flags.target, default_target)?;
    if source == target {
        return Err("Source and target branch must be different.".into());
    }
    Ok(Branches { source, target })
}

fn flag_or(
    name: &str,
    flag: Option<&str>,
    fallback: impl FnOnce() -> Result<String, String>,
) -> Result<String, String> {
    match flag.map(str::trim) {
        None => fallback(),
        Some("") => Err(format!("{name} branch name cannot be empty.")),
        Some(branch) => Ok(branch.to_owned()),
    }
}

pub fn default_target(branch_list: &str) -> Option<&'static str> {
    let branches: Vec<&str> = branch_list
        .lines()
        .map(|line| line.trim_start_matches(['*', '+']).trim())
        .collect();
    ["main", "master"].into_iter().find(|candidate| {
        branches.iter().any(|branch| {
            branch == candidate
                || branch
                    .strip_prefix("remotes/")
                    .is_some_and(|remote| remote.ends_with(&format!("/{candidate}")))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str) -> impl FnOnce() -> Result<String, String> {
        let name = name.to_owned();
        move || Ok(name)
    }

    fn unused() -> Result<String, String> {
        panic!("a flag was given, so git must not be asked")
    }

    #[test]
    fn flags_win_and_are_trimmed() {
        let flags = BranchFlags {
            source: Some(" dev "),
            target: Some("main"),
        };
        let branches = choose_branches(flags, unused, unused).unwrap();
        assert_eq!((&*branches.source, &*branches.target), ("dev", "main"));
    }

    #[test]
    fn same_branch_is_rejected() {
        let error = choose_branches(BranchFlags::default(), found("main"), found("main"));
        assert_eq!(
            error.unwrap_err(),
            "Source and target branch must be different."
        );
    }

    #[test]
    fn default_target_prefers_main_anywhere() {
        assert_eq!(default_target("* dev\n  main\n  master\n"), Some("main"));
        assert_eq!(
            default_target("  master\n  remotes/origin/main\n"),
            Some("main")
        );
        assert_eq!(default_target("+ master\n"), Some("master"));
        assert_eq!(
            default_target("  remotes/origin/HEAD -> origin/main\n"),
            Some("main")
        );
        assert_eq!(default_target("  feature/main\n  domain\n"), None);
        assert_eq!(default_target(""), None);
    }
}
