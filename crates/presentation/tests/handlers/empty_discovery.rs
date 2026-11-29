use ephact::application::{
    dtos::requests::DiscoverRunInputsRequest, errors::DiscoverRunInputsError,
    ports::outbound::RunInputsDiscovererPort,
};

pub struct EmptyDiscovery;

impl RunInputsDiscovererPort for EmptyDiscovery {
    fn discover(
        &self,
        _request: DiscoverRunInputsRequest,
    ) -> Result<
        Vec<ephact::application::dtos::responses::RunInputDeclarationResponse>,
        DiscoverRunInputsError,
    > {
        Ok(Vec::new())
    }
}
