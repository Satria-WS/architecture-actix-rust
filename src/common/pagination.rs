use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct Pagination {
    #[serde(default = "default_page")]
    pub page: u32,

    #[serde(deserialize_with = "deserialize_limit", default = "default_limit")]
    pub limit: usize,
}

fn default_page() -> u32 {
    1
}

fn default_limit() -> usize {
    10
}

impl Default for Pagination {
    fn default() -> Self {
        Self { page: 1, limit: 10 }
    }
}

fn deserialize_limit<'de, D>(deserializer: D) -> Result<usize, D::Error>
where
    D: Deserializer<'de>,
{
    let val = u32::deserialize(deserializer)?;

    if val == 0 {
        return Err(serde::de::Error::custom("limit must be at least 1"));
    }
    if val > 100 {
        return Err(serde::de::Error::custom("limit cannot exceed 100"));
    }

    Ok(val as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pagination_defaults() {
        let empty_query: Pagination = serde_json::from_str("{}").expect("deserialize");
        assert_eq!(empty_query.page, 1);
        assert_eq!(empty_query.limit, 10);
    }

    #[test]
    fn test_pagination_with_params() {
        let query = Pagination { page: 2, limit: 50 };
        let json = serde_json::to_string(&query).expect("serialize");
        assert_eq!(json, r#"{"page":2,"limit":50}"#);
    }

    #[test]
    fn test_pagination_limit_validation() {
        let result: Result<Pagination, _> = serde_json::from_str(r#"{"limit":150}"#);
        assert!(result.is_err());
    }
}
