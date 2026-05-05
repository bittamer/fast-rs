use anyhow::{Context, Result, bail};
use url::Url;

use crate::cli::Args;

pub const DEFAULT_DURATION_SECONDS: u64 = 10;
pub const DEFAULT_CONNECTIONS: usize = 8;
pub const DEFAULT_LATENCY_SAMPLES: usize = 10;
pub const DEFAULT_TIMEOUT_SECONDS: u64 = 10;
pub const DEFAULT_API_URL: &str = "https://api.fast.com/netflix/speedtest/v2?https=true&token=YXNkZmFzZGxmbnNkYWZoYXNkZmhrYWxm&urlCount=5";
pub const DEFAULT_USER_AGENT: &str = concat!("fast-rs/", env!("CARGO_PKG_VERSION"));

pub const MAX_DURATION_SECONDS: u64 = 300;
pub const MAX_CONNECTIONS: usize = 64;
pub const MAX_LATENCY_SAMPLES: usize = 1_000;
pub const MAX_TIMEOUT_SECONDS: u64 = 120;

#[derive(Debug, Clone)]
pub struct Config {
    pub duration: u64,
    pub connections: usize,
    pub latency_samples: usize,
    pub timeout: u64,
    pub json: bool,
    pub simple: bool,
    pub quiet: bool,
    pub verbose: bool,
    pub no_progress: bool,
    pub api_url: Url,
    pub user_agent: String,
}

impl TryFrom<Args> for Config {
    type Error = anyhow::Error;

    fn try_from(args: Args) -> Result<Self> {
        validate_nonzero("duration", args.duration)?;
        validate_nonzero("connections", args.connections)?;
        validate_nonzero("latency samples", args.latency_samples)?;
        validate_nonzero("timeout", args.timeout)?;

        validate_max("duration", args.duration, MAX_DURATION_SECONDS)?;
        validate_max("connections", args.connections, MAX_CONNECTIONS)?;
        validate_max("latency samples", args.latency_samples, MAX_LATENCY_SAMPLES)?;
        validate_max("timeout", args.timeout, MAX_TIMEOUT_SECONDS)?;

        if args.json && args.simple {
            bail!("--json and --simple cannot be used together");
        }

        if args.quiet && args.verbose {
            bail!("--quiet and --verbose cannot be used together");
        }

        let api_url = Url::parse(&args.api_url).context("invalid --api-url")?;
        match api_url.scheme() {
            "http" | "https" => {}
            scheme => bail!("--api-url must use http or https, got {scheme:?}"),
        }

        let user_agent = args.user_agent.trim().to_owned();
        if user_agent.is_empty() {
            bail!("--user-agent cannot be empty");
        }

        Ok(Self {
            duration: args.duration,
            connections: args.connections,
            latency_samples: args.latency_samples,
            timeout: args.timeout,
            json: args.json,
            simple: args.simple,
            quiet: args.quiet,
            verbose: args.verbose,
            no_progress: args.no_progress,
            api_url,
            user_agent,
        })
    }
}

fn validate_nonzero<T>(name: &str, value: T) -> Result<()>
where
    T: PartialEq + From<u8>,
{
    if value == T::from(0) {
        bail!("{name} must be greater than zero");
    }

    Ok(())
}

fn validate_max<T>(name: &str, value: T, max: T) -> Result<()>
where
    T: PartialOrd + std::fmt::Display,
{
    if value > max {
        bail!("{name} must be less than or equal to {max}");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_args() -> Args {
        Args {
            duration: DEFAULT_DURATION_SECONDS,
            connections: DEFAULT_CONNECTIONS,
            latency_samples: DEFAULT_LATENCY_SAMPLES,
            timeout: DEFAULT_TIMEOUT_SECONDS,
            json: false,
            simple: false,
            quiet: false,
            verbose: false,
            no_progress: false,
            api_url: DEFAULT_API_URL.to_owned(),
            user_agent: DEFAULT_USER_AGENT.to_owned(),
        }
    }

    #[test]
    fn accepts_defaults() {
        let config = Config::try_from(default_args()).expect("default config should be valid");

        assert_eq!(config.duration, DEFAULT_DURATION_SECONDS);
        assert_eq!(config.connections, DEFAULT_CONNECTIONS);
        assert_eq!(config.latency_samples, DEFAULT_LATENCY_SAMPLES);
        assert_eq!(config.timeout, DEFAULT_TIMEOUT_SECONDS);
        assert_eq!(config.api_url.as_str(), DEFAULT_API_URL);
        assert_eq!(config.user_agent, DEFAULT_USER_AGENT);
    }

    #[test]
    fn rejects_zero_numeric_values() {
        let mut args = default_args();
        args.duration = 0;
        assert!(Config::try_from(args).is_err());

        let mut args = default_args();
        args.connections = 0;
        assert!(Config::try_from(args).is_err());

        let mut args = default_args();
        args.latency_samples = 0;
        assert!(Config::try_from(args).is_err());

        let mut args = default_args();
        args.timeout = 0;
        assert!(Config::try_from(args).is_err());
    }

    #[test]
    fn accepts_numeric_upper_bounds() {
        let mut args = default_args();
        args.duration = MAX_DURATION_SECONDS;
        args.connections = MAX_CONNECTIONS;
        args.latency_samples = MAX_LATENCY_SAMPLES;
        args.timeout = MAX_TIMEOUT_SECONDS;

        assert!(Config::try_from(args).is_ok());
    }

    #[test]
    fn rejects_values_above_upper_bounds() {
        let mut args = default_args();
        args.duration = MAX_DURATION_SECONDS + 1;
        assert!(Config::try_from(args).is_err());

        let mut args = default_args();
        args.connections = MAX_CONNECTIONS + 1;
        assert!(Config::try_from(args).is_err());

        let mut args = default_args();
        args.latency_samples = MAX_LATENCY_SAMPLES + 1;
        assert!(Config::try_from(args).is_err());

        let mut args = default_args();
        args.timeout = MAX_TIMEOUT_SECONDS + 1;
        assert!(Config::try_from(args).is_err());
    }

    #[test]
    fn validates_api_url() {
        let mut args = default_args();
        args.api_url = "https://example.test/speedtest".to_owned();
        assert_eq!(
            Config::try_from(args)
                .expect("url should parse")
                .api_url
                .host_str(),
            Some("example.test")
        );

        let mut args = default_args();
        args.api_url = "not a url".to_owned();
        assert!(Config::try_from(args).is_err());

        let mut args = default_args();
        args.api_url = "file:///tmp/speedtest.json".to_owned();
        assert!(Config::try_from(args).is_err());
    }

    #[test]
    fn rejects_empty_user_agent() {
        let mut args = default_args();
        args.user_agent = "  ".to_owned();

        assert!(Config::try_from(args).is_err());
    }

    #[test]
    fn rejects_conflicting_output_modes() {
        let mut args = default_args();
        args.json = true;
        args.simple = true;
        assert!(Config::try_from(args).is_err());

        let mut args = default_args();
        args.quiet = true;
        args.verbose = true;
        assert!(Config::try_from(args).is_err());
    }
}
