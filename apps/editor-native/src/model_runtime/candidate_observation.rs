use std::time::Duration;

use serde_json::Value;

pub const BODY_CANDIDATE_INPUT_CHARS: usize = 12_000;
pub const BODY_CANDIDATE_TIME_LIMIT: Duration = Duration::from_secs(120);
pub const BODY_CANDIDATE_OUTPUT_TOKENS_PER_CALL: u32 = 2048;

/// Sum of the requested output limits, independent of reported usage or billing.
pub fn body_candidate_output_token_limit(rounds: usize) -> Option<u32> {
    (2..=3).contains(&rounds).then(|| (rounds as u32) * BODY_CANDIDATE_OUTPUT_TOKENS_PER_CALL)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateRunEnd {
    InvalidCallCount,
    InputLimit,
    TimeLimit,
}

pub fn check_candidate_input(rounds: usize, prompt: &str) -> Result<(), CandidateRunEnd> {
    if body_candidate_output_token_limit(rounds).is_none() {
        return Err(CandidateRunEnd::InvalidCallCount);
    }
    if prompt.chars().count() > BODY_CANDIDATE_INPUT_CHARS / rounds {
        return Err(CandidateRunEnd::InputLimit);
    }
    Ok(())
}

pub fn remaining_candidate_time(elapsed: Duration) -> Result<Duration, CandidateRunEnd> {
    BODY_CANDIDATE_TIME_LIMIT.checked_sub(elapsed)
        .filter(|remaining| !remaining.is_zero())
        .ok_or(CandidateRunEnd::TimeLimit)
}

/// Provider-reported counts only. Neither outcome text nor diagnostic payloads are retained here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenAiUsage {
    Missing,
    Malformed,
    Reported { input_tokens: u64, output_tokens: u64 },
}

impl OpenAiUsage {
    pub(super) fn from_response(response: &Value) -> Self {
        let Some(usage) = response.get("usage").filter(|value| !value.is_null()) else {
            return Self::Missing;
        };
        let Some(input_tokens) = usage["input_tokens"].as_u64() else { return Self::Malformed };
        let Some(output_tokens) = usage["output_tokens"].as_u64() else { return Self::Malformed };
        let Some(sum) = input_tokens.checked_add(output_tokens) else { return Self::Malformed };
        if usage.get("total_tokens").is_some_and(|total| total.as_u64() != Some(sum)) {
            return Self::Malformed;
        }
        Self::Reported { input_tokens, output_tokens }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn usage_distinguishes_unavailable_and_invalid_counts() {
        for response in [json!({}), json!({"usage": null})] {
            assert_eq!(OpenAiUsage::from_response(&response), OpenAiUsage::Missing);
        }
        for usage in [
            json!([]), json!({"input_tokens": 1}), json!({"input_tokens": -1, "output_tokens": 1}),
            json!({"input_tokens": 1, "output_tokens": "1"}), json!({"input_tokens": 1.5, "output_tokens": 1}),
            json!({"input_tokens": 1, "output_tokens": 1, "total_tokens": 3}),
            json!({"input_tokens": u64::MAX, "output_tokens": 1}),
        ] {
            assert_eq!(OpenAiUsage::from_response(&json!({"usage": usage})), OpenAiUsage::Malformed);
        }
        assert_eq!(OpenAiUsage::from_response(&json!({
            "usage": {"input_tokens": 12, "output_tokens": 0, "total_tokens": 12}
        })), OpenAiUsage::Reported { input_tokens: 12, output_tokens: 0 });
        assert_eq!(OpenAiUsage::from_response(&json!({
            "usage": {"input_tokens": 3, "output_tokens": 2}
        })), OpenAiUsage::Reported { input_tokens: 3, output_tokens: 2 });
    }

    #[test]
    fn candidate_limits_classify_count_input_and_time_separately() {
        assert_eq!(check_candidate_input(4, "text"), Err(CandidateRunEnd::InvalidCallCount));
        assert_eq!(check_candidate_input(2, &"한".repeat(6_000)), Ok(()));
        assert_eq!(check_candidate_input(3, &"🙂".repeat(4_001)), Err(CandidateRunEnd::InputLimit));
        assert_eq!(remaining_candidate_time(Duration::from_secs(119)), Ok(Duration::from_secs(1)));
        assert_eq!(remaining_candidate_time(Duration::from_secs(120)), Err(CandidateRunEnd::TimeLimit));
    }
}
