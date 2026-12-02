//! Scheduler publish — background job. Konten yang jatuh tempo TIDAK dipublish
//! langsung: scheduler membuat task `publish` untuk Muse AI (connector platform
//! ditangani Muse — lihat PLAN.md), lalu menandai konten `publishing`.
//! Idempoten: satu konten tidak punya dua task publish terbuka.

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
    for item in due {
        let prepared = {
            let db = state.db();
            if crate::tasks::open_publish_task(&db, &item.user_id, &item.id)?.is_some() {
                continue;
            }
            let Some(user) = crate::auth::get_user(&db, &item.user_id)? else {
                continue;
            };
            let brief = format!(
                "Publish konten ini ke platform sosmed (API resmi / sesuai kesepakatan).\n\n\
                 - judul: {title}\n- kind: {kind}\n- caption: {caption}\n- hashtags: {tags}\n\
                 - jadwal: {sched}\n\n\
                 Setelah terbit, selesaikan task dengan result JSON berisi external_id post:\n\
                 `{{\"external_id\": \"...\"}}`. Kalau tidak bisa publish, tandai `failed` dengan alasannya.",
                title = item.title,
                kind = item.kind,
                caption = item.caption,
                tags = item.hashtags,
                sched = item.scheduled_at.unwrap_or(0),
            );
            let input = crate::tasks::TaskInput {
                kind: Some("publish".into()),
                title: Some(format!(
                    "Publish: {}",
                    if item.title.is_empty() { item.id.as_str() } else { item.title.as_str() }
                )),
                brief: Some(brief),
                status: Some("pending".into()),
                content_id: Some(item.id.clone()),
            };
            let task = crate::tasks::create_task(&db, &user.id, &input)
                .map_err(|e| anyhow::anyhow!("{e:?}"))?;
            crate::social::set_content_status(&db, &user.id, &item.id, "publishing")?;
            (task, user.username)
        };
        let (task, username) = prepared;
        if let Err(e) = crate::worker::mirror_brief(&state.inner.config.worker_dir, &username, &task)
        {
            tracing::warn!(error = %e, "gagal mirror brief task ke worker/");
        }
        tracing::info!(
            task_id = %task.id,
            content_id = %item.id,
            "task publish dibuat untuk konten jatuh tempo"
        );
    }
    Ok(())
}
