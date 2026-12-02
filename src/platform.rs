use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use jni::objects::{Global, JClass, JObject, JString, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str, sys};
use serde::{Deserialize, Serialize};

pub type Result<T> = std::result::Result<T, PlatformError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchResponse {
    pub text: String,
    pub status: u16,
}

#[derive(Debug)]
pub struct PlatformError(pub String);

impl std::fmt::Display for PlatformError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PlatformError {}

impl From<serde_json::Error> for PlatformError {
    fn from(value: serde_json::Error) -> Self {
        Self(value.to_string())
    }
}

impl From<jni::errors::Error> for PlatformError {
    fn from(value: jni::errors::Error) -> Self {
        Self(value.to_string())
    }
}

/// Small, testable boundary to the JVM/Android platform.
///
/// The Java implementation preserves the preference names and Keystore format
/// used by the original Kotlin application so existing installations can be
/// upgraded without losing their data.
pub trait Platform: Send + Sync {
    fn get_string(&self, prefs: &str, key: &str) -> Option<String>;
    fn set_string(&self, prefs: &str, key: &str, value: &str) -> Result<()>;
    fn remove(&self, prefs: &str, key: &str) -> Result<()>;

    fn get_string_set(&self, prefs: &str, key: &str) -> BTreeSet<String>;
    fn set_string_set(&self, prefs: &str, key: &str, values: &BTreeSet<String>) -> Result<()>;
    fn get_bool(&self, prefs: &str, key: &str, default: bool) -> bool;
    fn set_bool(&self, prefs: &str, key: &str, value: bool) -> Result<()>;

    /// Returns `(Base64 ciphertext, Base64 IV)` from Android Keystore.
    fn secure_encrypt(&self, plaintext: &str) -> Result<(String, String)>;
    fn secure_decrypt(&self, data: &str, iv: &str) -> Result<String>;

    fn native_fetch(&self, url: &str) -> Result<FetchResponse>;
    fn version(&self) -> String;
    fn now_millis(&self) -> i64;
    fn notification_permission_granted(&self) -> bool;
    fn exact_alarm_allowed(&self) -> bool;
    fn ignoring_battery_optimizations(&self) -> bool;
    fn is_dark_mode(&self) -> bool;
}

pub type SharedPlatform = Arc<dyn Platform>;

pub(crate) static JAVA_VM: OnceLock<JavaVM> = OnceLock::new();
static PLATFORM_CLASS: OnceLock<Global<JClass<'static>>> = OnceLock::new();

pub(crate) fn set_java_vm(vm: JavaVM) {
    let _ = JAVA_VM.set(vm);
}

pub(crate) fn jni_version() -> i32 {
    sys::JNI_VERSION_1_6
}

pub(crate) struct JniPlatform {
    context: Global<JObject<'static>>,
}

impl JniPlatform {
    pub(crate) fn new(env: &mut Env<'_>, context: JObject<'_>) -> Result<Self> {
        let class = env.find_class(jni_str!("com/radian0523/kulms_plus_for_android/Platform"))?;
        let class = env.new_global_ref(class)?;
        let _ = PLATFORM_CLASS.set(class);
        let context = env.new_global_ref(context)?;
        Ok(Self { context })
    }

    fn with_env<T>(&self, function: impl FnOnce(&mut Env<'_>) -> Result<T>) -> Result<T> {
        let vm = JAVA_VM
            .get()
            .ok_or_else(|| PlatformError("JavaVM is not initialized".into()))?;
        vm.attach_current_thread(function)
    }

    fn class(&self) -> Result<&JClass<'static>> {
        PLATFORM_CLASS
            .get()
            .map(Global::as_ref)
            .ok_or_else(|| PlatformError("Platform class is not initialized".into()))
    }

    fn get_string(&self, prefs: &str, key: &str) -> Option<String> {
        self.with_env(|env| {
            let prefs = JString::new(env, prefs)?;
            let key = JString::new(env, key)?;
            let result = env
                .call_static_method(
                    self.class()?,
                    jni_str!("prefsGetString"),
                    jni_sig!(
                        "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"
                    ),
                    &[
                        JValue::Object(self.context.as_ref()),
                        JValue::Object(&prefs),
                        JValue::Object(&key),
                    ],
                )?
                .l()?;
            if result.is_null() {
                return Ok(None);
            }
            let result = JString::cast_local(env, result)?;
            Ok(Some(result.try_to_string(env)?))
        })
        .ok()
        .flatten()
    }
}

