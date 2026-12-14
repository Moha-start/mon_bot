use std::env;
use std::sync::OnceLock;

pub const LOGS_ACTIFS: bool = true;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub discord_token: String,
    pub initial_chat_id: u64,
    pub db_name: String,
    pub db_user: String,
    pub db_password: String,
    pub db_host: String,
    pub db_port: u16,
}

static CONFIG: OnceLock<AppConfig> = OnceLock::new();

pub fn init_config() -> &'static AppConfig {
    CONFIG.get_or_init(|| {
        dotenvy::dotenv().ok();

        let discord_token = env::var("DISCORD_TOKEN").expect("DISCORD_TOKEN manquant dans .env");
        let initial_chat_id = env::var("DISCORD_CHANNEL_ID")
            .unwrap_or_else(|_| "0".to_string())
            .parse::<u64>()
            .expect("DISCORD_CHANNEL_ID invalide");

        let db_name = env::var("DB_NAME").expect("DB_NAME manquant dans .env");
        let db_user = env::var("DB_USER").expect("DB_USER manquant dans .env");
        let db_password = env::var("DB_PASSWORD").expect("DB_PASSWORD manquant dans .env");
        let db_host = env::var("DB_HOST").expect("DB_HOST manquant dans .env");
        let db_port = env::var("DB_PORT")
            .expect("DB_PORT manquant dans .env")
            .parse::<u16>()
            .expect("DB_PORT invalide");

        AppConfig {
            discord_token,
            initial_chat_id,
            db_name,
            db_user,
            db_password,
            db_host,
            db_port,
        }
    })
}

pub fn get() -> &'static AppConfig {
    init_config()
}

pub fn log(msg: impl AsRef<str>) {
    if LOGS_ACTIFS {
        println!("{}", msg.as_ref());
    }
}