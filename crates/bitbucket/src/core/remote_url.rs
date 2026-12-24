use regex_lite::Regex;

const HTTPS: &str = r"^https?://(?:[^@]+@)?bitbucket\.org/([^/]+)/([^/]+?)(?:\.git)?$";
const SSH: &str = r"^git@(?:\w[\w.-]*\.)?bitbucket\.org:([^/]+)/([^/]+?)(?:\.git)?$";

#[derive(Clone, Debug, PartialEq)]
pub struct Repository {
    pub workspace: String,
    pub repo: String,
}

pub fn parse(url: &str) -> Option<Repository> {
    [HTTPS, SSH].iter().find_map(|pattern| {
        let captures = Regex::new(pattern)
            .expect("the remote patterns are valid")
            .captures(url)?;
        Some(Repository {
            workspace: captures[1].to_owned(),
            repo: captures[2].to_owned(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_https_and_ssh() {
        for url in [
            "https://bitbucket.org/acme/shop.git",
            "https://me@bitbucket.org/acme/shop",
            "git@bitbucket.org:acme/shop.git",
            "git@work.bitbucket.org:acme/shop",
        ] {
            let found = parse(url).unwrap();
            assert_eq!((&*found.workspace, &*found.repo), ("acme", "shop"), "{url}");
        }
    }

    #[test]
    fn keeps_dots_in_the_repository_name() {
        assert_eq!(
            parse("git@bitbucket.org:acme/shop.io.git").unwrap().repo,
            "shop.io"
        );
    }

    #[test]
    fn rejects_other_hosts_and_shapes() {
        for url in [
            "git@github.com:acme/shop.git",
            "https://bitbucket.org/acme",
            "https://bitbucket.org/acme/shop/extra",
            "https://notbitbucket.org/acme/shop",
            "git@notbitbucket.org:acme/shop",
            "",
        ] {
            assert_eq!(parse(url), None, "{url}");
        }
    }
}
