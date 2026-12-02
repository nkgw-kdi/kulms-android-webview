//! Notification, alarm, and shortcut planning ported from the Android helpers.
//!
//! Assignment deadlines and [`plan_notifications`]'s `now` argument are Unix
//! timestamps in **milliseconds**, matching `JSONObject.optLong` and
//! `System.currentTimeMillis` in the original Kotlin implementation.

use chrono::{Local, TimeZone};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

const DEFAULT_SITE_URL: &str = "https://lms.gakusei.kyoto-u.ac.jp/portal/site";
const MILLIS_PER_MINUTE: i64 = 60_000;
const MAX_SHORTCUTS: usize = 4;

/// Assignment data supplied by the KULMS extension.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Assignment {
    pub course_name: String,
    pub course_id: String,
    pub name: String,
    pub url: String,
    #[serde(deserialize_with = "deserialize_timestamp")]
    pub deadline: i64,
    #[serde(deserialize_with = "deserialize_timestamp")]
    pub close_time: i64,
    pub deadline_text: String,
    pub status: String,
    #[serde(deserialize_with = "deserialize_text_or_number")]
    pub grade: String,
    #[serde(deserialize_with = "deserialize_text_or_number")]
    pub entity_id: String,
    #[serde(rename = "type")]
    pub r#type: String,
    pub allow_resubmission: bool,
}

// Sakai sends some text fields as numbers, and optional fields can be null.
pub(crate) fn deserialize_text_or_number<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    match Value::deserialize(deserializer)? {
        Value::String(text) => Ok(text),
        Value::Number(number) => Ok(number.to_string()),
        Value::Null => Ok(String::new()),
        _ => Err(serde::de::Error::custom("expected text, a number or null")),
    }
}

fn deserialize_timestamp<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    Ok(value
        .as_i64()
        .or_else(|| value.as_str()?.parse().ok())
        .unwrap_or_default())
}

/// An immediately displayed notification (a newly added assignment).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationItem {
    pub id: i32,
    pub title: String,
    pub body: String,
    pub url: String,
}

/// A deadline alarm to schedule. This matches the bridge's alarm item schema.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationPlan {
    pub id: i32,
    pub title: String,
    pub body: String,
    pub trigger_at: i64,
    pub url: String,
    pub deadline: i64,
    pub assignment_name: String,
    pub course_name: String,
}

/// An Android dynamic shortcut for an assignment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutItem {
    pub id: String,
    pub label: String,
    pub long_label: String,
    pub url: String,
}

/// All platform work produced by one notification planning pass.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NotificationBatch {
    /// New-assignment notifications to display immediately.
    pub notifications: Vec<NotificationItem>,
    /// Deadline alarms, ordered from the earliest trigger to the latest.
    pub alarms: Vec<NotificationPlan>,
    /// Up to four shortcuts, ordered by nearest deadline.
    pub shortcuts: Vec<ShortcutItem>,
    /// Previously scheduled alarm IDs that are no longer in this batch.
    pub cancel_alarm_ids: Vec<i32>,
    /// Keys to persist for new-assignment detection on the next pass.
    pub known_keys: BTreeSet<String>,
}

struct Candidate<'a> {
    composite_key: String,
    assignment: &'a Assignment,
    url: String,
}

