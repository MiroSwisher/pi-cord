mod config;
mod discord;
mod pi;
mod policy;

use config::Config;
use discord::Handler;
use serenity::prelude::*;
use std::process;

#[tokio::main]
async fn main() {
    let config = Config::load_from_env_or_args().unwrap_or_else(|error| {
        eprintln!("{}", error);
        process::exit(1);
    });

    let token = config.read_token().unwrap_or_else(|error| {
        eprintln!("{}", error);
        process::exit(1);
    });

    let intents = GatewayIntents::GUILD_MESSAGES
        | GatewayIntents::DIRECT_MESSAGES
        | GatewayIntents::MESSAGE_CONTENT;

    let mut client = Client::builder(token, intents)
        .event_handler(Handler::new(config))
        .await
        .expect("Error creating Discord client");

    if let Err(error) = client.start().await {
        eprintln!("Client error: {:?}", error);
    }
}
