use crate::bot_utils::{self, envoyer_message};
use crate::config::log;
use crate::database::{
    delete_tache, done_tache, get_information, get_pool, inject_in_db_notification,
    inject_in_db_tache, Pile,
};
use crate::parsers;
use chrono::{Local, TimeZone};
use serde_json::json;
use serenity::model::channel::Message;
use tokio::process::Command;

pub async fn fonc_add(texte: &str) -> Result<i32, String> {
    let trimmed = texte.trim();
    let (flags, index) = parsers::get_flags(trimmed);
    let reste_apres_flags = trimmed[index..].trim();

    let (nb_opt, reste_apres_nb) = parsers::get_number_flag(reste_apres_flags);
    let nb = nb_opt.unwrap_or(30);

    let (raw_title, reste_apres_titre) = parsers::get_entry_title(&reste_apres_nb);
    let title = raw_title.trim();

    let (date, reste) = parsers::get_date(&reste_apres_titre)?;
    let commanter = parsers::get_commanter(&reste);

    let date_ts = parsers::naive_to_local_ts(date);
    let days = parsers::get_days(date_ts);

    let (times, tache_id_opt) = if let Some(&first_flag) = flags.first() {
        let flag_str = first_flag.to_string();
        let times = parsers::list_times_flags(date, nb, first_flag);
        let id = inject_in_db_tache(title, date_ts, &commanter, days, Some(&flag_str)).await;
        (times, id)
    } else {
        let times = parsers::list_time(date);
        let id = inject_in_db_tache(title, date_ts, &commanter, days, None).await;
        (times, id)
    };

    let tache_id = tache_id_opt.ok_or_else(|| "Échec d'insertion en base".to_string())?;
    inject_in_db_notification(&times, tache_id, title).await;
    envoyer_message(&format!("📝 La tâche N°{tache_id} a été ajoutée.")).await;
    Ok(tache_id)
}

pub async fn fonc_list(texte: &str) {
    let trimmed = texte.trim();
    let (flags, index_start) = parsers::get_flags(trimmed);

    let client = match get_pool().get().await {
        Ok(c) => c,
        Err(e) => {
            log(format!("Erreur SQL : {e}"));
            return;
        }
    };

    let mut query = String::from(
        "SELECT id, Chat_id, titre, date_limite, note, statut, Days, flag FROM taches",
    );
    let commentaire = flags.contains(&'c');

    let titre_liste = if flags.contains(&'f') {
        query.push_str(" WHERE statut='FINI'");
        "📋 Tâches terminées :\n\n"
    } else if flags.contains(&'a') {
        "📋 Toutes les tâches :\n\n"
    } else {
        query.push_str(" WHERE statut='EN_COURS'");
        "📋 Tâches en cours :\n\n"
    };

    query.push_str(" ORDER BY date_limite ASC, titre");

    if flags.contains(&'n') {
        let (nb, _) = parsers::get_number_flag(&trimmed[index_start..]);
        if let Some(n) = nb {
            query.push_str(&format!(" LIMIT {n}"));
        }
    }

    query.push(';');

    match client.query(&query, &[]).await {
        Ok(resultats) => {
            let liste = if resultats.is_empty() {
                "il y a aucune tache ouvert".to_string()
            } else {
                let mut out = String::from(titre_liste);
                for row in resultats {
                    let id: i32 = row.get(0);
                    let titre: String = row.get::<_, Option<String>>(2).unwrap_or_default();
                    let date_limite: i32 = row.get::<_, Option<i32>>(3).unwrap_or(0);
                    let com: Option<String> = row.get(4);
                    let days: String = row.get::<_, Option<String>>(6).unwrap_or_default();
                    let tache_flag: Option<String> = row.get(7);

                    let affichage_flag = match tache_flag {
                        Some(ref f) if !f.trim().is_empty() => {
                            format!(" 🔄 [{}]", f.trim().to_uppercase())
                        }
                        _ => String::new(),
                    };

                    let date_str = parsers::format_ts_local(date_limite);
                    let ligne_tache =
                        format!("🔹 {id} : {titre} \n📅 {days} le {date_str}{affichage_flag}\n");

                    if commentaire {
                        if let Some(ref c) = com {
                            if !c.trim().is_empty() {
                                out.push_str(&format!("{ligne_tache}📝 {c}\n\n"));
                                continue;
                            }
                        }
                    }
                    out.push_str(&format!("{ligne_tache}\n"));
                }
                out
            };

            envoyer_message(&liste).await;
        }
        Err(e) => log(format!("Erreur SQL : {e}")),
    }
}

