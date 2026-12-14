import discord
from discord.ext import tasks
from datetime import datetime
import psycopg2

import config
from config import log
import bot_utils
from commands import cerveaux

intents = discord.Intents.default()
intents.message_content = True
client = discord.Client(intents=intents)

@tasks.loop(seconds=60)
async def verification_periodique():
    timestamp_actuel = int(datetime.now().timestamp())
    conn = None
    try:
        conn = psycopg2.connect(**config.DB_PARAMS)
        curseur = conn.cursor()
        curseur.execute("SELECT * FROM notification WHERE date_to_send <= %s AND envoye=0", (timestamp_actuel,))
        resultats = curseur.fetchall()
        if resultats:
            for row in resultats:
                notif_id = row[0]
                message_texte = f"{row[3]} expire dans {row[4]}"
                await bot_utils.envoyer_message(f"⏳ RAPPEL : {message_texte}")
                curseur.execute("UPDATE notification SET envoye = 1 WHERE id = %s", (notif_id,))
                conn.commit()
    except Exception as e:
        log(f"Erreur SQL : {e}")
    finally:
        if conn:
            conn.close()

@verification_periodique.before_loop
async def before_verification():
    await client.wait_until_ready()

@client.event
async def on_ready():
    bot_utils.bot_service = client
    log(f"✅ Bot Discord connecté en tant que {client.user} !")
    if not verification_periodique.is_running():
        verification_periodique.start()
    await bot_utils.envoyer_message("🟢 Bot en ligne et prêt à être utilisé !")

@client.event
async def on_message(message: discord.Message):
    if message.author.bot:
        return
    if message.channel.id != config.INITIAL_CHAT_ID:
        return
    await cerveaux(message)

def start():
    log("Démarrage du bot Discord...")
    client.run(config.TOKEN)

if __name__ == "__main__":
    start()