impl Platform for JniPlatform {
    fn get_string(&self, prefs: &str, key: &str) -> Option<String> {
        JniPlatform::get_string(self, prefs, key)
    }

    fn set_string(&self, prefs: &str, key: &str, value: &str) -> Result<()> {
        self.with_env(|env| {
            let prefs = JString::new(env, prefs)?;
            let key = JString::new(env, key)?;
            let value = JString::new(env, value)?;
            env.call_static_method(
                self.class()?,
                jni_str!("prefsSetString"),
                jni_sig!(
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"
                ),
                &[
                    JValue::Object(self.context.as_ref()),
                    JValue::Object(&prefs),
                    JValue::Object(&key),
                    JValue::Object(&value),
                ],
            )?;
            Ok(())
        })
    }

    fn remove(&self, prefs: &str, key: &str) -> Result<()> {
        self.with_env(|env| {
            let prefs = JString::new(env, prefs)?;
            let key = JString::new(env, key)?;
            env.call_static_method(
                self.class()?,
                jni_str!("prefsRemove"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V"),
                &[
                    JValue::Object(self.context.as_ref()),
                    JValue::Object(&prefs),
                    JValue::Object(&key),
                ],
            )?;
            Ok(())
        })
    }

    fn get_string_set(&self, prefs: &str, key: &str) -> BTreeSet<String> {
        self.with_env(|env| {
            let prefs = JString::new(env, prefs)?;
            let key = JString::new(env, key)?;
            let result = env
                .call_static_method(
                    self.class()?,
                    jni_str!("prefsGetStringSet"),
                    jni_sig!(
                        "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"
                    ),
                    &[
                        JValue::Object(self.context.as_ref()),
                        JValue::Object(&prefs),
                        JValue::Object(&key),
                    ],
                )?
                .l()?;
            if result.is_null() {
                return Ok(BTreeSet::new());
            }
            let result = JString::cast_local(env, result)?;
            let raw = result.try_to_string(env)?;
            Ok(serde_json::from_str::<Vec<String>>(&raw)
                .unwrap_or_default()
                .into_iter()
                .collect())
        })
        .unwrap_or_default()
    }

    fn set_string_set(&self, prefs: &str, key: &str, values: &BTreeSet<String>) -> Result<()> {
        let raw = serde_json::to_string(values)?;
        self.with_env(|env| {
            let prefs = JString::new(env, prefs)?;
            let key = JString::new(env, key)?;
            let values = JString::new(env, raw)?;
            env.call_static_method(
                self.class()?,
                jni_str!("prefsSetStringSet"),
                jni_sig!(
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"
                ),
                &[
                    JValue::Object(self.context.as_ref()),
                    JValue::Object(&prefs),
                    JValue::Object(&key),
                    JValue::Object(&values),
                ],
            )?;
            Ok(())
        })
    }

    fn get_bool(&self, prefs: &str, key: &str, default: bool) -> bool {
        self.with_env(|env| {
            let prefs = JString::new(env, prefs)?;
            let key = JString::new(env, key)?;
            let result = env
                .call_static_method(
                    self.class()?,
                    jni_str!("prefsGetBoolean"),
                    jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Z)Z"),
                    &[
                        JValue::Object(self.context.as_ref()),
                        JValue::Object(&prefs),
                        JValue::Object(&key),
                        JValue::Bool(default),
                    ],
                )?
                .z()?;
            Ok(result)
        })
        .unwrap_or(default)
    }

    fn set_bool(&self, prefs: &str, key: &str, value: bool) -> Result<()> {
        self.with_env(|env| {
            let prefs = JString::new(env, prefs)?;
            let key = JString::new(env, key)?;
            env.call_static_method(
                self.class()?,
                jni_str!("prefsSetBoolean"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Z)V"),
                &[
                    JValue::Object(self.context.as_ref()),
                    JValue::Object(&prefs),
                    JValue::Object(&key),
                    JValue::Bool(value),
                ],
            )?;
            Ok(())
        })
    }

