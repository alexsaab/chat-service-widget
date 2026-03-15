use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

pub async fn create_pool(database_url: &str) -> PgPool {
    PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await
        .expect("Failed to create database pool")
}

pub async fn run_migrations(pool: &PgPool) {
    // Run the initial migration
    let migration = include_str!("../migrations/001_initial.sql");
    
    // Split by semicolons and execute each statement
    for statement in migration.split(';') {
        let stmt = statement.trim();
        if !stmt.is_empty() {
            match sqlx::query(stmt).execute(pool).await {
                Ok(_) => {},
                Err(e) => {
                    // Ignore "already exists" errors for idempotent migrations
                    let err_str = e.to_string();
                    if !err_str.contains("already exists") && !err_str.contains("duplicate key") {
                        log::warn!("Migration statement warning: {}", e);
                    }
                }
            }
        }
    }
    log::info!("Database migrations completed");
}
