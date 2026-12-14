use crate::bot_utils::{self, envoyer_message};
use crate::config::{self, log};
use crate::parsers::format_ts_local;
use deadpool_postgres::{Config, Pool, Runtime};
use serde_json::{json, Value};
use std::sync::OnceLock;
use tokio_postgres::NoTls;

static DB_POOL: OnceLock<Pool> = OnceLock::new();

pub fn get_pool() -> &'static Pool {
    DB_POOL.get_or_init(|| {
        let app_cfg = config::get();
        let mut cfg = Config::new();
        cfg.dbname = Some(app_cfg.db_name.clone());
        cfg.user = Some(app_cfg.db_user.clone());
        cfg.password = Some(app_cfg.db_password.clone());
        cfg.host = Some(app_cfg.db_host.clone());
        cfg.port = Some(app_cfg.db_port);

        cfg.create_pool(Some(Runtime::Tokio1), NoTls)
            .expect("Impossible de créer le pool PostgreSQL")
    })
}

pub struct Pile;

impl Pile {
    pub async fn init() {
        match get_pool().get().await {
            Ok(client) => {
                let sql = "
                    CREATE TABLE IF NOT EXISTS pile_historique (
                        id SERIAL PRIMARY KEY,
                        donnees JSONB NOT NULL,
                        date_action TIMESTAMP DEFAULT CURRENT_TIMESTAMP
                    );
                ";
                if let Err(e) = client.batch_execute(sql).await {
                    log(format!("❌ Erreur création table Pile : {e}"));
                }
            }
            Err(e) => log(format!("❌ Erreur connexion Pile : {e}")),
        }
    }

    pub async fn add(element: Value) {
        match get_pool().get().await {
            Ok(client) => {
                if let Err(e) = client
                    .execute(
                        "INSERT INTO pile_historique (donnees) VALUES ($1)",
                        &[&element],
                    )
                    .await
                {
                    log(format!("❌ Erreur insertion Pile : {e}"));
                }
            }
            Err(e) => log(format!("❌ Erreur connexion Pile : {e}")),
        }
    }

    pub async fn get() -> Option<Value> {
        let client = match get_pool().get().await {
            Ok(c) => c,
            Err(e) => {
                log(format!("❌ Erreur connexion Pile : {e}"));
                return None;
            }
        };

        let sql = "
            DELETE FROM pile_historique
            WHERE id = (SELECT id FROM pile_historique ORDER BY id DESC LIMIT 1)
            RETURNING donnees;
        ";

        match client.query_opt(sql, &[]).await {
            Ok(Some(row)) => Some(row.get::<_, Value>(0)),
            Ok(None) => None,
            Err(e) => {
                log(format!("❌ Erreur récupération Pile : {e}"));
                None
            }
        }
    }
}

pub async fn inject_in_db_tache(
    title: &str,
    date_ts: i32,
    commanter: &str,
    days: &str,
    flag: Option<&str>,
) -> Option<i32> {
    let client = match get_pool().get().await {
        Ok(c) => c,
        Err(e) => {
            envoyer_message(&format!("Erreur lors de l'insertion : {e}")).await;
            return None;
        }
    };

    let chat_id = bot_utils::chat_id() as i64;
    let res = if let Some(f) = flag {
        client
            .query_one(
                "INSERT INTO taches (Chat_id, titre, date_limite, note, Days, flag) VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
                &[&chat_id, &title, &date_ts, &commanter, &days, &f],
            )
            .await
    } else {
        client
            .query_one(
                "INSERT INTO taches (Chat_id, titre, date_limite, note, Days) VALUES ($1, $2, $3, $4, $5) RETURNING id",
                &[&chat_id, &title, &date_ts, &commanter, &days],
            )
            .await
    };

    match res {
        Ok(row) => {
            let tache_id: i32 = row.get(0);
            log(format!("l'injection de {title} est bien fait"));
            Some(tache_id)
        }
        Err(e) => {
            let is_integrity = e
                .code()
                .map(|c| c.code().starts_with("23"))
                .unwrap_or(false);
            if is_integrity {
                envoyer_message("Erreur : il y a un problemme avec le key primaire").await;
            } else {
                envoyer_message(&format!("Erreur lors de l'insertion : {e}")).await;
            }
            None
        }
    }
}

pub async fn inject_in_db_notification(
    listetimes: &[(i32, String)],
    tache_id: i32,
    message: &str,
) {
    let client = match get_pool().get().await {
        Ok(c) => c,
        Err(e) => {
            envoyer_message(&format!("Erreur lors de l'insertion : {e}")).await;
            return;
        }
    };

    for (date_to_send, name_times) in listetimes {
        if let Err(e) = client
            .execute(
                "INSERT INTO notification (tache_id, date_to_send, message, name_times) VALUES ($1, $2, $3, $4)",
                &[&tache_id, date_to_send, &message, name_times],
            )
            .await
        {
            envoyer_message(&format!("Erreur lors de l'insertion : {e}")).await;
            return;
        }
    }
}

