use crate::config::Config;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestDecision {
    RunImmediately,
    AskOwnerForApproval,
    Reject,
}

pub fn decide(config: &Config, requester_id: u64) -> RequestDecision {
    if config.is_trusted(requester_id) {
        RequestDecision::RunImmediately
    } else if config.approval.enabled {
        RequestDecision::AskOwnerForApproval
    } else {
        RequestDecision::Reject
    }
}
