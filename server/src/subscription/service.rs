pub struct SubscriptionService;

impl SubscriptionService {
    pub fn get_storage_limit(plan: &str) -> i64 {
        match plan {
            "pro" => 100_i64 * 1024 * 1024 * 1024,
            "max" => 500_i64 * 1024 * 1024 * 1024,
            _ => 2_i64 * 1024 * 1024 * 1024,
        }
    }

    pub fn get_file_size_limit(plan: &str) -> i64 {
        match plan {
            "pro" => 5_i64 * 1024 * 1024 * 1024,
            "max" => 10_i64 * 1024 * 1024 * 1024,
            _ => 200_i64 * 1024 * 1024,
        }
    }
}