pub async fn rollback() {
    let Some(elem) = Pile::get().await else {
        return;
    };

    let Some(cmd) = elem.get("commande").and_then(|v| v.as_str()) else {
        return;
    };

    match cmd {
        "add" => {
            if let Some(id) = elem.get("id").and_then(|v| v.as_i64()) {
                delete_tache(id as i32).await;
                envoyer_message("la tache est bien supprimer").await;
            }
        }
        "done" => {
            let Some(tache_id) = elem.get("id").and_then(|v| v.as_i64()).map(|v| v as i32) else {
                return;
            };
            let Ok(client) = get_pool().get().await else {
                return;
            };
            let now_ts = Local::now().timestamp() as i32;
            let _ = client
                .execute(
                    "UPDATE taches SET statut = 'EN_COURS' WHERE id = $1;",
                    &[&tache_id],
                )
                .await;
            let _ = client
                .execute(
                    "UPDATE notification SET envoye = 0 WHERE tache_id = $1 AND date_to_send >= $2;",
                    &[&tache_id, &now_ts],
                )
                .await;
            envoyer_message("la tache est bien indefinie").await;
        }
        "delete" => {
            let Some(tache_id) = elem.get("id").and_then(|v| v.as_i64()).map(|v| v as i32) else {
                return;
            };
            let title = elem
                .get("titre")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let timestamp = elem
                .get("date_limite")
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            let note = elem.get("note").and_then(|v| v.as_str());
            let days = elem
                .get("Days")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let flag_sauvegarde = elem
                .get("flag")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());

            let Ok(client) = get_pool().get().await else {
                return;
            };
            let chat_id = bot_utils::chat_id() as i64;
            let _ = client
                .execute(
                    "INSERT INTO taches (id, Chat_id, titre, date_limite, note, statut, Days, flag) VALUES ($1, $2, $3, $4, $5, 'EN_COURS', $6, $7)",
                    &[&tache_id, &chat_id, &title, &timestamp, &note, &days, &flag_sauvegarde],
                )
                .await;

            let date = Local
                .timestamp_opt(timestamp as i64, 0)
                .single()
                .map(|dt| dt.naive_local())
                .unwrap_or_else(|| Local::now().naive_local());

            let times = match flag_sauvegarde.and_then(|f| f.chars().next()) {
                Some(f_char) => parsers::list_times_flags(date, 30, f_char),
                None => parsers::list_time(date),
            };

            inject_in_db_notification(&times, tache_id, title).await;
            envoyer_message(&format!(
                "🔄 Restauration : La tâche N°{tache_id} a été réajoutée."
            ))
            .await;
        }
        "rename" | "comment" => {
            let Some(id_tache) = elem.get("id").and_then(|v| v.as_i64()).map(|v| v as i32) else {
                return;
            };
            let ancien = elem
                .get("ancien")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let col = if cmd == "rename" { "titre" } else { "note" };

            let Ok(client) = get_pool().get().await else {
                return;
            };
            let sql_tache = format!("UPDATE taches SET {col} = $1 WHERE id = $2;");
            let _ = client.execute(&sql_tache, &[&ancien, &id_tache]).await;

            if col == "titre" {
                let _ = client
                    .execute(
                        "UPDATE notification SET message = $1 WHERE tache_id = $2;",
                        &[&ancien, &id_tache],
                    )
                    .await;
            }
            envoyer_message(&format!(
                "📝 la tache N°{id_tache} a retrouvé sa valeur précédente."
            ))
            .await;
        }
        _ => {}
    }
}

