import config
from config import log

# Variables globales pour l'état du bot
bot_service = None
CHAT_ID = config.INITIAL_CHAT_ID

async def envoyer_message(message: str):
    """Envoie un message sur le salon Discord configuré."""
    if bot_service is None:
        log("⚠️ Erreur : Le bot n'est pas encore prêt pour envoyer des messages.")
        return
    try:
        channel = bot_service.get_channel(CHAT_ID)
        if channel is None:
            channel = await bot_service.fetch_channel(CHAT_ID)

        for i in range(0, len(message), 1900):
            await channel.send(message[i:i + 1900])

        log(f"📤 Message envoyé : {message}")
    except Exception as e:
        log(f"❌ Erreur Discord lors de l'envoi : {e}")