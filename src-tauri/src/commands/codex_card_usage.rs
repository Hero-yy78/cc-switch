//! Attribute retained Codex session detail to thread creators, never to the
//! currently selected provider or to a workspace alone.
use super::CodexOAuthState;
use crate::codex_config::{get_codex_auth_path, get_codex_config_dir, read_codex_config_text};
use crate::codex_state_db::{codex_state_db_is_lockable, codex_state_db_paths};
use crate::proxy::providers::codex_oauth_auth::session_owner;
use crate::services::sql_helpers::real_total_tokens_sql;
use rusqlite::{Connection, OpenFlags};
use std::collections::HashMap;
use tauri::State;

type Owner = (String, String);

#[derive(Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardUsage {
    tokens: i64,
    usd: f64,
    unpriced: i64,
    records: i64,
}

fn current_owner() -> Option<Owner> {
    let auth: serde_json::Value = crate::config::read_json_file(&get_codex_auth_path()).ok()?;
    let tokens = auth.get("tokens")?;
    session_owner(tokens.get("account_id")?.as_str()?, tokens.get("id_token")?.as_str()?)
}

fn thread_owners() -> Result<HashMap<String, Option<Owner>>, String> {
    let config = read_codex_config_text().unwrap_or_default();
    let mut owners = HashMap::new();
    let mut readable = false;
    for path in codex_state_db_paths(&get_codex_config_dir(), &config) {
        if !path.is_file() || !codex_state_db_is_lockable(&path) {
            continue;
        }
        let Ok(db) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
            continue;
        };
        let Ok(mut stmt) = db.prepare(
            "SELECT id, creator_account_id, creator_user_id FROM threads
             WHERE creator_account_id <> '' AND creator_user_id <> '' AND model_provider='openai'"
        ) else { continue };
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
        }).map_err(|e| e.to_string())?;
        for row in rows {
            let (id, owner) = row.map_err(|e| e.to_string())?;
            owners.entry(id).and_modify(|entry: &mut Option<Owner>| {
                if entry.as_ref() != Some(&owner) {
                    *entry = None;
                }
            }).or_insert(Some(owner));
        }
        readable = true;
    }
    readable.then_some(owners).ok_or_else(|| "Codex thread metadata unavailable".into())
}

fn aggregate(db: &Connection, owners: &HashMap<String, Option<Owner>>) -> rusqlite::Result<HashMap<Owner, CardUsage>> {
    let sql = format!(
        "SELECT session_id, SUM({}), SUM(CAST(total_cost_usd AS REAL)),
                SUM(CASE WHEN COALESCE(CAST(total_cost_usd AS REAL),0) <= 0 THEN 1 ELSE 0 END), COUNT(*)
         FROM proxy_request_logs
         WHERE app_type='codex' AND data_source='codex_session' AND session_id IS NOT NULL
         GROUP BY session_id", real_total_tokens_sql("")
    );
    let mut stmt = db.prepare(&sql)?;
    let mut rows = stmt.query([])?;
    let mut totals = HashMap::<Owner, CardUsage>::new();
    while let Some(row) = rows.next()? {
        let session: String = row.get(0)?;
        let Some(Some(owner)) = owners.get(&session) else { continue };
        let sum = totals.entry(owner.clone()).or_default();
        sum.tokens += row.get::<_, i64>(1)?;
        sum.usd += row.get::<_, Option<f64>>(2)?.unwrap_or_default();
        sum.unpriced += row.get::<_, i64>(3)?;
        sum.records += row.get::<_, i64>(4)?;
    }
    Ok(totals)
}

#[tauri::command]
pub async fn get_codex_card_usage(
    app_state: State<'_, crate::store::AppState>,
    state: State<'_, CodexOAuthState>,
) -> Result<HashMap<String, CardUsage>, String> {
    let mut accounts = state.0.usage_owners().await;
    let db = app_state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(owner) = current_owner() {
            accounts.insert("native".into(), owner);
        }
        let owners = thread_owners()?;
        let conn = db.conn.lock().map_err(|_| "usage database unavailable".to_string())?;
        let totals = aggregate(&conn, &owners).map_err(|e| e.to_string())?;
        Ok(accounts.into_iter().map(|(id, owner)| {
            (id, totals.get(&owner).cloned().unwrap_or_default())
        }).collect())
    }).await.map_err(|e| e.to_string())?
}
