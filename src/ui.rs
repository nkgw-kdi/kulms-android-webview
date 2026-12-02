#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiRoute {
    Login,
    Settings,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiModel {
    pub route: UiRoute,
    pub username: String,
    pub has_password: bool,
    pub has_totp: bool,
    pub totp_secret: Option<String>,
    pub totp_code: Option<String>,
    pub totp_seconds_remaining: Option<u64>,
    pub offsets: Vec<i64>,
    pub notify_new: bool,
    pub background_sync: bool,
    pub sync_interval_minutes: i64,
    pub notification_permission_granted: bool,
    pub exact_alarm_allowed: bool,
    pub ignoring_battery_optimizations: bool,
    pub dark_mode: bool,
    pub version: String,
    pub message: Option<String>,
}

const STYLES: &str = r#"
:root {
  color-scheme: light;
  --primary: #6750a4;
  --on-primary: #ffffff;
  --primary-container: #eaddff;
  --on-primary-container: #21005d;
  --surface: #fffbfe;
  --surface-container: #f3edf7;
  --surface-container-high: #ece6f0;
  --on-surface: #1d1b20;
  --on-surface-variant: #49454f;
  --outline: #79747e;
  --error: #ba1a1a;
  --error-container: #ffdad6;
  --success: #386a20;
  --shadow: 0 2px 10px rgba(0, 0, 0, 0.08);
  font-family: "Noto Sans JP", "Noto Sans CJK JP", "Hiragino Sans",
    "Hiragino Kaku Gothic ProN", "Yu Gothic", Meiryo, system-ui, -apple-system,
    BlinkMacSystemFont, "Segoe UI", sans-serif;
  font-synthesis: none;
}

html.dark {
  color-scheme: dark;
  --primary: #d0bcff;
  --on-primary: #381e72;
  --primary-container: #4f378b;
  --on-primary-container: #eaddff;
  --surface: #141218;
  --surface-container: #211f26;
  --surface-container-high: #2b2930;
  --on-surface: #e6e0e9;
  --on-surface-variant: #cac4d0;
  --outline: #938f99;
  --error: #ffb4ab;
  --error-container: #93000a;
  --success: #b8d397;
  --shadow: 0 2px 12px rgba(0, 0, 0, 0.3);
}

* {
  box-sizing: border-box;
}

html {
  min-height: 100%;
  background: var(--surface);
}

body {
  min-height: 100vh;
  min-height: 100dvh;
  margin: 0;
  display: flex;
  flex-direction: column;
  background: var(--surface);
  color: var(--on-surface);
  line-height: 1.6;
  -webkit-tap-highlight-color: transparent;
}

button,
input {
  font: inherit;
}

button {
  touch-action: manipulation;
}

.topbar {
  position: sticky;
  top: 0;
  z-index: 10;
  padding-top: env(safe-area-inset-top, 0);
  border-bottom: 1px solid var(--surface-container-high);
  background: var(--surface);
}

.topbar-inner {
  width: 100%;
  max-width: 680px;
  min-height: 54px;
  margin: 0 auto;
  padding: 4px 12px;
  display: flex;
  align-items: center;
  gap: 8px;
}

.brand {
  min-width: 0;
  flex: 1;
}

.brand-name {
  margin: 0;
  color: var(--primary);
  font-size: 1.15rem;
  font-weight: 700;
  letter-spacing: 0.005em;
  line-height: 1.2;
}

.brand-subtitle,
.page-subtitle {
  margin: 0;
  color: var(--on-surface-variant);
  font-size: 0.72rem;
  line-height: 1.35;
}

.icon-button {
  width: 40px;
  height: 40px;
  flex: 0 0 40px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--on-surface-variant);
  font-size: 1.5rem;
  line-height: 1;
  cursor: pointer;
}

.icon-button:hover {
  background: var(--surface-container);
}

.icon-button:active {
  background: var(--surface-container-high);
}

.main {
  width: 100%;
  max-width: 680px;
  flex: 1;
  margin: 0 auto;
  padding: 12px 16px calc(10px + env(safe-area-inset-bottom, 0px));
}

.card {
  padding: 24px;
  border-radius: 28px;
  background: var(--surface);
  box-shadow: var(--shadow);
}

.login-card {
  margin-top: 0;
}

.page-title {
  margin: 0 0 4px;
  font-size: 1.65rem;
  font-weight: 650;
  line-height: 1.3;
}

