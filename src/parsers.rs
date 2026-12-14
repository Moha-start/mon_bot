use chrono::{Datelike, Duration, Local, Months, NaiveDateTime, NaiveTime, TimeZone};
use regex::Regex;
use std::sync::OnceLock;

pub fn get_command(texte: &str) -> (String, String) {
    let mut s = texte.to_string();
    s.push(' ');
    match s.find(' ') {
        Some(idx) => {
            let first = s[..idx].to_lowercase();
            let rest = s[idx + 1..].to_string();
            (first, rest)
        }
        None => (s.to_lowercase(), String::new()),
    }
}

pub fn get_entry_title(texte: &str) -> (String, String) {
    match texte.find(',') {
        Some(idx) => (texte[..idx].to_string(), texte[idx + 1..].to_string()),
        None => (texte.to_string(), String::new()),
    }
}

pub fn get_date(texte: &str) -> Result<(NaiveDateTime, String), String> {
    static DATE_RE: OnceLock<Regex> = OnceLock::new();
    let re = DATE_RE.get_or_init(|| {
        Regex::new(r"(\d{1,2}/\d{1,2})(?:/(\d{4}))?(?:\s+(\d{1,2}:\d{1,2}))?").unwrap()
    });

    let caps = re
        .captures(texte)
        .ok_or_else(|| "Format de date invalide. Utilisez au moins JJ/MM".to_string())?;

    let full_match = caps.get(0).unwrap();
    let day_month = caps.get(1).unwrap().as_str();
    let current_year = Local::now().year().to_string();
    let year = caps.get(2).map_or(current_year.as_str(), |m| m.as_str());
    let time = caps.get(3).map_or("23:59", |m| m.as_str());

    let final_str = format!("{day_month}/{year} {time}");
    let date_obj = NaiveDateTime::parse_from_str(&final_str, "%d/%m/%Y %H:%M")
        .map_err(|_| "La date ou l'heure fournie est illogique.".to_string())?;

    let mut reste = texte[full_match.end()..].trim();
    if let Some(stripped) = reste.strip_prefix(',') {
        reste = stripped.trim();
    }

    Ok((date_obj, reste.to_string()))
}

pub fn naive_to_local_ts(dt: NaiveDateTime) -> i64 {
    Local
        .from_local_datetime(&dt)
        .earliest()
        .unwrap_or_else(|| Local.from_utc_datetime(&dt))
        .timestamp()
}

pub fn format_ts_local(ts: i64) -> String {
    match Local.timestamp_opt(ts, 0).single() {
        Some(dt) => dt.format("%d/%m/%Y %H:%M").to_string(),
        None => String::new(),
    }
}

pub fn get_days(ts: i64) -> &'static str {
    const JOURS: [&str; 7] = [
        "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche",
    ];
    let dt = Local
        .timestamp_opt(ts, 0)
        .single()
        .unwrap_or_else(Local::now);
    let idx = dt.weekday().num_days_from_monday() as usize;
    JOURS[idx]
}

pub fn get_commanter(texte: &str) -> String {
    if texte.is_empty() {
        return " ".to_string();
    }
    match texte.find(',') {
        Some(idx) => texte[..idx].to_string(),
        None => texte.to_string(),
    }
}

pub fn est_dans_la_tranche(dt_a_tester: NaiveDateTime) -> bool {
    let h_debut = NaiveTime::from_hms_opt(22, 0, 0).unwrap();
    let h_fin = NaiveTime::from_hms_opt(6, 0, 0).unwrap();
    let t = dt_a_tester.time();
    if h_debut <= h_fin {
        t >= h_debut && t <= h_fin
    } else {
        t >= h_debut || t <= h_fin
    }
}

pub fn clean_past_times(times: Vec<(NaiveDateTime, String)>) -> Vec<(i64, String)> {
    let timestamp_actuel = Local::now().timestamp();
    let mut table = Vec::new();
    for (dt_obj, label) in times {
        let ts = naive_to_local_ts(dt_obj);
        if ts > timestamp_actuel {
            table.push((ts, label));
        }
    }
    table
}

fn sub_months(dt: NaiveDateTime, months: u32) -> NaiveDateTime {
    dt.checked_sub_months(Months::new(months)).unwrap_or(dt)
}

pub fn list_time(time: NaiveDateTime) -> Vec<(i64, String)> {
    let mut times: Vec<(NaiveDateTime, String)> = Vec::new();
    times.push((time, "Now".to_string()));

    for i in 1..=10 {
        times.push((time - Duration::minutes(i), format!("{i} minutes")));
    }

    times.extend([
        (time - Duration::minutes(15), "15 minutes".to_string()),
        (time - Duration::minutes(20), "20 minutes".to_string()),
        (time - Duration::minutes(25), "25 minutes".to_string()),
        (time - Duration::minutes(30), "30 minutes".to_string()),
        (time - Duration::minutes(45), "45 minutes".to_string()),
        (time - Duration::hours(1), "1 Heure".to_string()),
        (time - Duration::minutes(90), "1:30 Heures".to_string()),
    ]);

    for i in 2..=6 {
        times.push((time - Duration::hours(i), format!("{i} Heures")));
    }
    times.push((time - Duration::hours(12), "12 Heures".to_string()));

    let base = if est_dans_la_tranche(time) {
        time - Duration::hours(12)
    } else {
        time
    };

    for i in 1..=6 {
        times.push((base - Duration::days(i), format!("{i} Joures")));
    }
    for i in 1..=4 {
        times.push((base - Duration::weeks(i), format!("{i} Semaines")));
    }
    for i in 1..=3 {
        times.push((sub_months(base, i), format!("{i} Mois")));
    }

    times.reverse();
    clean_past_times(times)
}

