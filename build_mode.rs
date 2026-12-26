// Règle Rust partagée par le script de build et les tests du binaire.
// Les scripts Fedora reprennent la même allowlist en Bash.
// Une source sans branche explicitement éligible doit rester en mode release.
#![allow(dead_code)]

pub fn branch_from_ref(reference: &str) -> Option<&str> {
    reference.strip_prefix("refs/heads/")
}

fn valid_prefixed_branch(branch: &str, prefix: &str) -> bool {
    let Some(suffix) = branch.strip_prefix(prefix) else {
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

pub fn branch_allows_total_edit(branch: &str) -> bool {
    branch == "develop"
        || valid_prefixed_branch(branch, "feature/")
        || valid_prefixed_branch(branch, "release/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_develop_feature_and_release_branches_are_allowed() {
        for branch in [
            "develop",
            "feature/badges",
            "feature/v2-lan-network",
            "feature/a.b",
            "release/V1",
            "release/1.0",
            "release/candidate/1.0",
        ] {
            assert!(branch_allows_total_edit(branch), "refusé : {branch}");
        }
        for branch in [
            "",
            "main",
            "master",
            "release/",
            "release//V1",
            "release/V1/",
            "release/./V1",
            "release/../main",
            "release/V 1",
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
        assert_eq!(branch_from_ref("refs/heads/release/V1"), Some("release/V1"));
        assert_eq!(branch_from_ref("refs/pull/42/merge"), None);
        assert_eq!(branch_from_ref("feature/badges"), None);
    }
}
