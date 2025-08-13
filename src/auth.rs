use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Auth {
    tokens: Mutex<HashMap<String, (Instant, u32)>>,
}

impl Default for Auth {
    fn default() -> Self {
        Self::new()
    }
}

impl Auth {
    pub fn new() -> Self {
        Self {
            tokens: Mutex::new(HashMap::new()),
        }
    }

    pub fn is_authenticated(&self, token: &str) -> bool {
        let mut tokens = self.tokens.lock().unwrap();
        if let Some((last_seen, count)) = tokens.get_mut(token) {
            if last_seen.elapsed() > Duration::from_secs(60) {
                *last_seen = Instant::now();
                *count = 1;
            } else {
                *count += 1;
            }
            *count <= 100
        } else {
            tokens.insert(token.to_string(), (Instant::now(), 1));
            true
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_auth_new() {
        let auth = Auth::new();
        // Initially, no tokens are stored.
        assert!(auth.tokens.lock().unwrap().is_empty());
    }

    #[test]
    fn test_is_authenticated_new_token() {
        let auth = Auth::new();
        assert!(auth.is_authenticated("new_token"));
        // A new token should be added to the map.
        assert_eq!(auth.tokens.lock().unwrap().len(), 1);
    }

    #[test]
    fn test_is_authenticated_rate_limiting() {
        let auth = Auth::new();
        for i in 0..100 {
            assert!(
                auth.is_authenticated("rate_limited_token"),
                "Request {} should be allowed",
                i + 1
            );
        }
        // The 101st request should be denied.
        assert!(!auth.is_authenticated("rate_limited_token"));
    }

    #[test]
    fn test_is_authenticated_token_expiration() {
        let auth = Auth::new();
        // Expire the token by setting its last_seen time to be in the past.
        let mut tokens = auth.tokens.lock().unwrap();
        tokens.insert(
            "expired_token".to_string(),
            (Instant::now() - Duration::from_secs(61), 100),
        );
        drop(tokens);

        // The token should be considered expired, and the count should reset.
        assert!(auth.is_authenticated("expired_token"));
        let tokens = auth.tokens.lock().unwrap();
        let (_, count) = tokens.get("expired_token").unwrap();
        assert_eq!(*count, 1);
    }

    #[test]
    fn test_is_authenticated_multiple_tokens() {
        let auth = Auth::new();
        assert!(auth.is_authenticated("token_1"));
        assert!(auth.is_authenticated("token_2"));
        assert_eq!(auth.tokens.lock().unwrap().len(), 2);
    }

    #[test]
    fn test_is_authenticated_concurrency() {
        let auth = std::sync::Arc::new(Auth::new());
        let mut handles = vec![];

        for _ in 0..10 {
            let auth_clone = auth.clone();
            handles.push(thread::spawn(move || {
                for _ in 0..10 {
                    assert!(auth_clone.is_authenticated("concurrent_token"));
                }
            }));
        }

        for handle in handles {
            handle.join().unwrap();
        }

        // All 100 requests should have been allowed.
        assert_eq!(
            auth.tokens
                .lock()
                .unwrap()
                .get("concurrent_token")
                .unwrap()
                .1,
            100
        );
        // The next request should be denied.
        assert!(!auth.is_authenticated("concurrent_token"));
    }
}
