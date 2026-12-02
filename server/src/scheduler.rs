//! Scheduler publish — background job yang menjalankan tugas terjadwal.
//! Fase ini baru memantau konten yang jatuh tempo; eksekusi publish menyusul
//! di `publish_due` (tempat connector platform dipanggil).

use std::time::Duration;

use crate::routes::AppState;
use crate::store::now;

const TICK: Duration = Duration::from_secs(60);

pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        tracing::info!("scheduler publish mulai");
        let mut interval = tokio::time::interval(TICK);
        loop {
            interval.tick().await;
            if let Err(e) = tick(&state).await {
                tracing::error!(error = %e, "scheduler tick gagal");
            }
        }
    });
}

async fn tick(state: &AppState) -> anyhow::Result<()> {
    let due = {
        let db = state.db();
        crate::social::due_content(&db, now())?
    };
    if due.is_empty() {
        return Ok(());
    }
    for item in &due {
        // TODO(fase connector): panggil connector platform sesuai akun konten,
        // tandai publishing → published/failed, catat publish_log.
        tracing::info!(
            content_id = %item.id,
            account_id = %item.account_id,
            scheduled_at = ?item.scheduled_at,
            "konten jatuh tempo — connector publish belum tersedia, ditunda"
        );
    }
    Ok(())
}
