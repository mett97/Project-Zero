use std::borrow::Cow;

use shared_config::RuntimeConfig;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

pub fn init_telemetry(
    service_name: &'static str,
    runtime: &RuntimeConfig,
) -> Option<sentry::ClientInitGuard> {
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(runtime.log_level.clone()));

    if matches!(
        runtime.environment.as_str(),
        "development" | "dev" | "local" | "test"
    ) {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(tracing_subscriber::fmt::layer().compact())
            .with(sentry_tracing::layer())
            .init();
    } else {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(tracing_subscriber::fmt::layer().json())
            .with(sentry_tracing::layer())
            .init();
    }

    tracing::info!(
        service = service_name,
        environment = runtime.environment,
        "telemetry initialized"
    );

    runtime.sentry_dsn.as_ref().map(|dsn| {
        let guard = sentry::init((
            dsn.as_str(),
            sentry::ClientOptions {
                release: sentry::release_name!(),
                environment: Some(Cow::Owned(runtime.environment.clone())),
                attach_stacktrace: true,
                ..Default::default()
            },
        ));

        sentry::configure_scope(|scope| {
            scope.set_tag("service", service_name);
            scope.set_tag("environment", runtime.environment.clone());
        });

        guard
    })
}
