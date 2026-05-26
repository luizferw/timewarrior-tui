use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Deserializer};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Interval {
    pub id: u32,
    #[serde(with = "timew_dt")]
    pub start: DateTime<Utc>,
    #[serde(default, deserialize_with = "timew_dt::deserialize_opt")]
    pub end: Option<DateTime<Utc>>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub annotation: Option<String>,
}

mod timew_dt {
    use super::*;
    use chrono::NaiveDateTime;
    use serde::de;

    const FORMAT: &str = "%Y%m%dT%H%M%SZ";

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
        let s = String::deserialize(d)?;
        let ndt = NaiveDateTime::parse_from_str(&s, FORMAT).map_err(de::Error::custom)?;
        Ok(Utc.from_utc_datetime(&ndt))
    }

    pub fn deserialize_opt<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<DateTime<Utc>>, D::Error> {
        let opt: Option<String> = Option::deserialize(d)?;
        match opt {
            None => Ok(None),
            Some(s) => {
                let ndt = NaiveDateTime::parse_from_str(&s, FORMAT).map_err(de::Error::custom)?;
                Ok(Some(Utc.from_utc_datetime(&ndt)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_active_interval() {
        let json = r#"[{"id":1,"start":"20260526T163000Z","tags":["meeting","CBF"]}]"#;
        let v: Vec<Interval> = serde_json::from_str(json).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].id, 1);
        assert!(v[0].end.is_none());
        assert_eq!(v[0].tags, vec!["meeting", "CBF"]);
        assert_eq!(v[0].annotation, None);
    }

    #[test]
    fn parses_closed_interval_with_annotation() {
        let json = r#"[{"id":2,"start":"20260526T100000Z","end":"20260526T110000Z","tags":[],"annotation":"morning sync"}]"#;
        let v: Vec<Interval> = serde_json::from_str(json).unwrap();
        let e = v[0].end.unwrap();
        assert_eq!(e.timestamp(), 1779793200);
        assert_eq!(v[0].annotation.as_deref(), Some("morning sync"));
        assert!(v[0].tags.is_empty());
    }

    #[test]
    fn parses_empty_array() {
        let v: Vec<Interval> = serde_json::from_str("[]").unwrap();
        assert!(v.is_empty());
    }
}
