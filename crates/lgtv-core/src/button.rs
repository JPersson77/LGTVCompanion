//! `-button` / `-button_nocheck`: a virtual remote button press. The TV takes button
//! presses on a second WebSocket, the "pointer input socket", whose path it returns
//! on request.

use crate::config::Device;
use crate::lg_api::LG_URI_GETINPUTSOCKET;
use crate::session::{self, Attempt, AttemptError, Outcome, open, request_message};
use crate::ssap::{SsapClient, SsapError, Timeouts};

/// How a button press went.
#[derive(Debug, Clone, PartialEq)]
pub enum ButtonResult {
    /// The button frame was written to the pointer socket.
    Pressed,
    /// The `socketPath` in the reply has no `/resources` part.
    InvalidResourcePath,
    /// The reply to `getPointerInputSocket` wasn't a successful response with a
    /// `socketPath` (also for an error reply, as C++).
    InvalidResponse,
}

/// Why a press on an open connection failed, and whether the button may have been
/// pressed already (then it must not be retried: plan.md decision M8).
#[derive(Debug)]
pub enum PressError {
    /// Before the button frame was written: nothing was pressed.
    BeforeSending(SsapError),
    /// While writing the button frame: it may have reached the TV.
    WhileSending(SsapError),
}

/// What is written to the pointer socket for `button`.
///
/// Port of: Console.cpp SendButtonRequest() (`button_command`)
pub fn button_frame(button: &str) -> String {
    format!("type:button\nname:{button}\n\n")
}

/// The path to open: `socketPath` from `/resources` on
/// ("wss://192.168.1.2:3001/resources/abc/netinput.pointer.sock" →
/// "/resources/abc/netinput.pointer.sock"); None if there is no `/resources`.
///
/// Port of: Console.cpp SendButtonRequest() (`path.find("/resources")`)
pub fn resource_path(socket_path: &str) -> Option<&str> {
    socket_path
        .find("/resources")
        .map(|pos| &socket_path[pos..])
}

/// Press `button` on an open, registered connection: ask for the pointer socket,
/// open it, write the button frame, close it.
///
/// Port of: LGTV Companion Console/Console.cpp SendButtonRequest() (after the
/// register)
pub async fn press_on(client: &mut SsapClient, button: &str) -> Result<ButtonResult, PressError> {
    let request = request_message(LG_URI_GETINPUTSOCKET, None);
    let reply = client
        .request(request)
        .await
        .map_err(PressError::BeforeSending)?;
    let payload = &reply["payload"];
    if reply["type"] != "response" || payload["returnValue"] != true {
        return Ok(ButtonResult::InvalidResponse);
    }
    let Some(socket_path) = payload["socketPath"].as_str() else {
        return Ok(ButtonResult::InvalidResponse);
    };
    let Some(path) = resource_path(socket_path) else {
        return Ok(ButtonResult::InvalidResourcePath);
    };
    let mut pointer = client
        .open_pointer_socket(path)
        .await
        .map_err(PressError::BeforeSending)?;
    pointer
        .send_text(button_frame(button))
        .await
        .map_err(PressError::WhileSending)?;
    pointer.close().await;
    Ok(ButtonResult::Pressed)
}

/// Press `button` on `device`. Up to three attempts while nothing was pressed yet;
/// none once the button frame was being written (plan.md decision M8).
// PORT-NOTE: the service retries button work regardless (button_client.cpp
// onError(): `retry_count_ < 2`); the C++ CLI tries once.
pub async fn press(device: &Device, button: &str) -> Outcome<ButtonResult> {
    session::with_retries(&mut ButtonAttempt { device, button }).await
}

struct ButtonAttempt<'a> {
    device: &'a Device,
    button: &'a str,
}

impl Attempt for ButtonAttempt<'_> {
    type Output = ButtonResult;

    async fn attempt(&mut self) -> Result<ButtonResult, AttemptError> {
        let mut client = open(self.device, Timeouts::default()).await?;
        let result = match press_on(&mut client, self.button).await {
            Ok(result) => result,
            Err(PressError::BeforeSending(error)) => return Err(AttemptError::Lost(error)),
            Err(PressError::WhileSending(error)) => return Err(AttemptError::Final(error)),
        };
        client.close().await;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_like_cpp() {
        assert_eq!(button_frame("HOME"), "type:button\nname:HOME\n\n");
    }

    #[test]
    fn resource_paths() {
        assert_eq!(
            resource_path("wss://192.168.1.2:3001/resources/abc/netinput.pointer.sock"),
            Some("/resources/abc/netinput.pointer.sock")
        );
        assert_eq!(resource_path("/resources/x"), Some("/resources/x"));
        assert_eq!(resource_path("wss://192.168.1.2:3001/other/x"), None);
        assert_eq!(resource_path(""), None);
    }
}
