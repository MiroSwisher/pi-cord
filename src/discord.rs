use crate::config::Config;
use crate::pi::run_authorized_request;
use crate::policy::{RequestDecision, decide};
use serenity::async_trait;
use serenity::builder::{
    CreateButton, CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage,
    EditMessage,
};
use serenity::model::application::{ButtonStyle, Interaction};
use serenity::model::channel::{Message, ReactionType};
use serenity::model::gateway::Ready;
use serenity::model::id::{ChannelId, MessageId, UserId};
use serenity::prelude::*;

const DISCORD_SAFE_MAX_CHARS: usize = 1900;

pub struct Handler {
    config: Config,
}

impl Handler {
    pub fn new(config: Config) -> Self {
        Self { config }
    }
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, _ctx: Context, ready: Ready) {
        println!("{} is connected!", ready.user.name);
    }

    async fn message(&self, ctx: Context, msg: Message) {
        if msg.author.bot {
            return;
        }

        let is_dm = msg.guild_id.is_none();

        if is_dm && !self.config.discord.allow_dm_commands {
            return;
        }

        let bot_id = ctx.cache.current_user().id;
        let mention_1 = format!("<@{}>", bot_id.get());
        let mention_2 = format!("<@!{}>", bot_id.get());
        let mentioned_bot = msg.mentions.iter().any(|user| user.id == bot_id)
            || msg.content.contains(&mention_1)
            || msg.content.contains(&mention_2);

        if !is_dm && (!self.config.discord.allow_server_mentions || !mentioned_bot) {
            return;
        }

        let request = if is_dm {
            msg.content.trim().to_string()
        } else {
            msg.content
                .replace(&mention_1, "")
                .replace(&mention_2, "")
                .trim()
                .to_string()
        };

        if request.is_empty() {
            let empty_request_message = if is_dm {
                "Send me a request and I can run it if you are authorized."
            } else {
                "You mentioned me, but did not give me a request."
            };

            if let Err(error) = msg.channel_id.say(&ctx.http, empty_request_message).await {
                eprintln!("Error sending empty-request message: {:?}", error);
            }

            return;
        }

        let requester_id = msg.author.id.get();

        match decide(&self.config, requester_id) {
            RequestDecision::RunImmediately => {
                self.run_and_respond(&ctx, &msg, request, requester_id, is_dm)
                    .await;
            }
            RequestDecision::AskOwnerForApproval => {
                self.request_owner_approval(&ctx, &msg, request, is_dm)
                    .await;
            }
            RequestDecision::Reject => {
                let response = if is_dm {
                    "Sorry, this bot only accepts requests from the owner or trusted users."
                        .to_string()
                } else {
                    format!(
                        "<@{}> sorry, this bot only accepts requests from the owner or trusted users.",
                        requester_id
                    )
                };

                if let Err(error) = msg.channel_id.say(&ctx.http, response).await {
                    eprintln!("Error sending rejection message: {:?}", error);
                }
            }
        }
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        let Interaction::Component(component) = interaction else {
            return;
        };

        if component.user.id.get() != self.config.discord.owner_id {
            return;
        }

        let custom_id = &component.data.custom_id;
        let parts: Vec<&str> = custom_id.split(':').collect();

        let [action, request_id, channel_id_raw] = parts.as_slice() else {
            return;
        };

        let action = *action;

        if action != "pc_approve" && action != "pc_reject" {
            return;
        }

        let Ok(channel_id_number) = channel_id_raw.parse::<u64>() else {
            return;
        };

        let Ok(request_id_number) = request_id.parse::<u64>() else {
            return;
        };

        let original_channel_id = ChannelId::new(channel_id_number);
        let original_message_id = MessageId::new(request_id_number);

        let request_text = extract_request_text(&component.message.content, request_id)
            .unwrap_or_else(|| request_id.to_string());

        let requester_id = extract_field(&component.message.content, "User")
            .and_then(|user_line| {
                user_line
                    .rsplit_once(" (")
                    .and_then(|(_, id_with_paren)| id_with_paren.strip_suffix(')'))
                    .and_then(|id| id.parse::<u64>().ok())
            })
            .unwrap_or(0);

        let source = extract_field(&component.message.content, "Source")
            .unwrap_or_else(|| "channel".to_string());
        let is_dm = source == "dm";

        let approve_button =
            CreateButton::new(format!("pc_approve:{}:{}", request_id, channel_id_raw))
                .label("Approve")
                .style(ButtonStyle::Success)
                .disabled(true);

        let reject_button =
            CreateButton::new(format!("pc_reject:{}:{}", request_id, channel_id_raw))
                .label("Reject")
                .style(ButtonStyle::Danger)
                .disabled(true);

        let initial_text = match action {
            "pc_approve" => format!("Approved request.\n\nRunning pi...\n\n{}", request_text),
            "pc_reject" => format!("Rejected request.\n\n{}", request_text),
            _ => return,
        };

        let response = CreateInteractionResponse::UpdateMessage(
            CreateInteractionResponseMessage::new()
                .content(truncate_for_discord(&initial_text))
                .button(approve_button.clone())
                .button(reject_button.clone()),
        );

        if let Err(error) = component.create_response(&ctx, response).await {
            eprintln!("Error responding to approval interaction: {:?}", error);
            return;
        }

        remove_reaction_from_message(
            &ctx,
            original_channel_id,
            original_message_id,
            waiting_reaction(),
            "approved/rejected request",
        )
        .await;

        if action == "pc_reject" {
            let requester_response =
                response_for_requester(requester_id, is_dm, "Your request was not approved.");

            if let Err(error) = original_channel_id.say(&ctx.http, requester_response).await {
                eprintln!("Error sending requester rejection: {:?}", error);
            }

            return;
        }

        add_reaction_to_message(
            &ctx,
            original_channel_id,
            original_message_id,
            success_reaction(),
            "approved request",
        )
        .await;

        let config = self.config.clone();
        let request_for_pi = request_text.clone();
        let requester_id_for_pi = requester_id;
        let command_result = tokio::task::spawn_blocking(move || {
            run_authorized_request(&config, &request_for_pi, requester_id_for_pi)
        })
        .await
        .map_err(|error| format!("Failed to join pi task: {}", error))
        .and_then(|result| result);

        let owner_text = match &command_result {
            Ok(output) => format!(
                "Approved request completed.\n\nRequest:\n{}\n\nPi output:\n{}",
                request_text, output
            ),
            Err(error) => format!(
                "Approved request failed.\n\nRequest:\n{}\n\nError:\n{}",
                request_text, error
            ),
        };

        let edit = EditMessage::new()
            .content(truncate_for_discord(&owner_text))
            .button(approve_button)
            .button(reject_button);

        if let Err(error) = component
            .channel_id
            .edit_message(&ctx.http, component.message.id, edit)
            .await
        {
            eprintln!(
                "Error editing approval message after pi finished: {:?}",
                error
            );
        }

        let requester_text = match &command_result {
            Ok(output) => output.as_str(),
            Err(_) => "Request approved, but I ran into a problem completing it.",
        };
        let requester_response = response_for_requester(requester_id, is_dm, requester_text);

        if let Err(error) = original_channel_id.say(&ctx.http, requester_response).await {
            eprintln!("Error sending requester result: {:?}", error);
        }
    }
}

