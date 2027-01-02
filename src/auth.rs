use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process;

use anyhow::{Context as _, Result, anyhow};
use base64::{Engine as _, engine::general_purpose::STANDARD as base64_standard};
use regex_lite::Regex;
use reqwest::blocking::{Request, Response};
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderName, HeaderValue, WWW_AUTHENTICATE};
use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cli::AuthType;
use crate::middleware::{Context, Middleware};
use crate::netrc;
use crate::redirect::is_cross_domain_redirect;
use crate::utils::{clone_request, is_path};

#[derive(Debug, PartialEq, Eq)]
pub enum Auth {
    Bearer(String),
    Basic(String, Option<String>),
    Digest(String, String),
}

impl Auth {
    pub fn from_str(auth: &str, auth_type: AuthType, host: &str) -> Result<Auth> {
        match auth_type {
            AuthType::Basic => {
                let (username, password) = parse_auth(auth, host)?;
                Ok(Auth::Basic(username, password))
            }
            AuthType::Digest => {
                let (username, password) = parse_auth(auth, host)?;
                Ok(Auth::Digest(
                    username,
                    password.unwrap_or_else(|| "".into()),
                ))
            }
            AuthType::Bearer => Ok(Auth::Bearer(auth.into())),
        }
    }

    pub fn from_netrc(auth_type: AuthType, entry: netrc::Entry) -> Option<Auth> {
        match auth_type {
            AuthType::Basic => Some(Auth::Basic(entry.login?, Some(entry.password))),
            AuthType::Bearer => Some(Auth::Bearer(entry.password)),
            AuthType::Digest => Some(Auth::Digest(entry.login?, entry.password)),
        }
    }
}

pub fn parse_auth(auth: &str, host: &str) -> io::Result<(String, Option<String>)> {
    if let Some(cap) = Regex::new(r"^([^:]*):$").unwrap().captures(auth) {
        Ok((cap[1].to_string(), None))
    } else if let Some(cap) = Regex::new(r"^(.*?):(.+)$").unwrap().captures(auth) {
        let username = cap[1].to_string();
        let password = cap[2].to_string();
        Ok((username, Some(password)))
    } else {
        let username = auth.to_string();
        let prompt = format!("http: password for {username}@{host}: ");
        let password = rpassword::prompt_password(prompt)?;
        Ok((username, Some(password)))
    }
}

pub struct DigestAuthMiddleware<'a> {
    username: &'a str,
    password: &'a str,
}

impl<'a> DigestAuthMiddleware<'a> {
    pub fn new(username: &'a str, password: &'a str) -> Self {
        DigestAuthMiddleware { username, password }
    }
}