pub async fn done_tache(id_tache: i32) {
    match get_pool().get().await {
        Ok(client) => {
            if let Err(e) = client
                .execute(
                    "UPDATE taches SET statut = 'FINI' WHERE id = $1",
                    &[&id_tache],
                )
                .await
            {
                log(format!("Erreur SQL : {e}"));
                return;
            }
            if let Err(e) = client
                .execute(
                    "UPDATE notification SET envoye = 1 WHERE tache_id = $1",
                    &[&id_tache],
                )
                .await
            {
                log(format!("Erreur SQL : {e}"));
            }
        }
        Err(e) => log(format!("Erreur SQL : {e}")),
    }
}

pub async fn delete_tache(id_tache: i32) {
    let client = match get_pool().get().await {
        Ok(c) => c,
        Err(e) => {
            log(format!("Erreur SQL : {e}"));
            return;
        }
    };

    match client
        .query_opt(
            "SELECT id, Chat_id, titre, date_limite, note, statut, Days, flag FROM taches WHERE id = $1",
            &[&id_tache],
        )
        .await
    {
        Ok(Some(res)) => {
            let clean_flag = res
                .get::<_, Option<String>>(7)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            let elem = json!({
                "commande": "delete",
                "id": res.get::<_, i32>(0),
                "chat_id": res.get::<_, Option<i64>>(1),
                "titre": res.get::<_, Option<String>>(2),
                "date_limite": res.get::<_, Option<i32>>(3),
                "note": res.get::<_, Option<String>>(4),
                "statut": res.get::<_, Option<String>>(5),
                "Days": res.get::<_, Option<String>>(6),
                "flag": clean_flag,
            });
            Pile::add(elem).await;
        }
        Ok(None) => {}
        Err(e) => {
            log(format!("Erreur SQL : {e}"));
            return;
        }
    }

    if let Err(e) = client
        .execute("DELETE FROM notification WHERE tache_id = $1;", &[&id_tache])
        .await
    {
        log(format!("Erreur SQL : {e}"));
        return;
    }

    if let Err(e) = client
        .execute("DELETE FROM taches WHERE id = $1", &[&id_tache])
        .await
    {
        log(format!("Erreur SQL : {e}"));
    }
}

pub async fn get_information(ids: &[i32]) -> String {
    if ids.is_empty() {
        return "⚠️ Aucun ID valide fourni. Exemple : `/get 1, 2`".to_string();
    }

    let client = match get_pool().get().await {
        Ok(c) => c,
        Err(e) => {
            log(format!("Erreur SQL : {e}"));
            return "❌ Une erreur SQL s'est produite lors de la récupération des informations."
                .to_string();
        }
    };

    let mut result_text = String::new();

    for &tache_id in ids {
        let row_opt = match client
            .query_opt(
                "SELECT id, Chat_id, titre, date_limite, note, statut, Days, flag FROM taches WHERE id = $1;",
                &[&tache_id],
            )
            .await
        {
            Ok(r) => r,
            Err(e) => {
                log(format!("Erreur SQL : {e}"));
                return "❌ Une erreur SQL s'est produite lors de la récupération des informations."
                    .to_string();
            }
        };

        let Some(row) = row_opt else {
            result_text.push_str(&format!("❌ Tâche N°{tache_id} introuvable.\n\n"));
            continue;
        };

        let notifs_restantes: i64 = match client
            .query_one(
                "SELECT COUNT(*) FROM notification WHERE tache_id = $1 AND envoye = 0;",
                &[&tache_id],
            )
            .await
        {
            Ok(r) => r.get(0),
            Err(e) => {
                log(format!("Erreur SQL : {e}"));
                return "❌ Une erreur SQL s'est produite lors de la récupération des informations."
                    .to_string();
            }
        };

        let id: i32 = row.get(0);
        let titre: String = row.get::<_, Option<String>>(2).unwrap_or_default();
        let date_limite: i32 = row.get::<_, Option<i32>>(3).unwrap_or(0);
        let raw_note: Option<String> = row.get(4);
        let raw_statut: String = row.get::<_, Option<String>>(5).unwrap_or_default();
        let days: String = row.get::<_, Option<String>>(6).unwrap_or_default();
        let raw_flag: Option<String> = row.get(7);

        let date_str = format_ts_local(date_limite);
        let note = match raw_note {
            Some(ref n) if !n.trim().is_empty() => n.trim().to_string(),
            _ => "Aucune".to_string(),
        };
        let statut = if raw_statut == "FINI" {
            "✅ FINI"
        } else {
            "⏳ EN_COURS"
        };
        let flag = match raw_flag {
            Some(ref f) if !f.trim().is_empty() => f.trim().to_uppercase(),
            _ => "Aucune".to_string(),
        };

        result_text.push_str(&format!(
            "🔹 **Tâche N°{id} : {titre}**\n\
             📌 **Statut :** {statut}\n\
             📅 **Date limite :** {days} le {date_str}\n\
             🔄 **Récurrence :** {flag}\n\
             📝 **Note :** {note}\n\
             🔔 **Rappels restants :** {notifs_restantes}\n\n"
        ));
    }

    result_text.trim().to_string()
}