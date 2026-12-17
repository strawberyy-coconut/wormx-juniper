use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR is set by Cargo"));
    let db_path = out_dir.join("wormx-juniper-fixture.db");
    let cache_dir = out_dir.join("wormx-cache");

    let _ = fs::remove_file(&db_path);
    let _ = fs::remove_dir_all(&cache_dir);

    let connection = rusqlite::Connection::open(&db_path).expect("create fixture database");
    connection
        .execute_batch(
            r#"
            PRAGMA foreign_keys = ON;

            CREATE TABLE users (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                email TEXT,
                active BOOLEAN NOT NULL DEFAULT 1
            );

            CREATE TABLE todos (
                id INTEGER PRIMARY KEY,
                user_id INTEGER NOT NULL REFERENCES users(id),
                title TEXT NOT NULL,
                completed BOOLEAN NOT NULL DEFAULT 0
            );

            INSERT INTO users (id, name, email, active)
            VALUES
                (1, 'Ada', 'ada@example.com', 1),
                (2, 'Bob', NULL, 0);

            CREATE TABLE tags (
                id INTEGER PRIMARY KEY,
                label TEXT NOT NULL UNIQUE
            );

            INSERT INTO tags (id, label) VALUES (1, 'rust');

            INSERT INTO todos (id, user_id, title, completed)
            VALUES
                (1, 1, 'Design the schema', 1),
                (2, 1, 'Query it with wormx', 0),
                (3, 2, 'Write docs', 0);
            "#,
        )
        .expect("create fixture schema");
    drop(connection);

    println!(
        "cargo:rustc-env=DATABASE_URL=sqlite://{}",
        db_path.display()
    );
    println!("cargo:rustc-env=WORMX_PREPARE=1");
    println!("cargo:rustc-env=WORMX_OFFLINE_DIR={}", cache_dir.display());
}
