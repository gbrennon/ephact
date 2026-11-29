use std::sync::Arc;

use ephact_infrastructure::{
    application::ports::outbound::{DomainEventHandlerPort, DomainEventPublisherPort},
    domain::messages::events::Event,
    logging::FailureLogHandler,
};

pub struct HandlingEvents {
    pub handler: Arc<FailureLogHandler>,
}

impl DomainEventPublisherPort for HandlingEvents {
    fn publish(&self, event: Event) {
        self.handler.handle(&event);
    }
}
