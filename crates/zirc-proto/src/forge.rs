//! Pages on a repository's forge, from the repository's web address that commits, pushes and
//! CI's events carry (`repo`, such as `https://github.com/zircapp/monorepo`): what a landing's
//! card links its branch and commit to ([`crate::ci::landing_card`]), and zirc-chat a row's.

/// A commit's page: `<repo>/commit/<sha>`, `/-/commit/` on GitLab.
#[must_use]
pub fn commit_link(repo: &str, sha: &str) -> String {
    format!(
        "{}/{}commit/{sha}",
        repo.trim_end_matches('/'),
        gitlab(repo)
    )
}

/// A branch's page: `<repo>/tree/<branch>`, `/-/tree/` on GitLab.
#[must_use]
pub fn branch_link(repo: &str, branch: &str) -> String {
    format!(
        "{}/{}tree/{branch}",
        repo.trim_end_matches('/'),
        gitlab(repo)
    )
}

/// GitLab's pages sit under `/-/`.
fn gitlab(repo: &str) -> &'static str {
    let host = repo
        .split_once("://")
        .map_or(repo, |(_, rest)| rest)
        .split('/')
        .next()
        .unwrap_or_default();
    if host == "gitlab.com" || host.starts_with("gitlab.") {
        "-/"
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forges_pages_for_a_commit_and_a_branch() {
        assert_eq!(
            commit_link("https://github.com/zircapp/monorepo", "abc1234"),
            "https://github.com/zircapp/monorepo/commit/abc1234"
        );
        assert_eq!(
            branch_link("https://gitlab.com/zirc/api/", "fix-login"),
            "https://gitlab.com/zirc/api/-/tree/fix-login"
        );
    }
}
