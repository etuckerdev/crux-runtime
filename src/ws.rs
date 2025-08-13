use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct WebSocketRequest {
    pub workflow_id: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WebSocketResponse {
    pub workflow_id: String,
    pub status: String,
    pub step: String,
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_websocket_request_serialization() {
        let request = WebSocketRequest {
            workflow_id: "123".to_string(),
        };
        let json = serde_json::to_string(&request).unwrap();
        assert_eq!(json, r#"{"workflow_id":"123"}"#);
    }

    #[test]
    fn test_websocket_response_deserialization() {
        let json = r#"{"workflow_id":"123","status":"running","step":"test"}"#;
        let response: WebSocketResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.workflow_id, "123");
        assert_eq!(response.status, "running");
        assert_eq!(response.step, "test");
    }
}