impl Handler {
    async fn run_and_respond(
        &self,
        ctx: &Context,
        msg: &Message,
        request: String,
        requester_id: u64,
        is_dm: bool,
    ) {
        react_to_message(ctx, msg, waiting_reaction(), "authorized request").await;

        let config = self.config.clone();
        let request_for_pi = request.clone();
        let command_result = tokio::task::spawn_blocking(move || {
            run_authorized_request(&config, &request_for_pi, requester_id)
        })
        .await
        .map_err(|error| format!("Failed to join pi task: {}", error))
        .and_then(|result| result);

        remove_reaction_from_message(
            ctx,
            msg.channel_id,
            msg.id,
            waiting_reaction(),
            "authorized request",
        )
        .await;

        if command_result.is_ok() {
            react_to_message(ctx, msg, success_reaction(), "authorized request").await;
        }

        let result_text = match &command_result {
            Ok(output) => output.as_str(),
            Err(error) => error.as_str(),
        };
        let response = response_for_requester(requester_id, is_dm, result_text);

        if let Err(error) = msg.channel_id.say(&ctx.http, response).await {
            eprintln!("Error sending authorized request result: {:?}", error);
        }
    }

    async fn request_owner_approval(
        &self,
        ctx: &Context,
        msg: &Message,
        request: String,
        is_dm: bool,
    ) {
        react_to_message(ctx, msg, waiting_reaction(), "pending approval").await;

        let owner_id = UserId::new(self.config.discord.owner_id);
        let request_id = msg.id.get();
        let channel_id = msg.channel_id.get();
        let (request_start_marker, request_end_marker) = request_markers(request_id);
        let source = if is_dm { "dm" } else { "channel" };

        let approval_message = build_approval_message(
            &msg.author.name,
            msg.author.id.get(),
            source,
            &msg.channel_id.to_string(),
            &request_start_marker,
            &request,
            &request_end_marker,
        );

        match owner_id.create_dm_channel(&ctx.http).await {
            Ok(channel) => {
                let approve_button =
                    CreateButton::new(format!("pc_approve:{}:{}", request_id, channel_id))
                        .label("Approve")
                        .style(ButtonStyle::Success);

                let reject_button =
                    CreateButton::new(format!("pc_reject:{}:{}", request_id, channel_id))
                        .label("Reject")
                        .style(ButtonStyle::Danger);

                let approval_dm = CreateMessage::new()
                    .content(approval_message)
                    .button(approve_button)
                    .button(reject_button);

                if let Err(error) = channel.send_message(&ctx.http, approval_dm).await {
                    eprintln!("Error sending approval DM: {:?}", error);
                }
            }
            Err(error) => {
                eprintln!("Error creating approval DM channel: {:?}", error);
            }
        }
    }
}

