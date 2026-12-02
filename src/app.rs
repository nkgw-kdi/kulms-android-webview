use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value, json};
use url::Url;

use crate::background;
use crate::notifications::{self, NotificationItem, NotificationPlan, ShortcutItem};
use crate::platform::{Platform, Result, SharedPlatform};
use crate::totp;
use crate::ui::{self, UiModel, UiRoute};

pub const LOGIN_PORTAL_URL: &str = "https://lms.gakusei.kyoto-u.ac.jp/portal/login";
pub const PORTAL_URL: &str = "https://lms.gakusei.kyoto-u.ac.jp/portal";
const LMS_BASE_URL: &str = "https://lms.gakusei.kyoto-u.ac.jp";
const IIMC_HOST: &str = "auth.iimc.kyoto-u.ac.jp";
const LMS_HOST: &str = "lms.gakusei.kyoto-u.ac.jp";

const STORE_PREFS: &str = "kulms_extension_storage";
const STORE_KEY: &str = "kulms-extension-storage";
const CREDENTIAL_PREFS: &str = "kulms_credentials";
const USERNAME_DATA: &str = "username_data";
const USERNAME_IV: &str = "username_iv";
const PASSWORD_DATA: &str = "password_data";
const PASSWORD_IV: &str = "password_iv";
const TOTP_DATA: &str = "totp_secret_data";
const TOTP_IV: &str = "totp_secret_iv";
const SETTINGS_PREFS: &str = "kulms_settings";
const OFFSETS_KEY: &str = "notificationOffsets";
const NEW_ASSIGNMENT_KEY: &str = "newAssignmentNotification";
const KNOWN_KEYS_KEY: &str = "knownAssignmentKeys";
const SCHEDULED_IDS_KEY: &str = "scheduledAlarmIds";
const BACKGROUND_SYNC_KEY: &str = "backgroundSyncEnabled";
const SYNC_INTERVAL_KEY: &str = "backgroundSyncIntervalMinutes";
const DEFAULT_SYNC_INTERVAL_MINUTES: i64 = 30;
const MIN_SYNC_INTERVAL_MINUTES: i64 = 15;
const MAX_SYNC_INTERVAL_MINUTES: i64 = 1440;
const SYNC_PREFS: &str = "kulms_background";
const SYNC_ASSIGNMENTS_KEY: &str = "syncedAssignments";

#[derive(Debug, Clone)]
struct Credentials {
    username: String,
    password: String,
}

#[derive(Debug, Clone)]
struct PendingLogin {
    username: String,
    password: String,
    credentials_injected: bool,
    totp_injected: bool,
}

