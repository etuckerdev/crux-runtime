use std::sync::Mutex;

pub struct Alerter {
    alerts: Mutex<Vec<String>>,
}

impl Default for Alerter {
    fn default() -> Self {
        Self::new()
    }
}

impl Alerter {
    pub fn new() -> Self {
        Self {
            alerts: Mutex::new(Vec::new()),
        }
    }

    pub fn alert(&self, message: &str) {
        let mut alerts = self.alerts.lock().unwrap();
        alerts.push(message.to_string());
    }

    pub fn get_alerts(&self) -> Vec<String> {
        self.alerts.lock().unwrap().clone()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_alerter_new() {
        let alerter = Alerter::new();
        assert!(alerter.get_alerts().is_empty());
    }

    #[test]
    fn test_alerter_alert() {
        let alerter = Alerter::new();
        alerter.alert("test message");
        let alerts = alerter.get_alerts();
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0], "test message");
    }

    #[test]
    fn test_alerter_multiple_alerts() {
        let alerter = Alerter::new();
        alerter.alert("first");
        alerter.alert("second");
        let alerts = alerter.get_alerts();
        assert_eq!(alerts.len(), 2);
        assert_eq!(alerts, vec!["first", "second"]);
    }
}