fn waiting_reaction() -> ReactionType {
    ReactionType::Unicode("⏳".to_string())
}

fn success_reaction() -> ReactionType {
    ReactionType::Unicode("✅".to_string())
}

async fn react_to_message(ctx: &Context, msg: &Message, reaction: ReactionType, context: &str) {
    if let Err(error) = msg.react(&ctx.http, reaction).await {
        eprintln!("Error reacting to {}: {:?}", context, error);
    }
}

async fn add_reaction_to_message(
    ctx: &Context,
    channel_id: ChannelId,
    message_id: MessageId,
    reaction: ReactionType,
    context: &str,
) {
    if let Err(error) = channel_id
        .create_reaction(&ctx.http, message_id, reaction)
        .await
    {
        eprintln!("Error adding reaction to {}: {:?}", context, error);
    }
}

async fn remove_reaction_from_message(
    ctx: &Context,
    channel_id: ChannelId,
    message_id: MessageId,
    reaction: ReactionType,
    context: &str,
) {
    let bot_id = ctx.cache.current_user().id;

    if let Err(error) = channel_id
        .delete_reaction(&ctx.http, message_id, Some(bot_id), reaction)
        .await
    {
        eprintln!("Error removing reaction from {}: {:?}", context, error);
    }
}

fn response_for_requester(requester_id: u64, is_dm: bool, text: &str) -> String {
    let text = truncate_for_discord(text);

    if is_dm || requester_id == 0 {
        text
    } else {
        truncate_for_discord(&format!("<@{}>:\n\n{}", requester_id, text))
    }
}

fn truncate_for_discord(text: &str) -> String {
    if text.chars().count() <= DISCORD_SAFE_MAX_CHARS {
        return text.to_string();
    }

    let mut truncated = text
        .chars()
        .take(DISCORD_SAFE_MAX_CHARS)
        .collect::<String>();
    truncated.push_str("\n\n… truncated");
    truncated
}

fn build_approval_message(
    requester_name: &str,
    requester_id: u64,
    source: &str,
    channel_id: &str,
    request_start_marker: &str,
    request: &str,
    request_end_marker: &str,
) -> String {
    let header = format!(
        "Approval requested.\n\nUser: {} ({})\nSource: {}\nChannel: {}\nRequest:\n{}\n",
        requester_name, requester_id, source, channel_id, request_start_marker
    );
    let footer = format!("\n{}", request_end_marker);

    let overhead = header.chars().count() + footer.chars().count();
    let available_for_request = DISCORD_SAFE_MAX_CHARS.saturating_sub(overhead);

    let request = if request.chars().count() <= available_for_request {
        request.to_string()
    } else {
        let truncation_note = "\n… request truncated in approval message";
        let take_count = available_for_request.saturating_sub(truncation_note.chars().count());
        let mut truncated = request.chars().take(take_count).collect::<String>();
        truncated.push_str(truncation_note);
        truncated
    };

    format!("{}{}{}", header, request, footer)
}

fn request_markers(request_id: u64) -> (String, String) {
    (
        format!("---PI_CORD_REQUEST_{}---", request_id),
        format!("---END_PI_CORD_REQUEST_{}---", request_id),
    )
}

fn extract_request_text(content: &str, request_id: &str) -> Option<String> {
    let request_id = request_id.parse::<u64>().ok()?;
    let (start_marker, end_marker) = request_markers(request_id);
    extract_between_markers(content, &start_marker, &end_marker)
}

fn extract_between_markers(content: &str, start_marker: &str, end_marker: &str) -> Option<String> {
    let (_, after_start) = content.split_once(start_marker)?;
    let (request, _) = after_start.split_once(end_marker)?;
    let request = request.trim();

    if request.is_empty() {
        None
    } else {
        Some(request.to_string())
    }
}

fn extract_field(content: &str, field_name: &str) -> Option<String> {
    let prefix = format!("{}: ", field_name);
    content
        .lines()
        .find_map(|line| line.strip_prefix(&prefix).map(ToString::to_string))
}
