//! Mirror file kerja Muse: `worker/inbox/<user>/<task-id>/brief.md` saat task dibuat,
//! `worker/outbox/<user>/<task-id>/report.md` saat task selesai. Muse membaca/menulis
//! folder ini di VM-nya (sinkronisasi git / Tailscale — lihat PLAN.md §0).

use std::path::Path;

use crate::tasks::Task;

pub fn mirror_brief(worker_dir: &Path, username: &str, task: &Task) -> std::io::Result<()> {
    let dir = worker_dir.join("inbox").join(username).join(&task.id);
    std::fs::create_dir_all(&dir)?;
    let md = format!(
        "# Brief: {title}\n\n\
         - task_id: `{id}`\n\
         - user: `{user}`\n\
         - kind: {kind}\n\
         - status: {status}\n\
         - content_id: {content}\n\n\
         ## Tugas\n\n{brief}\n\n\
         ## Cara menyelesaikan\n\n\
         Jalankan dari repo ini:\n\n\
         ```bash\n\
         python worker/scripts/task.py complete --task-id {id} --status done --result \"ringkasan hasil\"\n\
         ```\n\
         (atau `--status failed` kalau gagal). Taruh file hasil di \
         `worker/outbox/{user}/{id}/`.\n",
        title = task.title,
        id = task.id,
        user = username,
        kind = task.kind,
        status = task.status,
        content = task.content_id.as_deref().unwrap_or("-"),
        brief = if task.brief.is_empty() { "(lihat judul)" } else { &task.brief },
    );
    std::fs::write(dir.join("brief.md"), md)
}

pub fn mirror_report(worker_dir: &Path, username: &str, task: &Task) -> std::io::Result<()> {
    let dir = worker_dir.join("outbox").join(username).join(&task.id);
    std::fs::create_dir_all(&dir)?;
    let md = format!(
        "# Report: {title}\n\n- task_id: `{id}`\n- status: {status}\n\n## Hasil\n\n{result}\n",
        title = task.title,
        id = task.id,
        status = task.status,
        result = if task.result.is_empty() { "(tanpa keterangan)" } else { &task.result },
    );
    std::fs::write(dir.join("report.md"), md)
}
