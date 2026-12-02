//! Pure parsing and merge logic for background assignment synchronization.
//!
//! The network calls are performed through [`crate::platform::Platform`]. This
//! module deliberately has no Android knowledge so it can be tested on the host.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Local, TimeZone};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::notifications::{Assignment, deserialize_text_or_number};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubmissionInfo {
    pub status: String,
    pub grade: String,
    pub allow_resubmission: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Deserialize)]
struct RawSite {
    #[serde(default)]
    id: Value,
    #[serde(default)]
    title: String,
    #[serde(default, rename = "type")]
    kind: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawAssignment {
    title: String,
    due_time: Value,
    due_date: Value,
    close_time: Value,
    entity_id: Value,
    id: Value,
    submissions: Value,
    allow_resubmission: bool,
    #[serde(deserialize_with = "deserialize_text_or_number")]
    grade_display: String,
    #[serde(deserialize_with = "deserialize_text_or_number")]
    grade: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawSubmission {
    status: String,
    graded: bool,
    returned: bool,
    user_submission: bool,
    draft: bool,
    #[serde(deserialize_with = "deserialize_text_or_number")]
    grade: String,
    properties: Value,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawQuiz {
    title: String,
    due_date: Value,
    retract_date: Value,
    start_date: Value,
    published_assessment_id: Value,
}

pub fn parse_sites(text: &str) -> Result<Vec<Site>, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|_| "LMS のセッションが切れています".to_string())?;
    let sites = value
        .get("site_collection")
        .and_then(Value::as_array)
        .ok_or_else(|| "サイト一覧を取得できませんでした".to_string())?;
    let mut result = Vec::new();
    for site in sites {
        let Ok(raw) = serde_json::from_value::<RawSite>(site.clone()) else {
            continue;
        };
        let id = value_to_string(&raw.id);
        if id.is_empty() || raw.title.is_empty() {
            continue;
        }
        if raw.kind != "course" && raw.kind != "project" {
            continue;
        }
        result.push(Site {
            id,
            name: raw.title,
            kind: raw.kind,
        });
    }
    Ok(result)
}

pub fn parse_assignments(text: &str, site: &Site) -> Result<Vec<Assignment>, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|_| "課題一覧が JSON ではありません".to_string())?;
    let collection = value
        .get("assignment_collection")
        .and_then(Value::as_array)
        .ok_or_else(|| "課題一覧を取得できませんでした".to_string())?;
    Ok(collection
        .iter()
        .filter_map(|item| {
            serde_json::from_value::<RawAssignment>(item.clone())
                .ok()
                .map(|raw| assignment_from_raw(site, raw))
        })
        .collect())
}

pub fn parse_quizzes(text: &str, site: &Site, now: i64) -> Result<Vec<Assignment>, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|_| "クイズ一覧が JSON ではありません".to_string())?;
    let collection = value
        .get("sam_pub_collection")
        .and_then(Value::as_array)
        .ok_or_else(|| "クイズ一覧を取得できませんでした".to_string())?;
    Ok(collection
        .iter()
        .filter_map(|item| {
            let raw = serde_json::from_value::<RawQuiz>(item.clone()).ok()?;
            let start = extract_timestamp(&raw.start_date);
            if start.is_some_and(|value| value > now) {
                return None;
            }
            let deadline = extract_timestamp(&raw.due_date).unwrap_or(0);
            let close = extract_timestamp(&raw.retract_date)
                .filter(|value| *value > 0)
                .unwrap_or(deadline);
            Some(Assignment {
                course_name: site.name.clone(),
                course_id: site.id.clone(),
                name: raw.title,
                url: format!("https://lms.gakusei.kyoto-u.ac.jp/portal/site/{}", site.id),
                deadline,
                close_time: close,
                deadline_text: format_deadline(deadline),
                status: String::new(),
                grade: String::new(),
                entity_id: value_to_string(&raw.published_assessment_id),
                r#type: "quiz".to_string(),
                allow_resubmission: false,
            })
        })
        .collect())
}

