# SSAP fixtures

Frames a TV sends, replayed by the mock TV in `tests/common/mod.rs`. The mock
replaces `"id"` with the id of the request it answers.

Captured from a real TV (2026-12-11, `tests/real_tv.rs`, TLS on port 3001; keys
redacted):
- `register_prompt.json`: answer to a register without key, or with a wrong key
  (the TV then shows the prompt).
- `register_already_in_progress.json`: a second register on a connection whose
  prompt is still open.
- `register_too_many_requests.json`: a register on a new connection right after.
- `registered_new_key.json`: after accepting the prompt (key replaced by a dummy).

Still **hand-written** (from the C++ code `web_os_client.cpp` `onRead()`), to be
replaced by captures: `registered_stored_key.json`, `register_rejected.json`,
`luna_alert_created.json`, `luna_alert_closed.json`.
