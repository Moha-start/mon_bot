use crate::config::{self, log};
use serenity::http::Http;
use serenity::model::id::ChannelId;
use std::sync::{Arc, OnceLock};

static BOT_SERVICE: OnceLock<Arc<Http>> = OnceLock::new();

pub fn set_bot_service(http: Arc<Http>) {
    let _ = BOT_SERVICE.set(http);
}

pub fn chat_id() -> u64 {
    config::get().initial_chat_id
}

/// Envoie un message sur le salon Discord configuré (découpé par tranches de 1900 caractères).
pub async fn envoyer_message(message: &str) {
    let Some(http) = BOT_SERVICE.get() else {
        log("⚠️ Erreur : Le bot n'est pas encore prêt pour envoyer des messages.");
        return;
    };

    let channel = ChannelId::new(chat_id());
    let chars: Vec<char> = message.chars().collect();

    if chars.is_empty() {
        if let Err(e) = channel.say(http, "").await {
            log(format!("❌ Erreur Discord lors de l'envoi : {e}"));
            return;
        }
    } else {
        for chunk in chars.chunks(1900) {
            let part: String = chunk.iter().collect();
            if let Err(e) = channel.say(http, &part).await {
                log(format!("❌ Erreur Discord lors de l'envoi : {e}"));
                return;
            }
        }
    }

    log(format!("📤 Message envoyé : {message}"));
}