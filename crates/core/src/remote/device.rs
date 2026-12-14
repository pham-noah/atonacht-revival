//! "Sign in with GitHub" for sync: the OAuth device flow (docs/design/sync.md §2.2).
//!
//! The app asks GitHub for a code, shows it and opens `github.com/login/device`; the person
//! approves in the browser; the app polls until GitHub hands back a token. No pasting, no
//! token expiry to manage (a GitHub App's user token refreshes itself), and the client id
//! below is public by design — the device flow needs no secret.
//!
//! The client id is blank until the maintainer registers the app (docs/design/sync-setup.md).
//! Blank means the button says so and does nothing; a filled one turns the whole flow on.

use super::{Http, Request, Result};

/// The GitHub App's public client id (`Iv…`). Registration: docs/design/sync-setup.md.
pub const CLIENT_ID: &str = "Iv23liZzwgT1jFqWGwoS";

/// Whether the sign-in button can run at all.
pub fn available() -> bool {
    !CLIENT_ID.is_empty()
}

/// One step of the flow, as the page needs to show it.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Show this code, open this page: the person is approving in the browser now.
    /// `device_code` is what the polls ride on; it is never shown.
    Code {
        code: String,
        url: String,
        device_code: String,
        interval: u64,
    },
    /// Still waiting: poll again after this many seconds.
    Wait(u64),
    /// Approved: the token to keep on this computer (and its refresh token, when offered).
    Done { token: String, refresh: String },
    /// Denied, expired or dead: the page says what happened in plain words.
    Gone(String),
}

/// The first step: ask for a code. `http` is the same transport sync itself rides.
pub fn begin<H: Http>(http: &H) -> Result<Step> {
    if !available() {
        return Ok(Step::Gone("not-registered".into()));
    }
    let body = format!("client_id={}&scope=repo", url_encode(CLIENT_ID));
    let r = http.send(Request {
        method: "POST".into(),
        url: "https://github.com/login/device/code".into(),
        headers: vec![
            ("Accept".into(), "application/json".into()),
            (
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            ),
        ],
        body: Some(body.into_bytes()),
    })?;
    Ok(read(&r))
}

/// The next step: ask whether the code has been approved yet.
pub fn poll<H: Http>(http: &H, device_code: &str) -> Result<Step> {
    if !available() {
        return Ok(Step::Gone("not-registered".into()));
    }
    let body = format!(
        "client_id={}&device_code={}&grant_type=urn:ietf:params:oauth:grant-type:device_code",
        url_encode(CLIENT_ID),
        url_encode(device_code)
    );
    let r = http.send(Request {
        method: "POST".into(),
        url: "https://github.com/login/oauth/access_token".into(),
        headers: vec![
            ("Accept".into(), "application/json".into()),
            (
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            ),
        ],
        body: Some(body.into_bytes()),
    })?;
    Ok(read(&r))
}

fn read(r: &super::Response) -> Step {
    let v: serde_json::Value = match serde_json::from_slice(&r.body) {
        Ok(v) => v,
        Err(_) => return Step::Gone("bad-answer".into()),
    };
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let n = |k: &str| v.get(k).and_then(|x| x.as_u64()).unwrap_or(5);
    if !s("access_token").is_empty() {
        return Step::Done {
            token: s("access_token"),
            refresh: s("refresh_token"),
        };
    }
    match s("error").as_str() {
        // The person has not approved yet: GitHub asks us to slow down and try again.
        "authorization_pending" => Step::Wait(n("interval").max(5)),
        "slow_down" => Step::Wait(n("interval").max(5) + 5),
        "expired_token" => Step::Gone("expired".into()),
        "access_denied" => Step::Gone("denied".into()),
        // A code was issued: this is `begin`'s answer, carrying the code to show.
        _ if !s("device_code").is_empty() => Step::Code {
            code: s("user_code"),
            url: {
                let u = s("verification_uri");
                if u.is_empty() {
                    s("verification_url")
                } else {
                    u
                }
            },
            device_code: s("device_code"),
            interval: n("interval").max(5),
        },
        other => Step::Gone(if other.is_empty() {
            "bad-answer".into()
        } else {
            other.to_string()
        }),
    }
}

/// Trade a refresh token for a fresh access token (a GitHub App's user token expires in
/// hours; the refresh token is valid for six months). Returns the new access token and,
/// when GitHub rotates it, the new refresh token.
pub fn refresh_token<H: Http>(http: &H, refresh: &str) -> Result<(String, String)> {
    if !available() || refresh.is_empty() {
        return Ok((String::new(), String::new()));
    }
    let body = format!(
        "client_id={}&grant_type=refresh_token&refresh_token={}",
        url_encode(CLIENT_ID),
        url_encode(refresh)
    );
    let r = http.send(Request {
        method: "POST".into(),
        url: "https://github.com/login/oauth/access_token".into(),
        headers: vec![
            ("Accept".into(), "application/json".into()),
            (
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            ),
        ],
        body: Some(body.into_bytes()),
    })?;
    let v: serde_json::Value = serde_json::from_slice(&r.body)
        .map_err(|e| super::Error::Other(format!("refresh: {e}")))?;
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    Ok((s("access_token"), s("refresh_token")))
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(status: u16, body: serde_json::Value) -> crate::remote::Response {
        crate::remote::Response {
            status,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: body.to_string().into_bytes(),
        }
    }

    #[test]
    fn an_issued_code_comes_back_with_the_page_to_open() {
        // Registered only in a build that carries the id; the transport is what is under test,
        // so drive `read` there directly when the constant is blank.
        let issued = answer(
            200,
            json!({
                "device_code": "dc-1", "user_code": "WDJB-MJHT",
                "verification_uri": "https://github.com/login/device",
                "verification_url": "https://github.com/login/device",
                "expires_in": 900, "interval": 5
            }),
        );
        assert_eq!(
            read(&issued),
            Step::Code {
                code: "WDJB-MJHT".into(),
                url: "https://github.com/login/device".into(),
                device_code: "dc-1".into(),
                interval: 5
            }
        );
    }

    #[test]
    fn the_poll_reads_wait_done_and_denied() {
        let wait = answer(
            200,
            json!({ "error": "authorization_pending", "interval": 5 }),
        );
        assert_eq!(read(&wait), Step::Wait(5));
        let slow = answer(200, json!({ "error": "slow_down", "interval": 5 }));
        assert_eq!(read(&slow), Step::Wait(10));
        let done = answer(
            200,
            json!({ "access_token": "ghu_tok", "refresh_token": "ghr_ref" }),
        );
        assert_eq!(
            read(&done),
            Step::Done {
                token: "ghu_tok".into(),
                refresh: "ghr_ref".into()
            }
        );
        let denied = answer(200, json!({ "error": "access_denied" }));
        assert_eq!(read(&denied), Step::Gone("denied".into()));
        let expired = answer(200, json!({ "error": "expired_token" }));
        assert_eq!(read(&expired), Step::Gone("expired".into()));
    }

    #[test]
    fn form_values_are_encoded() {
        assert_eq!(url_encode("a b:c/d"), "a%20b%3Ac%2Fd");
        assert_eq!(url_encode("WDJB-MJHT"), "WDJB-MJHT");
    }
}