fn assignment_from_raw(site: &Site, raw: RawAssignment) -> Assignment {
    let deadline = extract_timestamp(&raw.due_time)
        .or_else(|| extract_timestamp(&raw.due_date))
        .or_else(|| extract_timestamp(&raw.close_time))
        .unwrap_or(0);
    let close_time = extract_timestamp(&raw.close_time)
        .filter(|value| *value > 0)
        .unwrap_or(deadline);
    let (status, submission_grade, allow_resubmission) = submission_status(&raw);
    let entity_id = {
        let value = value_to_string(&raw.entity_id);
        if value.is_empty() {
            value_to_string(&raw.id)
        } else {
            value
        }
    };
    Assignment {
        course_name: site.name.clone(),
        course_id: site.id.clone(),
        name: raw.title,
        url: format!("https://lms.gakusei.kyoto-u.ac.jp/portal/site/{}", site.id),
        deadline,
        close_time,
        deadline_text: format_deadline(deadline),
        status,
        grade: if submission_grade.is_empty() {
            if raw.grade_display.is_empty() {
                raw.grade
            } else {
                raw.grade_display
            }
        } else {
            submission_grade
        },
        entity_id,
        r#type: "assignment".to_string(),
        allow_resubmission: raw.allow_resubmission && allow_resubmission,
    }
}

/// Parse the individual assignment endpoint, which has more accurate
/// submission state than the list endpoint.
pub fn parse_submission(text: &str) -> Result<SubmissionInfo, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|_| "課題詳細が JSON ではありません".to_string())?;
    let Some(submission) = first_submission(value.get("submissions").unwrap_or(&Value::Null))
    else {
        return Ok(SubmissionInfo::default());
    };
    let (status, grade, allow_resubmission) = status_from_submission(&submission);
    Ok(SubmissionInfo {
        status,
        grade,
        allow_resubmission,
    })
}

fn submission_status(raw: &RawAssignment) -> (String, String, bool) {
    let submission = first_submission(&raw.submissions);
    let Some(submission) = submission else {
        return (String::new(), String::new(), true);
    };
    status_from_submission(&submission)
}

fn status_from_submission(submission: &RawSubmission) -> (String, String, bool) {
    let raw_status = submission.status.trim();
    let lower = raw_status.to_lowercase();
    let submitted = lower.contains("提出済")
        || lower.contains("submitted")
        || lower.contains("再提出")
        || lower.contains("resubmitted")
        || lower.contains("評定済")
        || lower.contains("graded")
        || lower.contains("採点済")
        || lower.contains("返却")
        || lower.contains("returned");

    let mut allow_resubmission = true;
    if let Some(remaining) = submission
        .properties
        .get("allow_resubmit_number")
        .and_then(value_to_i64)
        && remaining == 0
    {
        allow_resubmission = false;
    }

    if submitted {
        if submission.graded && submission.returned {
            (
                "評定済".to_string(),
                submission.grade.clone(),
                allow_resubmission,
            )
        } else {
            (
                "提出済".to_string(),
                submission.grade.clone(),
                allow_resubmission,
            )
        }
    } else if submission.user_submission && !submission.draft && raw_status.is_empty() {
        (
            "提出済".to_string(),
            submission.grade.clone(),
            allow_resubmission,
        )
    } else if !raw_status.is_empty() && raw_status != "未開始" && lower != "not started" {
        (
            raw_status.to_string(),
            submission.grade.clone(),
            allow_resubmission,
        )
    } else {
        (String::new(), submission.grade.clone(), allow_resubmission)
    }
}

fn first_submission(value: &Value) -> Option<RawSubmission> {
    let item = match value {
        Value::Array(values) => values.first()?,
        Value::Object(_) => value,
        _ => return None,
    };
    serde_json::from_value(item.clone()).ok()
}

/// Replace only courses that were synchronized successfully. Failed courses keep
/// their previously cached assignments, avoiding stale alarm cancellation.
pub fn merge_assignments(
    old: &[Assignment],
    fetched: &BTreeMap<String, Vec<Assignment>>,
    successful_courses: &BTreeSet<String>,
) -> Vec<Assignment> {
    let mut result: Vec<Assignment> = old
        .iter()
        .filter(|assignment| !successful_courses.contains(&assignment.course_id))
        .cloned()
        .collect();
    for course_id in successful_courses {
        if let Some(assignments) = fetched.get(course_id) {
            result.extend(assignments.iter().cloned());
        }
    }
    result
}

pub fn assignments_payload(assignments: Vec<Assignment>, now: i64) -> Value {
    json!({
        "timestamp": now,
        "assignments": assignments,
    })
}

pub fn extract_timestamp(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| {
            number
                .as_f64()
                .filter(|value| value.is_finite())
                .map(|value| value as i64)
        }),
        Value::String(value) => value.trim().parse::<i64>().ok(),
        Value::Object(map) => map
            .get("epochSecond")
            .and_then(Value::as_i64)
            .map(|seconds| seconds.saturating_mul(1000))
            .or_else(|| map.get("time").and_then(Value::as_i64)),
        _ => None,
    }
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(value) => value.clone(),
        Value::Number(value) => value.to_string(),
        _ => String::new(),
    }
}

