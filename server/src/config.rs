use std::path::PathBuf;

/// Konfigurasi runtime. Semua bisa di-override lewat environment.
#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub data_dir: PathBuf,
    pub web_dir: PathBuf,
    pub worker_dir: PathBuf,
    pub listen: String,
}

impl Config {
    pub fn from_env() -> Self {
        let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));

        let data_dir = std::env::var_os("VO_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| repo_root.join("vo-data"));
        let web_dir = std::env::var_os("VO_WEB_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| repo_root.join("web"));
        let worker_dir = std::env::var_os("VO_WORKER_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| repo_root.join("worker"));

        let port: u16 = std::env::var("VO_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(8090);
        let listen = std::env::var("VO_LISTEN").unwrap_or_else(|_| "0.0.0.0".into());

        Self { port, data_dir, web_dir, worker_dir, listen }
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("office.db")
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.data_dir.join("assets")
    }
}