#[derive(Debug, Clone)]
struct Settings {
    offsets: Vec<i64>,
    notify_new: bool,
    background_sync: bool,
    sync_interval_minutes: i64,
    known_keys: BTreeSet<String>,
    scheduled_ids: BTreeSet<i32>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Command {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub reload_ui: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toast: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub clear_data: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub scan_qr: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_file: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scripts: Vec<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub probe_login: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub callback: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alarms: Vec<NotificationPlan>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notifications: Vec<NotificationItem>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shortcuts: Vec<ShortcutItem>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cancel_alarm_ids: Vec<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_interval_minutes: Option<i64>,
    #[serde(skip_serializing_if = "is_false")]
    pub open_notification_settings: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub open_exact_alarm_settings: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub open_battery_optimization_settings: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub open_app_details_settings: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Command {
    pub fn ui() -> Self {
        Self {
            screen: Some("ui"),
            reload_ui: true,
            ..Self::default()
        }
    }

    pub fn lms(url: impl Into<String>) -> Self {
        Self {
            screen: Some("lms"),
            url: Some(url.into()),
            ..Self::default()
        }
    }

    pub fn with_toast(mut self, message: impl Into<String>) -> Self {
        self.toast = Some(message.into());
        self
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }
}

pub struct AppState {
    platform: SharedPlatform,
    store: Map<String, Value>,
    settings: Settings,
    credentials: Option<Credentials>,
    totp_secret: Option<String>,
    last_username: String,
    logged_in: bool,
    route: UiRoute,
    message: Option<String>,
    show_totp_secret: bool,
    pending_login: Option<PendingLogin>,
    web_login: bool,
    web_totp_injected: bool,
}

impl AppState {
    pub fn new(platform: SharedPlatform) -> Self {
        let store = platform
            .get_string(STORE_PREFS, STORE_KEY)
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default();

        let mut offsets: Vec<i64> = platform
            .get_string_set(SETTINGS_PREFS, OFFSETS_KEY)
            .iter()
            .filter_map(|value| value.parse().ok())
            .filter(|value| *value > 0)
            .collect();
        if offsets.is_empty() {
            offsets = vec![1440, 60];
        }
        offsets.sort_unstable_by(|a, b| b.cmp(a));
        offsets.dedup();

        let scheduled_ids = platform
            .get_string_set(SETTINGS_PREFS, SCHEDULED_IDS_KEY)
            .iter()
            .filter_map(|value| value.parse::<i32>().ok())
            .collect();

        let sync_interval_minutes = platform
            .get_string(SETTINGS_PREFS, SYNC_INTERVAL_KEY)
            .and_then(|value| value.parse::<i64>().ok())
            .filter(|value| (MIN_SYNC_INTERVAL_MINUTES..=MAX_SYNC_INTERVAL_MINUTES).contains(value))
            .unwrap_or(DEFAULT_SYNC_INTERVAL_MINUTES);
        let settings = Settings {
            offsets,
            notify_new: platform.get_bool(SETTINGS_PREFS, NEW_ASSIGNMENT_KEY, true),
            background_sync: platform.get_bool(SETTINGS_PREFS, BACKGROUND_SYNC_KEY, true),
            sync_interval_minutes,
            known_keys: platform.get_string_set(SETTINGS_PREFS, KNOWN_KEYS_KEY),
            scheduled_ids,
        };
        // Keystore keys may be absent after restoring app data to another device.
        // Treat unreadable saved secrets as unset so the app can still start.
        let credentials = Self::load_credentials(platform.as_ref());
        let last_username = credentials
            .as_ref()
            .map(|value| value.username.clone())
            .unwrap_or_default();
        let totp_secret = Self::load_totp(platform.as_ref());

        Self {
            platform,
            store,
            settings,
            credentials,
            totp_secret,
            last_username,
            logged_in: false,
            route: UiRoute::Login,
            message: None,
            show_totp_secret: false,
            pending_login: None,
            web_login: false,
            web_totp_injected: false,
        }
    }

    fn load_credentials(platform: &dyn Platform) -> Option<Credentials> {
        let username_data = platform.get_string(CREDENTIAL_PREFS, USERNAME_DATA)?;
        let password_data = platform.get_string(CREDENTIAL_PREFS, PASSWORD_DATA)?;
        let username_iv = platform.get_string(CREDENTIAL_PREFS, USERNAME_IV)?;
        let password_iv = platform.get_string(CREDENTIAL_PREFS, PASSWORD_IV)?;
        let username = platform.secure_decrypt(&username_data, &username_iv).ok()?;
        let password = platform.secure_decrypt(&password_data, &password_iv).ok()?;
        Some(Credentials { username, password })
    }

    fn save_credentials(&mut self, username: &str, password: &str) -> Result<()> {
        let (username_data, username_iv) = self.platform.secure_encrypt(username)?;
        let (password_data, password_iv) = self.platform.secure_encrypt(password)?;
        self.platform
            .set_string(CREDENTIAL_PREFS, USERNAME_DATA, &username_data)?;
        self.platform
            .set_string(CREDENTIAL_PREFS, USERNAME_IV, &username_iv)?;
        self.platform
            .set_string(CREDENTIAL_PREFS, PASSWORD_DATA, &password_data)?;
        self.platform
            .set_string(CREDENTIAL_PREFS, PASSWORD_IV, &password_iv)?;
        self.credentials = Some(Credentials {
            username: username.to_string(),
            password: password.to_string(),
        });
        Ok(())
    }

    fn clear_credentials(&mut self) -> Result<()> {
        for key in [USERNAME_DATA, USERNAME_IV, PASSWORD_DATA, PASSWORD_IV] {
            self.platform.remove(CREDENTIAL_PREFS, key)?;
        }
        self.credentials = None;
        Ok(())
    }

    fn load_totp(platform: &dyn Platform) -> Option<String> {
        let data = platform.get_string(CREDENTIAL_PREFS, TOTP_DATA)?;
        let iv = platform.get_string(CREDENTIAL_PREFS, TOTP_IV)?;
        platform.secure_decrypt(&data, &iv).ok()
    }

    fn save_totp(&mut self, secret: &str) -> Result<()> {
        let normalized = secret.trim().to_ascii_uppercase().replace([' ', '-'], "");
        if !totp::is_valid_base32(&normalized) {
            return Err(crate::platform::PlatformError(
                "有効な Base32 形式のシークレットキーを入力してください。".into(),
            ));
        }
        let (data, iv) = self.platform.secure_encrypt(&normalized)?;
        self.platform
            .set_string(CREDENTIAL_PREFS, TOTP_DATA, &data)?;
        self.platform.set_string(CREDENTIAL_PREFS, TOTP_IV, &iv)?;
        self.totp_secret = Some(normalized);
        Ok(())
    }

    fn clear_totp(&mut self) -> Result<()> {
        self.platform.remove(CREDENTIAL_PREFS, TOTP_DATA)?;
        self.platform.remove(CREDENTIAL_PREFS, TOTP_IV)?;
        self.totp_secret = None;
        self.show_totp_secret = false;
        Ok(())
    }

    fn save_store(&self) -> Result<()> {
        let raw = serde_json::to_string(&self.store)?;
        self.platform.set_string(STORE_PREFS, STORE_KEY, &raw)
    }

    /// User-facing settings are only written by the main process.
    fn save_user_settings(&self) -> Result<()> {
        let offsets: BTreeSet<String> = self
            .settings
            .offsets
            .iter()
            .map(|value| value.to_string())
            .collect();
        self.platform
            .set_string_set(SETTINGS_PREFS, OFFSETS_KEY, &offsets)?;
        self.platform
            .set_bool(SETTINGS_PREFS, NEW_ASSIGNMENT_KEY, self.settings.notify_new)?;
        self.platform.set_bool(
            SETTINGS_PREFS,
            BACKGROUND_SYNC_KEY,
            self.settings.background_sync,
        )?;
        self.platform.set_string(
            SETTINGS_PREFS,
            SYNC_INTERVAL_KEY,
            &self.settings.sync_interval_minutes.to_string(),
        )
    }

    /// Notification planning state can be updated by the :sync process.
    fn save_sync_state(&self) -> Result<()> {
        let known_keys = self.settings.known_keys.clone();
        let scheduled_ids: BTreeSet<String> = self
            .settings
            .scheduled_ids
            .iter()
            .map(|value| value.to_string())
            .collect();
        self.platform
            .set_string_set(SETTINGS_PREFS, KNOWN_KEYS_KEY, &known_keys)?;
        self.platform
            .set_string_set(SETTINGS_PREFS, SCHEDULED_IDS_KEY, &scheduled_ids)
    }

    pub fn render_ui(&self) -> String {
        let now = (self.platform.now_millis() / 1000).max(0) as u64;
        let totp_code = self
            .totp_secret
            .as_deref()
            .and_then(|secret| totp::generate(secret, now));
        let model = UiModel {
            route: self.route,
            username: self.last_username.clone(),
            has_password: self.credentials.is_some(),
            has_totp: self.totp_secret.is_some(),
            totp_secret: if self.show_totp_secret {
                self.totp_secret.clone()
            } else {
                None
            },
            totp_code,
            totp_seconds_remaining: Some(totp::remaining_seconds(now)),
            offsets: self.settings.offsets.clone(),
            notify_new: self.settings.notify_new,
            background_sync: self.settings.background_sync,
            sync_interval_minutes: self.settings.sync_interval_minutes,
            notification_permission_granted: self.platform.notification_permission_granted(),
            exact_alarm_allowed: self.platform.exact_alarm_allowed(),
            ignoring_battery_optimizations: self.platform.ignoring_battery_optimizations(),
            dark_mode: self.platform.is_dark_mode(),
            version: self.platform.version(),
            message: self.message.clone(),
        };
        ui::render_ui(&model)
    }

    fn begin_credential_login(
        &mut self,
        username: String,
        password: String,
        save: bool,
    ) -> Result<Command> {
        self.last_username = username.clone();
        if save {
            self.save_credentials(&username, &password)?;
        } else {
            self.clear_credentials()?;
        }
        self.pending_login = Some(PendingLogin {
            username,
            password,
            credentials_injected: false,
            totp_injected: false,
        });
        self.web_login = false;
        self.logged_in = false;
        self.route = UiRoute::Login;
        self.message = None;
        Ok(Command::lms(LOGIN_PORTAL_URL).with_toast("ログイン中…"))
    }

    pub fn ui_action(&mut self, raw: &str) -> Result<Command> {
        let _ = self.merge_background_snapshot();
        let request: Value = serde_json::from_str(raw)?;
        let action = request
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or_default();
        self.message = None;

        match action {
            "startup" => {
                if let Some(credentials) = self.credentials.clone() {
                    self.begin_credential_login(credentials.username, credentials.password, true)
                } else {
                    Ok(Command::ui())
                }
            }
            "login" => {
                let username = string_field(&request, "username");
                let password = string_field(&request, "password");
                if username.is_empty() || password.is_empty() {
                    self.message = Some("ECS-ID / SPS-ID とパスワードを入力してください。".into());
                    return Ok(Command::ui());
                }
                let save = request
                    .get("savePassword")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                self.begin_credential_login(username, password, save)
            }
            "webLogin" => {
                self.pending_login = None;
                self.web_login = true;
                self.web_totp_injected = false;
                self.logged_in = false;
                self.route = UiRoute::Login;
                Ok(Command::lms(LOGIN_PORTAL_URL))
            }
            "settings" => {
                self.route = UiRoute::Settings;
                Ok(Command::ui())
            }
            "showLogin" => {
                self.logged_in = false;
                self.pending_login = None;
                self.web_login = false;
                self.route = UiRoute::Login;
                Ok(Command::ui())
            }
            "back" => {
                if self.route == UiRoute::Settings {
                    if self.logged_in {
                        self.route = UiRoute::Login;
                        Ok(Command::lms(PORTAL_URL))
                    } else {
                        self.route = UiRoute::Login;
                        Ok(Command::ui())
                    }
                } else if self.logged_in {
                    Ok(Command::lms(PORTAL_URL))
                } else {
                    // Empty command tells the Android shell to finish the activity.
                    Ok(Command::default())
                }
            }
            "logout" => {
                self.clear_credentials()?;
                self.pending_login = None;
                self.web_login = false;
                self.logged_in = false;
                self.route = UiRoute::Login;
                self.show_totp_secret = false;
                let mut command = Command::ui().with_toast("ログアウトしました");
                command.clear_data = true;
                Ok(command)
            }
            "saveTotp" => {
                let secret = string_field(&request, "secret");
                match self.save_totp(&secret) {
                    Ok(()) => {
                        self.message = Some("TOTP シークレットキーを保存しました。".into());
                        Ok(Command::ui())
                    }
                    Err(error) => {
                        self.message = Some(error.to_string());
                        Ok(Command::ui())
                    }
                }
            }
            "deleteTotp" => {
                self.clear_totp()?;
                self.message = Some("TOTP シークレットキーを削除しました。".into());
                Ok(Command::ui())
            }
            "scanQr" => {
                let mut command = Command::ui();
                command.scan_qr = true;
                Ok(command)
            }
            "showTotp" => {
                self.show_totp_secret = true;
                Ok(Command::ui())
            }
            "toggleNew" => {
                self.settings.notify_new = request
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                self.save_user_settings()?;
                let mut command = self.refresh_notifications()?;
                command.screen = Some("ui");
                command.reload_ui = true;
                Ok(command)
            }
            "toggleBackgroundSync" => {
                self.settings.background_sync = request
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                self.save_user_settings()?;
                Ok(Command {
                    screen: Some("ui"),
                    reload_ui: true,
                    sync_enabled: Some(self.settings.background_sync),
                    sync_interval_minutes: Some(self.settings.sync_interval_minutes),
                    ..Command::default()
                })
            }
            "openNotificationSettings" => Ok(Command {
                open_notification_settings: true,
                ..Command::default()
            }),
            "openExactAlarmSettings" => Ok(Command {
                open_exact_alarm_settings: true,
                ..Command::default()
            }),
            "openBatteryOptimizationSettings" => Ok(Command {
                open_battery_optimization_settings: true,
                ..Command::default()
            }),
            "openAppDetailsSettings" => Ok(Command {
                open_app_details_settings: true,
                ..Command::default()
            }),
            "setSyncInterval" => {
                let minutes = request.get("minutes").and_then(Value::as_i64).unwrap_or(0);
                if !(MIN_SYNC_INTERVAL_MINUTES..=MAX_SYNC_INTERVAL_MINUTES).contains(&minutes) {
                    self.message = Some("同期間隔は15分〜24時間の範囲で指定してください。".into());
                    return Ok(Command::ui());
                }
                self.settings.sync_interval_minutes = minutes;
                self.save_user_settings()?;
                Ok(Command {
                    screen: Some("ui"),
                    reload_ui: true,
                    sync_enabled: Some(self.settings.background_sync),
                    sync_interval_minutes: Some(minutes),
                    ..Command::default()
                })
            }
            "addOffset" => {
                let minutes = request.get("minutes").and_then(Value::as_i64).unwrap_or(0);
                if !(1..=525600).contains(&minutes) {
                    self.message = Some("通知タイミングは 1 分〜365 日で指定してください。".into());
                    return Ok(Command::ui());
                }
                if !self.settings.offsets.contains(&minutes) {
                    self.settings.offsets.push(minutes);
                    self.settings.offsets.sort_unstable_by(|a, b| b.cmp(a));
                }
                self.save_user_settings()?;
                let mut command = self.refresh_notifications()?;
                command.screen = Some("ui");
                command.reload_ui = true;
                Ok(command)
            }
            "removeOffset" => {
                let minutes = request.get("minutes").and_then(Value::as_i64).unwrap_or(0);
                self.settings.offsets.retain(|value| *value != minutes);
                if self.settings.offsets.is_empty() {
                    self.message = Some("通知タイミングを 1 つ以上設定してください。".into());
                    return Ok(Command::ui());
                }
                self.save_user_settings()?;
                let mut command = self.refresh_notifications()?;
                command.screen = Some("ui");
                command.reload_ui = true;
                Ok(command)
            }
            "openGithub" => Ok(Command {
                open_url: Some("https://github.com/Radian0523/kulms-android-webview".to_string()),
                ..Command::default()
            }),
            _ => Ok(Command::ui()),
        }
    }

    pub fn web_event(&mut self, raw: &str) -> Result<Command> {
        let _ = self.merge_background_snapshot();
        let event: Value = serde_json::from_str(raw)?;
        let event_type = event
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let url = string_field(&event, "url");

        match event_type {
            "openFile" => {
                let allowed = Url::parse(&url)
                    .map(|value| value.scheme() == "https")
                    .unwrap_or(false);
                if !allowed {
                    return Ok(Command::default().with_toast("HTTPS のファイルのみ開けます"));
                }
                Ok(Command {
                    open_file: Some(url),
                    ..Command::default()
                })
            }
            "loginState" => self.handle_login_state(
                event
                    .get("state")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
                &string_field(&event, "message"),
            ),
            "pageFinished" => self.handle_page_finished(&url),
            "pageStarted" => Ok(Command::default()),
            _ => Ok(Command::default()),
        }
    }

    fn handle_page_finished(&mut self, url: &str) -> Result<Command> {
        if is_file_url(url) {
            return Ok(Command {
                open_file: Some(url.to_string()),
                ..Command::default()
            });
        }

        if is_portal_url(url) {
            self.logged_in = true;
            self.pending_login = None;
            self.web_login = false;
            self.route = UiRoute::Login;
            // Do not include a URL here: the portal page is already loaded and
            // reloading it from onPageFinished would create a navigation loop.
            return Ok(Command {
                screen: Some("lms"),
                toast: Some("ログイン完了".into()),
                ..Command::default()
            });
        }

        if !is_iimc_url(url) {
            return Ok(Command::default());
        }

        if self.logged_in {
            self.logged_in = false;
            self.pending_login = None;
            self.web_login = false;
            self.route = UiRoute::Login;
            self.message =
                Some("セッションの有効期限が切れました。再度ログインしてください。".into());
            return Ok(Command::ui().with_toast("セッションの有効期限が切れました"));
        }

        let path = Url::parse(url)
            .ok()
            .map(|value| value.path().to_string())
            .unwrap_or_default();

        if let Some(pending) = self.pending_login.as_mut() {
            if path == "/otplogin.cgi" {
                return Ok(self.inject_pending_totp());
            }
            if path == "/login.cgi" {
                if !pending.credentials_injected {
                    pending.credentials_injected = true;
                    let script = credentials_script(&pending.username, &pending.password);
                    return Ok(Command {
                        scripts: vec![script],
                        ..Command::default()
                    });
                }
                return Ok(Command {
                    probe_login: true,
                    ..Command::default()
                });
            }
            if matches!(
                path.as_str(),
                "/authselect.php" | "/u2flogin.cgi" | "/motplogin.cgi"
            ) {
                self.pending_login = None;
                return Ok(Command::default().with_toast("WebView で認証を続行してください"));
            }
        }

        if self.web_login && !self.web_totp_injected {
            if path == "/otplogin.cgi" {
                if let Some(secret) = self.totp_secret.clone() {
                    let now = (self.platform.now_millis() / 1000).max(0) as u64;
                    if let Some(code) = totp::generate(&secret, now) {
                        self.web_totp_injected = true;
                        return Ok(Command {
                            scripts: vec![totp_script(&code)],
                            ..Command::default()
                        });
                    }
                }
            } else if path == "/login.cgi" {
                // The first login.cgi page is the password form. Probe before
                // deciding whether this is actually an OTP page.
                return Ok(Command {
                    probe_login: true,
                    ..Command::default()
                });
            }
        }

        Ok(Command::default())
    }

    fn inject_pending_totp(&mut self) -> Command {
        if let Some(secret) = self.totp_secret.clone() {
            let now = (self.platform.now_millis() / 1000).max(0) as u64;
            if let Some(code) = totp::generate(&secret, now) {
                if let Some(pending) = self.pending_login.as_mut() {
                    pending.totp_injected = true;
                }
                return Command {
                    scripts: vec![totp_script(&code)],
                    ..Command::default()
                };
            }
        }
        self.pending_login = None;
        Command::default().with_toast("WebView で OTP を入力してください")
    }

    fn handle_login_state(&mut self, state: &str, message: &str) -> Result<Command> {
        let Some(pending) = self.pending_login.as_ref() else {
            if state == "otp" && self.web_login && !self.web_totp_injected {
                if let Some(secret) = self.totp_secret.clone() {
                    let now = (self.platform.now_millis() / 1000).max(0) as u64;
                    if let Some(code) = totp::generate(&secret, now) {
                        self.web_totp_injected = true;
                        return Ok(Command {
                            scripts: vec![totp_script(&code)],
                            ..Command::default()
                        });
                    }
                }
                return Ok(Command::default().with_toast("WebView で OTP を入力してください"));
            }
            return Ok(Command::default());
        };
        match state {
            "otp" => {
                if !pending.totp_injected
                    && let Some(secret) = self.totp_secret.clone()
                {
                    let now = (self.platform.now_millis() / 1000).max(0) as u64;
                    if let Some(code) = totp::generate(&secret, now) {
                        if let Some(pending) = self.pending_login.as_mut() {
                            pending.totp_injected = true;
                        }
                        return Ok(Command {
                            scripts: vec![totp_script(&code)],
                            ..Command::default()
                        });
                    }
                }
                self.pending_login = None;
                Ok(Command::default().with_toast("WebView で OTP を入力してください"))
            }
            "error" => {
                let fallback = pending.totp_injected;
                self.pending_login = None;
                if fallback {
                    Ok(Command::default().with_toast("WebView で認証を続行してください"))
                } else {
                    self.message = Some(if message.is_empty() {
                        "ログインに失敗しました。".into()
                    } else {
                        message.to_string()
                    });
                    Ok(Command::ui())
                }
            }
            _ => Ok(Command::default()),
        }
    }

    pub fn storage_request(&mut self, raw: &str) -> Result<Command> {
        let _ = self.merge_background_snapshot();
        let request: Value = serde_json::from_str(raw)?;
        let callback_id = request
            .get("callbackId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if callback_id.is_empty()
            || callback_id.len() > 32
            || !callback_id.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Ok(Command::default());
        }
        let callback_number: u64 = callback_id.parse().unwrap_or(0);
        let action = request
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or_default();

        let mut notification_command = Command::default();
        let response = match action {
            "get" => match request.get("keys") {
                None | Some(Value::Null) => Value::Object(self.store.clone()),
                Some(Value::Array(keys)) => {
                    let mut selected = Map::new();
                    for key in keys.iter().filter_map(Value::as_str) {
                        if let Some(value) = self.store.get(key) {
                            selected.insert(key.to_string(), value.clone());
                        }
                    }
                    Value::Object(selected)
                }
                _ => json!({}),
            },
            "set" => {
                let items = request
                    .get("items")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let affects_notifications = items.contains_key("kulms-assignments")
                    || items.contains_key("kulms-checked-assignments");
                for (key, value) in items {
                    self.store.insert(key, value);
                }
                self.save_store()?;
                if affects_notifications {
                    notification_command = self.refresh_notifications()?;
                }
                json!({})
            }
            "remove" => {
                if let Some(keys) = request.get("keys").and_then(Value::as_array) {
                    for key in keys.iter().filter_map(Value::as_str) {
                        self.store.remove(key);
                    }
                }
                self.save_store()?;
                json!({})
            }
            "clear" => {
                self.store.clear();
                self.save_store()?;
                json!({})
            }
            "nativeFetch" => {
                let url = string_field(&request, "url");
                match self.native_fetch(&url) {
                    Ok(response) => serde_json::to_value(response)?,
                    Err(error) => json!({"error": error.to_string()}),
                }
            }
            _ => json!({}),
        };

        notification_command.callback = Some(format!(
            "window.__kulmsStorageCallback({callback_number}, {});",
            serde_json::to_string(&response)?
        ));
        Ok(notification_command)
    }

    fn native_fetch(&self, raw_url: &str) -> Result<crate::platform::FetchResponse> {
        let url = Url::parse(raw_url)
            .map_err(|_| crate::platform::PlatformError("Invalid URL".into()))?;
        if url.scheme() != "https" {
            return Err(crate::platform::PlatformError(
                "HTTPS URL のみ利用できます。".into(),
            ));
        }
        let allowed = matches!(
            url.host_str(),
            Some("www.k.kyoto-u.ac.jp") | Some("lms.gakusei.kyoto-u.ac.jp")
        );
        if !allowed {
            return Err(crate::platform::PlatformError(
                "許可されていないホストです。".into(),
            ));
        }
        self.platform.native_fetch(url.as_str())
    }

    fn refresh_notifications(&mut self) -> Result<Command> {
        let Some(assignments_value) = self.store.get("kulms-assignments") else {
            return Ok(Command::default());
        };
        let assignments = Self::assignments_from_value(assignments_value);
        let empty = Map::new();
        let checked = self
            .store
            .get("kulms-checked-assignments")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let batch = notifications::plan_notifications(
            &assignments,
            checked,
            &self.settings.offsets,
            self.settings.notify_new,
            &self.settings.known_keys,
            self.platform.now_millis(),
        );

        let new_ids: BTreeSet<i32> = batch.alarms.iter().map(|item| item.id).collect();
        let mut stale_ids: BTreeSet<i32> = self
            .settings
            .scheduled_ids
            .difference(&new_ids)
            .copied()
            .collect();
        stale_ids.extend(batch.cancel_alarm_ids.iter().copied());
        self.settings.known_keys = batch.known_keys;
        self.settings.scheduled_ids = new_ids;
        self.save_sync_state()?;

        Ok(Command {
            alarms: batch.alarms,
            notifications: batch.notifications,
            shortcuts: batch.shortcuts,
            cancel_alarm_ids: stale_ids.into_iter().collect(),
            ..Command::default()
        })
    }

    /// Refresh assignment data without opening the WebView or an Activity.
    ///
    /// The Android JobService runs this in a short-lived `:sync` process. The
    /// cached assignments are replaced per-course only when that course was
    /// fetched successfully, so a temporary API failure never cancels all
    /// existing alarms.
    pub fn background_sync(&mut self) -> Result<Command> {
        let sites_text = self.fetch_api("/direct/site.json?_limit=200")?;
        let sites = background::parse_sites(&sites_text).map_err(crate::platform::PlatformError)?;
        if sites.is_empty() {
            return Err(crate::platform::PlatformError(
                "同期対象の科目がありません".into(),
            ));
        }

        let now = self.platform.now_millis();
        let old = self.latest_assignments();
        let mut fetched: BTreeMap<String, Vec<notifications::Assignment>> = BTreeMap::new();
        let mut successful_courses = BTreeSet::new();
        let mut last_error = String::new();

        for site in sites.iter().take(200) {
            let assignment_path = format!("/direct/assignment/site/{}.json", site.id);
            let assignment_text = match self.fetch_api(&assignment_path) {
                Ok(text) => text,
                Err(error) => {
                    last_error = error.to_string();
                    continue;
                }
            };
            let mut course_assignments = match background::parse_assignments(&assignment_text, site)
            {
                Ok(assignments) => assignments,
                Err(error) => {
                    last_error = error;
                    continue;
                }
            };

            // The list endpoint can contain stale submission state. Check only
            // upcoming assignments whose status is still unknown; this keeps
            // the periodic job's request count bounded.
            let candidates: Vec<(usize, String)> = course_assignments
                .iter()
                .enumerate()
                .filter(|(_, assignment)| {
                    assignment.r#type == "assignment"
                        && assignment.status.is_empty()
                        && assignment.deadline > now
                        && !assignment.entity_id.is_empty()
                })
                .map(|(index, assignment)| (index, assignment.entity_id.clone()))
                .take(50)
                .collect();
            let mut updates = Vec::new();
            for (index, entity_id) in candidates {
                let item_path = format!("/direct/assignment/item/{entity_id}.json");
                if let Ok(text) = self.fetch_api(&item_path)
                    && let Ok(info) = background::parse_submission(&text)
                {
                    updates.push((index, info));
                }
            }
            for (index, info) in updates {
                if let Some(assignment) = course_assignments.get_mut(index) {
                    assignment.status = info.status;
                    if !info.grade.is_empty() {
                        assignment.grade = info.grade;
                    }
                    assignment.allow_resubmission &= info.allow_resubmission;
                }
            }

            let quiz_path = format!("/direct/sam_pub/context/{}.json", site.id);
            if let Ok(quiz_text) = self.fetch_api(&quiz_path)
                && let Ok(quizzes) = background::parse_quizzes(&quiz_text, site, now)
            {
                course_assignments.extend(quizzes);
            }

            fetched.insert(site.id.clone(), course_assignments);
            successful_courses.insert(site.id.clone());
        }

        if successful_courses.is_empty() {
            return Err(crate::platform::PlatformError(if last_error.is_empty() {
                "課題を同期的に取得できませんでした".into()
            } else {
                last_error
            }));
        }

        let merged = background::merge_assignments(&old, &fetched, &successful_courses);
        let payload = background::assignments_payload(merged, now);

        // The sync process must not rewrite the main extension store: it would
        // overwrite memos/checked state with a stale copy. Write a separate
        // snapshot, then let the main process merge it in its own process.
        self.platform.set_string(
            SYNC_PREFS,
            SYNC_ASSIGNMENTS_KEY,
            &serde_json::to_string(&payload)?,
        )?;
        self.store.insert("kulms-assignments".to_string(), payload);

        // No screen command is emitted, so a background job never starts an
        // Activity.
        self.refresh_notifications()
    }

    fn latest_assignments(&self) -> Vec<notifications::Assignment> {
        let main = self.store.get("kulms-assignments");
        let snapshot = self
            .platform
            .get_string(SYNC_PREFS, SYNC_ASSIGNMENTS_KEY)
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
        let main_timestamp = main
            .and_then(|value| value.get("timestamp"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let snapshot_timestamp = snapshot
            .as_ref()
            .and_then(|value| value.get("timestamp"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let selected = if snapshot_timestamp > main_timestamp {
            snapshot.as_ref()
        } else {
            main
        };
        selected
            .map(Self::assignments_from_value)
            .unwrap_or_default()
    }

    fn assignments_from_value(value: &Value) -> Vec<notifications::Assignment> {
        value
            .get("assignments")
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(|value| serde_json::from_value(value.clone()).ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn merge_background_snapshot(&mut self) -> Result<bool> {
        let Some(raw) = self.platform.get_string(SYNC_PREFS, SYNC_ASSIGNMENTS_KEY) else {
            return Ok(false);
        };
        let Ok(snapshot) = serde_json::from_str::<Value>(&raw) else {
            return Ok(false);
        };
        let snapshot_timestamp = snapshot
            .get("timestamp")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let main_timestamp = self
            .store
            .get("kulms-assignments")
            .and_then(|value| value.get("timestamp"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        if snapshot_timestamp <= main_timestamp {
            return Ok(false);
        }
        self.store.insert("kulms-assignments".to_string(), snapshot);
        self.save_store()?;
        Ok(true)
    }

    fn fetch_api(&self, path: &str) -> Result<String> {
        let url = format!("{LMS_BASE_URL}{path}");
        let response = self.platform.native_fetch(&url)?;
        if response.status != 200 {
            return Err(crate::platform::PlatformError(format!(
                "LMS API {} returned {}",
                path, response.status
            )));
        }
        let text = response.text.trim_start();
        if text.starts_with('<') {
            return Err(crate::platform::PlatformError(
                "LMS のセッションが切れています。アプリを開いて再ログインしてください。".into(),
            ));
        }
        Ok(response.text)
    }

    pub fn on_boot(&mut self) -> Result<Command> {
        self.merge_background_snapshot()?;
        self.refresh_notifications()
    }

    pub fn on_alarm(&mut self, raw: &str) -> Result<Command> {
        let event: Value = serde_json::from_str(raw)?;
        let id = event.get("id").and_then(Value::as_i64).unwrap_or(0) as i32;
        let fallback_title = string_field(&event, "title");
        let fallback_body = string_field(&event, "body");
        let url = string_field(&event, "url");
        let deadline = event.get("deadline").and_then(Value::as_i64).unwrap_or(0);
        let assignment_name = string_field(&event, "assignmentName");
        let course_name = string_field(&event, "courseName");

        let (title, body) = if deadline > 0 && !assignment_name.is_empty() {
            (
                notifications::format_remaining_title(deadline, self.platform.now_millis()),
                notifications::format_deadline_body(&assignment_name, &course_name),
            )
        } else {
            // Alarms scheduled by older app versions do not carry deadline
            // metadata. Keep their original text until they are rescheduled.
            (fallback_title, fallback_body)
        };

        Ok(Command {
            notifications: vec![NotificationItem {
                id,
                title,
                body,
                url,
            }],
            ..Command::default()
        })
    }

    pub fn on_qr(&mut self, value: &str) -> Result<Command> {
        let secret = totp::extract_secret(value).ok_or_else(|| {
            crate::platform::PlatformError("TOTP の QR コードではありません。".into())
        })?;
        self.save_totp(&secret)?;
        self.message = Some("QR コードから TOTP を登録しました。".into());
        Ok(Command::ui().with_toast("TOTP を登録しました"))
    }

    pub fn on_target_url(&mut self, url: &str) -> Result<Command> {
        let parsed =
            Url::parse(url).map_err(|_| crate::platform::PlatformError("Invalid URL".into()))?;
        if parsed.scheme() != "https"
            || !matches!(parsed.host_str(), Some("lms.gakusei.kyoto-u.ac.jp"))
        {
            return Err(crate::platform::PlatformError(
                "許可されていない URL です。".into(),
            ));
        }
        self.logged_in = true;
        self.pending_login = None;
        self.web_login = false;
        self.route = UiRoute::Login;
        Ok(Command::lms(url.to_string()))
    }
}

fn string_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn is_portal_url(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    url.scheme() == "https"
        && url.host_str() == Some(LMS_HOST)
        && url.path().starts_with("/portal")
        && !["/login", "/relogin", "/logout"]
            .iter()
            .any(|part| url.path().contains(part))
}

fn is_iimc_url(raw: &str) -> bool {
    Url::parse(raw)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string))
        .as_deref()
        == Some(IIMC_HOST)
}

fn is_file_url(raw: &str) -> bool {
    Url::parse(raw)
        .ok()
        .map(|url| {
            url.scheme() == "https"
                && url.host_str() == Some(LMS_HOST)
                && url.path().starts_with("/access/")
        })
        .unwrap_or(false)
}

fn credentials_script(username: &str, password: &str) -> String {
    let username = serde_json::to_string(username).unwrap_or_else(|_| "\"\"".into());
    let password = serde_json::to_string(password).unwrap_or_else(|_| "\"\"".into());
    format!(
        "(function(){{try{{var u=document.getElementById('username_input');var p=document.getElementById('password_input');var f=document.getElementById('login');if(u&&p&&f){{u.value={username};p.value={password};u.dispatchEvent(new Event('input',{{bubbles:true}}));p.dispatchEvent(new Event('input',{{bubbles:true}}));f.submit();}}}}catch(e){{}}}})();"
    )
}

fn totp_script(code: &str) -> String {
    let code = serde_json::to_string(code).unwrap_or_else(|_| "\"\"".into());
    format!(
        "(function(){{try{{var p=document.getElementById('password_input');var f=document.getElementById('login');if(p&&f){{p.value={code};p.dispatchEvent(new Event('input',{{bubbles:true}}));f.submit();return 'ok';}}return 'not_ready';}}catch(e){{return 'error';}}}})();"
    )
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use crate::platform::{FetchResponse, Platform};

    use super::*;

    #[derive(Default)]
    struct MockPlatform {
        strings: Mutex<BTreeMap<String, String>>,
        sets: Mutex<BTreeMap<String, BTreeSet<String>>>,
        bools: Mutex<BTreeMap<String, bool>>,
        responses: Mutex<BTreeMap<String, FetchResponse>>,
        now: i64,
    }

    impl MockPlatform {
        fn key(prefs: &str, key: &str) -> String {
            format!("{prefs}/{key}")
        }

        fn response(&self, url: &str, body: &str) {
            self.responses.lock().unwrap().insert(
                url.to_string(),
                FetchResponse {
                    text: body.to_string(),
                    status: 200,
                },
            );
        }
    }

    impl Platform for MockPlatform {
        fn get_string(&self, prefs: &str, key: &str) -> Option<String> {
            self.strings
                .lock()
                .unwrap()
                .get(&Self::key(prefs, key))
                .cloned()
        }

        fn set_string(&self, prefs: &str, key: &str, value: &str) -> Result<()> {
            self.strings
                .lock()
                .unwrap()
                .insert(Self::key(prefs, key), value.to_string());
            Ok(())
        }

        fn remove(&self, prefs: &str, key: &str) -> Result<()> {
            self.strings.lock().unwrap().remove(&Self::key(prefs, key));
            Ok(())
        }

        fn get_string_set(&self, prefs: &str, key: &str) -> BTreeSet<String> {
            self.sets
                .lock()
                .unwrap()
                .get(&Self::key(prefs, key))
                .cloned()
                .unwrap_or_default()
        }

        fn set_string_set(&self, prefs: &str, key: &str, values: &BTreeSet<String>) -> Result<()> {
            self.sets
                .lock()
                .unwrap()
                .insert(Self::key(prefs, key), values.clone());
            Ok(())
        }

        fn get_bool(&self, prefs: &str, key: &str, default: bool) -> bool {
            self.bools
                .lock()
                .unwrap()
                .get(&Self::key(prefs, key))
                .copied()
                .unwrap_or(default)
        }

        fn set_bool(&self, prefs: &str, key: &str, value: bool) -> Result<()> {
            self.bools
                .lock()
                .unwrap()
                .insert(Self::key(prefs, key), value);
            Ok(())
        }

        fn secure_encrypt(&self, plaintext: &str) -> Result<(String, String)> {
            Ok((plaintext.to_string(), "iv".to_string()))
        }

        fn secure_decrypt(&self, data: &str, iv: &str) -> Result<String> {
            if iv == "unreadable" {
                return Err(crate::platform::PlatformError("key unavailable".into()));
            }
            Ok(data.to_string())
        }

        fn native_fetch(&self, url: &str) -> Result<FetchResponse> {
            self.responses
                .lock()
                .unwrap()
                .get(url)
                .cloned()
                .ok_or_else(|| crate::platform::PlatformError(format!("no mock for {url}")))
        }

        fn version(&self) -> String {
            "2.11.0".to_string()
        }

        fn now_millis(&self) -> i64 {
            self.now
        }

        fn notification_permission_granted(&self) -> bool {
            true
        }

        fn exact_alarm_allowed(&self) -> bool {
            true
        }

        fn ignoring_battery_optimizations(&self) -> bool {
            false
        }

        fn is_dark_mode(&self) -> bool {
            false
        }
    }

    fn background_app() -> Arc<MockPlatform> {
        let now = 1_700_000_000_000;
        let platform = Arc::new(MockPlatform {
            now,
            ..MockPlatform::default()
        });
        platform.response(
            "https://lms.gakusei.kyoto-u.ac.jp/direct/site.json?_limit=200",
            r#"{"site_collection":[{"id":"course-1","title":"数学","type":"course"}]}"#,
        );
        platform.response(
            "https://lms.gakusei.kyoto-u.ac.jp/direct/assignment/site/course-1.json",
            r#"{"assignment_collection":[{"title":"レポート","dueTime":{"epochSecond":1700172800},"entityId":"assignment-1"}]}"#,
        );
        platform.response(
            "https://lms.gakusei.kyoto-u.ac.jp/direct/sam_pub/context/course-1.json",
            r#"{"sam_pub_collection":[]}"#,
        );
        platform
    }

    #[test]
    fn background_sync_updates_cache_and_notification_plan() {
        let platform = background_app();
        let mut app = AppState::new(platform);
        let command = app.background_sync().unwrap();

        assert_eq!(command.alarms.len(), 2);
        let stored = app.store.get("kulms-assignments").unwrap();
        assert_eq!(stored["assignments"].as_array().unwrap().len(), 1);
        assert_eq!(stored["assignments"][0]["name"], "レポート");
    }

    #[test]
    fn main_process_merges_newer_background_snapshot() {
        let platform = Arc::new(MockPlatform::default());
        platform
            .set_string(
                STORE_PREFS,
                STORE_KEY,
                r#"{"kulms-assignments":{"timestamp":100,"assignments":[{"courseId":"course-1","name":"old"}]}}"#,
            )
            .unwrap();
        platform
            .set_string(
                SYNC_PREFS,
                SYNC_ASSIGNMENTS_KEY,
                r#"{"timestamp":200,"assignments":[{"courseId":"course-1","name":"new"}]}"#,
            )
            .unwrap();
        let mut app = AppState::new(platform.clone());

        assert!(app.merge_background_snapshot().unwrap());
        assert_eq!(
            app.store["kulms-assignments"]["assignments"][0]["name"],
            "new"
        );
        let persisted = platform.get_string(STORE_PREFS, STORE_KEY).unwrap();
        assert!(persisted.contains("\"name\":\"new\""));
    }

    #[test]
    fn notification_restore_uses_the_latest_background_assignments() {
        let platform = Arc::new(MockPlatform::default());
        platform
            .set_string(
                SYNC_PREFS,
                SYNC_ASSIGNMENTS_KEY,
                r#"{"timestamp":200,"assignments":[{"name":"課題","deadline":172800000,"entityId":42,"grade":90,"closeTime":null}]}"#,
            )
            .unwrap();
        let mut app = AppState::new(platform);

        let command = app.on_boot().unwrap();
        assert_eq!(command.alarms.len(), 2);
        assert_eq!(command.alarms[0].assignment_name, "課題");
        assert_eq!(
            command.alarms[0].id,
            notifications::java_hash("kulms-1440m-42")
        );
    }

    #[test]
    fn unreadable_saved_secrets_do_not_prevent_startup() {
        let platform = Arc::new(MockPlatform::default());
        for (key, value) in [
            (USERNAME_DATA, "saved"),
            (USERNAME_IV, "unreadable"),
            (PASSWORD_DATA, "saved"),
            (PASSWORD_IV, "iv"),
            (TOTP_DATA, "saved"),
        ] {
            platform.set_string(CREDENTIAL_PREFS, key, value).unwrap();
        }
        let mut app = AppState::new(platform.clone());

        assert!(app.credentials.is_none());
        assert!(app.totp_secret.is_none());
        assert_eq!(
            app.ui_action(r#"{"action":"startup"}"#).unwrap().screen,
            Some("ui")
        );
        assert_eq!(
            platform.get_string(CREDENTIAL_PREFS, TOTP_DATA).as_deref(),
            Some("saved")
        );
    }

    #[test]
    fn background_sync_keeps_cache_when_login_is_required() {
        let now = 1_700_000_000_000;
        let platform = Arc::new(MockPlatform {
            now,
            ..MockPlatform::default()
        });
        platform.response(
            "https://lms.gakusei.kyoto-u.ac.jp/direct/site.json?_limit=200",
            "<html>login</html>",
        );
        platform.set_string(
            STORE_PREFS,
            STORE_KEY,
            r#"{"kulms-assignments":{"timestamp":1,"assignments":[{"courseId":"course-1","name":"keep"}]}}"#,
        )
        .unwrap();
        let mut app = AppState::new(platform);

        assert!(app.background_sync().is_err());
        assert_eq!(
            app.store["kulms-assignments"]["assignments"][0]["name"],
            "keep"
        );
    }

    #[test]
    fn background_sync_settings_are_persisted_and_returned_to_android() {
        let platform = Arc::new(MockPlatform::default());
        let mut app = AppState::new(platform.clone());

        let disabled = app
            .ui_action(r#"{"action":"toggleBackgroundSync","enabled":false}"#)
            .unwrap();
        assert_eq!(disabled.sync_enabled, Some(false));
        assert!(!platform.get_bool(SETTINGS_PREFS, BACKGROUND_SYNC_KEY, true));

        let interval = app
            .ui_action(r#"{"action":"setSyncInterval","minutes":60}"#)
            .unwrap();
        assert_eq!(interval.sync_interval_minutes, Some(60));
        assert_eq!(
            platform.get_string(SETTINGS_PREFS, SYNC_INTERVAL_KEY),
            Some("60".to_string())
        );
    }

    #[test]
    fn alarm_recomputes_title_and_body_at_fire_time() {
        let platform = Arc::new(MockPlatform::default());
        let mut app = AppState::new(platform);
        let event = json!({
            "id": 42,
            "title": "課題の締切が近づいています",
            "body": "古い本文",
            "url": "https://example.com",
            "deadline": app.platform.now_millis() + 2 * 3_600_000 + 15 * 60_000,
            "assignmentName": "レポート",
            "courseName": "数学"
        });
        let command = app.on_alarm(&event.to_string()).unwrap();
        assert_eq!(
            command.notifications[0].title,
            "課題の期限まであと2時間15分"
        );
        assert_eq!(command.notifications[0].body, "「レポート」（数学）");
    }

    #[test]
    fn alarm_without_deadline_metadata_keeps_legacy_text() {
        let platform = Arc::new(MockPlatform::default());
        let mut app = AppState::new(platform);
        let event = json!({
            "id": 7,
            "title": "課題の締切まもなく",
            "body": "旧形式の本文",
            "url": "https://example.com"
        });
        let command = app.on_alarm(&event.to_string()).unwrap();
        assert_eq!(command.notifications[0].title, "課題の締切まもなく");
        assert_eq!(command.notifications[0].body, "旧形式の本文");
    }

    #[test]
    fn reliability_actions_emit_system_setting_commands() {
        let platform = Arc::new(MockPlatform::default());
        let mut app = AppState::new(platform);

        assert!(
            app.ui_action(r#"{"action":"openNotificationSettings"}"#)
                .unwrap()
                .open_notification_settings
        );
        assert!(
            app.ui_action(r#"{"action":"openExactAlarmSettings"}"#)
                .unwrap()
                .open_exact_alarm_settings
        );
        assert!(
            app.ui_action(r#"{"action":"openBatteryOptimizationSettings"}"#)
                .unwrap()
                .open_battery_optimization_settings
        );
        assert!(
            app.ui_action(r#"{"action":"openAppDetailsSettings"}"#)
                .unwrap()
                .open_app_details_settings
        );
    }

    #[test]
    fn portal_url_requires_exact_https_origin() {
        assert!(is_portal_url(
            "https://lms.gakusei.kyoto-u.ac.jp/portal/site/1"
        ));
        assert!(is_portal_url("https://lms.gakusei.kyoto-u.ac.jp/portal"));
        assert!(!is_portal_url(
            "https://lms.gakusei.kyoto-u.ac.jp/portal/login"
        ));
        assert!(!is_portal_url(
            "https://lms.gakusei.kyoto-u.ac.jp.evil.example/portal"
        ));
        assert!(!is_portal_url("http://lms.gakusei.kyoto-u.ac.jp/portal"));
    }

    #[test]
    fn credentials_are_json_escaped() {
        let script = credentials_script("a'\"b", "x</script>\\y");
        assert!(script.contains("a'\\\"b"));
        assert!(script.contains("x</script>\\\\y"));
        assert!(!script.contains("p.value='"));
    }
}
