//! Sürüm geçmişi: herkese açık sürüm deposunun GitHub release listesini okur.

use serde::{Deserialize, Serialize};

const RELEASES_URL: &str = "https://api.github.com/repos/Fatal-IV/download-manager-releases/releases?per_page=100";

#[derive(Debug, Serialize, PartialEq)]
pub struct ReleaseDto {
    pub version: String,
    /// ISO 8601 yayın zamanı (ör. 2026-10-04T16:19:00Z).
    pub date: String,
    pub notes: String,
}

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// GitHub yanıtını (JSON) en yeniden eskiye sürüm listesine çevirir; taslak ve ön sürümleri atlar.
pub fn parse(json: &str) -> Result<Vec<ReleaseDto>, String> {
    let raw: Vec<RawRelease> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(raw
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .map(|r| ReleaseDto {
            version: r.tag_name.trim_start_matches('v').to_string(),
            date: r.published_at.unwrap_or_default(),
            notes: r.body.unwrap_or_default(),
        })
        .collect())
}

pub async fn fetch() -> Result<Vec<ReleaseDto>, String> {
    let client = reqwest::Client::builder()
        .user_agent("DownloadManager")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("GitHub {} döndürdü", resp.status()));
    }
    parse(&resp.text().await.map_err(|e| e.to_string())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_filters() {
        let json = r#"[
          {"tag_name":"v0.1.2","body":"- a\n- b","published_at":"2026-10-04T16:19:00Z","draft":false,"prerelease":false},
          {"tag_name":"v0.1.1","body":null,"published_at":null,"draft":false,"prerelease":false},
          {"tag_name":"v0.2.0","body":"x","draft":true},
          {"tag_name":"v0.1.0-beta","body":"x","prerelease":true}
        ]"#;
        let r = parse(json).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].version, "0.1.2");
        assert_eq!(r[0].notes, "- a\n- b");
        assert_eq!(r[1].notes, "");
        assert_eq!(r[1].date, "");
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("{}").is_err());
    }
}
