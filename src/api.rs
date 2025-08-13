use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct TaskRequest {
    pub task_description: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TaskResponse {
    pub workflow_id: String,
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_request_serialization() {
        let request = TaskRequest {
            task_description: "test".to_string(),
        };
        let json = serde_json::to_string(&request).unwrap();
        assert_eq!(json, r#"{"task_description":"test"}"#);
    }

    #[test]
    fn test_task_response_deserialization() {
        let json = r#"{"workflow_id":"123"}"#;
        let response: TaskResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.workflow_id, "123");
    }
}
