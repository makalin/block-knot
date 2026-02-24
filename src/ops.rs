use std::time::{Duration, Instant};

#[cfg(feature = "async-ops")]
use reqwest::Client;

use crate::errors::{DeploymentError, HealthCheckError};
use crate::profile::DeploymentHelper;

/// Summary describing the state of a rollup RPC endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthStatus {
    pub ok: bool,
    pub status_code: Option<u16>,
    pub latency_ms: Option<u128>,
    pub message: Option<String>,
}

impl HealthStatus {
    pub fn new(ok: bool) -> Self {
        Self {
            ok,
            status_code: None,
            latency_ms: None,
            message: None,
        }
    }

    pub fn with_latency(mut self, latency_ms: u128) -> Self {
        self.latency_ms = Some(latency_ms);
        self
    }

    pub fn with_status_code(mut self, status_code: u16) -> Self {
        self.status_code = Some(status_code);
        self
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }
}

/// Contract for performing RPC health checks.
pub trait RpcHealthClient {
    fn check(&self, endpoint: &str) -> Result<HealthStatus, HealthCheckError>;
}

/// Contract for triggering rollup deployment automation.
pub trait DeploymentAutomator {
    fn trigger(&self, helper: &DeploymentHelper) -> Result<DeploymentReport, DeploymentError>;
}

/// Structured response describing deployment automation outcomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeploymentReport {
    pub accepted: bool,
    pub status_code: Option<u16>,
    pub message: Option<String>,
}

impl DeploymentReport {
    pub fn new(accepted: bool) -> Self {
        Self {
            accepted,
            status_code: None,
            message: None,
        }
    }

    pub fn with_status_code(mut self, code: u16) -> Self {
        self.status_code = Some(code);
        self
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }
}

/// Blocking HTTP implementation that pings RPC endpoints using GET requests.
pub struct HttpRpcHealthClient {
    timeout: Duration,
    retries: u8,
}

impl HttpRpcHealthClient {
    pub fn new(timeout: Duration, retries: u8) -> Self {
        Self { timeout, retries }
    }

    pub fn with_retries(mut self, retries: u8) -> Self {
        self.retries = retries;
        self
    }
}

impl Default for HttpRpcHealthClient {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(2),
            retries: 3,
        }
    }
}

impl RpcHealthClient for HttpRpcHealthClient {
    fn check(&self, endpoint: &str) -> Result<HealthStatus, HealthCheckError> {
        let attempts = self.retries.max(1);
        let mut last_error = None;
        for attempt in 0..attempts {
            let start = Instant::now();
            let response = ureq::get(endpoint).timeout(self.timeout).call();
            match response {
                Ok(resp) => {
                    let latency = start.elapsed().as_millis();
                    let status = resp.status();
                    let ok = status < 400;
                    return Ok(HealthStatus::new(ok)
                        .with_status_code(status)
                        .with_latency(latency)
                        .with_message(format!("HTTP {}", status)));
                }
                Err(err) => {
                    last_error = Some(err.to_string());
                    if attempt + 1 == attempts {
                        return Err(HealthCheckError::RequestFailed(
                            last_error.unwrap_or_else(|| "unknown error".into()),
                        ));
                    }
                }
            }
        }
        Err(HealthCheckError::RequestFailed(
            last_error.unwrap_or_else(|| "unknown error".into()),
        ))
    }
}

/// Blocking HTTP automation hook that POSTs to deployment helper URLs.
pub struct HttpDeploymentAutomator {
    timeout: Duration,
}

impl HttpDeploymentAutomator {
    pub fn new(timeout: Duration) -> Self {
        Self { timeout }
    }
}

impl Default for HttpDeploymentAutomator {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(5),
        }
    }
}

