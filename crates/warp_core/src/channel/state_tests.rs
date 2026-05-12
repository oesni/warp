use std::sync::Mutex;

use crate::{
    channel::{Channel, ChannelConfig, ChannelState, OzConfig, WarpServerConfig},
    AppId,
};

use super::derive_http_origin_from_ws_url;

static CHANNEL_STATE_TEST_LOCK: Mutex<()> = Mutex::new(());

fn test_config(default_session_sharing_url: Option<&'static str>) -> ChannelConfig {
    ChannelConfig {
        app_id: AppId::new("dev", "warp", "WarpOss"),
        logfile_name: "".into(),
        server_config: WarpServerConfig {
            server_root_url: "https://app.warp.dev".into(),
            rtc_server_url: "wss://rtc.app.warp.dev/graphql/v2".into(),
            session_sharing_server_url: default_session_sharing_url.map(Into::into),
            firebase_auth_api_key: "".into(),
        },
        oz_config: OzConfig::production(),
        telemetry_config: None,
        autoupdate_config: None,
        crash_reporting_config: None,
        mcp_static_config: None,
    }
}

#[test]
fn wss_becomes_https_and_strips_path() {
    let got = derive_http_origin_from_ws_url("wss://rtc.app.warp.dev/graphql/v2");
    assert_eq!(got.as_deref(), Some("https://rtc.app.warp.dev"));
}

#[test]
fn ws_becomes_http_and_preserves_port() {
    let got = derive_http_origin_from_ws_url("ws://localhost:8080/graphql/v2");
    assert_eq!(got.as_deref(), Some("http://localhost:8080"));
}

#[test]
fn unparseable_input_returns_none() {
    assert!(derive_http_origin_from_ws_url("not a url").is_none());
    assert!(derive_http_origin_from_ws_url("https://app.warp.dev").is_none());
}

#[test]
fn session_sharing_settings_override_falls_back_to_channel_default() {
    let _guard = CHANNEL_STATE_TEST_LOCK.lock().unwrap();
    ChannelState::set(ChannelState::new(
        Channel::Oss,
        test_config(Some("wss://default.example")),
    ));

    assert_eq!(
        ChannelState::session_sharing_server_url().as_deref(),
        Some("wss://default.example")
    );

    ChannelState::set_session_sharing_server_url_settings_override(Some("ws://settings.example"))
        .unwrap();
    assert_eq!(
        ChannelState::session_sharing_server_url().as_deref(),
        Some("ws://settings.example")
    );

    ChannelState::set_session_sharing_server_url_settings_override(None::<String>).unwrap();
    assert_eq!(
        ChannelState::session_sharing_server_url().as_deref(),
        Some("wss://default.example")
    );
    ChannelState::set(ChannelState::init());
}

#[test]
fn session_sharing_cli_override_takes_precedence_over_settings_override() {
    let _guard = CHANNEL_STATE_TEST_LOCK.lock().unwrap();
    ChannelState::set(ChannelState::new(
        Channel::Oss,
        test_config(Some("wss://default.example")),
    ));

    ChannelState::set_session_sharing_server_url_settings_override(Some("ws://settings.example"))
        .unwrap();
    ChannelState::override_session_sharing_server_url("ws://cli.example").unwrap();

    assert_eq!(
        ChannelState::session_sharing_server_url().as_deref(),
        Some("ws://cli.example")
    );
    ChannelState::set(ChannelState::init());
}

#[test]
fn session_sharing_settings_override_is_ignored_on_release_channels() {
    let _guard = CHANNEL_STATE_TEST_LOCK.lock().unwrap();
    ChannelState::set(ChannelState::new(
        Channel::Stable,
        test_config(Some("wss://default.example")),
    ));

    ChannelState::set_session_sharing_server_url_settings_override(Some("ws://settings.example"))
        .unwrap();

    assert_eq!(
        ChannelState::session_sharing_server_url().as_deref(),
        Some("wss://default.example")
    );
    ChannelState::set(ChannelState::init());
}
