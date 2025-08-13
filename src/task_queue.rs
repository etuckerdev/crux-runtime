use std::collections::BinaryHeap;
use std::sync::Mutex;

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Task {
    pub priority: i32,
    pub description: String,
}

impl Ord for Task {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.priority.cmp(&other.priority)
    }
}

impl PartialOrd for Task {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

pub struct TaskQueue {
    tasks: Mutex<BinaryHeap<Task>>,
}

impl Default for TaskQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskQueue {
    pub fn new() -> Self {
        Self {
            tasks: Mutex::new(BinaryHeap::new()),
        }
    }

    pub fn push(&self, task: Task) {
        let mut tasks = self.tasks.lock().unwrap();
        tasks.push(task);
    }

    pub fn pop(&self) -> Option<Task> {
        let mut tasks = self.tasks.lock().unwrap();
        tasks.pop()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_queue_new() {
        let queue = TaskQueue::new();
        assert!(queue.pop().is_none());
    }

    #[test]
    fn test_push_and_pop() {
        let queue = TaskQueue::new();
        queue.push(Task {
            priority: 1,
            description: "low priority".to_string(),
        });
        queue.push(Task {
            priority: 10,
            description: "high priority".to_string(),
        });

        let task = queue.pop().unwrap();
        assert_eq!(task.priority, 10);
        assert_eq!(task.description, "high priority");

        let task = queue.pop().unwrap();
        assert_eq!(task.priority, 1);
        assert_eq!(task.description, "low priority");
    }

    #[test]
    fn test_pop_from_empty() {
        let queue = TaskQueue::new();
        assert!(queue.pop().is_none());
    }

    #[test]
    fn test_task_ordering() {
        let task1 = Task {
            priority: 1,
            description: "a".to_string(),
        };
        let task2 = Task {
            priority: 5,
            description: "b".to_string(),
        };
        let task3 = Task {
            priority: 5,
            description: "c".to_string(),
        };

        assert!(task2 > task1);
        assert!(task1 < task2);
        // For tasks with the same priority, the ordering is not guaranteed.
        assert_eq!(task2.cmp(&task3), std::cmp::Ordering::Equal);
    }
}
