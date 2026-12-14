import os
from dotenv import load_dotenv

load_dotenv()

LOGS_ACTIFS = True

def log(*args, **kwargs):
    if LOGS_ACTIFS:
        print(*args, **kwargs)

# Discord
TOKEN = os.getenv("DISCORD_TOKEN")
INITIAL_CHAT_ID = int(os.getenv("DISCORD_CHANNEL_ID", "0"))

# Base de données
DB_PARAMS = {
    "dbname": os.getenv("DB_NAME"),
    "user": os.getenv("DB_USER"),
    "password": os.getenv("DB_PASSWORD"),
    "host": os.getenv("DB_HOST"),
    "port": int(os.getenv("DB_PORT"))
}