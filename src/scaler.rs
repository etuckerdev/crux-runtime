use std::sync::Mutex;

pub struct Scaler {
    instances: Mutex<u32>,
}

impl Default for Scaler {
    fn default() -> Self {
        Self::new()
    }
}

impl Scaler {
    pub fn new() -> Self {
        Self {
            instances: Mutex::new(1),
        }
    }

    pub fn scale_up(&self) {
        let mut instances = self.instances.lock().unwrap();
        *instances += 1;
    }

    pub fn scale_down(&self) {
        let mut instances = self.instances.lock().unwrap();
        if *instances > 1 {
            *instances -= 1;
        }
    }

    pub fn get_instances(&self) -> u32 {
        *self.instances.lock().unwrap()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scaler_new() {
        let scaler = Scaler::new();
        assert_eq!(scaler.get_instances(), 1);
    }

    #[test]
    fn test_scale_up() {
        let scaler = Scaler::new();
        scaler.scale_up();
        assert_eq!(scaler.get_instances(), 2);
    }

    #[test]
    fn test_scale_down() {
        let scaler = Scaler::new();
        scaler.scale_up();
        scaler.scale_up();
        scaler.scale_down();
        assert_eq!(scaler.get_instances(), 2);
    }

    #[test]
    fn test_scale_down_to_one() {
        let scaler = Scaler::new();
        scaler.scale_down();
        assert_eq!(scaler.get_instances(), 1);
    }
}
