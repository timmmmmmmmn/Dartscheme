use std::time::Duration;

const UA: &str = "Dartscheme/1.0 (https://github.com/timmmmmmmmn/Dartscheme)";

pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .user_agent(UA)
        .build()
}
