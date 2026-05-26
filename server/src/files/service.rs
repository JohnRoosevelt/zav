pub struct FileService;

impl FileService {
    pub fn get_storage_limit_by_plan(plan: &str) -> i64 {
        match plan {
            "pro" => 100 * 1024 * 1024 * 1024,
            "max" => 500 * 1024 * 1024 * 1024,
            _ => 2 * 1024 * 1024 * 1024,
        }
    }

    pub fn get_file_size_limit_by_plan(plan: &str) -> i64 {
        match plan {
            "pro" => 5 * 1024 * 1024 * 1024,
            "max" => 10 * 1024 * 1024 * 1024,
            _ => 200 * 1024 * 1024,
        }
    }
}
