use std::collections::HashMap;
use std::sync::Mutex;

pub struct Persistence {
    storage: Mutex<HashMap<String, String>>,
}

impl Default for Persistence {
    fn default() -> Self {
        Self::new()
    }
}

impl Persistence {
    pub fn new() -> Self {
        Self {
            storage: Mutex::new(HashMap::new()),
        }
    }

    pub fn save(&self, key: &str, value: &str) {
        let mut storage = self.storage.lock().unwrap();
        storage.insert(key.to_string(), value.to_string());
    }

    pub fn load(&self, key: &str) -> Option<String> {
        let storage = self.storage.lock().unwrap();
        storage.get(key).cloned()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_persistence_new() {
        let persistence = Persistence::new();
        assert!(persistence.storage.lock().unwrap().is_empty());
    }

    #[test]
    fn test_save_and_load() {
        let persistence = Persistence::new();
        persistence.save("key_1", "value_1");
        assert_eq!(persistence.load("key_1"), Some("value_1".to_string()));
    }

    #[test]
    fn test_load_nonexistent() {
        let persistence = Persistence::new();
        assert!(persistence.load("nonexistent_key").is_none());
    }

    #[test]
    fn test_overwrite_value() {
        let persistence = Persistence::new();
        persistence.save("key_1", "value_1");
        persistence.save("key_1", "value_2");
        assert_eq!(persistence.load("key_1"), Some("value_2".to_string()));
    }
}