.section {
  margin-top: 28px;
  padding-top: 24px;
  border-top: 1px solid var(--surface-container-high);
}

.section:first-child {
  margin-top: 0;
  padding-top: 0;
  border-top: 0;
}

.section-title {
  margin: 0 0 8px;
  color: var(--primary);
  font-size: 0.82rem;
  font-weight: 700;
  letter-spacing: 0.06em;
}

.section-description,
.supporting-text {
  margin: 0 0 16px;
  color: var(--on-surface-variant);
  font-size: 0.88rem;
}

.field {
  display: block;
  margin-bottom: 18px;
}

.field-label {
  display: block;
  margin: 0 0 6px 4px;
  color: var(--on-surface-variant);
  font-size: 0.82rem;
  font-weight: 600;
}

.text-input {
  width: 100%;
  min-height: 52px;
  padding: 12px 14px;
  border: 1px solid var(--outline);
  border-radius: 12px;
  outline: none;
  background: var(--surface);
  color: var(--on-surface);
  font-size: 16px;
}

.text-input:focus {
  border: 2px solid var(--primary);
  padding: 11px 13px;
  box-shadow: 0 0 0 1px var(--primary);
}

.text-input::placeholder {
  color: var(--on-surface-variant);
  opacity: 0.75;
}

.mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}

.checkbox-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  margin: 2px 0 22px;
  color: var(--on-surface-variant);
  font-size: 0.88rem;
  cursor: pointer;
}

.checkbox-row input {
  width: 20px;
  height: 20px;
  flex: 0 0 20px;
  margin: 1px 0 0;
  accent-color: var(--primary);
}

.button {
  min-height: 48px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 10px 22px;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: var(--primary);
  font-size: 0.92rem;
  font-weight: 650;
  line-height: 1.35;
  text-align: center;
  cursor: pointer;
}

.button-primary {
  background: var(--primary);
  color: var(--on-primary);
}

.button-tonal {
  background: var(--primary-container);
  color: var(--on-primary-container);
}

.button-outlined {
  border: 1px solid var(--outline);
  background: transparent;
  color: var(--primary);
}

.button-danger {
  background: var(--error-container);
  color: var(--error);
}

.button-text-danger {
  color: var(--error);
}

.button-block {
  width: 100%;
}

.button:hover {
  filter: brightness(0.97);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.16);
}

.button:active {
  filter: brightness(0.92);
  box-shadow: none;
}

.button:focus-visible,
.icon-button:focus-visible,
.preset-button:focus-visible {
  outline: 3px solid var(--primary);
  outline-offset: 3px;
}

.web-login {
  margin-top: 20px;
  text-align: center;
}

.web-login .supporting-text {
  margin: 6px 0 0;
}

.message {
  margin-bottom: 20px;
  padding: 13px 16px;
  border-radius: 12px;
  background: var(--error-container);
  color: var(--error);
  font-size: 0.9rem;
  overflow-wrap: anywhere;
}

.status-row,
.setting-row,
.offset-row {
  display: flex;
  align-items: center;
  gap: 12px;
}

.status-row {
  flex-wrap: wrap;
  justify-content: space-between;
  margin-bottom: 12px;
}

.status-badge {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  color: var(--success);
  font-size: 0.92rem;
  font-weight: 650;
}

.status-badge::before {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: currentColor;
  content: "";
}

.status-badge.warning {
  color: var(--error);
}

.reliability-block {
  padding: 14px 0;
  border-bottom: 1px solid var(--surface-container-high);
}

.reliability-block:last-of-type {
  border-bottom: 0;
}

.reliability-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.reliability-title {
  margin: 0;
  color: var(--on-surface);
  font-size: 0.95rem;
  font-weight: 650;
}

.reliability-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 10px;
}

.field-row {
  display: flex;
  align-items: flex-end;
  gap: 10px;
}

.field-row .field {
  min-width: 0;
  flex: 1;
  margin-bottom: 0;
}

.field-row .button {
  flex: 0 0 auto;
}

.code-panel {
  margin: 12px 0;
  padding: 16px;
  border-radius: 16px;
  background: var(--surface-container);
}

.code-line {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
}

.totp-code {
  margin: 0;
  font-size: 2rem;
  font-weight: 700;
  letter-spacing: 0.14em;
  line-height: 1.3;
  overflow-wrap: anywhere;
}

