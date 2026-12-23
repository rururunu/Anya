use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::core::ai::deepseek::{self, DeepSeekBalanceReport};
use crate::core::token::report::{usage_report, TokenUsageReport, TokenUsageReportRequest};
use crate::services::settings_store::get_settings;

#[tauri::command]
pub async fn get_token_usage_report(
    state: State<'_, AppState>,
    request: TokenUsageReportRequest,
) -> Result<TokenUsageReport, String> {
    usage_report(&state.core.chat().conversation().db_pool(), request).await
}

/// DeepSeek GET /user/balance for the Token usage page.
#[tauri::command]
pub async fn get_deepseek_balance(app: AppHandle) -> Result<DeepSeekBalanceReport, String> {
    let settings = get_settings(&app)?;
    deepseek::get_user_balance(&settings.deepseek_api_key)
        .await
        .map_err(|error| error.to_string())
}
