//! Retry logic with exponential backoff

use std::time::Duration;
use tokio::time::sleep;
use tracing::debug;

/// Retry policy trait
pub trait RetryPolicy {
    /// Get the delay for the given attempt number (starting from 0)
    fn delay(&self, attempt: u32) -> Option<Duration>;

    /// Get the maximum number of retries
    fn max_retries(&self) -> u32;
}

/// Exponential backoff retry policy
pub struct ExponentialBackoff {
    /// Initial delay
    pub initial_delay: Duration,
    /// Maximum delay
    pub max_delay: Duration,
    /// Backoff multiplier
    pub multiplier: f64,
    /// Maximum number of retries
    pub max_retries: u32,
}

impl Default for ExponentialBackoff {
    fn default() -> Self {
        Self {
            initial_delay: Duration::from_millis(100),
            max_delay: Duration::from_secs(30),
            multiplier: 2.0,
            max_retries: 5,
        }
    }
}

impl RetryPolicy for ExponentialBackoff {
    fn delay(&self, attempt: u32) -> Option<Duration> {
        if attempt >= self.max_retries {
            return None;
        }

        let delay = self.initial_delay.as_secs_f64() * self.multiplier.powi(attempt as i32);
        let delay = Duration::from_secs_f64(delay.min(self.max_delay.as_secs_f64()));
        Some(delay)
    }

    fn max_retries(&self) -> u32 {
        self.max_retries
    }
}

/// Execute a function with retry logic
pub async fn with_retry<F, Fut, T, E>(policy: &dyn RetryPolicy, mut f: F) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
{
    let mut attempt = 0;

    loop {
        match f().await {
            Ok(result) => return Ok(result),
            Err(e) => {
                if let Some(delay) = policy.delay(attempt) {
                    debug!("Retry attempt {} after {:?}", attempt + 1, delay);
                    sleep(delay).await;
                    attempt += 1;
                } else {
                    return Err(e);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exponential_backoff() {
        let policy = ExponentialBackoff::default();

        assert_eq!(policy.delay(0), Some(Duration::from_millis(100)));
        assert_eq!(policy.delay(1), Some(Duration::from_millis(200)));
        assert_eq!(policy.delay(2), Some(Duration::from_millis(400)));
        assert_eq!(policy.delay(3), Some(Duration::from_millis(800)));
        assert_eq!(policy.delay(4), Some(Duration::from_millis(1600)));
        assert_eq!(policy.delay(5), None); // max retries exceeded
    }

    #[test]
    fn test_max_delay() {
        let policy = ExponentialBackoff {
            initial_delay: Duration::from_secs(1),
            max_delay: Duration::from_secs(5),
            multiplier: 2.0,
            max_retries: 10,
        };

        assert_eq!(policy.delay(0), Some(Duration::from_secs(1)));
        assert_eq!(policy.delay(1), Some(Duration::from_secs(2)));
        assert_eq!(policy.delay(2), Some(Duration::from_secs(4)));
        assert_eq!(policy.delay(3), Some(Duration::from_secs(5))); // capped at max_delay
        assert_eq!(policy.delay(4), Some(Duration::from_secs(5))); // capped at max_delay
    }
}
