use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

pub struct Dashboard {
    performance_data: Mutex<HashMap<String, Vec<Duration>>>,
}

impl Default for Dashboard {
    fn default() -> Self {
        Self::new()
    }
}

impl Dashboard {
    pub fn new() -> Self {
        Self {
            performance_data: Mutex::new(HashMap::new()),
        }
    }

    pub fn record_performance(&self, voice: &str, duration: Duration) {
        let mut data = self.performance_data.lock().unwrap();
        let entry = data.entry(voice.to_string()).or_default();
        entry.push(duration);
    }

    pub fn get_performance_data(&self) -> HashMap<String, Vec<Duration>> {
        self.performance_data.lock().unwrap().clone()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dashboard_new() {
        let dashboard = Dashboard::new();
        assert!(dashboard.get_performance_data().is_empty());
    }

    #[test]
    fn test_record_and_get_performance_data() {
        let dashboard = Dashboard::new();
        dashboard.record_performance("voice_1", Duration::from_secs(1));
        dashboard.record_performance("voice_2", Duration::from_secs(2));
        dashboard.record_performance("voice_1", Duration::from_secs(3));

        let data = dashboard.get_performance_data();
        assert_eq!(data.len(), 2);
        assert_eq!(data.get("voice_1").unwrap().len(), 2);
        assert_eq!(data.get("voice_2").unwrap().len(), 1);
        assert_eq!(
            data.get("voice_1").unwrap(),
            &vec![Duration::from_secs(1), Duration::from_secs(3)]
        );
    }
}
