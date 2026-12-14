mod bot_utils;
mod commands;
mod config;
mod database;
mod parsers;

use chrono::Local;
use config::log;
use database::{get_pool, Pile};
use serenity::async_trait;
use serenity::model::channel::Message;
use serenity::model::gateway::Ready;
use serenity::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::time::{interval, Duration};

struct Handler {
    loop_started: AtomicBool,
}

async fn verification_periodique() {
    let mut ticker = interval(Duration::from_secs(60));
    loop {
        ticker.tick().await;
        let timestamp_actuel = Local::now().timestamp() as i32;

        let client = match get_pool().get().await {
            Ok(c) => c,
            Err(e) => {
                log(format!("Erreur SQL : {e}"));
                continue;
            }
        };

        match client
            .query(
                "SELECT id, tache_id, date_to_send, message, name_times FROM notification WHERE date_to_send <= $1 AND envoye = 0",
                &[&timestamp_actuel],
            )
            .await
        {
            Ok(resultats) => {
                for row in resultats {
                    let notif_id: i32 = row.get(0);
                    let msg: String = row.get::<_, Option<String>>(3).unwrap_or_default();
                    let name_times: String = row.get::<_, Option<String>>(4).unwrap_or_default();

                    let message_texte = format!("{msg} expire dans {name_times}");
                    bot_utils::envoyer_message(&format!("⏳ RAPPEL : {message_texte}")).await;

                    if let Err(e) = client
                        .execute(
                            "UPDATE notification SET envoye = 1 WHERE id = $1",
                            &[&notif_id],
                        )
                        .await
                    {
                        log(format!("Erreur SQL : {e}"));
                    }
                }
            }
            Err(e) => log(format!("Erreur SQL : {e}")),
        }
    }
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        bot_utils::set_bot_service(Arc::clone(&ctx.http));
        log(format!("✅ Bot Discord connecté en tant que {} !", ready.user.name));

        if !self.loop_started.swap(true, Ordering::SeqCst) {
            tokio::spawn(verification_periodique());
        }

        bot_utils::envoyer_message("🟢 Bot en ligne et prêt à être utilisé !").await;
    }

    async fn message(&self, _ctx: Context, msg: Message) {
        if msg.author.bot {
            return;
        }
        if msg.channel_id.get() != config::get().initial_chat_id {
            return;
        }
        commands::cerveaux(&msg).await;
    }
}

#[tokio::main]
async fn main() {
    let cfg = config::init_config();
    Pile::init().await;

    log("Démarrage du bot Discord...");

    let intents = GatewayIntents::non_privileged() | GatewayIntents::MESSAGE_CONTENT;
    let handler = Handler {
        loop_started: AtomicBool::new(false),
    };

    let mut client = Client::builder(&cfg.discord_token, intents)
        .event_handler(handler)
        .await
        .expect("Erreur lors de la création du client Discord");

    if let Err(why) = client.start().await {
        log(format!("Erreur client Discord : {why:?}"));
    }
}