/// Plan deadline alarms, new-assignment notifications, shortcuts, and stale
/// alarm cancellations using the original `NotificationHelper` rules.
///
/// New-assignment notifications are suppressed on the first synchronization
/// (`known_keys` is empty), matching the Kotlin implementation. Checked values
/// are excluded when they are truthy and are not the literal string `active`.
pub fn plan_notifications(
    assignments: &[Assignment],
    checked: &Map<String, Value>,
    offsets: &[i64],
    notify_new: bool,
    known_keys: &BTreeSet<String>,
    now: i64,
) -> NotificationBatch {
    let mut notifications = Vec::new();
    let mut alarms = Vec::new();
    let mut shortcut_candidates = Vec::new();
    let mut current_keys = BTreeSet::new();

    for assignment in assignments {
        if assignment.deadline <= 0 || assignment.deadline <= now {
            continue;
        }
        if !assignment.status.is_empty() {
            continue;
        }

        let composite_key = if assignment.entity_id.is_empty() {
            format!("{}:{}", assignment.course_id, assignment.name)
        } else {
            assignment.entity_id.clone()
        };

        if checked
            .get(&composite_key)
            .is_some_and(is_excluded_by_checked)
        {
            continue;
        }

        let url = if assignment.url.is_empty() {
            format!("{DEFAULT_SITE_URL}/{}", assignment.course_id)
        } else {
            assignment.url.clone()
        };

        current_keys.insert(composite_key.clone());

        if notify_new && !known_keys.is_empty() && !known_keys.contains(&composite_key) {
            notifications.push(NotificationItem {
                id: java_hash(&format!("kulms-new-{composite_key}")),
                title: "新しい課題".to_owned(),
                body: format!(
                    "「{}」（{}）が追加されました",
                    assignment.name, assignment.course_name
                ),
                url: url.clone(),
            });
        }

        for &offset in offsets {
            let Some(offset_millis) = offset.checked_mul(MILLIS_PER_MINUTE) else {
                continue;
            };
            let Some(trigger_at) = assignment.deadline.checked_sub(offset_millis) else {
                continue;
            };
            if trigger_at <= now {
                continue;
            }

            let label = format_offset_label(offset);
            let label = label.strip_suffix("前").unwrap_or(&label);
            let title = if offset <= 60 {
                "課題の締切まもなく"
            } else {
                "課題の締切が近づいています"
            };

            alarms.push(NotificationPlan {
                id: java_hash(&format!("kulms-{offset}m-{composite_key}")),
                title: title.to_owned(),
                body: format!(
                    "「{}」（{}）の締切まで{}",
                    assignment.name, assignment.course_name, label
                ),
                trigger_at,
                url: url.clone(),
                deadline: assignment.deadline,
                assignment_name: assignment.name.clone(),
                course_name: assignment.course_name.clone(),
            });
        }

        shortcut_candidates.push(Candidate {
            composite_key,
            assignment,
            url,
        });
    }

    // Both Android helpers use a stable ascending deadline/trigger sort.
    alarms.sort_by_key(|alarm| alarm.trigger_at);
    shortcut_candidates.sort_by_key(|candidate| candidate.assignment.deadline);

    let shortcuts = shortcut_candidates
        .into_iter()
        .filter_map(|candidate| {
            let deadline_text = format_shortcut_deadline(candidate.assignment.deadline)?;
            Some(ShortcutItem {
                id: format!("assignment-{}", candidate.composite_key),
                label: format!("{} {}", deadline_text, candidate.assignment.name),
                long_label: format!(
                    "{} {} - {}",
                    deadline_text, candidate.assignment.course_name, candidate.assignment.name
                ),
                url: candidate.url,
            })
        })
        .take(MAX_SHORTCUTS)
        .collect();

    let new_alarm_ids: BTreeSet<i32> = alarms.iter().map(|alarm| alarm.id).collect();
    let mut previous_alarm_ids = BTreeSet::new();
    for key in known_keys {
        for &offset in offsets {
            previous_alarm_ids.insert(java_hash(&format!("kulms-{offset}m-{key}")));
        }
    }

    let cancel_alarm_ids = previous_alarm_ids
        .difference(&new_alarm_ids)
        .copied()
        .collect();
    let known_keys = if current_keys.is_empty() {
        known_keys.clone()
    } else {
        current_keys
    };

    NotificationBatch {
        notifications,
        alarms,
        shortcuts,
        cancel_alarm_ids,
        known_keys,
    }
}

/// Java/Kotlin `String.hashCode`, including UTF-16 code units for supplementary
/// Unicode characters and wrapping signed 32-bit arithmetic.
pub fn java_hash(value: &str) -> i32 {
    let mut hash = 0i32;
    for code_unit in value.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(i32::from(code_unit));
    }
    hash
}

/// Format a seconds-based offset label (`%d秒前`).
#[allow(dead_code)]
pub fn format_seconds_label(seconds: i64) -> String {
    format!("{seconds}秒前")
}

