use settings::Setting;
use url::Url;
use warpui::{
    elements::{
        Align, CrossAxisAlignment, Element, Empty, Flex, MouseStateHandle, ParentElement,
        Shrinkable, Text,
    },
    ui_components::components::{Coords, UiComponent, UiComponentStyles},
    AppContext, Entity, SingletonEntity, TypedActionView, View, ViewContext, ViewHandle,
};

use crate::{
    appearance::Appearance,
    channel::{Channel, ChannelState},
    editor::{EditorView, Event as EditorEvent, SingleLineEditorOptions, TextOptions},
    report_if_error,
    terminal::shared_session::settings::{
        SharedSessionSettings, SharedSessionSettingsChangedEvent,
    },
    themes,
};

use super::{
    settings_page::{
        build_reset_button, render_body_item, AdditionalInfo, MatchData, PageType,
        SettingsPageMeta, SettingsPageViewHandle, SettingsWidget, CONTENT_FONT_SIZE,
    },
    LocalOnlyIconState, SettingsSection, ToggleState,
};

#[derive(Debug, Clone)]
pub enum OssSettingsPageAction {
    ResetSessionSharingServerUrl,
}

pub struct OssSettingsPageView {
    page: PageType<Self>,
    session_sharing_server_url_editor: ViewHandle<EditorView>,
    valid_session_sharing_server_url: bool,
}

impl OssSettingsPageView {
    pub fn new(ctx: &mut ViewContext<Self>) -> Self {
        let editor_options = SingleLineEditorOptions {
            text: TextOptions::ui_font_size(Appearance::as_ref(ctx)),
            ..Default::default()
        };
        let session_sharing_server_url_editor =
            ctx.add_typed_action_view(|ctx| EditorView::single_line(editor_options, ctx));

        session_sharing_server_url_editor.update(ctx, |editor, ctx| {
            editor.set_placeholder_text("wss://sessions.app.warp.dev", ctx);
        });

        ctx.subscribe_to_view(&session_sharing_server_url_editor, |me, _, event, ctx| {
            me.handle_session_sharing_server_url_editor_event(event, ctx);
        });

        ctx.subscribe_to_model(&SharedSessionSettings::handle(ctx), |me, _, event, ctx| {
            if matches!(
                event,
                SharedSessionSettingsChangedEvent::SessionSharingServerUrlOverride { .. }
            ) {
                me.sync_editor_from_settings(ctx);
            }
        });

        let mut page = Self {
            page: PageType::new_uncategorized(
                vec![Box::new(SessionSharingServerUrlWidget::default())],
                Some("OSS"),
            ),
            session_sharing_server_url_editor,
            valid_session_sharing_server_url: true,
        };
        page.sync_editor_from_settings(ctx);
        page
    }

    fn sync_editor_from_settings(&mut self, ctx: &mut ViewContext<Self>) {
        let value = SharedSessionSettings::as_ref(ctx)
            .session_sharing_server_url_override
            .value()
            .clone()
            .unwrap_or_default();
        self.session_sharing_server_url_editor
            .update(ctx, |editor, ctx| {
                editor.set_buffer_text(&value, ctx);
            });
        self.valid_session_sharing_server_url = validate_session_sharing_server_url(&value);
        ctx.notify();
    }

    fn handle_session_sharing_server_url_editor_event(
        &mut self,
        event: &EditorEvent,
        ctx: &mut ViewContext<Self>,
    ) {
        match event {
            EditorEvent::Edited(_) => {
                let buffer_text = self
                    .session_sharing_server_url_editor
                    .as_ref(ctx)
                    .buffer_text(ctx);
                self.valid_session_sharing_server_url =
                    validate_session_sharing_server_url(buffer_text.as_str());
                ctx.notify();
            }
            EditorEvent::Enter | EditorEvent::Blurred => {
                self.save_session_sharing_server_url(ctx);
            }
            EditorEvent::Escape => ctx.emit(super::settings_page::SettingsPageEvent::FocusModal),
            _ => {}
        }
    }

    fn save_session_sharing_server_url(&mut self, ctx: &mut ViewContext<Self>) {
        let buffer_text = self
            .session_sharing_server_url_editor
            .as_ref(ctx)
            .buffer_text(ctx);

        let Some(new_value) = parse_session_sharing_server_url(buffer_text.as_str()) else {
            self.valid_session_sharing_server_url = false;
            ctx.notify();
            return;
        };

        SharedSessionSettings::handle(ctx).update(ctx, |settings, ctx| {
            if let Some(new_value) = new_value {
                report_if_error!(settings
                    .session_sharing_server_url_override
                    .set_value(Some(new_value), ctx));
            } else {
                report_if_error!(settings
                    .session_sharing_server_url_override
                    .clear_value(ctx));
            }
        });
        self.valid_session_sharing_server_url = true;
        ctx.notify();
    }
}

impl Entity for OssSettingsPageView {
    type Event = super::settings_page::SettingsPageEvent;
}

impl TypedActionView for OssSettingsPageView {
    type Action = OssSettingsPageAction;

