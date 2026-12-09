use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::broadcast;
use tokio_graceful_shutdown::{SubsystemBuilder, SubsystemHandle, Toplevel};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};
use tracing_unwrap::ResultExt;

use crate::APP_NAME;
use crate::service::{PersistenceService, TracerouteService, UpdateService};
use crate::{
    log2state::LogToState,
    meshtastic::MeshtasticService,
    service::{AppService, ChatService, ConfigService, ConnectionService, NodesService, SettingsService},
    state::{State, Store},
    types::UiAction,
    ui::Ui,
};

pub async fn run(data_dir: PathBuf, config_dir: PathBuf) {
    let (store, state_action_tx, state_rx, stored_action_rx) = Store::new(State::default());

    let (file_writer, _file_writer_guard) = tracing_appender::non_blocking(tracing_appender::rolling::daily(
        data_dir.join("logs"),
        format!("{}.log", APP_NAME),
    ));

    let file_logger_layer = tracing_subscriber::fmt::layer()
        .with_writer(file_writer)
        .with_ansi(false);

    let log_to_state_layer = LogToState::new(state_action_tx.clone());

    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,meshtastic=off")))
        .with(file_logger_layer)
        .with(log_to_state_layer)
        .init();

    tracing::info!("application started");
    tracing::info!("data dir: {}", data_dir.display());
    tracing::info!("config dir: {}", config_dir.display());

    let (ui_action_tx, ui_action_rx) = broadcast::channel::<UiAction>(2000);

    let persistence_service = PersistenceService::new(
        state_rx.clone(),
        state_action_tx.clone(),
        stored_action_rx.resubscribe(),
        data_dir.clone(),
    );

    let (meshtastic_service, meshtastic_command_tx, meshtastic_event_rx) = MeshtasticService::new();

    let config_service = ConfigService::new(
        ui_action_rx.resubscribe(),
        state_rx.clone(),
        state_action_tx.clone(),
        stored_action_rx.resubscribe(),
        config_dir,
    );

    let app_service = AppService::new(ui_action_rx.resubscribe(), state_action_tx.clone());

    let nodes_service = NodesService::new(
        ui_action_rx.resubscribe(),
        state_rx.clone(),
        state_action_tx.clone(),
        meshtastic_command_tx.clone(),
        meshtastic_event_rx.resubscribe(),
    );

    let traceroute_service = TracerouteService::new(
        ui_action_rx.resubscribe(),
        state_rx.clone(),
        state_action_tx.clone(),
        stored_action_rx.resubscribe(),
        meshtastic_command_tx.clone(),
        meshtastic_event_rx.resubscribe(),
    );

    let connection_service = ConnectionService::new(
        ui_action_rx.resubscribe(),
        state_rx.clone(),
        state_action_tx.clone(),
        stored_action_rx.resubscribe(),
        meshtastic_command_tx.clone(),
        meshtastic_event_rx.resubscribe(),
    );

    let chat_service = ChatService::new(
        ui_action_rx.resubscribe(),
        state_rx.clone(),
        state_action_tx.clone(),
        meshtastic_command_tx.clone(),
        meshtastic_event_rx.resubscribe(),
    );

    let settings_service = SettingsService::new(
        ui_action_rx.resubscribe(),
        state_rx.clone(),
        state_action_tx.clone(),
        stored_action_rx.resubscribe(),
        meshtastic_command_tx.clone(),
        meshtastic_event_rx.resubscribe(),
    );

    let update_service = UpdateService::new(
        state_rx.clone(),
        state_action_tx.clone(),
        stored_action_rx.resubscribe(),
        data_dir,
    );

    ui_action_tx
        .send(UiAction::Initialize)
        .expect_or_log("InitializationRequested event should be sent");

    Toplevel::new(async |s: &mut SubsystemHandle| {
        s.start(SubsystemBuilder::new(
            "PersistenceService",
            async |subsys: &mut SubsystemHandle| persistence_service.run(subsys).await,
        ));

        s.start(SubsystemBuilder::new(
            "ConfigService",
            async |subsys: &mut SubsystemHandle| config_service.run(subsys).await,
        ));

        s.start(SubsystemBuilder::new("Store", async |subsys: &mut SubsystemHandle| {
            store.run(subsys).await
        }));

        s.start(SubsystemBuilder::new(
            "AppService",
            async |subsys: &mut SubsystemHandle| app_service.run(subsys).await,
        ));

        s.start(SubsystemBuilder::new(
            "NodesService",
            async |subsys: &mut SubsystemHandle| nodes_service.run(subsys).await,
        ));

        s.start(SubsystemBuilder::new(
            "TracerouteService",
            async |subsys: &mut SubsystemHandle| traceroute_service.run(subsys).await,
        ));

        s.start(SubsystemBuilder::new(
            "ConnectionService",
            async |subsys: &mut SubsystemHandle| connection_service.run(subsys).await,
        ));

        s.start(SubsystemBuilder::new(
            "SettingsService",
            async |subsys: &mut SubsystemHandle| settings_service.run(subsys).await,
        ));

        s.start(SubsystemBuilder::new(
            "ChatService",
            async |subsys: &mut SubsystemHandle| chat_service.run(subsys).await,
        ));

        s.start(SubsystemBuilder::new(
            "UpdateService",
            async |subsys: &mut SubsystemHandle| update_service.run(subsys).await,
        ));

        s.start(SubsystemBuilder::new(
            "MeshtasticService",
            async |subsys: &mut SubsystemHandle| meshtastic_service.run(subsys).await,
        ));

        s.start(SubsystemBuilder::new(
            "UI",
            async move |subsys: &mut SubsystemHandle| Ui::new(ui_action_tx, state_rx).run(subsys).await,
        ));
    })
    .catch_signals()
    .handle_shutdown_requests(Duration::from_secs(5))
    .await
    .expect_or_log("application stopped unexpectedly");

    tracing::info!("application stopped gracefully");
}
