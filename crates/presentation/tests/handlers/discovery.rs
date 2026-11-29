use ephact::application::{
    dtos::{
        requests::DiscoverRunInputsRequest,
        responses::{RunInputDeclarationResponse, RunInputSourceResponse},
    },
    errors::DiscoverRunInputsError,
    ports::outbound::RunInputsDiscovererPort,
};

pub struct Discovery;

impl RunInputsDiscovererPort for Discovery {
    fn discover(
        &self,
        _request: DiscoverRunInputsRequest,
    ) -> Result<Vec<RunInputDeclarationResponse>, DiscoverRunInputsError> {
        Ok(vec![RunInputDeclarationResponse::new(
            "environment".to_owned(),
            RunInputSourceResponse::Action("./actions/deploy".to_owned()),
            None,
            true,
            None,
        )])
    }
}
