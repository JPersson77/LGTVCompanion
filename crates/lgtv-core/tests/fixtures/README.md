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
replaced by captures: `registered_stored_key.json`, `register_rejected.json`. (`luna_alert_created.json` and
`luna_alert_closed.json` were captured in M7, see below.)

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

## M5 (power)
Captured from a real TV (2026-12-11, `capture_screen_off_on`, `capture_power_toggle`;
OLED CX, TLS; nothing to redact, only the `id`s replaced):
- `power_state_active.json`, `power_state_screen_off.json`,
  `power_state_active_standby.json`: `getPowerState` in the three steady states.
- `power_state_preparing_standby.json`: `getPowerState` about 0.4 s after the power
  toggle while on: still "Active", with `"processing":"Prepare Active Standby"`
  (Active Standby 0.5 s later). The connection stays open.
- `power_state_waking.json`: `getPowerState` right after the toggle from standby:
  still "Active Standby", with `"processing":"Screen On"`, for about 3 s; then
  "Active". (The service must wait here, not toggle again.)
- `power_toggled.json`: the reply to `ssap://system/turnOff`, in both directions.
- `screen_off_done.json`, `screen_on_done.json`: replies to `turnOffScreen` /
  `turnOnScreen`; they carry the new state.
- `screen_off_not_active.json`, `screen_on_not_screen_off.json`: the `"error"`
  replies when the screen is already off / already on.

## M6 (plain requests)

`tests/request.rs` reuses `screen_off_done.json` (a response) and
`screen_off_not_active.json` (an error reply): how a reply is printed does not depend
on the request.

## M7 (luna)

Captured from a real TV (2026-12-11, `capture_luna_alert`, OLED CX, sets the backlight
to its current value): `luna_alert_created.json` (alert number replaced by a dummy;
note the real ID is `com.webos.service.apiadapter.pub-<n>`, while C++ closes
`com.webos.service.apiadapter-<n>`), `luna_alert_closed.json` (unchanged). The TV
answers `closeAlert` with `returnValue: true` even for an alert that no longer
exists. `luna_close_refused.json` is hand-written (an error reply).

## M8 (buttons)

Captured from a real TV (2026-12-12, `capture_pointer_socket`, OLED CX):
`pointer_socket.json` (IP and resource hash replaced by dummies). The TV sends nothing
on the pointer socket itself.
