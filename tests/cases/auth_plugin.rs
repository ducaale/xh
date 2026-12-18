use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

use indoc::indoc;

use crate::prelude::*;

fn path_with_plugins_dir() -> OsString {
    let path = env::var_os("PATH").expect("PATH var missing");
    env::join_paths(
        std::iter::once(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/plugins"
        )))
        .chain(env::split_paths(&path)),
    )
    .unwrap()
}

#[test]
fn set_auth_based_on_url() {
    get_command()
        .env("PATH", path_with_plugins_dir())
        .args([
            "example.com",
            "--offline",
            if cfg!(windows) {
                "--auth-plugin=token.cmd"
            } else {
                "--auth-plugin=token"
            },
        ])
        .assert()
        .stdout(indoc! {r#"
            GET / HTTP/1.1
            Accept: */*
            Accept-Encoding: gzip, deflate, br, zstd
            Connection: keep-alive
            Host: http.mock
            User-Agent: xh/0.0.0 (test mode)
            X-Token: 42

        "#});

    // no auth for example.org
    get_command()
        .env("PATH", path_with_plugins_dir())
        .args([
            "example.org",
            "--offline",
            if cfg!(windows) {
                "--auth-plugin=token.cmd"
            } else {
                "--auth-plugin=token"
            },
        ])
        .assert()
        .stdout(indoc! {r#"
            GET / HTTP/1.1
            Accept: */*
            Accept-Encoding: gzip, deflate, br, zstd
            Connection: keep-alive
            Host: http.mock
            User-Agent: xh/0.0.0 (test mode)

        "#});
}

#[test]
fn can_refer_to_plugin_by_path() {
    get_command()
        .args([
            "example.com",
            "--offline",
            if cfg!(windows) {
                "--auth-plugin=./tests/fixtures/plugins/xh-plugin-token.cmd"
            } else {
                "--auth-plugin=./tests/fixtures/plugins/xh-plugin-token"
            },
        ])
        .assert()
        .stdout(indoc! {r#"
            GET / HTTP/1.1
            Accept: */*
            Accept-Encoding: gzip, deflate, br, zstd
            Connection: keep-alive
            Host: http.mock
            User-Agent: xh/0.0.0 (test mode)
            X-Token: 42

        "#});
}

#[test]
fn can_parse_error_from_plugin() {
    get_command()
        .args([
            "example.com",
            "--offline",
            if cfg!(windows) {
                "--auth-plugin=./tests/fixtures/plugins/xh-plugin-token.cmd"
            } else {
                "--auth-plugin=./tests/fixtures/plugins/xh-plugin-token"
            },
            "--auth=secret-token",
        ])
        .assert()
        .stderr(indoc! {r#"
            xh: error: -a/--auth cannot be used with xh-plugin-token
        "#});
}

#[test]
fn generate_signature_from_body() {
    get_command()
        .env("PATH", path_with_plugins_dir())
        .args([
            ":",
            "--offline",
            if cfg!(windows) {
                "--auth-sign-plugin=hmac256.cmd"
            } else {
                "--auth-sign-plugin=hmac256"
            },
            "--auth=123456",
            "hello=world",
        ])
        .assert()
        .stdout(indoc! {r#"
            POST / HTTP/1.1
            Accept: application/json, */*;q=0.5
            Accept-Encoding: gzip, deflate, br, zstd
            Connection: keep-alive
            Content-Length: 17
            Content-Type: application/json
            Host: http.mock
            User-Agent: xh/0.0.0 (test mode)
            X-Signature: af96906743949248f47e5cc5f5bab43b9e59f624740c975d40733822b8b1452f

            {
                "hello": "world"
            }



        "#});
}
