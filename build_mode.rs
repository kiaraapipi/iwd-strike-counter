// Règle Rust partagée par le script de build et les tests du binaire.
// Le script Fedora reprend la même allowlist en Bash.
// Une source sans branche explicitement éligible doit rester en mode release.
#![allow(dead_code)]

pub fn branch_from_ref(reference: &str) -> Option<&str> {
    reference.strip_prefix("refs/heads/")
}

pub fn branch_allows_total_edit(branch: &str) -> bool {
    if branch == "develop" {
        return true;
    }
    let Some(suffix) = branch.strip_prefix("feature/") else {
        return false;
    };
    !suffix.is_empty()
        && !suffix.starts_with('/')
        && !suffix.ends_with('/')
        && !suffix.contains("//")
        && !suffix.chars().any(char::is_whitespace)
        && suffix
            .split('/')
            .all(|component| !component.is_empty() && component != "." && component != "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_develop_and_nonempty_feature_branches_are_allowed() {
        for branch in [
            "develop",
            "feature/badges",
            "feature/v2-lan-network",
            "feature/a.b",
        ] {
            assert!(branch_allows_total_edit(branch), "refusé : {branch}");
        }
        for branch in [
            "",
            "main",
            "release/0.3",
            "release/",
            "hotfix/0.3.1",
            "feature",
            "feature/",
            "feature//badges",
            "feature/badges/",
            "feature/./badges",
            "feature/../main",
            "feature/bad ges",
            "refs/heads/feature/badges",
            " develop",
            "develop ",
        ] {
            assert!(!branch_allows_total_edit(branch), "accepté : {branch}");
        }
    }

    #[test]
    fn only_head_refs_are_converted_to_branch_names() {
        assert_eq!(
            branch_from_ref("refs/heads/feature/badges"),
            Some("feature/badges")
        );
        assert_eq!(branch_from_ref("refs/pull/42/merge"), None);
        assert_eq!(branch_from_ref("feature/badges"), None);
    }
}