/// Format a minutes-based offset label (`%d分前`).
pub fn format_minutes_label(minutes: i64) -> String {
    format!("{minutes}分前")
}

/// Format an hours-based offset label (`%d時間前`).
pub fn format_hours_label(hours: i64) -> String {
    format!("{hours}時間前")
}

/// Format a days-based offset label (`%d日前`).
pub fn format_days_label(days: i64) -> String {
    format!("{days}日前")
}

/// Format a notification offset using the original Kotlin unit-selection rules.
pub fn format_offset_label(minutes: i64) -> String {
    if minutes >= 1440 && minutes % 1440 == 0 {
        format_days_label(minutes / 1440)
    } else if minutes >= 60 && minutes % 60 == 0 {
        format_hours_label(minutes / 60)
    } else {
        format_minutes_label(minutes)
    }
}

fn is_excluded_by_checked(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(false) => false,
        Value::Number(number) if number.as_f64() == Some(0.0) => false,
        Value::String(string) if string.is_empty() => false,
        Value::String(active) if active == "active" => false,
        _ => true,
    }
}

/// Build the notification title from the actual remaining time at fire time.
///
/// The first line of a notification is intentionally kept short enough for the
/// collapsed notification shade while still showing hours/days and minutes.
pub fn format_remaining_title(deadline: i64, now: i64) -> String {
    let remaining = deadline.saturating_sub(now);
    if remaining <= 0 {
        return "課題の期限を過ぎています".to_string();
    }
    if remaining < 60_000 {
        return "課題の期限までまもなく".to_string();
    }
    if remaining < 3_600_000 {
        let minutes = (remaining / 60_000).max(1);
        return format!("課題の期限まであと{minutes}分");
    }
    if remaining < 86_400_000 {
        let hours = remaining / 3_600_000;
        let minutes = (remaining % 3_600_000) / 60_000;
        if minutes > 0 {
            return format!("課題の期限まであと{hours}時間{minutes}分");
        }
        return format!("課題の期限まであと{hours}時間");
    }
    let days = remaining / 86_400_000;
    let hours = (remaining % 86_400_000) / 3_600_000;
    if hours > 0 {
        format!("課題の期限まであと{days}日{hours}時間")
    } else {
        format!("課題の期限まであと{days}日")
    }
}

/// Body for a deadline notification: assignment and course only.
pub fn format_deadline_body(assignment_name: &str, course_name: &str) -> String {
    if course_name.is_empty() {
        format!("「{assignment_name}」")
    } else {
        format!("「{assignment_name}」（{course_name}）")
    }
}

