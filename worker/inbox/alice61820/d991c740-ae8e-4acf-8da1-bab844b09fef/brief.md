# Brief: Bikin 3 ide konten

- task_id: `d991c740-ae8e-4acf-8da1-bab844b09fef`
- user: `alice61820`
- kind: content
- status: in_progress
- content_id: -

## Tugas

Untuk brand AliceCo

## Cara menyelesaikan

Jalankan dari repo ini:

```bash
python worker/scripts/task.py complete --task-id d991c740-ae8e-4acf-8da1-bab844b09fef --status done --result "ringkasan hasil"
```
(atau `--status failed` kalau gagal). Taruh file hasil di `worker/outbox/alice61820/d991c740-ae8e-4acf-8da1-bab844b09fef/`.
