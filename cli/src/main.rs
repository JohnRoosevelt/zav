use clap::{Parser, Subcommand};
use sqlx::sqlite::SqlitePoolOptions;
use sqlx::SqlitePool;
use uuid::Uuid;

#[derive(Parser)]
#[command(name = "zav-cli", about = "Admin tool for zav activation code management")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate activation codes
    GenCodes {
        /// Plan type: pro or max
        #[arg(long)]
        plan: String,

        /// Duration in months (1, 12)
        #[arg(long)]
        months: u32,

        /// Number of codes to generate
        #[arg(long, default_value = "1")]
        count: u32,
    },
    /// Show activation code statistics
    Stats,
    /// List activation codes
    List {
        /// Filter by status: unused, used
        #[arg(long)]
        status: Option<String>,
    },
}

async fn connect_db() -> SqlitePool {
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite:zav.db?mode=rwc".to_string());

    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .expect("Failed to connect to database");

    // Ensure migrations are applied
    let migration = include_str!("../../server/src/migrations/001_init.sql");
    sqlx::query(migration)
        .execute(&pool)
        .await
        .ok();

    pool
}

async fn gen_codes(pool: &SqlitePool, plan: &str, months: u32, count: u32) {
    if !["pro", "max"].contains(&plan) {
        eprintln!("Error: plan must be 'pro' or 'max', got '{plan}'");
        std::process::exit(1);
    }

    println!("{count} activation code(s) for plan '{plan}', {months} month(s):");

    for i in 0..count {
        let id = Uuid::new_v4().to_string();
        let prefix = plan.to_uppercase();
        let code = format!("ZAV-{prefix}-{}-{}", &id[..8], &id[9..13]);

        sqlx::query(
            "INSERT INTO activation_codes (id, code, plan, duration_months) VALUES (?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(&code)
        .bind(plan)
        .bind(months as i64)
        .execute(pool)
        .await
        .expect("Failed to insert activation code");

        println!("{code}");
    }

    println!("Done! Generated {count} code(s).");
}

async fn stats(pool: &SqlitePool) {
    let total = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM activation_codes")
        .fetch_one(pool)
        .await
        .unwrap_or(0);

    let unused = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM activation_codes WHERE status = 'unused'",
    )
    .fetch_one(pool)
    .await
    .unwrap_or(0);

    let used = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM activation_codes WHERE status = 'used'",
    )
    .fetch_one(pool)
    .await
    .unwrap_or(0);

    println!("Activation Code Statistics:");
    println!("  Total: {total}");
    println!("  Unused: {unused}");
    println!("  Used: {used}");
}

async fn list_codes(pool: &SqlitePool, status_filter: Option<&str>) {
    let rows = match status_filter {
        Some(status) => {
            sqlx::query_as::<_, (String, String, i64, String, Option<String>, Option<String>)>(
                "SELECT code, plan, duration_months, status, used_by, used_at FROM activation_codes WHERE status = ? ORDER BY created_at DESC",
            )
            .bind(status)
            .fetch_all(pool)
            .await
            .unwrap_or_default()
        }
        None => {
            sqlx::query_as::<_, (String, String, i64, String, Option<String>, Option<String>)>(
                "SELECT code, plan, duration_months, status, used_by, used_at FROM activation_codes ORDER BY created_at DESC",
            )
            .fetch_all(pool)
            .await
            .unwrap_or_default()
        }
    };

    if rows.is_empty() {
        println!("No activation codes found.");
        return;
    }

    println!("{:<30} {:<6} {:<8} {:<8} used_by", "Code", "Plan", "Months", "Status");
    println!("{}", "-".repeat(70));

    for (code, plan, months, status, used_by, _used_at) in &rows {
        let used_by_str = used_by.as_deref().unwrap_or("-");
        println!("{code:<30} {plan:<6} {months:<8} {status:<8} {used_by_str}");
    }
    println!("Total: {} code(s)", rows.len());
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    let cli = Cli::parse();
    let pool = connect_db().await;

    match &cli.command {
        Commands::GenCodes { plan, months, count } => {
            gen_codes(&pool, plan, *months, *count).await;
        }
        Commands::Stats => {
            stats(&pool).await;
        }
        Commands::List { status } => {
            list_codes(&pool, status.as_deref()).await;
        }
    }
}