impl Middleware for DigestAuthMiddleware<'_> {
    fn handle(&mut self, mut ctx: Context, mut request: Request) -> Result<Response> {
        let mut response = self.next(&mut ctx, clone_request(&mut request)?)?;
        match response.headers().get(WWW_AUTHENTICATE) {
            Some(wwwauth) if response.status() == StatusCode::UNAUTHORIZED => {
                let uri = match request.url().query() {
                    Some(query) => format!("{}?{}", request.url().path(), query),
                    None => request.url().path().to_string(),
                };
                let method = digest_auth::HttpMethod(request.method().as_str().into());
                let mut context = digest_auth::AuthContext::new_with_method(
                    self.username,
                    self.password,
                    &uri,
                    None::<&[u8]>,
                    method,
                );
                if let Some(cnonc) = std::env::var_os("XH_TEST_DIGEST_AUTH_CNONCE") {
                    context.set_custom_cnonce(cnonc.to_string_lossy().to_string());
                }
                let mut prompt = digest_auth::parse(wwwauth.to_str()?)?;
                let answer = prompt.respond(&context)?.to_header_string();
                request
                    .headers_mut()
                    .insert(AUTHORIZATION, HeaderValue::from_str(&answer)?);
                self.print(&mut ctx, &mut response, &mut request)?;
                Ok(self.next(&mut ctx, request)?)
            }
            _ => Ok(response),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum PluginInput<'a> {
    Auth {
        url: &'a str,
        auth: &'a [String],
    },
    AuthSign {
        method: &'a str,
        url: &'a str,
        headers: &'a [Header],
        body_base64: Option<&'a str>,
        auth: &'a [String],
    },
}

#[derive(Debug, Serialize, Deserialize)]
struct Header {
    name: String,
    value: String,
}

#[derive(Debug, Deserialize)]
struct PluginResponse {
    add_headers: Option<Vec<Header>>,

    #[serde(flatten)]
    extra: HashMap<String, Value>,
}

#[derive(Debug, Deserialize)]
struct PluginResponseErr {
    error_message: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct AuthPlugin {
    plugin_path: PathBuf,
    url: Url,
    auth: Vec<String>,
    is_auth_sign: bool,
    prev_header_names: Vec<HeaderName>,
}

impl AuthPlugin {
    pub fn new(name_or_path: OsString, url: Url, auth: Vec<String>, is_auth_sign: bool) -> Self {
        let mut name_with_prefix = OsString::from("xh-plugin-");
        let plugin_path = std::path::PathBuf::from(if is_path(&name_or_path) {
            &name_or_path
        } else {
            name_with_prefix.push(&name_or_path);
            &name_with_prefix
        });

        AuthPlugin {
            plugin_path,
            url,
            auth,
            is_auth_sign,
            prev_header_names: Vec::new(),
        }
    }

    pub fn exec(&mut self, request: &mut Request) -> Result<()> {
        for header_name in self.prev_header_names.iter() {
            request.headers_mut().remove(header_name);
        }
        if is_cross_domain_redirect(request.url(), &self.url) {
            return Ok(());
        }

        let mut body_base64 = None;
        let plugin_input = if !self.is_auth_sign {
            PluginInput::Auth {
                url: request.url().as_str(),
                auth: &self.auth,
            }
        } else {
            if let Some(body) = request.body_mut() {
                let body = body.buffer()?;
                body_base64 = Some(base64_standard.encode(body));
            }
            PluginInput::AuthSign {
                method: request.method().as_str(),
                url: request.url().as_str(),
                headers: &request
                    .headers()
                    .iter()
                    .map(|(name, value)| {
                        Ok(Header {
                            name: name.to_string(),
                            value: value.to_str()?.into(),
                        })
                    })
                    .collect::<Result<Vec<_>>>()?,
                body_base64: body_base64.as_deref(),
                auth: &self.auth,
            }
        };

        log::debug!("Spawning plugin {:?}", self.plugin_path);
        let mut child = process::Command::new(&self.plugin_path)
            .env(
                "XH_PLUGIN",
                if !self.is_auth_sign {
                    "auth"
                } else {
                    "auth-sign"
                },
            )
            .env("XH_VERSION", env!("CARGO_PKG_VERSION"))
            .stdin(process::Stdio::piped())
            .stdout(process::Stdio::piped())
            .spawn()
            .map_err(|e| anyhow!("Unable to spawn plugin {:?}: {}", self.plugin_path, e))?;

        let child_stdin = child.stdin.as_mut().unwrap();
        log::debug!("Writing to plugin's stdin");
        child_stdin.write_all(&serde_json::to_vec(&plugin_input)?)?;

        let output = child
            .wait_with_output()
            .context("Failed to wait for plugin output")?;

        if !output.status.success() {
            if let Ok(PluginResponseErr { error_message }) = serde_json::from_slice(&output.stdout)
            {
                return Err(anyhow!(error_message));
            } else {
                log::debug!(
                    "Failed to parse plugin output: {:?}",
                    String::from_utf8_lossy(&output.stdout),
                )
            }
            if let Some(code) = output.status.code() {
                return Err(anyhow!("Plugin exited with exit code {}", code,));
            } else {
                // Usually means termination by a signal
                return Err(anyhow!("Plugin exited no exit code",));
            }
        }

        let plugin_output =
            serde_json::from_slice::<PluginResponse>(&output.stdout).with_context(|| {
                format!(
                    "Failed to parse plugin output: {:?}",
                    String::from_utf8_lossy(&output.stdout),
                )
            })?;

        for key in plugin_output.extra.keys() {
            log::debug!("Unknown {key:?} key received from plugin");
        }

        let headers = plugin_output
            .add_headers
            .unwrap_or_default()
            .iter()
            .map(|Header { name, value }| Ok((name.try_into()?, value.try_into()?)))
            .collect::<Result<HeaderMap>>()?;

        self.prev_header_names = headers.keys().cloned().collect();

        request.headers_mut().extend(headers);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsing() {
        let expected = vec![
            ("user:", ("user", None)),
            ("user:password", ("user", Some("password"))),
            ("user:pass:with:colons", ("user", Some("pass:with:colons"))),
            (":", ("", None)),
            (":password", ("", Some("password"))),
            (":pass:with:colons", ("", Some("pass:with:colons"))),
        ];
        for (input, output) in expected {
            let (user, pass) = parse_auth(input, "").unwrap();
            assert_eq!(output, (user.as_str(), pass.as_deref()));
        }
    }
}
