use std::sync::Mutex;

pub struct LoadBalancer {
    instances: Mutex<Vec<String>>,
    next_instance: Mutex<usize>,
}

impl Default for LoadBalancer {
    fn default() -> Self {
        Self::new()
    }
}

impl LoadBalancer {
    pub fn new() -> Self {
        Self {
            instances: Mutex::new(Vec::new()),
            next_instance: Mutex::new(0),
        }
    }

    pub fn add_instance(&self, instance: String) {
        let mut instances = self.instances.lock().unwrap();
        instances.push(instance);
    }

    pub fn get_next_instance(&self) -> Option<String> {
        let instances = self.instances.lock().unwrap();
        if instances.is_empty() {
            return None;
        }
        let mut next_instance = self.next_instance.lock().unwrap();
        let instance = instances[*next_instance].clone();
        *next_instance = (*next_instance + 1) % instances.len();
        Some(instance)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_balancer_new() {
        let lb = LoadBalancer::new();
        assert!(lb.get_next_instance().is_none());
    }

    #[test]
    fn test_add_and_get_instance() {
        let lb = LoadBalancer::new();
        lb.add_instance("instance_1".to_string());
        assert_eq!(lb.get_next_instance(), Some("instance_1".to_string()));
        // With only one instance, it should always return that instance.
        assert_eq!(lb.get_next_instance(), Some("instance_1".to_string()));
    }

    #[test]
    fn test_round_robin() {
        let lb = LoadBalancer::new();
        lb.add_instance("instance_1".to_string());
        lb.add_instance("instance_2".to_string());
        lb.add_instance("instance_3".to_string());

        assert_eq!(lb.get_next_instance(), Some("instance_1".to_string()));
        assert_eq!(lb.get_next_instance(), Some("instance_2".to_string()));
        assert_eq!(lb.get_next_instance(), Some("instance_3".to_string()));
        // It should wrap around to the first instance.
        assert_eq!(lb.get_next_instance(), Some("instance_1".to_string()));
    }

    #[test]
    fn test_get_from_empty() {
        let lb = LoadBalancer::new();
        assert!(lb.get_next_instance().is_none());
    }
}