pub fn list_times_flags(time: NaiveDateTime, number: i64, flag: char) -> Vec<(i64, String)> {
    let mut times: Vec<(NaiveDateTime, String)> = Vec::new();

    for i in 1..=10 {
        times.push((time - Duration::minutes(i), format!("{i} minutes")));
    }

    times.extend([
        (time - Duration::minutes(15), "15 minutes".to_string()),
        (time - Duration::minutes(20), "20 minutes".to_string()),
        (time - Duration::minutes(25), "25 minutes".to_string()),
        (time - Duration::minutes(30), "30 minutes".to_string()),
        (time - Duration::minutes(45), "45 minutes".to_string()),
        (time - Duration::hours(1), "1 Heure".to_string()),
        (time - Duration::minutes(90), "1:30 Heures".to_string()),
    ]);

    let tranche = est_dans_la_tranche(time);

    match flag {
        'h' => {
            for i in 2..=number {
                times.push((time - Duration::hours(i), format!("{i} Heures")));
            }
        }
        'd' => {
            for i in 2..=6 {
                times.push((time - Duration::hours(i), format!("{i} Heures")));
            }
            times.push((time - Duration::hours(12), "12 Heures".to_string()));
            let base_time = if tranche {
                time - Duration::hours(12)
            } else {
                time
            };
            for i in 2..=number {
                times.push((base_time - Duration::days(i), format!("{i} Jours")));
            }
        }
        'w' => {
            for i in 2..=6 {
                times.push((time - Duration::hours(i), format!("{i} Heures")));
            }
            times.push((time - Duration::hours(12), "12 Heures".to_string()));
            times.push((time - Duration::days(1), "1 Jour".to_string()));
            let base_time = if tranche {
                time - Duration::hours(12)
            } else {
                time
            };
            for i in 2..=number {
                times.push((base_time - Duration::weeks(i), format!("{i} Semaines")));
            }
        }
        'm' => {
            for i in 2..=6 {
                times.push((time - Duration::hours(i), format!("{i} Heures")));
            }
            times.push((time - Duration::hours(12), "12 Heures".to_string()));
            times.push((time - Duration::days(1), "1 Jour".to_string()));
            let base_time = if tranche {
                time - Duration::hours(12)
            } else {
                time
            };
            for i in 2..=number {
                times.push((sub_months(base_time, i as u32), format!("{i} Mois")));
            }
        }
        _ => {}
    }

    clean_past_times(times)
}

pub fn get_number_flag(texte: &str) -> (Option<i64>, String) {
    let trimmed = texte.trim();
    let digit_bytes: usize = trimmed
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .map(char::len_utf8)
        .sum();

    if digit_bytes == 0 {
        return (None, trimmed.to_string());
    }

    let num = trimmed[..digit_bytes].parse::<i64>().ok();
    (num, trimmed[digit_bytes..].to_string())
}

pub fn get_flags(texte: &str) -> (Vec<char>, usize) {
    let trimmed = texte.trim();
    let mut flags = Vec::new();
    let mut index = 0;

    if let Some(rest) = trimmed.strip_prefix('-') {
        index = 1;
        for ch in rest.chars() {
            if ch == ' ' {
                break;
            }
            flags.push(ch.to_ascii_lowercase());
            index += ch.len_utf8();
        }
    }

    (flags, index)
}

pub fn get_list_ids(texte: &str) -> Vec<i32> {
    let mut ids = Vec::new();
    let mut current = String::new();

    for elem in texte.chars() {
        if elem != ' ' && elem != ',' {
            current.push(elem);
        } else if elem == ',' && !current.is_empty() {
            if let Ok(id) = current.parse::<i32>() {
                ids.push(id);
            }
            current.clear();
        }
    }

    if !current.is_empty() {
        if let Ok(id) = current.parse::<i32>() {
            ids.push(id);
        }
    }

    ids
}

pub fn get_elem_id(text: &str) -> Option<(i32, String)> {
    let trimmed = text.trim();
    let mut id_tache = String::new();
    let mut byte_idx = 0;

    for ch in trimmed.chars() {
        if ch.is_alphanumeric() {
            id_tache.push(ch);
            byte_idx += ch.len_utf8();
        } else {
            break;
        }
    }

    // Saute le caractère séparateur (espace), comme `index += 1` en Python
    if let Some(next_ch) = trimmed[byte_idx..].chars().next() {
        byte_idx += next_ch.len_utf8();
    }

    let id = id_tache.parse::<i32>().ok()?;
    let rest = trimmed.get(byte_idx..).unwrap_or("").to_string();
    Some((id, rest))
}