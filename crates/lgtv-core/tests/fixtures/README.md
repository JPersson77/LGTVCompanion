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

## M4 (device setup)
Captured from a real TV (2026-12-11, `capture_ssdp_and_description`,
`capture_getinfo`). UUIDs, MACs and the Hue bridge id replaced by dummies:
- `ssdp_webos.txt`: the TV's answer to an M-SEARCH for
  `urn:lge-com:service:webos-second-screen:1` (sent with CRLF; git may check it out
  with LF, so the parser accepts both). The TV answers each
  search twice, from two different source ports.
- `ssdp_other_device.txt`: a Philips Hue bridge, which answers the same search with
  its own service types (`ST` doesn't match): must be ignored.
- `description_webos.xml`: the body of the TV's LOCATION URL. The model is in
  `modelNumber`; `modelName` is only "LG Smart TV".
- `getinfo.json`: `ssap://com.webos.service.connectionmanager/getinfo` with the V3
  permissions. The three MACs were masked, then given distinct dummy values
  (wired `…:01`, Wi-Fi `…:02`, Wi-Fi Direct `p2pInfo` `…:03`).