pub async fn trait_tache(texte: &str) {
    let trimmed = texte.trim();
    let (commande, rest) = parsers::get_command(trimmed);

    match commande.as_str() {
        "/add" | "add" => match fonc_add(&rest).await {
            Ok(tache_id) => {
                Pile::add(json!({"commande": "add", "id": tache_id})).await;
            }
            Err(e) => {
                log(e);
                envoyer_message("un erreur s'est produit").await;
            }
        },
        "/list" | "list" => {
            fonc_list(&rest).await;
        }
        "/done" | "done" => match rest.trim().parse::<i32>() {
            Ok(tache_id) => {
                done_tache(tache_id).await;
                envoyer_message(&format!("✅ la tache {tache_id} est fait")).await;
                Pile::add(json!({"commande": "done", "id": tache_id})).await;
            }
            Err(_) => {
                envoyer_message("ID invalide").await;
            }
        },
        "/delete" | "delete" => {
            if let Ok(tache_id) = rest.trim().parse::<i32>() {
                delete_tache(tache_id).await;
                envoyer_message(&format!("🗑️ la tache {tache_id} est supprimer")).await;
            }
        }
        "/rollback" | "rollback" => {
            rollback().await;
        }
        "/sync" | "sync" => {
            envoyer_message("⚙️ Lancement de la synchronisation du calendrier...").await;
            if let Err(e) = Command::new("/home/mohamed/calander/V2/celcat-sync")
                .arg("--force")
                .current_dir("/home/mohamed/calander/V2")
                .spawn()
            {
                log(format!("Erreur lancement celcat-sync : {e}"));
            }
        }
        "/rename" | "rename" | "/comment" | "comment" => {
            if let Some((id_tache, new_val)) = parsers::get_elem_id(&rest) {
                let is_rename = commande.contains("rename");
                let col = if is_rename { "titre" } else { "note" };
                let hist_cmd = if is_rename { "rename" } else { "comment" };

                if let Ok(client) = get_pool().get().await {
                    if let Ok(Some(res)) = client
                        .query_opt(
                            "SELECT titre, note FROM taches WHERE id = $1",
                            &[&id_tache],
                        )
                        .await
                    {
                        let ancien: String = if is_rename {
                            res.get::<_, Option<String>>(0).unwrap_or_default()
                        } else {
                            res.get::<_, Option<String>>(1).unwrap_or_default()
                        };

                        Pile::add(json!({
                            "commande": hist_cmd,
                            "id": id_tache,
                            "ancien": ancien
                        }))
                        .await;

                        let sql_update = format!("UPDATE taches SET {col} = $1 WHERE id = $2;");
                        let _ = client.execute(&sql_update, &[&new_val, &id_tache]).await;

                        if is_rename {
                            let _ = client
                                .execute(
                                    "UPDATE notification SET message = $1 WHERE tache_id = $2;",
                                    &[&new_val, &id_tache],
                                )
                                .await;
                        }
                    }
                }
                envoyer_message(&format!(
                    "✅ Mise à jour effectuée sur la tâche N°{id_tache}"
                ))
                .await;
            }
        }
        "/help" | "help" => {
            let help_text = concat!(
                "LE texte entre [] est Optionelle\n",
                "**Assistant de Tâches - Guide des Commandes**\n\n",
                "✨ **Gestion des tâches :**\n",
                "• `/add [-flag] [nb] Titre, JJ/MM[/AAAA] [HH:mm], [Note]`\n",
                "       -nb : de base = 30 c'est le nombre de repition\n",
                "       -h : hourly chaque heure\n",
                "       -d : daily chaque jour\n",
                "       -w : weekly chaque semaine\n",
                "       -m : monthly chaque mois\n",
                "• `/list` : Affiche les [nb] prochaines tâches en cours.\n",
                "       -a : renvois tous les tache existant\n",
                "       -f : renvois tous les tache fini\n",
                "       -n nb: renvois un nombre d'elemnt donner\n",
                "       -c : renvois les element avec les commantaire si possible\n",
                "• `/get ID1, ID2` : Affiche les détails de tâches spécifiques.\n\n",
                "⚙️ **Actions :**\n",
                "• `/done ID` : Marquer une tâche comme terminée.\n",
                "• `/delete ID` : Supprimer définitivement une tâche.\n",
                "• `/rollback` : Annuler la dernière action (add, done, delete).\n",
                "• `/sync` : Lancer la synchronisation manuelle.\n",
                "• `/rename ID nouveaux nom` : permet de renoumer les element.\n",
                "• `/comment ID nouveaux nom` : permet d'ajouter ou modifier les commande.\n\n",
                "💡 *Note : Si vous ne précisez pas d'heure, 23:59 est utilisé par défaut.*"
            );
            envoyer_message(help_text).await;
        }
        "/get" | "get" => {
            let ids = parsers::get_list_ids(&rest);
            let info = get_information(&ids).await;
            envoyer_message(&info).await;
        }
        _ => {
            envoyer_message("commande inconnue. Tapez /help pour voir la liste.").await;
        }
    }
}

pub async fn cerveaux(message: &Message) {
    let texte = &message.content;
    log(format!("📩 REÇU: {texte}"));

    if !texte.is_empty() {
        trait_tache(texte).await;
    }
}