.countdown {
  color: var(--on-surface-variant);
  font-size: 0.82rem;
}

.secret-label {
  margin: 14px 0 4px;
  color: var(--on-surface-variant);
  font-size: 0.75rem;
  font-weight: 600;
}

.totp-secret {
  display: block;
  color: var(--on-surface-variant);
  font-size: 0.78rem;
  line-height: 1.5;
  overflow-wrap: anywhere;
  user-select: all;
}

.setting-row {
  justify-content: space-between;
  padding: 10px 0;
}

.setting-text {
  min-width: 0;
  flex: 1;
  font-size: 0.95rem;
  cursor: pointer;
}

.setting-note {
  display: block;
  margin-top: 2px;
  color: var(--on-surface-variant);
  font-size: 0.78rem;
}

.switch {
  position: relative;
  width: 52px;
  height: 32px;
  flex: 0 0 52px;
  cursor: pointer;
}

.switch input {
  position: absolute;
  width: 1px;
  height: 1px;
  opacity: 0;
}

.switch-track {
  position: absolute;
  inset: 0;
  border: 2px solid var(--outline);
  border-radius: 999px;
  background: var(--surface-container-high);
  transition: background 150ms ease, border-color 150ms ease;
}

.switch-track::after {
  position: absolute;
  top: 4px;
  left: 4px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--outline);
  content: "";
  transition: transform 150ms ease, background 150ms ease;
}

.switch input:checked + .switch-track {
  border-color: var(--primary);
  background: var(--primary);
}

.switch input:checked + .switch-track::after {
  background: var(--on-primary);
  transform: translateX(20px);
}

.switch input:focus-visible + .switch-track {
  outline: 3px solid var(--primary);
  outline-offset: 3px;
}

.offset-list {
  margin: 8px 0 14px;
  padding: 0;
  list-style: none;
}

.offset-row {
  min-height: 48px;
  justify-content: space-between;
  border-bottom: 1px solid var(--surface-container-high);
}

.offset-row:last-child {
  border-bottom: 0;
}

.offset-label {
  font-size: 0.92rem;
}

.offset-remove {
  min-width: 44px;
  min-height: 44px;
  padding: 0 12px;
  border-radius: 50%;
  font-size: 1.2rem;
}

.preset-list {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 10px;
}

.preset-button {
  min-height: 40px;
  padding: 8px 14px;
  border: 1px solid var(--outline);
  border-radius: 10px;
  background: transparent;
  color: var(--primary);
  font-size: 0.84rem;
  font-weight: 600;
  cursor: pointer;
}

.preset-button:hover {
  background: var(--surface-container);
}

.preset-button[aria-pressed="true"] {
  border-color: var(--primary);
  background: var(--primary-container);
  color: var(--on-primary-container);
}

.empty-text {
  margin: 8px 0 14px;
  color: var(--on-surface-variant);
  font-size: 0.86rem;
}

.security-copy p {
  margin: 0 0 12px;
  color: var(--on-surface-variant);
  font-size: 0.86rem;
}

.security-copy p:last-child {
  margin-bottom: 0;
}

.info-row {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 16px;
  min-height: 48px;
  padding: 10px 0;
  border-bottom: 1px solid var(--surface-container-high);
  font-size: 0.9rem;
}

.info-label {
  color: var(--on-surface-variant);
}

.info-value {
  min-width: 0;
  font-weight: 600;
  overflow-wrap: anywhere;
  text-align: right;
}

.github-button {
  width: 100%;
  justify-content: space-between;
  margin-top: 12px;
}

.logout-section {
  margin-top: 28px;
  padding-top: 20px;
  border-top: 1px solid var(--surface-container-high);
  text-align: center;
}

.footer {
  margin: 8px 0 0;
  color: var(--on-surface-variant);
  font-size: 0.68rem;
  text-align: center;
}

@media (min-width: 768px) {
  .main {
    padding-top: 24px;
  }
}

@media (max-width: 440px) {
  .main {
    padding-right: 14px;
    padding-left: 14px;
  }

  .card {
    padding: 20px;
    border-radius: 22px;
  }

  .field-row {
    flex-direction: column;
    align-items: stretch;
  }

  .field-row .button {
    width: 100%;
  }

  .status-row .button {
    padding-right: 16px;
    padding-left: 16px;
  }
}

@media (prefers-reduced-motion: reduce) {
  *,
  *::before,
  *::after {
    scroll-behavior: auto !important;
    transition: none !important;
  }
}
"#;

