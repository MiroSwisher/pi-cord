use crate::config::Config;
use std::process::Command;

pub fn run_authorized_request(
    config: &Config,
    request: &str,
    requester_id: u64,
) -> Result<String, String> {
    let session_id = format!("{}-user-{}", config.pi.session_prefix, requester_id);
    let prompt = build_prompt(&config.pi.context, request);

    let mut command = Command::new(&config.pi.bin);
    command
        .current_dir(&config.pi.working_dir)
        .args(&config.pi.extra_args)
        .arg("--session-id")
        .arg(session_id)
        .arg("-p")
        .arg(prompt);

    let output = command
        .output()
        .map_err(|error| format!("Failed to run pi: {}", error))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if output.status.success() {
        Ok(stdout)
    } else if stderr.is_empty() {
        Err(stdout)
    } else {
        Err(stderr)
    }
}

fn build_prompt(context: &str, request: &str) -> String {
    let context = if context.trim().is_empty() {
        "No additional machine context was configured."
    } else {
        context.trim()
    };

    format!(
        "You are a Pi agent being controlled through Discord.\n\nMachine context:\n{}\n\nThis Discord request is authorized by the bot policy. It either came from the owner, a trusted user, or was explicitly approved by the owner.\n\nAuthorized Discord user request:\n\n{}\n\nDo only what was requested. If the request asks you to inspect files, perform maintenance, restart services, change configuration, search the web, answer a factual question, or take another administrative action, do it. Prefer read-only inspection for informational requests, but make changes when the request clearly asks for changes. Be careful with destructive actions: only do destructive work if the request explicitly asks for it, and choose the safest reasonable method.\n\nYour final response will be sent back to Discord. Keep it concise, friendly, and appropriate for the requester. Do not reveal secrets, tokens, private keys, sensitive paths, internal logs, implementation details, or excessive command output.",
        context, request
    )
}
