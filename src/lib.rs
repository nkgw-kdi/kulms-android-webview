mod app;
mod background;
mod notifications;
mod platform;
mod totp;
mod ui;

use std::ffi::c_void;
use std::sync::{Arc, Mutex};

use jni::errors::LogErrorAndDefault;
use jni::objects::{JClass, JObject, JString};
use jni::sys::{jint, jstring};
use jni::{Env, EnvUnowned, JavaVM};
use serde_json::json;

use crate::app::AppState;
use crate::platform::{JniPlatform, PlatformError, SharedPlatform};

static APP: Mutex<Option<AppState>> = Mutex::new(None);

type AppResult<T> = std::result::Result<T, PlatformError>;

fn call_app<T>(function: impl FnOnce(&mut AppState) -> AppResult<T>) -> AppResult<T> {
    let mut guard = APP
        .lock()
        .map_err(|_| PlatformError("application state lock poisoned".into()))?;
    let state = guard
        .as_mut()
        .ok_or_else(|| PlatformError("application is not initialized".into()))?;
    function(state)
}

fn command_response(function: impl FnOnce() -> AppResult<String>) -> String {
    match function() {
        Ok(value) => value,
        Err(error) => json!({"error": error.to_string()}).to_string(),
    }
}

fn error_page(message: &str) -> String {
    format!(
        "<!doctype html><html lang=\"ja\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>KULMS+</title><body style=\"font-family:system-ui,sans-serif;padding:2rem;background:#f8fafc;color:#172033\"><h1>KULMS+</h1><p>初期化エラー</p><pre style=\"white-space:pre-wrap;color:#b42318\">{}</pre></body></html>",
        html_escape(message)
    )
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn read_input(env: &mut Env<'_>, value: &JString<'_>) -> AppResult<String> {
    Ok(value.try_to_string(env)?)
}

fn output_string(env: &mut Env<'_>, value: &str) -> AppResult<jstring> {
    Ok(JString::new(env, value)?.as_raw())
}

/// # Safety
/// Called by the JVM when the native library is loaded.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn JNI_OnLoad(
    vm: *mut jni::sys::JavaVM,
    _reserved: *mut c_void,
) -> jint {
    // SAFETY: The JVM passes a live JavaVM pointer to JNI_OnLoad.
    platform::set_java_vm(unsafe { JavaVM::from_raw(vm) });
    platform::jni_version()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_radian0523_kulms_1plus_1for_1android_RustBridge_initialize<
    'local,
>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    context: JObject<'local>,
) {
    unowned_env
        .with_env(|env| -> AppResult<()> {
            let mut guard = APP
                .lock()
                .map_err(|_| PlatformError("application state lock poisoned".into()))?;
            if guard.is_some() {
                return Ok(());
            }
            let platform: SharedPlatform = Arc::new(JniPlatform::new(env, context)?);
            *guard = Some(AppState::new(platform));
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_radian0523_kulms_1plus_1for_1android_RustBridge_renderUi<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> AppResult<jstring> {
            let html = match call_app(|state| Ok(state.render_ui())) {
                Ok(value) => value,
                Err(error) => error_page(&error.to_string()),
            };
            output_string(env, &html)
        })
        .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_radian0523_kulms_1plus_1for_1android_RustBridge_uiAction<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    request: JString<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> AppResult<jstring> {
            let request = read_input(env, &request)?;
            let response = command_response(|| {
                call_app(|state| state.ui_action(&request).map(|value| value.to_json()))
            });
            output_string(env, &response)
        })
        .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_radian0523_kulms_1plus_1for_1android_RustBridge_webEvent<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    event: JString<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> AppResult<jstring> {
            let event = read_input(env, &event)?;
            let response = command_response(|| {
                call_app(|state| state.web_event(&event).map(|value| value.to_json()))
            });
            output_string(env, &response)
        })
        .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_radian0523_kulms_1plus_1for_1android_RustBridge_storageRequest<
    'local,
>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    request: JString<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> AppResult<jstring> {
            let request = read_input(env, &request)?;
            let response = command_response(|| {
                call_app(|state| state.storage_request(&request).map(|value| value.to_json()))
            });
            output_string(env, &response)
        })
        .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_radian0523_kulms_1plus_1for_1android_RustBridge_onAlarm<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    event: JString<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> AppResult<jstring> {
            let event = read_input(env, &event)?;
            let response = command_response(|| {
                call_app(|state| state.on_alarm(&event).map(|value| value.to_json()))
            });
            output_string(env, &response)
        })
        .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_radian0523_kulms_1plus_1for_1android_RustBridge_backgroundSync<
    'local,
>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> AppResult<jstring> {
            let response = command_response(|| {
                call_app(|state| state.background_sync().map(|value| value.to_json()))
            });
            output_string(env, &response)
        })
        .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_radian0523_kulms_1plus_1for_1android_RustBridge_onBoot<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> AppResult<jstring> {
            let response =
                command_response(|| call_app(|state| state.on_boot().map(|value| value.to_json())));
            output_string(env, &response)
        })
        .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_radian0523_kulms_1plus_1for_1android_RustBridge_onQr<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    value: JString<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> AppResult<jstring> {
            let value = read_input(env, &value)?;
            let response = command_response(|| {
                call_app(|state| state.on_qr(&value).map(|value| value.to_json()))
            });
            output_string(env, &response)
        })
        .resolve::<LogErrorAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_radian0523_kulms_1plus_1for_1android_RustBridge_onTargetUrl<
    'local,
>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    url: JString<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> AppResult<jstring> {
            let url = read_input(env, &url)?;
            let response = command_response(|| {
                call_app(|state| state.on_target_url(&url).map(|value| value.to_json()))
            });
            output_string(env, &response)
        })
        .resolve::<LogErrorAndDefault>()
}