const SCRIPT: &str = r#"
(() => {
  "use strict";

  const uiAction = (payload) => {
    if (typeof AndroidUi === "undefined" || typeof AndroidUi.uiAction !== "function") {
      return;
    }
    AndroidUi.uiAction(JSON.stringify(payload));
  };

  document.addEventListener("click", (event) => {
    const button = event.target.closest("button[data-action]");
    if (!button) {
      return;
    }

    const action = button.getAttribute("data-action");
    if (action === "addOffset" || action === "removeOffset"
        || action === "setSyncInterval") {
      uiAction({
        action,
        minutes: Number(button.getAttribute("data-minutes")),
      });
      return;
    }

    uiAction({ action });
  });

  const loginForm = document.getElementById("login-form");
  if (loginForm) {
    loginForm.addEventListener("submit", (event) => {
      event.preventDefault();
      uiAction({
        action: "login",
        username: document.getElementById("username").value,
        password: document.getElementById("password").value,
        savePassword: document.getElementById("savePassword").checked,
      });
    });
  }

  const totpForm = document.getElementById("totp-form");
  if (totpForm) {
    totpForm.addEventListener("submit", (event) => {
      event.preventDefault();
      uiAction({
        action: "saveTotp",
        secret: document.getElementById("totp-secret").value,
      });
    });
  }

  const notifyNew = document.getElementById("notify-new");
  if (notifyNew) {
    notifyNew.addEventListener("change", () => {
      uiAction({ action: "toggleNew", enabled: notifyNew.checked });
    });
  }

  const backgroundSync = document.getElementById("background-sync");
  if (backgroundSync) {
    backgroundSync.addEventListener("change", () => {
      uiAction({ action: "toggleBackgroundSync", enabled: backgroundSync.checked });
    });
  }
})();
"#;

const PRESET_OFFSETS: [i64; 9] = [10, 30, 60, 180, 300, 720, 1440, 2880, 4320];

pub fn render_ui(model: &UiModel) -> String {
    let message = model
        .message
        .as_deref()
        .map_or_else(String::new, |message| {
            format!(
                r#"<div class="message" role="alert">{}</div>"#,
                escape_html(message)
            )
        });
    let content = match model.route {
        UiRoute::Login => render_login(model, &message),
        UiRoute::Settings => render_settings(model, &message),
    };
    let (html_class, theme_color) = if model.dark_mode {
        ("dark", "#141218")
    } else {
        ("", "#fffbfe")
    };

    format!(
        r##"<!doctype html>
<html lang="ja" class="{html_class}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
  <meta name="theme-color" content="{theme_color}">
  <title>KULMS+</title>
  <style>{STYLES}</style>
</head>
<body>
  {content}
  <script>{SCRIPT}</script>
</body>
</html>"##,
    )
}

fn render_login(model: &UiModel, message: &str) -> String {
    let username = escape_html(&model.username);
    let save_password_checked = if model.has_password { " checked" } else { "" };
    let totp = render_totp(model);

    format!(
        r#"<header class="topbar">
  <div class="topbar-inner">
    <div class="brand">
      <p class="brand-name">KULMS+</p>
      <p class="brand-subtitle">京都大学 学習支援システム</p>
    </div>
    <button type="button" class="icon-button" data-action="settings" aria-label="設定を開く">⚙</button>
  </div>
</header>
<main class="main">
  <section class="card login-card" aria-labelledby="login-title">
    {message}
    <h1 class="page-title" id="login-title">ログイン</h1>
    <p class="page-subtitle">ECS-ID / SPS-ID で認証してください</p>
    <form id="login-form" style="margin-top: 24px;">
      <label class="field" for="username">
        <span class="field-label">ECS-ID / SPS-ID</span>
        <input class="text-input" id="username" type="text" value="{username}" autocomplete="username" autocapitalize="none" spellcheck="false" required>
      </label>
      <label class="field" for="password">
        <span class="field-label">パスワード</span>
        <input class="text-input" id="password" type="password" autocomplete="current-password" required>
      </label>
      <label class="checkbox-row" for="savePassword">
        <input id="savePassword" type="checkbox"{save_password_checked}>
        <span>この端末にパスワードを保存（暗号化）</span>
      </label>
      <button type="submit" class="button button-primary button-block">ログイン</button>
    </form>
    <div class="web-login">
      <button type="button" class="button button-text" data-action="webLogin">Web ブラウザでログイン</button>
      <p class="supporting-text">パスキー / 多要素認証を使う場合はこちら</p>
    </div>
    <section class="section" aria-labelledby="login-totp-title">
      <h2 class="section-title" id="login-totp-title">2段階認証 (TOTP)</h2>
      {totp}
    </section>
  </section>
  <p class="footer">KULMS+ for Android</p>
</main>"#,
        message = message,
    )
}

