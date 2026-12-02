package com.radian0523.kulms_plus_for_android;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import android.util.Pair;

import org.json.JSONException;
import org.json.JSONObject;

import java.nio.charset.Charset;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * Java port of CredentialStore.kt. Preference keys, Keystore alias, AES/GCM and
 * Base64 encoding are intentionally unchanged so existing installations remain readable.
 */
public final class SecureStore {
    private static final String PREFS_NAME = "kulms_credentials";
    private static final String KEY_ALIAS = "kulms_credential_key";
    private static final String KEYSTORE_PROVIDER = "AndroidKeyStore";
    private static final String TRANSFORMATION = "AES/GCM/NoPadding";
    private static final int GCM_TAG_LENGTH = 128;
    private static final Charset UTF_8 = Charset.forName("UTF-8");

    private static final String PREF_USERNAME_DATA = "username_data";
    private static final String PREF_USERNAME_IV = "username_iv";
    private static final String PREF_PASSWORD_DATA = "password_data";
    private static final String PREF_PASSWORD_IV = "password_iv";
    private static final String PREF_TOTP_SECRET_DATA = "totp_secret_data";
    private static final String PREF_TOTP_SECRET_IV = "totp_secret_iv";

    private SecureStore() {
    }

    /** Returns {"data":"Base64 ciphertext","iv":"Base64 IV"}. */
    public static String encrypt(Context context, String plaintext) {
        try {
            String[] encrypted = encryptValue(plaintext);
            return new JSONObject()
                    .put("data", encrypted[0])
                    .put("iv", encrypted[1])
                    .toString();
        } catch (GeneralSecurityException | JSONException error) {
            throw new IllegalStateException("Secure encryption failed", error);
        }
    }

    /** Returns UTF-8 plaintext. */
    public static String decrypt(Context context, String data, String iv) {
        try {
            return decryptValue(data, iv);
        } catch (GeneralSecurityException | IllegalArgumentException error) {
            throw new IllegalArgumentException("Secure decryption failed", error);
        }
    }

    public static void save(Context context, String username, String password) {
        try {
            String[] usernameEncrypted = encryptValue(username);
            String[] passwordEncrypted = encryptValue(password);
            preferences(context).edit()
                    .putString(PREF_USERNAME_DATA, usernameEncrypted[0])
                    .putString(PREF_USERNAME_IV, usernameEncrypted[1])
                    .putString(PREF_PASSWORD_DATA, passwordEncrypted[0])
                    .putString(PREF_PASSWORD_IV, passwordEncrypted[1])
                    .apply();
        } catch (GeneralSecurityException error) {
            throw new IllegalStateException("Unable to save credentials", error);
        }
    }

    /** Returns null when credentials are absent or cannot be decrypted. */
    public static Pair<String, String> load(Context context) {
        SharedPreferences preferences = preferences(context);
        String usernameData = preferences.getString(PREF_USERNAME_DATA, null);
        String usernameIv = preferences.getString(PREF_USERNAME_IV, null);
        String passwordData = preferences.getString(PREF_PASSWORD_DATA, null);
        String passwordIv = preferences.getString(PREF_PASSWORD_IV, null);
        if (usernameData == null || usernameIv == null || passwordData == null || passwordIv == null) {
            return null;
        }
        try {
            return Pair.create(decryptValue(usernameData, usernameIv), decryptValue(passwordData, passwordIv));
        } catch (GeneralSecurityException | IllegalArgumentException error) {
            return null;
        }
    }

    public static void saveTotpSecret(Context context, String secret) {
        try {
            String[] encrypted = encryptValue(secret);
            preferences(context).edit()
                    .putString(PREF_TOTP_SECRET_DATA, encrypted[0])
                    .putString(PREF_TOTP_SECRET_IV, encrypted[1])
                    .apply();
        } catch (GeneralSecurityException error) {
            throw new IllegalStateException("Unable to save TOTP secret", error);
        }
    }

    /** Returns null when the TOTP secret is absent or cannot be decrypted. */
    public static String loadTotpSecret(Context context) {
        SharedPreferences preferences = preferences(context);
        String data = preferences.getString(PREF_TOTP_SECRET_DATA, null);
        String iv = preferences.getString(PREF_TOTP_SECRET_IV, null);
        if (data == null || iv == null) {
            return null;
        }
        try {
            return decryptValue(data, iv);
        } catch (GeneralSecurityException | IllegalArgumentException error) {
            return null;
        }
    }

    public static void clearTotpSecret(Context context) {
        preferences(context).edit()
                .remove(PREF_TOTP_SECRET_DATA)
                .remove(PREF_TOTP_SECRET_IV)
                .apply();
    }

    public static boolean hasCredentials(Context context) {
        SharedPreferences preferences = preferences(context);
        return preferences.contains(PREF_USERNAME_DATA) && preferences.contains(PREF_PASSWORD_DATA);
    }

    /** Clears ID/password only; the TOTP secret is retained, matching CredentialStore.kt. */
    public static void clear(Context context) {
        preferences(context).edit()
                .remove(PREF_USERNAME_DATA)
                .remove(PREF_USERNAME_IV)
                .remove(PREF_PASSWORD_DATA)
                .remove(PREF_PASSWORD_IV)
                .apply();
    }

    private static SharedPreferences preferences(Context context) {
        return context.getApplicationContext().getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
    }

    private static synchronized SecretKey getOrCreateKey() throws GeneralSecurityException {
        KeyStore keyStore = KeyStore.getInstance(KEYSTORE_PROVIDER);
        try {
            keyStore.load(null);
        } catch (java.io.IOException error) {
            throw new GeneralSecurityException("Unable to load AndroidKeyStore", error);
        }
        java.security.Key existing = keyStore.getKey(KEY_ALIAS, null);
        if (existing instanceof SecretKey) {
            return (SecretKey) existing;
        }

        KeyGenerator keyGenerator = KeyGenerator.getInstance(
                KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER
        );
        keyGenerator.init(new KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT
        )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build());
        return keyGenerator.generateKey();
    }

    private static String[] encryptValue(String plaintext) throws GeneralSecurityException {
        Cipher cipher = Cipher.getInstance(TRANSFORMATION);
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey());
        byte[] encrypted = cipher.doFinal(plaintext.getBytes(UTF_8));
        byte[] iv = cipher.getIV();
        return new String[]{
                Base64.encodeToString(encrypted, Base64.NO_WRAP),
                Base64.encodeToString(iv, Base64.NO_WRAP)
        };
    }

    private static String decryptValue(String data, String iv) throws GeneralSecurityException {
        Cipher cipher = Cipher.getInstance(TRANSFORMATION);
        byte[] ivBytes = Base64.decode(iv, Base64.NO_WRAP);
        cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(), new GCMParameterSpec(GCM_TAG_LENGTH, ivBytes));
        return new String(cipher.doFinal(Base64.decode(data, Base64.NO_WRAP)), UTF_8);
    }
}
