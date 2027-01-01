//! This machine's own setup, over the same engine as `ai-toolbox setup`.
//!
//! Apply takes the choices and the id of the plan that was shown for them. It plans
//! again and refuses if the answer has changed, so nothing is written that nobody saw.

use std::sync::TryLockError;

use ai_toolbox_core::setup::{self, Applied, Choices, Local, Record, Saved, Setup};
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::{AppState, Error, Result};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/setup", get(current))
        .route("/setup/plan", post(plan))
        .route("/setup/apply", post(apply))
        .route("/setup/local", get(local))
        .route("/setup/save", post(save))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Apply {
    id: String,
    choices: Choices,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    ids: Vec<String>,
    profile: String,
}

async fn current(State(state): State<AppState>) -> Result<Json<Setup>> {
    blocking(move || {
        let choices = Record::read(&state.host())?
            .as_ref()
            .map(Choices::from)
            .unwrap_or_default();
        Ok(setup::plan(&state.host(), &state.catalogue()?, &choices)?)
    })
    .await
}

async fn plan(State(state): State<AppState>, Json(choices): Json<Choices>) -> Result<Json<Setup>> {
    blocking(move || Ok(setup::plan(&state.host(), &state.catalogue()?, &choices)?)).await
}

async fn apply(State(state): State<AppState>, Json(request): Json<Apply>) -> Result<Json<Applied>> {
    blocking(move || {
        let _running = match state.setting_up.try_lock() {
            Ok(guard) => guard,
            // It guards no data, so a panic in an earlier run leaves nothing to distrust.
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => {
                return Err(Error::bad_request(
                    "This machine is already being set up. Wait for it to finish.",
                ))
            }
        };
        let host = state.host();
        let plan = setup::plan(&host, &state.catalogue()?, &request.choices)?;
        if plan.id != request.id {
            return Err(Error::bad_request(
                "Something changed since this was shown, so nothing was written. Look at the changes again.",
            ));
        }
        Ok(setup::apply(&host, &plan, |command| {
            setup::run(&host, command)
        })?)
    })
    .await
}

async fn local(State(state): State<AppState>) -> Result<Json<Vec<Local>>> {
    blocking(move || Ok(setup::local(&state.host(), &state.catalogue()?)?)).await
}

async fn save(State(state): State<AppState>, Json(request): Json<Save>) -> Result<Json<Saved>> {
    blocking(move || {
        Ok(setup::save(
            &state.host(),
            &state.catalogue()?,
            &request.ids,
            &request.profile,
        )?)
    })
    .await
}

/// Installing packages takes as long as the network does, and planning asks git about the
/// catalogue's history. Neither belongs on the executor.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<Json<T>> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| Error::bad_request(format!("setup task failed: {e}")))?
        .map(Json)
}