fn render_settings(model: &UiModel, message: &str) -> String {
    let notify_checked = if model.notify_new { " checked" } else { "" };
    let mut offsets = model.offsets.clone();
    offsets.sort_unstable_by(|left, right| right.cmp(left));

    let offset_list = if offsets.is_empty() {
        r#"<p class="empty-text">通知タイミングは設定されていません</p>"#.to_owned()
    } else {
        let rows = offsets
            .iter()
            .map(|minutes| {
                let label = format_offset_label(*minutes);
                format!(
                    r#"<li class="offset-row">
      <span class="offset-label">{label}</span>
      <button type="button" class="button offset-remove" data-action="removeOffset" data-minutes="{minutes}" aria-label="{label}の通知を削除">×</button>
    </li>"#,
                )
            })
            .collect::<String>();
        format!(r#"<ul class="offset-list">{rows}</ul>"#)
    };

    let presets = PRESET_OFFSETS
        .iter()
        .copied()
        .filter(|minutes| !model.offsets.contains(minutes))
        .map(|minutes| {
            format!(
                r#"<button type="button" class="preset-button" data-action="addOffset" data-minutes="{minutes}">+ {}</button>"#,
                format_offset_label(minutes)
            )
        })
        .collect::<String>();
    let preset_section = if presets.is_empty() {
        r#"<p class="empty-text">すべてのプリセットが追加されています</p>"#.to_owned()
    } else {
        format!(r#"<div class="preset-list">{presets}</div>"#)
    };

    let background_checked = if model.background_sync {
        " checked"
    } else {
        ""
    };
    let interval_buttons = [15_i64, 30, 60, 120, 360, 720, 1440]
        .iter()
        .map(|minutes| {
            let selected = if *minutes == model.sync_interval_minutes {
                "true"
            } else {
                "false"
            };
            format!(
                r#"<button type="button" class="preset-button" data-action="setSyncInterval" data-minutes="{minutes}" aria-pressed="{selected}">{}</button>"#,
                format_interval_label(*minutes)
            )
        })
        .collect::<String>();
    let background_note = if model.background_sync {
        format!(
            "現在は約{}ごとに新しい課題を確認します。Android の省電力制御により、実行時刻は前後する場合があります。",
            format_interval_label(model.sync_interval_minutes)
        )
    } else {
        "バックグラウンド同期はオフです。アプリを開いたときだけ課題を更新します。".to_string()
    };

    let reliability = render_reliability(model);
    let totp = render_totp(model);
    let version = escape_html(&model.version);

    format!(
        r#"<header class="topbar">
  <div class="topbar-inner">
    <button type="button" class="icon-button" data-action="back" aria-label="戻る">←</button>
    <div class="brand">
      <p class="brand-name">設定</p>
      <p class="brand-subtitle">通知と認証の設定</p>
    </div>
  </div>
</header>
<main class="main">
  <section class="card" aria-labelledby="settings-title">
    {message}
    <h1 class="page-title" id="settings-title">設定</h1>
    <section class="section" aria-labelledby="notification-title">
      <h2 class="section-title" id="notification-title">通知</h2>
      <div class="setting-row">
        <label class="setting-text" for="notify-new">
          新着課題の通知
          <span class="setting-note">新しい課題が追加されたときに通知します</span>
        </label>
        <label class="switch" for="notify-new">
          <input id="notify-new" type="checkbox" role="switch"{notify_checked}>
          <span class="switch-track" aria-hidden="true"></span>
        </label>
      </div>
      <h3 class="field-label" style="margin-top: 18px;">締切前の通知タイミング</h3>
      {offset_list}
      <p class="supporting-text">通知タイミングを追加</p>
      {preset_section}
      <div class="setting-row" style="margin-top: 22px;">
        <label class="setting-text" for="background-sync">
          バックグラウンド同期
          <span class="setting-note">アプリを閉じている間も新しい課題を確認します</span>
        </label>
        <label class="switch" for="background-sync">
          <input id="background-sync" type="checkbox" role="switch"{background_checked}>
          <span class="switch-track" aria-hidden="true"></span>
        </label>
      </div>
      <h3 class="field-label" style="margin-top: 18px;">同期間隔</h3>
      <div class="preset-list">{interval_buttons}</div>
      <p class="supporting-text">{background_note}</p>
    </section>
    <section class="section" aria-labelledby="reliability-title">
      <h2 class="section-title" id="reliability-title">通知の信頼性</h2>
      {reliability}
    </section>
    <section class="section" aria-labelledby="settings-totp-title">
      <h2 class="section-title" id="settings-totp-title">2段階認証 (TOTP)</h2>
      {totp}
    </section>
    <section class="section security-copy" aria-labelledby="security-title">
      <h2 class="section-title" id="security-title">セキュリティについて</h2>
      <p>ECS-ID とパスワードは、アプリ内の WebView を通じて京都大学の認証サーバー（auth.iimc.kyoto-u.ac.jp）に直接送信されます。KULMS+ の開発者のサーバーに認証情報が送信されることはありません。</p>
      <p>パスワードを端末に保存する場合、AES-256 暗号化（AndroidKeyStore 管理鍵）により保護されます。TOTP シークレットキーも同様に暗号化して保存されます。</p>
      <p>パスワードと TOTP シークレットキーを同一端末に保存した場合、2つの認証要素が1つの端末に集約されます。セキュリティを最重視する場合は、別端末の認証アプリをご利用ください。</p>
      <p>このアプリのソースコードは GitHub で公開されており、認証情報の取り扱いを確認できます。</p>
    </section>
    <section class="section" aria-labelledby="app-info-title">
      <h2 class="section-title" id="app-info-title">アプリ情報</h2>
      <div class="info-row">
        <span class="info-label">バージョン</span>
        <span class="info-value">{version}</span>
      </div>
      <button type="button" class="button button-outlined github-button" data-action="openGithub">
        <span>ソースコード (GitHub)</span>
        <span aria-hidden="true">↗</span>
      </button>
    </section>
    <div class="logout-section">
      <button type="button" class="button button-text-danger" data-action="logout">ログアウト</button>
    </div>
  </section>
  <p class="footer">KULMS+ for Android</p>
</main>"#,
        message = message,
    )
}

fn render_reliability(model: &UiModel) -> String {
    let notification_badge = if model.notification_permission_granted {
        r#"<span class="status-badge">許可済み</span>"#
    } else {
        r#"<span class="status-badge warning">未許可</span>"#
    };
    let notification_action = if model.notification_permission_granted {
        String::new()
    } else {
        r#"<button type="button" class="button button-tonal" data-action="openNotificationSettings">通知を許可</button>"#
            .to_string()
    };

    let exact_alarm_badge = if model.exact_alarm_allowed {
        r#"<span class="status-badge">許可済み</span>"#
    } else {
        r#"<span class="status-badge warning">未許可</span>"#
    };
    let exact_alarm_action = if model.exact_alarm_allowed {
        String::new()
    } else {
        r#"<button type="button" class="button button-tonal" data-action="openExactAlarmSettings">正確なアラームを許可</button>"#
            .to_string()
    };

    let battery_badge = if model.ignoring_battery_optimizations {
        r#"<span class="status-badge">最適化対象外</span>"#
    } else {
        r#"<span class="status-badge warning">最適化対象</span>"#
    };
    let battery_action = if model.ignoring_battery_optimizations {
        String::new()
    } else {
        r#"<button type="button" class="button button-tonal" data-action="openBatteryOptimizationSettings">電池の最適化を解除</button>"#
            .to_string()
    };

    format!(
        r#"<div class="reliability-block">
      <div class="reliability-head">
        <p class="reliability-title">通知</p>
        {notification_badge}
      </div>
      <p class="supporting-text">Android の通知権限とアプリの通知設定を確認します。</p>
      <div class="reliability-actions">{notification_action}</div>
    </div>
    <div class="reliability-block">
      <div class="reliability-head">
        <p class="reliability-title">正確なアラーム</p>
        {exact_alarm_badge}
      </div>
      <p class="supporting-text">締切時刻どおりに通知するために必要です。未許可の場合は省電力状態で通知が遅れることがあります。</p>
      <div class="reliability-actions">{exact_alarm_action}</div>
    </div>
    <div class="reliability-block">
      <div class="reliability-head">
        <p class="reliability-title">バッテリー最適化</p>
        {battery_badge}
      </div>
      <p class="supporting-text">新着課題の定期同期が遅れにくくなります。端末の設定で明示的に許可してください。</p>
      <div class="reliability-actions">{battery_action}</div>
    </div>
    <p class="supporting-text">Samsung Galaxy の場合: 「設定 &gt; アプリ &gt; KULMS+ &gt; バッテリー &gt; 無制限」に設定し、「スリープ状態のアプリ」に追加されていないことと、必要に応じて「自動起動」を許可してください。</p>
    <button type="button" class="button button-outlined" data-action="openAppDetailsSettings">端末のアプリ設定を開く</button>
    <p class="supporting-text">これらの設定はAndroid/端末側の管理です。アプリが自動的に変更することはできません。</p>"#
    )
}

fn render_totp(model: &UiModel) -> String {
    if model.has_totp {
        let current_code = model.totp_code.as_deref().map_or_else(String::new, |code| {
            let countdown = model
                .totp_seconds_remaining
                .map_or_else(String::new, |seconds| {
                    format!(r#"<span class="countdown">残り {seconds} 秒</span>"#)
                });
            let secret = model
                .totp_secret
                .as_deref()
                .map_or_else(String::new, |secret| {
                    format!(
                        r#"<p class="secret-label">シークレットキー</p>
      <code class="totp-secret mono">{}</code>"#,
                        escape_html(secret)
                    )
                });
            format!(
                r#"<div class="code-panel" aria-live="polite">
        <div class="code-line">
          <p class="totp-code mono">{}</p>
          {countdown}
        </div>
        {secret}
      </div>"#,
                escape_html(code)
            )
        });

        format!(
            r#"<div class="status-row">
        <span class="status-badge">設定済み</span>
        <button type="button" class="button button-text-danger" data-action="deleteTotp">削除</button>
      </div>
      <p class="supporting-text">ログイン時にワンタイムパスワードが自動入力されます。</p>
      {current_code}
      <button type="button" class="button button-tonal" data-action="showTotp">現在のコードを表示</button>"#,
        )
    } else {
        r#"<p class="supporting-text">TOTP シークレットキーを設定すると、ログイン時に OTP コードが自動入力されます。</p>
      <form id="totp-form">
        <div class="field-row">
          <label class="field" for="totp-secret">
            <span class="field-label">Base32 シークレットキー</span>
            <input class="text-input mono" id="totp-secret" type="text" placeholder="例: JBSWY3DPEHPK3PXP" autocomplete="off" autocapitalize="characters" spellcheck="false" required>
          </label>
          <button type="submit" class="button button-primary">保存</button>
        </div>
      </form>
      <button type="button" class="button button-text" data-action="scanQr">QRコードをスキャン</button>"#
            .to_string()
    }
}

fn format_interval_label(minutes: i64) -> String {
    let value = i128::from(minutes);
    if value >= 1440 {
        format!("{}日", value / 1440)
    } else if value >= 60 {
        format!("{}時間", value / 60)
    } else {
        format!("{value}分")
    }
}

fn format_offset_label(minutes: i64) -> String {
    let value = i128::from(minutes);
    let sign = if value < 0 { "-" } else { "" };
    let absolute = value.abs();

    if absolute >= 1440 {
        format!("{sign}{}日前", absolute / 1440)
    } else if absolute >= 60 {
        format!("{sign}{}時間前", absolute / 60)
    } else {
        format!("{sign}{absolute}分前")
    }
}

fn escape_html(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for character in input.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(route: UiRoute) -> UiModel {
        UiModel {
            route,
            username: String::new(),
            has_password: false,
            has_totp: false,
            totp_secret: None,
            totp_code: None,
            totp_seconds_remaining: None,
            offsets: Vec::new(),
            notify_new: false,
            background_sync: true,
            sync_interval_minutes: 30,
            notification_permission_granted: true,
            exact_alarm_allowed: true,
            ignoring_battery_optimizations: false,
            dark_mode: false,
            version: "2.11.0".to_owned(),
            message: None,
        }
    }

    #[test]
    fn escapes_all_html_sensitive_characters() {
        assert_eq!(escape_html("&<>\"'"), "&amp;&lt;&gt;&quot;&#39;");
        assert_eq!(escape_html("日本語"), "日本語");
    }

    #[test]
    fn dark_mode_sets_html_class_and_theme_color() {
        let mut model = model(UiRoute::Login);
        model.dark_mode = true;
        let html = render_ui(&model);
        assert!(html.contains(r#"<html lang="ja" class="dark">"#));
        assert!(html.contains(r##"<meta name="theme-color" content="#141218">"##));
    }

    #[test]
    fn login_controls_have_no_name_attributes() {
        let html = render_ui(&model(UiRoute::Login));

        for input in html.split("<input").skip(1) {
            let tag = input
                .split('>')
                .next()
                .expect("input tag has a closing bracket");
            assert!(!tag.contains("name="), "input must not have a name: {tag}");
        }

        assert!(html.contains("id=\"username\""));
        assert!(html.contains("id=\"password\""));
        assert!(html.contains("id=\"savePassword\""));
        assert!(html.contains("AndroidUi.uiAction(JSON.stringify(payload))"));
    }

    #[test]
    fn xss_payloads_are_escaped_in_every_dynamic_context() {
        let payload = r#"><img src=x onerror=alert(1)></main><script>alert("xss")</script>&'"#;
        let escaped = escape_html(payload);
        let mut login = model(UiRoute::Login);
        login.username = payload.to_owned();
        login.has_password = true;
        login.has_totp = true;
        login.totp_secret = Some(payload.to_owned());
        login.totp_code = Some(payload.to_owned());
        login.totp_seconds_remaining = Some(12);
        login.message = Some(payload.to_owned());
        login.version = payload.to_owned();

        let login_html = render_ui(&login);
        assert!(!login_html.contains(payload));
        assert!(!login_html.contains("<img src=x"));
        assert!(!login_html.contains("<script>alert"));
        assert_eq!(login_html.matches("<script>").count(), 1);
        assert_eq!(login_html.matches("</script>").count(), 1);
        assert!(login_html.contains(&format!("value=\"{escaped}\"")));
        assert!(login_html.contains(&escaped));

        let mut settings = model(UiRoute::Settings);
        settings.username = payload.to_owned();
        settings.has_totp = true;
        settings.totp_secret = Some(payload.to_owned());
        settings.totp_code = Some(payload.to_owned());
        settings.version = payload.to_owned();
        settings.message = Some(payload.to_owned());
        settings.offsets = vec![10, 1440, i64::MIN];
        settings.notify_new = true;

        let settings_html = render_ui(&settings);
        assert!(!settings_html.contains(payload));
        assert!(!settings_html.contains("<img src=x"));
        assert!(!settings_html.contains("<script>alert"));
        assert_eq!(settings_html.matches("<script>").count(), 1);
        assert_eq!(settings_html.matches("</script>").count(), 1);
        assert!(settings_html.contains(&escaped));
    }

    #[test]
    fn settings_controls_use_contract_actions_and_offset_labels() {
        let mut settings = model(UiRoute::Settings);
        settings.offsets = vec![10, 1440];
        let html = render_ui(&settings);

        for action in [
            "back",
            "removeOffset",
            "addOffset",
            "scanQr",
            "openGithub",
            "logout",
        ] {
            assert!(
                html.contains(&format!("data-action=\"{action}\"")),
                "missing action: {action}"
            );
        }
        assert!(html.contains("10分前"));
        assert!(html.contains("1日前"));
        assert!(html.contains("data-action=\"addOffset\" data-minutes=\"30\""));
        assert!(html.contains("action: \"toggleNew\", enabled: notifyNew.checked"));
        assert!(html.contains("id=\"background-sync\""));
        assert!(html.contains("data-action=\"setSyncInterval\" data-minutes=\"60\""));
        assert!(html.contains("action: \"toggleBackgroundSync\""));
        assert!(html.contains("data-action=\"openBatteryOptimizationSettings\""));
        assert!(html.contains("data-action=\"openAppDetailsSettings\""));
        assert!(!html.contains("data-action=\"addOffset\" data-minutes=\"10\""));
        assert!(format_offset_label(i64::MIN).starts_with('-'));

        settings.has_totp = true;
        let configured_html = render_ui(&settings);
        assert!(configured_html.contains("data-action=\"deleteTotp\""));
        assert!(configured_html.contains("data-action=\"showTotp\""));
        assert!(!configured_html.contains("data-action=\"scanQr\""));
    }
}
