// Tauri command handlers must take owned values: `State<'_, _>` is the framework's
// preferred wrapper, and serde-deserialized payloads (Vec, String, ...) cannot be borrowed.
#![allow(clippy::needless_pass_by_value)]

use serde::Deserialize;
use tauri::{AppHandle, Runtime, State, command, plugin::PermissionState};

use crate::{NotificationData, Notifications, Result};

#[derive(Debug, Deserialize)]
#[cfg_attr(target_os = "android", derive(serde::Serialize))]
#[allow(dead_code)]
pub struct NotificationIdentifier {
    pub id: i32,
    #[allow(dead_code)]
    pub tag: Option<String>,
}

#[command]
pub async fn is_permission_granted<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<Option<bool>> {
    let state = notification.permission_state().await?;
    match state {
        PermissionState::Granted => Ok(Some(true)),
        PermissionState::Denied => Ok(Some(false)),
        PermissionState::Prompt | PermissionState::PromptWithRationale => Ok(None),
    }
}

/// The OS permission as a state, without asking. The Flex app reads it before deciding whether to prompt.
#[command]
pub async fn permission_state<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<PermissionState> {
    notification.permission_state().await
}

#[command]
pub async fn request_permission<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<PermissionState> {
    notification.request_permission().await
}

#[command]
pub async fn register_for_push_notifications<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<String> {
    notification.register_for_push_notifications().await
}

/// Windows only: the WNS channel with its expiry (`register_for_push_notifications` returns just the URI).
#[cfg(all(target_os = "windows", not(feature = "notify-rust")))]
#[command]
pub async fn get_push_channel<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<crate::PushChannelInfo> {
    notification.push_channel().await
}

#[command]
pub async fn unregister_for_push_notifications<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<()> {
    #[cfg(all(desktop, target_os = "linux", feature = "push-notifications"))]
    {
        notification.unregister_for_push_notifications_async().await
    }
    #[cfg(not(all(desktop, target_os = "linux", feature = "push-notifications")))]
    {
        notification.unregister_for_push_notifications()
    }
}

#[cfg(all(desktop, target_os = "linux", feature = "push-notifications"))]
#[command]
pub async fn list_distributors<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<Vec<String>> {
    notification.list_distributors().await
}

#[cfg(all(desktop, target_os = "linux", feature = "push-notifications"))]
#[command]
pub async fn set_distributor<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
    name: String,
) -> Result<()> {
    notification.set_distributor(name).await
}

#[cfg(all(desktop, target_os = "linux", feature = "push-notifications"))]
#[command]
pub async fn set_token<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
    token: String,
) -> Result<()> {
    notification.set_token(token).await
}

#[command]
pub async fn notify<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
    options: NotificationData,
) -> Result<()> {
    let mut builder = notification.builder();
    builder.data = options;
    builder.show().await
}

#[command]
pub async fn register_action_types<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
    types: Vec<crate::ActionType>,
) -> Result<()> {
    notification.register_action_types(types)
}

#[command]
pub async fn get_pending<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<Vec<crate::PendingNotification>> {
    notification.pending().await
}

#[command]
pub async fn get_active<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<Vec<crate::ActiveNotification>> {
    notification.active().await
}

#[command]
pub fn set_click_listener_active<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
    active: bool,
) -> Result<()> {
    notification.set_click_listener_active(active)
}

#[command]
pub fn remove_active<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
    notifications: Vec<NotificationIdentifier>,
) -> Result<()> {
    // Android names a notification by tag AND id. One that Firebase drew for a push has id 0 and only its tag tells it from the others.
    #[cfg(target_os = "android")]
    return notification.remove_active_tagged(notifications);
    #[cfg(not(target_os = "android"))]
    {
        let ids: Vec<i32> = notifications.into_iter().map(|n| n.id).collect();
        notification.remove_active(ids)
    }
}

#[command]
pub fn remove_all<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<()> {
    notification.remove_all_active()
}

#[command]
pub fn cancel<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
    notifications: Vec<i32>,
) -> Result<()> {
    notification.cancel(notifications)
}

#[command]
pub fn cancel_all<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<()> {
    notification.cancel_all()
}

#[command]
pub fn create_channel<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
    channel: crate::Channel,
) -> Result<()> {
    notification.create_channel(channel)
}

#[command]
pub fn delete_channel<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
    id: String,
) -> Result<()> {
    notification.delete_channel(id)
}

/// Open this app's notification settings in the system settings (Android only; other platforms return an error).
#[command]
pub fn open_notification_settings<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<()> {
    notification.open_notification_settings()
}

/// The number on the app icon; 0 takes it away. Answers whether this platform has such a number: iOS, macOS and the packaged Windows
/// app do, the others answer `false` and change nothing.
#[command]
pub async fn set_badge_count<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
    count: u32,
) -> Result<bool> {
    notification.set_badge_count(count).await
}

#[command]
pub fn list_channels<R: Runtime>(
    _app: AppHandle<R>,
    notification: State<'_, Notifications<R>>,
) -> Result<Vec<crate::Channel>> {
    notification.list_channels()
}
