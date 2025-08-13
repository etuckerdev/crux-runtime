use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

pub struct Tracer {
    traces: Mutex<HashMap<String, Vec<Span>>>,
}

#[derive(Debug, Clone)]
pub struct Span {
    pub name: String,
    pub start_time: Instant,
    pub end_time: Instant,
    pub tags: HashMap<String, String>,
}

impl Default for Tracer {
    fn default() -> Self {
        Self::new()
    }
}

impl Tracer {
    pub fn new() -> Self {
        Self {
            traces: Mutex::new(HashMap::new()),
        }
    }

    pub fn start_trace(&self, trace_id: &str) {
        let mut traces = self.traces.lock().unwrap();
        traces.insert(trace_id.to_string(), Vec::new());
    }

    pub fn add_span(&self, trace_id: &str, span: Span) {
        let mut traces = self.traces.lock().unwrap();
        if let Some(trace) = traces.get_mut(trace_id) {
            trace.push(span);
        }
    }

    pub fn get_trace(&self, trace_id: &str) -> Option<Vec<Span>> {
        let traces = self.traces.lock().unwrap();
        traces.get(trace_id).cloned()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_tracer_new() {
        let tracer = Tracer::new();
        assert!(tracer.traces.lock().unwrap().is_empty());
    }

    #[test]
    fn test_start_and_get_trace() {
        let tracer = Tracer::new();
        tracer.start_trace("trace_1");
        assert!(tracer.get_trace("trace_1").is_some());
        assert!(tracer.get_trace("trace_1").unwrap().is_empty());
    }

    #[test]
    fn test_add_span() {
        let tracer = Tracer::new();
        tracer.start_trace("trace_1");
        let span = Span {
            name: "span_1".to_string(),
            start_time: Instant::now(),
            end_time: Instant::now() + Duration::from_secs(1),
            tags: HashMap::new(),
        };
        tracer.add_span("trace_1", span);
        let trace = tracer.get_trace("trace_1").unwrap();
        assert_eq!(trace.len(), 1);
        assert_eq!(trace[0].name, "span_1");
    }

    #[test]
    fn test_get_nonexistent_trace() {
        let tracer = Tracer::new();
        assert!(tracer.get_trace("nonexistent_trace").is_none());
    }
}
