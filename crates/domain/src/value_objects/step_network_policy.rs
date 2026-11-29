use crate::traits::NetworkCommandClassifier;

/// Evaluates a step's script against the network policy.
///
/// The policy rule lives in the domain; the knowledge of which commands touch
/// the network is provided by an injected [`NetworkCommandClassifier`], keeping
/// the domain agnostic of concrete tooling.
pub struct StepNetworkPolicy {
    script: String,
}

impl StepNetworkPolicy {
    pub fn new(script: &str) -> Self {
        Self {
            script: script.to_ascii_lowercase(),
        }
    }

    pub fn network_access_reason(
        &self,
        classifier: &dyn NetworkCommandClassifier,
    ) -> Option<&'static str> {
        self.http_request_block_reason(classifier)
            .or_else(|| self.network_command_block_reason(classifier))
    }

    fn http_request_block_reason(
        &self,
        classifier: &dyn NetworkCommandClassifier,
    ) -> Option<&'static str> {
        (classifier.issues_http_request(&self.script)
            && !classifier.is_read_only_http_request(&self.script))
        .then_some("network access is disabled; the step would send an HTTP request")
    }

    fn network_command_block_reason(
        &self,
        classifier: &dyn NetworkCommandClassifier,
    ) -> Option<&'static str> {
        (classifier.uses_network_command(&self.script)
            && !classifier.is_read_only_http_request(&self.script))
        .then_some("network access is disabled; the step would use a network command")
    }

    pub fn network_policy_violation(
        &self,
        classifier: &dyn NetworkCommandClassifier,
    ) -> Option<&'static str> {
        classifier
            .mutates_remote_environment(&self.script)
            .then_some("network operation blocked; the step would modify a remote environment")
    }
}

#[cfg(test)]
#[path = "tests/fake_classifier.rs"]
mod fake_classifier;

#[cfg(test)]
mod tests {
    use super::{fake_classifier::FakeClassifier, *};

    #[test]
    fn package_registry_access_is_allowed_when_it_is_the_only_network_use() {
        let policy = StepNetworkPolicy::new("Apt Install Curl");
        let classifier = FakeClassifier {
            package_registry: true,
            ..FakeClassifier::default()
        };

        let reason = policy.network_access_reason(&classifier);

        assert_eq!(reason, None);
    }

    #[test]
    fn package_registry_access_does_not_allow_other_network_commands() {
        let policy =
            StepNetworkPolicy::new("apt-get install curl && git clone https://example.com");
        let classifier = FakeClassifier {
            package_registry: true,
            network_command: true,
            ..FakeClassifier::default()
        };

        let reason = policy.network_access_reason(&classifier);

        assert_eq!(
            reason,
            Some("network access is disabled; the step would use a network command")
        );
    }

    #[test]
    fn http_request_without_package_access_is_reported() {
        let policy = StepNetworkPolicy::new("script");
        let classifier = FakeClassifier {
            http_request: true,
            network_command: true,
            ..FakeClassifier::default()
        };

        let reason = policy.network_access_reason(&classifier);

        assert_eq!(
            reason,
            Some("network access is disabled; the step would send an HTTP request")
        );
    }

    #[test]
    fn read_only_http_request_is_allowed_without_network_permission() {
        let policy = StepNetworkPolicy::new("curl --fail --silent https://example.com");
        let classifier = FakeClassifier {
            http_request: true,
            network_command: true,
            read_only_http: true,
            ..FakeClassifier::default()
        };

        let reason = policy.network_access_reason(&classifier);

        assert_eq!(reason, None);
    }

    #[test]
    fn network_command_without_http_is_reported() {
        let policy = StepNetworkPolicy::new("script");
        let classifier = FakeClassifier {
            network_command: true,
            ..FakeClassifier::default()
        };

        let reason = policy.network_access_reason(&classifier);

        assert_eq!(
            reason,
            Some("network access is disabled; the step would use a network command")
        );
    }

    #[test]
    fn no_network_usage_reports_no_reason() {
        let policy = StepNetworkPolicy::new("script");
        let classifier = FakeClassifier::default();

        let reason = policy.network_access_reason(&classifier);

        assert_eq!(reason, None);
    }

    #[test]
    fn remote_mutation_is_a_policy_violation() {
        let policy = StepNetworkPolicy::new("remote update");
        let classifier = FakeClassifier {
            remote_mutation: true,
            ..FakeClassifier::default()
        };

        let violation = policy.network_policy_violation(&classifier);

        assert_eq!(
            violation,
            Some("network operation blocked; the step would modify a remote environment")
        );
    }

    #[test]
    fn absence_of_remote_mutation_is_no_violation() {
        let policy = StepNetworkPolicy::new("script");
        let classifier = FakeClassifier::default();

        let violation = policy.network_policy_violation(&classifier);

        assert_eq!(violation, None);
    }

    #[test]
    fn new_lowercases_the_script() {
        let policy = StepNetworkPolicy::new("HELLO");

        assert_eq!(policy.script, "hello");
    }
}
