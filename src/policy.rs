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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ApprovalConfig, Config, DiscordConfig, PiConfig};

    fn config(owner_id: u64, trusted: Vec<u64>, approval_enabled: bool) -> Config {
        Config {
            discord_token: String::new(),
            discord: DiscordConfig {
                owner_id,
                trusted_users: trusted,
                ..DiscordConfig::default()
            },
            approval: ApprovalConfig {
                enabled: approval_enabled,
            },
            pi: PiConfig::default(),
        }
    }

    #[test]
    fn owner_runs_immediately() {
        let config = config(1, vec![], false);
        assert_eq!(decide(&config, 1), RequestDecision::RunImmediately);
    }

    #[test]
    fn trusted_user_runs_immediately() {
        let config = config(1, vec![2], false);
        assert_eq!(decide(&config, 2), RequestDecision::RunImmediately);
    }

    #[test]
    fn untrusted_rejected_when_approval_disabled() {
        let config = config(1, vec![2], false);
        assert_eq!(decide(&config, 3), RequestDecision::Reject);
    }

    #[test]
    fn untrusted_asks_for_approval_when_enabled() {
        let config = config(1, vec![2], true);
        assert_eq!(decide(&config, 3), RequestDecision::AskOwnerForApproval);
    }

    #[test]
    fn trusted_user_bypasses_approval() {
        let config = config(1, vec![2], true);
        assert_eq!(decide(&config, 2), RequestDecision::RunImmediately);
    }
}