fn format_shortcut_deadline(deadline: i64) -> Option<String> {
    Local
        .timestamp_millis_opt(deadline)
        .single()
        .map(|date| date.format("%m/%d %H:%M").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: i64 = 1_700_000_000_000;
    const DAY: i64 = 86_400_000;

    fn assignment(name: &str, deadline: i64) -> Assignment {
        Assignment {
            course_name: "講義名".to_owned(),
            course_id: "course-1".to_owned(),
            name: name.to_owned(),
            deadline,
            ..Assignment::default()
        }
    }

    fn composite_key(assignment: &Assignment) -> String {
        if assignment.entity_id.is_empty() {
            format!("{}:{}", assignment.course_id, assignment.name)
        } else {
            assignment.entity_id.clone()
        }
    }

    fn checked(entries: &[(&str, Value)]) -> Map<String, Value> {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    fn plan(assignments: &[Assignment]) -> NotificationBatch {
        plan_notifications(
            assignments,
            &Map::new(),
            &[1440, 60],
            false,
            &BTreeSet::new(),
            NOW,
        )
    }

    fn deadline_text(deadline: i64) -> String {
        Local
            .timestamp_millis_opt(deadline)
            .single()
            .unwrap()
            .format("%m/%d %H:%M")
            .to_string()
    }

    #[test]
    fn assignment_deserializes_all_extension_fields() {
        let value = json!({
            "courseName": "講義名",
            "courseId": "course-1",
            "name": "レポート",
            "url": "https://example.com/assignment",
            "deadline": 1_700_000_000_000i64,
            "closeTime": 1_700_000_100_000i64,
            "deadlineText": "2023/11/14 22:13",
            "status": "submitted",
            "grade": "A",
            "entityId": "entity-1",
            "type": "assignment",
            "allowResubmission": true,
            "unknownField": "ignored"
        });
        let decoded: Assignment = serde_json::from_value(value).unwrap();

        assert_eq!(decoded.course_name, "講義名");
        assert_eq!(decoded.course_id, "course-1");
        assert_eq!(decoded.name, "レポート");
        assert_eq!(decoded.url, "https://example.com/assignment");
        assert_eq!(decoded.deadline, NOW);
        assert_eq!(decoded.close_time, NOW + 100_000);
        assert_eq!(decoded.deadline_text, "2023/11/14 22:13");
        assert_eq!(decoded.status, "submitted");
        assert_eq!(decoded.grade, "A");
        assert_eq!(decoded.entity_id, "entity-1");
        assert_eq!(decoded.r#type, "assignment");
        assert!(decoded.allow_resubmission);

        let serialized = serde_json::to_value(decoded).unwrap();
        assert_eq!(serialized["type"], "assignment");
        assert_eq!(serialized["allowResubmission"], true);
        assert_eq!(serialized["closeTime"], NOW + 100_000);
        assert!(serialized.get("unknownField").is_none());
    }

    #[test]
    fn assignment_missing_fields_use_kotlin_style_defaults() {
        let decoded: Assignment = serde_json::from_value(json!({ "name": "課題" })).unwrap();
        assert_eq!(
            decoded,
            Assignment {
                name: "課題".to_owned(),
                ..Assignment::default()
            }
        );
    }

    #[test]
    fn java_hash_matches_kotlin_for_ascii_and_empty_strings() {
        assert_eq!(java_hash(""), 0);
        assert_eq!(java_hash("a"), 97);
        assert_eq!(java_hash("abc"), 96_354);
        assert_eq!(java_hash("hello"), 99_162_322);
        assert_eq!(java_hash("kulms-new-entity-1"), 61_518_489);
    }

    #[test]
    fn java_hash_uses_utf16_code_units_and_wraps_like_java() {
        // These values are Java String.hashCode results, not hashes of Unicode
        // scalar values. In particular, an emoji contributes two UTF-16 units.
        assert_eq!(java_hash("課題"), 1_139_674);
        assert_eq!(java_hash("A😀"), 1_835_364);
        assert_eq!(java_hash("😀"), 1_772_899);
    }

    #[test]
    fn remaining_title_uses_days_hours_and_minutes() {
        assert_eq!(
            format_remaining_title(NOW + 27 * 3_600_000, NOW),
            "課題の期限まであと1日3時間"
        );
        assert_eq!(
            format_remaining_title(NOW + 2 * 3_600_000 + 15 * 60_000, NOW),
            "課題の期限まであと2時間15分"
        );
        assert_eq!(
            format_remaining_title(NOW + 45 * 60_000, NOW),
            "課題の期限まであと45分"
        );
        assert_eq!(
            format_remaining_title(NOW + 30_000, NOW),
            "課題の期限までまもなく"
        );
        assert_eq!(
            format_remaining_title(NOW - 1, NOW),
            "課題の期限を過ぎています"
        );
    }

    #[test]
    fn deadline_body_contains_only_assignment_and_course() {
        assert_eq!(
            format_deadline_body("レポート", "数学"),
            "「レポート」（数学）"
        );
        assert_eq!(format_deadline_body("レポート", ""), "「レポート」");
    }

    #[test]
    fn offset_labels_match_android_strings() {
        assert_eq!(format_seconds_label(45), "45秒前");
        assert_eq!(format_minutes_label(90), "90分前");
        assert_eq!(format_hours_label(2), "2時間前");
        assert_eq!(format_days_label(3), "3日前");
        assert_eq!(format_offset_label(0), "0分前");
        assert_eq!(format_offset_label(30), "30分前");
        assert_eq!(format_offset_label(60), "1時間前");
        assert_eq!(format_offset_label(90), "90分前");
        assert_eq!(format_offset_label(120), "2時間前");
        assert_eq!(format_offset_label(1440), "1日前");
        assert_eq!(format_offset_label(2880), "2日前");
        assert_eq!(format_offset_label(1500), "25時間前");
        assert_eq!(format_offset_label(-10), "-10分前");
    }

    #[test]
    fn filters_past_missing_deadline_and_submitted_assignments() {
        let assignments = vec![
            assignment("kept", NOW + DAY),
            assignment("past", NOW - 1),
            assignment("now", NOW),
            assignment("zero", 0),
            Assignment {
                status: "submitted".to_owned(),
                ..assignment("submitted", NOW + DAY)
            },
            Assignment {
                status: " ".to_owned(),
                ..assignment("whitespace-status", NOW + DAY)
            },
        ];

        let batch = plan(&assignments);
        assert_eq!(batch.shortcuts.len(), 1);
        assert_eq!(batch.shortcuts[0].id, "assignment-course-1:kept");
        assert_eq!(
            batch.known_keys,
            BTreeSet::from(["course-1:kept".to_owned()])
        );
    }

    #[test]
    fn checked_truthiness_and_active_exception_match_jsonobject() {
        let allowed = [
            assignment("missing", NOW + DAY),
            assignment("null", NOW + 2 * DAY),
            assignment("false", NOW + 3 * DAY),
            assignment("zero", NOW + 4 * DAY),
            assignment("float-zero", NOW + 5 * DAY),
            assignment("empty", NOW + 6 * DAY),
            assignment("active", NOW + 7 * DAY),
        ];
        let excluded = [
            assignment("true", NOW + 8 * DAY),
            assignment("one", NOW + 9 * DAY),
            assignment("negative", NOW + 10 * DAY),
            assignment("done", NOW + 11 * DAY),
            assignment("string-false", NOW + 12 * DAY),
            assignment("array", NOW + 13 * DAY),
            assignment("object", NOW + 14 * DAY),
            assignment("Active", NOW + 15 * DAY),
        ];
        let assignments: Vec<Assignment> = allowed.iter().chain(&excluded).cloned().collect();
        let checked = checked(&[
            ("course-1:null", Value::Null),
            ("course-1:false", json!(false)),
            ("course-1:zero", json!(0)),
            ("course-1:float-zero", json!(0.0)),
            ("course-1:empty", json!("")),
            ("course-1:active", json!("active")),
            ("course-1:true", json!(true)),
            ("course-1:one", json!(1)),
            ("course-1:negative", json!(-1)),
            ("course-1:done", json!("done")),
            ("course-1:string-false", json!("false")),
            ("course-1:array", json!([])),
            ("course-1:object", json!({})),
            ("course-1:Active", json!("Active")),
        ]);

        let batch = plan_notifications(
            &assignments,
            &checked,
            &[],
            true,
            &BTreeSet::from(["course-1:existing".to_owned()]),
            NOW,
        );
        let bodies: Vec<&str> = batch
            .notifications
            .iter()
            .map(|notification| notification.body.as_str())
            .collect();
        assert_eq!(bodies.len(), allowed.len());
        for item in &allowed {
            assert!(
                bodies
                    .iter()
                    .any(|body| body.contains(&format!("「{}」", item.name)))
            );
        }
        for item in &excluded {
            assert!(
                !bodies
                    .iter()
                    .any(|body| body.contains(&format!("「{}」", item.name)))
            );
        }
    }

    #[test]
    fn entity_id_takes_precedence_for_checked_keys_and_shortcut_ids() {
        let mut assignment = assignment("課題", NOW + DAY);
        assignment.entity_id = "entity-42".to_owned();
        let batch = plan_notifications(
            &[assignment],
            &checked(&[("entity-42", json!(true))]),
            &[],
            false,
            &BTreeSet::new(),
            NOW,
        );

        assert!(batch.shortcuts.is_empty());
        assert!(batch.known_keys.is_empty());
    }

    #[test]
    fn uses_default_url_only_when_url_is_empty() {
        let defaulted = assignment("default", NOW + DAY);
        let mut explicit = assignment("explicit", NOW + 2 * DAY);
        explicit.url = "https://example.com/item".to_owned();
        let mut whitespace = assignment("whitespace", NOW + 3 * DAY);
        whitespace.url = " ".to_owned();

        let batch = plan(&[defaulted, explicit, whitespace]);
        let urls: Vec<&str> = batch
            .shortcuts
            .iter()
            .map(|shortcut| shortcut.url.as_str())
            .collect();
        assert_eq!(
            urls,
            vec![
                "https://lms.gakusei.kyoto-u.ac.jp/portal/site/course-1",
                "https://example.com/item",
                " ",
            ]
        );
    }

    #[test]
    fn deadline_alarms_are_sorted_and_use_japanese_strings() {
        let item = assignment("レポート", NOW + 3 * DAY);
        let batch = plan_notifications(
            &[item],
            &Map::new(),
            &[61, 60, 1440, 90],
            false,
            &BTreeSet::new(),
            NOW,
        );

        assert_eq!(batch.alarms.len(), 4);
        assert_eq!(batch.alarms[0].trigger_at, NOW + 2 * DAY);
        assert_eq!(batch.alarms[0].title, "課題の締切が近づいています");
        assert_eq!(batch.alarms[0].body, "「レポート」（講義名）の締切まで1日");
        assert_eq!(
            batch.alarms[1].trigger_at,
            NOW + 3 * DAY - 90 * MILLIS_PER_MINUTE
        );
        assert_eq!(batch.alarms[1].body, "「レポート」（講義名）の締切まで90分");
        assert_eq!(
            batch.alarms[2].trigger_at,
            NOW + 3 * DAY - 61 * MILLIS_PER_MINUTE
        );
        assert_eq!(batch.alarms[2].title, "課題の締切が近づいています");
        assert_eq!(
            batch.alarms[3].trigger_at,
            NOW + 3 * DAY - 60 * MILLIS_PER_MINUTE
        );
        assert_eq!(batch.alarms[3].title, "課題の締切まもなく");
        assert_eq!(
            batch.alarms[3].body,
            "「レポート」（講義名）の締切まで1時間"
        );
        assert!(
            batch
                .alarms
                .windows(2)
                .all(|pair| pair[0].trigger_at <= pair[1].trigger_at)
        );
    }

    #[test]
    fn alarm_ids_use_kotlin_string_hash_codes() {
        let item = assignment("課題", NOW + DAY);
        let batch = plan_notifications(&[item], &Map::new(), &[60], false, &BTreeSet::new(), NOW);
        assert_eq!(batch.alarms[0].id, java_hash("kulms-60m-course-1:課題"));
    }

    #[test]
    fn skips_alarms_triggering_now_or_in_the_past() {
        let item = assignment("課題", NOW + 60 * MILLIS_PER_MINUTE);
        let batch = plan_notifications(
            &[item],
            &Map::new(),
            &[60, 59],
            false,
            &BTreeSet::new(),
            NOW,
        );
        assert_eq!(batch.alarms.len(), 1);
        assert_eq!(batch.alarms[0].trigger_at, NOW + MILLIS_PER_MINUTE);
    }

    #[test]
    fn overflowing_offsets_do_not_panic_or_create_alarms() {
        let item = assignment("課題", NOW + DAY);
        let batch = plan_notifications(
            &[item],
            &Map::new(),
            &[i64::MAX, i64::MIN],
            false,
            &BTreeSet::new(),
            NOW,
        );
        assert!(batch.alarms.is_empty());
        assert_eq!(batch.shortcuts.len(), 1);
    }

    #[test]
    fn new_assignment_notification_uses_existing_title_body_and_url() {
        let old = assignment("既存", NOW + DAY);
        let mut new = assignment("新規", NOW + 2 * DAY);
        new.course_name = "特殊講義".to_owned();
        new.entity_id = "entity-new".to_owned();
        let known_keys = BTreeSet::from([composite_key(&old)]);

        let batch = plan_notifications(&[old, new], &Map::new(), &[], true, &known_keys, NOW);
        assert_eq!(batch.notifications.len(), 1);
        assert_eq!(batch.notifications[0].id, java_hash("kulms-new-entity-new"));
        assert_eq!(batch.notifications[0].title, "新しい課題");
        assert_eq!(
            batch.notifications[0].body,
            "「新規」（特殊講義）が追加されました"
        );
        assert_eq!(
            batch.notifications[0].url,
            "https://lms.gakusei.kyoto-u.ac.jp/portal/site/course-1"
        );
        assert!(batch.alarms.is_empty());
    }

    #[test]
    fn first_sync_does_not_notify_and_later_sync_uses_persisted_keys() {
        let item = assignment("課題", NOW + DAY);
        let first = plan_notifications(
            &[item.clone()],
            &Map::new(),
            &[],
            true,
            &BTreeSet::new(),
            NOW,
        );
        assert!(first.notifications.is_empty());
        assert_eq!(
            first.known_keys,
            BTreeSet::from(["course-1:課題".to_owned()])
        );

        let second = plan_notifications(
            &[item.clone()],
            &Map::new(),
            &[],
            true,
            &first.known_keys,
            NOW,
        );
        assert!(second.notifications.is_empty());
    }

    #[test]
    fn new_notifications_can_be_disabled_without_skipping_known_key_updates() {
        let item = assignment("課題", NOW + DAY);
        let batch = plan_notifications(
            &[item],
            &Map::new(),
            &[],
            false,
            &BTreeSet::from(["course-1:既存".to_owned()]),
            NOW,
        );
        assert!(batch.notifications.is_empty());
        assert_eq!(
            batch.known_keys,
            BTreeSet::from(["course-1:課題".to_owned()])
        );
    }

    #[test]
    fn new_notification_detection_uses_the_same_filters_as_shortcuts() {
        let kept = assignment("kept", NOW + DAY);
        let mut checked_assignment = assignment("checked", NOW + 2 * DAY);
        checked_assignment.entity_id = "checked-entity".to_owned();
        let submitted = Assignment {
            status: "done".to_owned(),
            ..assignment("submitted", NOW + 3 * DAY)
        };
        let batch = plan_notifications(
            &[kept, checked_assignment, submitted],
            &checked(&[("checked-entity", json!(true))]),
            &[],
            true,
            &BTreeSet::from(["course-1:既存".to_owned()]),
            NOW,
        );
        assert_eq!(batch.notifications.len(), 1);
        assert!(batch.notifications[0].body.contains("kept"));
    }

    #[test]
    fn shortcuts_are_limited_to_four_nearest_deadlines() {
        let assignments = vec![
            assignment(" fifth ", NOW + 5 * DAY),
            assignment("second", NOW + 2 * DAY),
            assignment("fourth", NOW + 4 * DAY),
            assignment("first", NOW + DAY),
            assignment("third", NOW + 3 * DAY),
        ];
        let batch = plan(&assignments);

        assert_eq!(batch.shortcuts.len(), 4);
        let names: Vec<&str> = batch
            .shortcuts
            .iter()
            .map(|shortcut| shortcut.label.rsplit_once(' ').unwrap().1)
            .collect();
        assert_eq!(names, vec!["first", "second", "third", "fourth"]);
    }

    #[test]
    fn shortcut_labels_match_the_original_shortcut_helper() {
        let mut item = assignment("課題", NOW + DAY);
        item.course_name = "講義".to_owned();
        item.url = "https://example.com".to_owned();
        let expected_deadline = deadline_text(item.deadline);
        let batch = plan(&[item]);

        assert_eq!(batch.shortcuts[0].id, "assignment-course-1:課題");
        assert_eq!(
            batch.shortcuts[0].label,
            format!("{expected_deadline} 課題")
        );
        assert_eq!(
            batch.shortcuts[0].long_label,
            format!("{expected_deadline} 講義 - 課題")
        );
        assert_eq!(batch.shortcuts[0].url, "https://example.com");
    }

    #[test]
    fn equal_deadlines_keep_input_order_for_shortcuts() {
        let assignments = vec![
            assignment("first", NOW + DAY),
            assignment("second", NOW + DAY),
            assignment("third", NOW + DAY),
        ];
        let batch = plan(&assignments);
        let labels: Vec<&str> = batch
            .shortcuts
            .iter()
            .map(|shortcut| shortcut.label.as_str())
            .collect();
        assert_eq!(labels[0].ends_with(" first"), true);
        assert_eq!(labels[1].ends_with(" second"), true);
        assert_eq!(labels[2].ends_with(" third"), true);
    }

    #[test]
    fn stale_alarm_ids_are_derived_from_previous_keys_and_removed_from_the_batch() {
        let kept = assignment("kept", NOW + 2 * DAY);
        let known_keys = BTreeSet::from([
            "course-1:kept".to_owned(),
            "course-1:gone".to_owned(),
            "course-1:past".to_owned(),
        ]);
        let batch = plan_notifications(&[kept], &Map::new(), &[1440, 60], false, &known_keys, NOW);

        let expected_cancel_ids = BTreeSet::from([
            java_hash("kulms-1440m-course-1:gone"),
            java_hash("kulms-60m-course-1:gone"),
            java_hash("kulms-1440m-course-1:past"),
            java_hash("kulms-60m-course-1:past"),
        ]);
        assert_eq!(
            batch
                .cancel_alarm_ids
                .iter()
                .copied()
                .collect::<BTreeSet<_>>(),
            expected_cancel_ids
        );
        let current_ids: BTreeSet<i32> = batch.alarms.iter().map(|alarm| alarm.id).collect();
        assert!(
            batch
                .cancel_alarm_ids
                .iter()
                .all(|id| !current_ids.contains(id))
        );
        assert_eq!(
            batch.known_keys,
            BTreeSet::from(["course-1:kept".to_owned()])
        );
    }

    #[test]
    fn empty_eligible_set_cancels_known_alarms_and_preserves_known_keys() {
        let known_keys = BTreeSet::from(["course-1:gone".to_owned()]);
        let batch = plan_notifications(&[], &Map::new(), &[60], false, &known_keys, NOW);
        assert!(batch.alarms.is_empty());
        assert!(batch.notifications.is_empty());
        assert!(batch.shortcuts.is_empty());
        assert_eq!(
            batch.cancel_alarm_ids,
            vec![java_hash("kulms-60m-course-1:gone")]
        );
        assert_eq!(batch.known_keys, known_keys);
    }

    #[test]
    fn no_offsets_still_plans_new_notifications_and_shortcuts() {
        let item = assignment("課題", NOW + DAY);
        let batch = plan_notifications(
            &[item],
            &Map::new(),
            &[],
            true,
            &BTreeSet::from(["course-1:既存".to_owned()]),
            NOW,
        );
        assert!(batch.alarms.is_empty());
        assert_eq!(batch.notifications.len(), 1);
        assert_eq!(batch.shortcuts.len(), 1);
        assert!(batch.cancel_alarm_ids.is_empty());
    }

    #[test]
    fn batch_serializes_using_bridge_camel_case_field_names() {
        let item = assignment("課題", NOW + DAY);
        let batch = plan_notifications(
            &[item],
            &Map::new(),
            &[60],
            true,
            &BTreeSet::from(["course-1:既存".to_owned()]),
            NOW,
        );
        let value = serde_json::to_value(batch).unwrap();

        assert_eq!(
            value["alarms"][0]["triggerAt"],
            NOW + DAY - 60 * MILLIS_PER_MINUTE
        );
        assert!(
            value["shortcuts"][0]["longLabel"]
                .as_str()
                .unwrap()
                .contains("講義名 - 課題")
        );
        assert!(value.get("trigger_at").is_none());
        assert!(value.get("long_label").is_none());
        assert!(value["cancelAlarmIds"].is_array());
        assert!(value["knownKeys"].is_array());
        assert!(value["notifications"][0].get("triggerAt").is_none());
    }
}
