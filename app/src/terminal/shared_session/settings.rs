use std::time::Duration;

use settings::{
    macros::define_settings_group, RespectUserSyncSetting, Setting, SupportedPlatforms, SyncToCloud,
};
use warpui::{AppContext, SingletonEntity, UpdateModel};

define_settings_group!(SharedSessionSettings, settings: [
    session_sharing_server_url_override: SessionSharingServerUrlOverride {
        type: Option<String>,
        default: None,
        supported_platforms: SupportedPlatforms::ALL,
        sync_to_cloud: SyncToCloud::Never,
        private: true,
    },
    onboarding_block_shown: SessionSharingOnboardingBlockShown {
        type: bool,
        default: false,
        supported_platforms: SupportedPlatforms::ALL,
        sync_to_cloud: SyncToCloud::Globally(RespectUserSyncSetting::Yes),
        private: true,
    },
    inactivity_period_before_ending_session: InactivityPeriodBeforeEndingSession {
        type: Duration,
        // After a total of 30 min of inactivity, we will end the session
        default: Duration::from_secs(1800),
        supported_platforms: SupportedPlatforms::ALL,
        sync_to_cloud: SyncToCloud::Globally(RespectUserSyncSetting::Yes),
        private: true,
    },
    inactivity_period_before_warning: InactivityPeriodBeforeWarning {
        type: Duration,
        // After a total of 25 min of inactivity, we will show a warning modal
        default: Duration::from_secs(1500),
        supported_platforms: SupportedPlatforms::ALL,
        sync_to_cloud: SyncToCloud::Globally(RespectUserSyncSetting::Yes),
        private: true,
    },
    inactivity_period_before_revoking_roles: InactivityPeriodBeforeRevokingRoles {
        type: Duration,
        // After a total of 10 min of inactivity, we will revoke all executor roles
        default: Duration::from_secs(600),
        supported_platforms: SupportedPlatforms::ALL,
        sync_to_cloud: SyncToCloud::Globally(RespectUserSyncSetting::Yes),
        private: true,
    },
    // Killswitch: when false, the sharer ignores viewer terminal size reports.
    viewer_driven_sizing_enabled: ViewerDrivenSizingEnabled {
        type: bool,
        default: true,
        supported_platforms: SupportedPlatforms::ALL,
        sync_to_cloud: SyncToCloud::Globally(RespectUserSyncSetting::Yes),
        private: true,
    },
]);

impl SharedSessionSettings {
    pub fn register_and_subscribe_to_events(app: &mut AppContext) {
        Self::register(app);
        Self::apply_session_sharing_server_url_override(app);

        app.update_model(&Self::handle(app), |_settings, ctx| {
            ctx.subscribe_to_model(&Self::handle(ctx), |settings, event, _ctx| {
                if matches!(
                    event,
                    SharedSessionSettingsChangedEvent::SessionSharingServerUrlOverride { .. }
                ) {
                    Self::apply_session_sharing_server_url_override_value(
                        settings.session_sharing_server_url_override.value().clone(),
                    );
                }
            });
        });
    }

    pub fn apply_session_sharing_server_url_override(ctx: &AppContext) {
        let value = Self::as_ref(ctx)
            .session_sharing_server_url_override
            .value()
            .clone();
        Self::apply_session_sharing_server_url_override_value(value);
    }

    fn apply_session_sharing_server_url_override_value(value: Option<String>) {
        if let Err(err) =
            crate::channel::ChannelState::set_session_sharing_server_url_settings_override(value)
        {
            log::error!("Invalid persisted session sharing server URL override: {err:#}");
            let _ = crate::channel::ChannelState::set_session_sharing_server_url_settings_override(
                None::<String>,
            );
        }
    }

    /// Returns time between showing the inactivity warning modal and ending the session.
    pub fn inactivity_period_between_warning_and_ending_session(&self) -> Duration {
        *self.inactivity_period_before_ending_session.value()
            - *self.inactivity_period_before_warning.value()
    }

    /// Returns time between revoking roles and showing the inactivity warning modal.
    pub fn inactivity_period_between_revoking_roles_and_warning(&self) -> Duration {
        *self.inactivity_period_before_warning.value()
            - *self.inactivity_period_before_revoking_roles.value()
    }
}

#[cfg(test)]
mod tests {
    use settings::{PrivatePreferences, PublicPreferences, SettingsManager};
    use warpui::{App, SingletonEntity as _};
    use warpui_extras::user_preferences;

    use super::*;

    fn init_test_app(ctx: &mut warpui::AppContext) {
        ctx.add_singleton_model(move |_| {
            PublicPreferences::new(
                Box::<user_preferences::in_memory::InMemoryPreferences>::default(),
            )
        });
        ctx.add_singleton_model(move |_| {
            PrivatePreferences::new(
                Box::<user_preferences::in_memory::InMemoryPreferences>::default(),
            )
        });
        ctx.add_singleton_model(|_| SettingsManager::default());
        SharedSessionSettings::register_and_subscribe_to_events(ctx);
    }

    #[test]
    fn session_sharing_server_url_override_change_does_not_reenter_settings_lookup() {
        App::test((), |mut app| async move {
            crate::channel::ChannelState::set_session_sharing_server_url_settings_override(
                None::<String>,
            )
            .unwrap();

            app.update(init_test_app);

            app.update(|ctx| {
                SharedSessionSettings::handle(ctx).update(ctx, |settings, ctx| {
                    settings
                        .session_sharing_server_url_override
                        .set_value(Some("ws://settings.example".to_owned()), ctx)
                        .unwrap();
                });
            });

            crate::channel::ChannelState::set_session_sharing_server_url_settings_override(
                None::<String>,
            )
            .unwrap();
        });
    }
}