fn value_to_i64(value: &Value) -> Option<i64> {
    match value {
        Value::Number(value) => value.as_i64(),
        Value::String(value) => value.parse().ok(),
        _ => None,
    }
}

fn format_deadline(deadline: i64) -> String {
    if deadline <= 0 {
        return String::new();
    }
    Local
        .timestamp_millis_opt(deadline)
        .single()
        .map(|value| value.format("%Y/%m/%d %H:%M").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_700_000_000_000;

    #[test]
    fn parses_sites_and_filters_non_courses() {
        let sites = parse_sites(
            r#"{"site_collection":[
                {"id":"course-1","title":"数学","type":"course"},
                {"id":"project-2","title":"研究","type":"project"},
                {"id":"user-3","title":"個人","type":"user"}
            ]}"#,
        )
        .unwrap();
        assert_eq!(sites.len(), 2);
        assert_eq!(sites[0].id, "course-1");
    }

    #[test]
    fn parses_assignment_deadline_and_submission() {
        let site = Site {
            id: "course-1".into(),
            name: "数学".into(),
            kind: "course".into(),
        };
        let assignments = parse_assignments(
            r#"{"assignment_collection":[{
                "title":"レポート",
                "dueTime":{"epochSecond":1700003600},
                "closeTime":{"epochSecond":1700007200},
                "entityId":"assignment-1",
                "submissions":[{"status":"提出済","graded":false}]
            }]}"#,
            &site,
        )
        .unwrap();
        assert_eq!(assignments.len(), 1);
        let assignment = &assignments[0];
        assert_eq!(assignment.name, "レポート");
        assert_eq!(assignment.deadline, 1_700_003_600_000);
        assert_eq!(assignment.status, "提出済");
        assert_eq!(assignment.entity_id, "assignment-1");
    }

    #[test]
    fn parses_graded_submission_and_resubmit_limit() {
        let site = Site {
            id: "course-1".into(),
            name: "数学".into(),
            kind: "course".into(),
        };
        let assignments = parse_assignments(
            r#"{"assignment_collection":[{
                "title":"小テスト",
                "dueDate":1700003600000,
                "allowResubmission":true,
                "gradeDisplay":null,
                "submissions":[{"status":"評定済","graded":true,"returned":true,"grade":90,
                    "properties":{"allow_resubmit_number":"0"}}]
            }]}"#,
            &site,
        )
        .unwrap();
        assert_eq!(assignments[0].status, "評定済");
        assert_eq!(assignments[0].grade, "90");
        assert!(!assignments[0].allow_resubmission);
    }

    #[test]
    fn parses_individual_submission_state() {
        let info =
            parse_submission(r#"{"submissions":[{"status":"提出済","userSubmission":true}]}"#)
                .unwrap();
        assert_eq!(info.status, "提出済");
        assert!(info.allow_resubmission);
    }

    #[test]
    fn parses_quizzes_and_skips_future_publication() {
        let site = Site {
            id: "course-1".into(),
            name: "数学".into(),
            kind: "course".into(),
        };
        let quizzes = parse_quizzes(
            r#"{"sam_pub_collection":[
                {"title":"公開済み","dueDate":1700003600000,"startDate":1690000000000},
                {"title":"未来","dueDate":1700003600000,"startDate":1800000000000}
            ]}"#,
            &site,
            NOW,
        )
        .unwrap();
        assert_eq!(quizzes.len(), 1);
        assert_eq!(quizzes[0].name, "公開済み");
        assert_eq!(quizzes[0].r#type, "quiz");
    }

    #[test]
    fn merge_preserves_failed_course_and_replaces_successful_course() {
        let old = vec![
            Assignment {
                course_id: "ok".into(),
                name: "old".into(),
                ..Assignment::default()
            },
            Assignment {
                course_id: "failed".into(),
                name: "keep".into(),
                ..Assignment::default()
            },
        ];
        let mut fetched = BTreeMap::new();
        fetched.insert(
            "ok".to_string(),
            vec![Assignment {
                course_id: "ok".into(),
                name: "new".into(),
                ..Assignment::default()
            }],
        );
        let successful = BTreeSet::from(["ok".to_string()]);
        let merged = merge_assignments(&old, &fetched, &successful);
        assert_eq!(merged.len(), 2);
        assert!(merged.iter().any(|item| item.name == "new"));
        assert!(merged.iter().any(|item| item.name == "keep"));
    }

    #[test]
    fn rejects_login_html_instead_of_clearing_cache() {
        assert!(parse_sites("<html>login</html>").is_err());
    }
}
