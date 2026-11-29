use crate::traits::NetworkCommandClassifier;

#[derive(Default)]
pub struct FakeClassifier {
    pub package_registry: bool,
    pub http_request: bool,
    pub network_command: bool,
    pub read_only_http: bool,
    pub remote_mutation: bool,
}

impl NetworkCommandClassifier for FakeClassifier {
    fn accesses_package_registry(&self, _script: &str) -> bool {
        self.package_registry
    }

    fn issues_http_request(&self, _script: &str) -> bool {
        self.http_request
    }

    fn uses_network_command(&self, _script: &str) -> bool {
        self.network_command
    }

    fn is_read_only_http_request(&self, _script: &str) -> bool {
        self.read_only_http
    }

    fn mutates_remote_environment(&self, _script: &str) -> bool {
        self.remote_mutation
    }
}
