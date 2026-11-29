use ephact::application::{
    dtos::{requests::DiscoverRunInputsRequest, responses::RunInputDeclarationResponse},
    errors::DiscoverRunInputsError,
    ports::outbound::RunInputsDiscovererPort,
};

pub struct DiscoverInputsFake {
    declarations: Vec<RunInputDeclarationResponse>,
}

impl DiscoverInputsFake {
    pub fn new(declarations: Vec<RunInputDeclarationResponse>) -> Self {
        Self { declarations }
    }
}
impl RunInputsDiscovererPort for DiscoverInputsFake {
    fn discover(
        &self,
        _request: DiscoverRunInputsRequest,
    ) -> Result<Vec<RunInputDeclarationResponse>, DiscoverRunInputsError> {
        Ok(self.declarations.clone())
    }
}
