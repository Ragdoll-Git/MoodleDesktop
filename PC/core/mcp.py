import logging

import requests

from utils.config import config_manager


def get_mcp_context(query: str) -> str:
    """Contexto del servidor MCP, o "" si está deshabilitado o falla."""
    if not config_manager.get("MCP_ENABLED"):
        return ""
    url = config_manager.get("MCP_URL")
    if not url:
        logging.warning("MCP activado pero no hay URL configurada.")
        return ""
    try:
        response = requests.post(url, json={"query": query, "mode": config_manager.get("MCP_MODE", "local")},
                                 headers={"Content-Type": "application/json"}, timeout=5)
        if response.status_code == 200:
            data = response.json()
            return data.get("context", data.get("data", data.get("text", str(data))))
        logging.warning(f"Error servidor MCP. Status: {response.status_code}")
    except Exception as e:
        logging.warning(f"No se pudo conectar al MCP: {e}")
    return ""


def inject_context_if_needed(query: str, use_mcp: bool) -> str:
    context_text = get_mcp_context(query) if use_mcp else ""
    if context_text:
        return f"[CONTEXTO ADICIONAL MCP:\n{context_text}\n]\n\nPREGUNTA DEL USUARIO:\n{query}"
    return query