    fn secure_encrypt(&self, plaintext: &str) -> Result<(String, String)> {
        let raw = self.with_env(|env| {
            let plaintext = JString::new(env, plaintext)?;
            let result = env
                .call_static_method(
                    self.class()?,
                    jni_str!("secureEncrypt"),
                    jni_sig!("(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;"),
                    &[
                        JValue::Object(self.context.as_ref()),
                        JValue::Object(&plaintext),
                    ],
                )?
                .l()?;
            if result.is_null() {
                return Err(PlatformError("secureEncrypt returned null".into()));
            }
            let result = JString::cast_local(env, result)?;
            Ok(result.try_to_string(env)?)
        })?;
        let value: serde_json::Value = serde_json::from_str(&raw)?;
        Ok((json_string(&value, "data")?, json_string(&value, "iv")?))
    }

    fn secure_decrypt(&self, data: &str, iv: &str) -> Result<String> {
        self.with_env(|env| {
            let data = JString::new(env, data)?;
            let iv = JString::new(env, iv)?;
            let result = env
                .call_static_method(
                    self.class()?,
                    jni_str!("secureDecrypt"),
                    jni_sig!(
                        "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"
                    ),
                    &[
                        JValue::Object(self.context.as_ref()),
                        JValue::Object(&data),
                        JValue::Object(&iv),
                    ],
                )?
                .l()?;
            if result.is_null() {
                return Err(PlatformError("secureDecrypt returned null".into()));
            }
            let result = JString::cast_local(env, result)?;
            Ok(result.try_to_string(env)?)
        })
    }

    fn native_fetch(&self, url: &str) -> Result<FetchResponse> {
        let raw = self.with_env(|env| {
            let url = JString::new(env, url)?;
            let result = env
                .call_static_method(
                    self.class()?,
                    jni_str!("nativeFetch"),
                    jni_sig!("(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;"),
                    &[JValue::Object(self.context.as_ref()), JValue::Object(&url)],
                )?
                .l()?;
            if result.is_null() {
                return Err(PlatformError("nativeFetch returned null".into()));
            }
            let result = JString::cast_local(env, result)?;
            Ok(result.try_to_string(env)?)
        })?;
        let value: serde_json::Value = serde_json::from_str(&raw)?;
        if let Some(error) = value.get("error").and_then(serde_json::Value::as_str) {
            return Err(PlatformError(error.to_string()));
        }
        Ok(FetchResponse {
            text: json_string(&value, "text")?,
            status: value
                .get("status")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0) as u16,
        })
    }

    fn version(&self) -> String {
        self.with_env(|env| {
            let result = env
                .call_static_method(
                    self.class()?,
                    jni_str!("getVersion"),
                    jni_sig!("(Landroid/content/Context;)Ljava/lang/String;"),
                    &[JValue::Object(self.context.as_ref())],
                )?
                .l()?;
            if result.is_null() {
                return Ok("2.11.0".to_string());
            }
            let result = JString::cast_local(env, result)?;
            Ok(result.try_to_string(env)?)
        })
        .unwrap_or_else(|_| "2.11.0".to_string())
    }

    fn now_millis(&self) -> i64 {
        self.with_env(|env| {
            let result = env
                .call_static_method(
                    self.class()?,
                    jni_str!("nowMillis"),
                    jni_sig!("(Landroid/content/Context;)J"),
                    &[JValue::Object(self.context.as_ref())],
                )?
                .j()?;
            Ok(result)
        })
        .unwrap_or_else(|_| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_millis() as i64)
                .unwrap_or_default()
        })
    }

    fn notification_permission_granted(&self) -> bool {
        self.context_bool("notificationPermissionGranted")
    }

    fn exact_alarm_allowed(&self) -> bool {
        self.context_bool("exactAlarmAllowed")
    }

    fn ignoring_battery_optimizations(&self) -> bool {
        self.context_bool("ignoringBatteryOptimizations")
    }

    fn is_dark_mode(&self) -> bool {
        self.context_bool("isDarkMode")
    }
}

impl JniPlatform {
    fn context_bool(&self, method: &str) -> bool {
        self.with_env(|env| {
            let method = jni::strings::JNIString::new(method);
            let result = env
                .call_static_method(
                    self.class()?,
                    &method,
                    jni_sig!("(Landroid/content/Context;)Z"),
                    &[JValue::Object(self.context.as_ref())],
                )?
                .z()?;
            Ok(result)
        })
        .unwrap_or(false)
    }
}

fn json_string(value: &serde_json::Value, key: &str) -> Result<String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| PlatformError(format!("missing JSON field: {key}")))
}
