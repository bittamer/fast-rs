use anyhow::{Context, Result, bail};
use serde::Deserialize;
use url::Url;

pub const DEFAULT_API_URL: &str = "https://api.fast.com/netflix/speedtest/v2?https=true&token=YXNkZmFzZGxmbnNkYWZoYXNkZmhrYWxm&urlCount=5";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeedtestTarget {
    pub url: Url,
    pub host: Option<String>,
}

pub fn latency_probe_url(target: &SpeedtestTarget) -> Url {
    let mut url = target.url.clone();
    let path = url.path();

    if path.contains("/range/") {
        url.set_path(&path.replacen("/range/", "/range/0-0", 1));
    }

    url
}

#[derive(Debug, Deserialize)]
struct SpeedtestApiResponse {
    targets: Vec<ApiTarget>,
}

#[derive(Debug, Deserialize)]
struct ApiTarget {
    url: String,
}

pub async fn discover_targets(
    client: &reqwest::Client,
    api_url: &Url,
) -> Result<Vec<SpeedtestTarget>> {
    let response = client
        .get(api_url.clone())
        .send()
        .await
        .context("failed to fetch Fast.com speedtest targets")?
        .error_for_status()
        .context("Fast.com speedtest target discovery returned an error status")?;

    let body = response
        .text()
        .await
        .context("failed to read Fast.com speedtest target response")?;

    parse_targets(&body)
}

pub fn parse_targets(body: &str) -> Result<Vec<SpeedtestTarget>> {
    let response: SpeedtestApiResponse =
        serde_json::from_str(body).context("failed to parse Fast.com speedtest target response")?;

    normalize_targets(response.targets)
}

fn normalize_targets(targets: Vec<ApiTarget>) -> Result<Vec<SpeedtestTarget>> {
    let mut normalized = Vec::with_capacity(targets.len());

    for (index, target) in targets.into_iter().enumerate() {
        let url = Url::parse(&target.url)
            .with_context(|| format!("invalid target URL at index {index}"))?;
        let host = url.host_str().map(str::to_owned);

        normalized.push(SpeedtestTarget { url, host });
    }

    if normalized.is_empty() {
        bail!("Fast.com speedtest target discovery returned no targets");
    }

    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/fast_api_response.json");

    #[test]
    fn parses_saved_fast_api_fixture() {
        let targets = parse_targets(FIXTURE).expect("fixture should parse");

        assert_eq!(targets.len(), 3);
        assert_eq!(
            targets[0].url.as_str(),
            "https://ipv4-c079-sin001-ix.1.oca.nflxvideo.net/speedtest?c=au&n=214155&v=109&e=1777944673&t=example_token_1"
        );
        assert_eq!(
            targets[0].host.as_deref(),
            Some("ipv4-c079-sin001-ix.1.oca.nflxvideo.net")
        );
    }

    #[test]
    fn errors_when_response_has_no_targets() {
        let error = parse_targets(r#"{"targets":[]}"#).expect_err("empty targets should fail");

        assert!(error.to_string().contains("returned no targets"));
    }

    #[test]
    fn errors_when_target_url_is_invalid() {
        let error = parse_targets(r#"{"targets":[{"url":"not a url"}]}"#)
            .expect_err("invalid target URL should fail");

        assert!(error.to_string().contains("invalid target URL at index 0"));
    }

    #[tokio::test]
    #[ignore = "uses the live Fast.com private API"]
    async fn live_discovery_returns_targets() {
        let api_url = Url::parse(DEFAULT_API_URL).expect("default API URL should parse");
        let client = reqwest::Client::new();
        let targets = discover_targets(&client, &api_url)
            .await
            .expect("live discovery should return targets on a working network");

        assert!(!targets.is_empty());
        assert!(targets.iter().all(|target| target.host.is_some()));
    }
}
