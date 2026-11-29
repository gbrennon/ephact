use ephact::application::{
    dtos::responses::ShowProjectBrandingInfoResponse, errors::ShowProjectBrandingInfoError,
    ports::inbound::ShowProjectBrandingInfoPort,
};

pub struct FakeShowProjectBrandingInfoPort;

impl ShowProjectBrandingInfoPort for FakeShowProjectBrandingInfoPort {
    fn execute(&self) -> Result<ShowProjectBrandingInfoResponse, ShowProjectBrandingInfoError> {
        Ok(ShowProjectBrandingInfoResponse::new(
            "ephact".to_string(),
            "Ephemeral action runner".to_string(),
            "0.1.0".to_string(),
            "shield".to_string(),
        ))
    }
}
