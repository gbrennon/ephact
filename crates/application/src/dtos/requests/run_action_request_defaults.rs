use std::collections::HashMap;

/// Adds runner defaults to an action request and mirrors them in its expression context.
pub trait RunActionRequestDefaults {
    fn with_default_environment(self, defaults: HashMap<String, String>) -> Self;
}