    fn handle_action(&mut self, action: &Self::Action, ctx: &mut ViewContext<Self>) {
        match action {
            OssSettingsPageAction::ResetSessionSharingServerUrl => {
                SharedSessionSettings::handle(ctx).update(ctx, |settings, ctx| {
                    report_if_error!(settings
                        .session_sharing_server_url_override
                        .clear_value(ctx));
                });
                self.sync_editor_from_settings(ctx);
            }
        }
    }
}

impl View for OssSettingsPageView {
    fn ui_name() -> &'static str {
        "OssSettingsPage"
    }

    fn render(&self, app: &AppContext) -> Box<dyn Element> {
        self.page.render(self, app)
    }
}

impl SettingsPageMeta for OssSettingsPageView {
    fn section() -> SettingsSection {
        SettingsSection::Oss
    }

    fn should_render(&self, _ctx: &AppContext) -> bool {
        matches!(ChannelState::channel(), Channel::Oss)
    }

    fn update_filter(&mut self, query: &str, ctx: &mut ViewContext<Self>) -> MatchData {
        self.page.update_filter(query, ctx)
    }

    fn scroll_to_widget(&mut self, widget_id: &'static str) {
        self.page.scroll_to_widget(widget_id)
    }

    fn clear_highlighted_widget(&mut self) {
        self.page.clear_highlighted_widget();
    }
}

impl From<ViewHandle<OssSettingsPageView>> for SettingsPageViewHandle {
    fn from(view_handle: ViewHandle<OssSettingsPageView>) -> Self {
        SettingsPageViewHandle::Oss(view_handle)
    }
}

#[derive(Default)]
struct SessionSharingServerUrlWidget {
    info_icon_state: MouseStateHandle,
    local_only_icon_state: MouseStateHandle,
    reset_button_state: MouseStateHandle,
}

impl SettingsWidget for SessionSharingServerUrlWidget {
    type View = OssSettingsPageView;

    fn search_terms(&self) -> &str {
        "oss open source session sharing server url custom"
    }

    fn render(
        &self,
        view: &Self::View,
        appearance: &Appearance,
        app: &AppContext,
    ) -> Box<dyn Element> {
        let settings = SharedSessionSettings::as_ref(app);
        let has_override = settings
            .session_sharing_server_url_override
            .value()
            .is_some();
        let border_color = if view.valid_session_sharing_server_url {
            None
        } else {
            Some(themes::theme::Fill::error().into())
        };

        let input = appearance
            .ui_builder()
            .text_input(view.session_sharing_server_url_editor.clone())
            .with_style(UiComponentStyles {
                width: Some(360.),
                padding: Some(Coords {
                    top: 4.,
                    bottom: 4.,
                    left: 6.,
                    right: 6.,
                }),
                background: Some(appearance.theme().surface_2().into()),
                border_color,
                font_family_id: Some(appearance.monospace_font_family()),
                ..Default::default()
            })
            .build()
            .finish();

        let mut input_column = Flex::column()
            .with_cross_axis_alignment(CrossAxisAlignment::End)
            .with_child(input);

        if !view.valid_session_sharing_server_url {
            input_column.add_child(
                Align::new(
                    Text::new(
                        "Use a ws:// or wss:// URL.",
                        appearance.ui_font_family(),
                        CONTENT_FONT_SIZE,
                    )
                    .with_color(themes::theme::Fill::error().into())
                    .finish(),
                )
                .right()
                .finish(),
            );
        }

        if has_override {
            input_column.add_child(
                build_reset_button(appearance, self.reset_button_state.clone(), true)
                    .build()
                    .on_click(|ctx, _, _| {
                        ctx.dispatch_typed_action(
                            OssSettingsPageAction::ResetSessionSharingServerUrl,
                        );
                    })
                    .finish(),
            );
        } else {
            input_column.add_child(Empty::new().finish());
        }

        let effective_server = ChannelState::session_sharing_server_url()
            .map(|url| url.into_owned())
            .unwrap_or_else(|| "disabled".to_owned());
        let description = format!(
            "Leave empty to use the default server for this channel. Current server: {effective_server}"
        );

        render_body_item::<OssSettingsPageAction>(
            "Session sharing server URL".to_owned(),
            Some(AdditionalInfo {
                mouse_state: self.info_icon_state.clone(),
                on_click_action: None,
                secondary_text: None,
                tooltip_override_text: Some(
                    "Overrides the websocket endpoint used for creating and joining shared sessions."
                        .to_owned(),
                ),
            }),
            LocalOnlyIconState::Visible {
                mouse_state: self.local_only_icon_state.clone(),
                custom_tooltip: Some(
                    "This setting is stored only on this device and is not synced.".to_owned(),
                ),
            },
            ToggleState::Enabled,
            appearance,
            Shrinkable::new(1., input_column.finish()).finish(),
            Some(description),
        )
    }
}

fn parse_session_sharing_server_url(value: &str) -> Option<Option<String>> {
    let value = value.trim();
    if value.is_empty() {
        return Some(None);
    }

    validate_session_sharing_server_url(value).then(|| Some(value.to_owned()))
}

fn validate_session_sharing_server_url(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() {
        return true;
    }

    Url::parse(value).is_ok_and(|url| matches!(url.scheme(), "ws" | "wss"))
}