impl DeploymentAutomator for HttpDeploymentAutomator {
    fn trigger(&self, helper: &DeploymentHelper) -> Result<DeploymentReport, DeploymentError> {
        let mut request = ureq::post(&helper.url).timeout(self.timeout);
        request = request.set("X-Deployment-Name", &helper.name);
        if let Some(notes) = &helper.notes {
            request = request.set("X-Deployment-Notes", notes);
        }
        if let Some(auth) = &helper.auth_header {
            request = request.set("Authorization", auth);
        }
        match request.call() {
            Ok(resp) if resp.status() < 500 => {
                let code = resp.status();
                let report = DeploymentReport::new(code < 400)
                    .with_status_code(code)
                    .with_message(format!("HTTP {}", code));
                Ok(report)
            }
            Ok(resp) => Err(DeploymentError::RequestFailed(format!(
                "bad status {}",
                resp.status()
            ))),
            Err(err) => Err(DeploymentError::RequestFailed(err.to_string())),
        }
    }
}

#[cfg(feature = "async-ops")]
pub struct AsyncHttpRpcHealthClient {
    client: Client,
    retries: u8,
    timeout: Duration,
}

#[cfg(feature = "async-ops")]
impl AsyncHttpRpcHealthClient {
    pub fn new(timeout: Duration, retries: u8) -> Result<Self, reqwest::Error> {
        let client = Client::builder().timeout(timeout).build()?;
        Ok(Self {
            client,
            retries,
            timeout,
        })
    }

    pub async fn check(&self, endpoint: &str) -> Result<HealthStatus, HealthCheckError> {
        let attempts = self.retries.max(1);
        let mut last_error = None;
        for attempt in 0..attempts {
            let start = Instant::now();
            let response = self.client.get(endpoint).send().await;
            match response {
                Ok(resp) => {
                    let status = resp.status();
                    let latency = start.elapsed().as_millis();
                    let ok = status.is_success();
                    return Ok(HealthStatus::new(ok)
                        .with_status_code(status.as_u16())
                        .with_latency(latency)
                        .with_message(format!("HTTP {}", status.as_u16())));
                }
                Err(err) => {
                    last_error = Some(err.to_string());
                    if attempt + 1 == attempts {
                        return Err(HealthCheckError::RequestFailed(
                            last_error.unwrap_or_else(|| "unknown error".into()),
                        ));
                    }
                }
            }
        }
        Err(HealthCheckError::RequestFailed(
            last_error.unwrap_or_else(|| "unknown error".into()),
        ))
    }
}

#[cfg(feature = "async-ops")]
pub struct AsyncHttpDeploymentAutomator {
    client: Client,
    timeout: Duration,
}

#[cfg(feature = "async-ops")]
impl AsyncHttpDeploymentAutomator {
    pub fn new(timeout: Duration) -> Result<Self, reqwest::Error> {
        let client = Client::builder().timeout(timeout).build()?;
        Ok(Self { client, timeout })
    }

    pub async fn trigger(
        &self,
        helper: &DeploymentHelper,
    ) -> Result<DeploymentReport, DeploymentError> {
        let mut request = self.client.post(&helper.url);
        request = request.header("X-Deployment-Name", &helper.name);
        if let Some(notes) = &helper.notes {
            request = request.header("X-Deployment-Notes", notes);
        }
        if let Some(auth) = &helper.auth_header {
            request = request.header("Authorization", auth);
        }
        let response = request
            .timeout(self.timeout)
            .send()
            .await
            .map_err(|err| DeploymentError::RequestFailed(err.to_string()))?;
        let status = response.status();
        if status.as_u16() < 500 {
            Ok(DeploymentReport::new(status.is_success())
                .with_status_code(status.as_u16())
                .with_message(format!("HTTP {}", status.as_u16())))
        } else {
            Err(DeploymentError::RequestFailed(format!(
                "bad status {}",
                status
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_status_helpers() {
        let status = HealthStatus::new(true)
            .with_status_code(200)
            .with_latency(120)
            .with_message("ok");
        assert!(status.ok);
        assert_eq!(status.status_code, Some(200));
        assert_eq!(status.latency_ms, Some(120));
        assert_eq!(status.message.as_deref(), Some("ok"));
    }
}
