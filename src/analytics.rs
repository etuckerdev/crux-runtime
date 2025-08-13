use std::collections::HashMap;
use std::sync::Mutex;

pub struct Analytics {
    workflow_status: Mutex<HashMap<String, bool>>,
}

impl Default for Analytics {
    fn default() -> Self {
        Self::new()
    }
}

impl Analytics {
    pub fn new() -> Self {
        Self {
            workflow_status: Mutex::new(HashMap::new()),
        }
    }

    pub fn record_workflow_status(&self, workflow_id: &str, success: bool) {
        let mut status = self.workflow_status.lock().unwrap();
        status.insert(workflow_id.to_string(), success);
    }

    pub fn get_workflow_status(&self) -> HashMap<String, bool> {
        self.workflow_status.lock().unwrap().clone()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_analytics_new() {
        let analytics = Analytics::new();
        assert!(analytics.get_workflow_status().is_empty());
    }

    #[test]
    fn test_record_and_get_workflow_status() {
        let analytics = Analytics::new();
        analytics.record_workflow_status("workflow_1", true);
        analytics.record_workflow_status("workflow_2", false);

        let statuses = analytics.get_workflow_status();
        assert_eq!(statuses.len(), 2);
        assert_eq!(statuses.get("workflow_1"), Some(&true));
        assert_eq!(statuses.get("workflow_2"), Some(&false));
    }

    #[test]
    fn test_overwrite_workflow_status() {
        let analytics = Analytics::new();
        analytics.record_workflow_status("workflow_1", true);
        analytics.record_workflow_status("workflow_1", false);

        let statuses = analytics.get_workflow_status();
        assert_eq!(statuses.len(), 1);
        assert_eq!(statuses.get("workflow_1"), Some(&false));
    }
}
