// background.js - captura, MCP opcional y consulta a la IA con fallback a Groq.
import { askGroq, askOpenAI, askClaude } from './providers.js';

const GEMINI_URL = "https://generativelanguage.googleapis.com/v1beta/models/";
const GEMINI_MODELS = ["gemini-3.5-flash", "gemini-2.5-flash", "gemini-2.5-flash-lite"];
const PROVIDERS = {
    groq: ['GROQ_API_KEY', 'Groq', askGroq],
    openai: ['OPENAI_API_KEY', 'OpenAI', askOpenAI],
    claude: ['CLAUDE_API_KEY', 'Claude', askClaude],
};

const screenshots = {};
const send = (tabId, message, retries = 5) => chrome.tabs.sendMessage(tabId, message).catch(async () => {
    if (retries > 0) { await new Promise(r => setTimeout(r, 300)); send(tabId, message, retries - 1); }
});
const getKey = async (name) => (await chrome.storage.sync.get([name]))[name];

// Eventos
chrome.runtime.onInstalled.addListener(() => {
    chrome.contextMenus.create({ id: "askGeminiAboutScreen", title: "Preguntar a la IA sobre esta pantalla", contexts: ["page", "selection", "image"] });
});
chrome.contextMenus.onClicked.addListener((info, tab) => { if (info.menuItemId === "askGeminiAboutScreen") start(tab); });
chrome.commands.onCommand.addListener((command) => {
    if (command === "activar-captura") chrome.tabs.query({ active: true, lastFocusedWindow: true }, (tabs) => { if (tabs?.[0]) start(tabs[0]); });
});
chrome.runtime.onMessage.addListener((request, sender, sendResponse) => {
    if (request.action === "sendQuestionToGemini") {
        ask(sender.tab?.id, request.question, request.provider, request.useMcp);
        sendResponse({ status: "processing" });
    }
});

// Inyecta el content script si hace falta y captura la pestaña.
async function start(tab) {
    if (!tab.id || tab.url.startsWith('chrome://') || tab.url.startsWith('edge://')) return;
    try {
        await chrome.tabs.sendMessage(tab.id, { action: "ping" });
        capture(tab.id);
    } catch {
        try {
            await chrome.scripting.executeScript({ target: { tabId: tab.id }, files: ['prompts.js', 'content.js'] });
            setTimeout(() => capture(tab.id), 500);
        } catch (err) { console.error("Falló inyección:", err); }
    }
}

function capture(tabId) {
    chrome.tabs.captureVisibleTab(null, { format: "png" }, (dataUrl) => {
        if (chrome.runtime.lastError || !dataUrl) return send(tabId, { action: "showError", message: "Error captura. Recarga la página." });
        screenshots[tabId] = dataUrl.split(',')[1];
        send(tabId, { action: "showQuestionInput" });
    });
}

// Reintenta ante errores de red, 429 y 5xx.
async function fetchWithRetry(url, options, retries = 2, backoff = 1000) {
    try {
        const r = await fetch(url, options);
        if (r.status === 429 || r.status >= 500) throw new Error(`Server Error ${r.status}`);
        return r;
    } catch (e) {
        if (retries <= 0) throw e;
        await new Promise(r => setTimeout(r, backoff));
        return fetchWithRetry(url, options, retries - 1, backoff * 2);
    }
}

async function mcpContext(question) {
    const { MCP_MODE, MCP_URL } = await chrome.storage.sync.get(['MCP_MODE', 'MCP_URL']);
    if (!MCP_URL) return question;
    try {
        const r = await fetchWithRetry(MCP_URL, {
            method: 'POST', headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ query: question, mode: MCP_MODE || 'local' })
        }, 1);
        if (!r.ok) { console.warn("MCP respondió con error:", r.status); return question; }
        const d = await r.json();
        return `[CONTEXTO ADICIONAL MCP:\n${d.context || d.data || d.text || JSON.stringify(d)}\n]\n\nPREGUNTA DEL USUARIO:\n${question}`;
    } catch (e) { console.warn("Error al contactar MCP:", e); return question; }
}

// Prueba los modelos Gemini en orden. La key va en el header, nunca en la URL.
async function askGemini(question, b64, key) {
    const body = JSON.stringify({ contents: [{ parts: [{ text: question }, { inlineData: { mimeType: "image/png", data: b64 } }] }] });
    for (const model of GEMINI_MODELS) {
        try {
            const r = await fetchWithRetry(`${GEMINI_URL}${model}:generateContent`, {
                method: 'POST', headers: { 'Content-Type': 'application/json', 'x-goog-api-key': key.trim() }, body
            });
            if (!r.ok) continue;
            const res = await r.json();
            return { text: res.candidates?.[0]?.content?.parts?.[0]?.text || "Sin respuesta.", model: `Gemini (${model})` };
        } catch { /* siguiente modelo */ }
    }
    throw new Error("Todos los modelos Gemini fallaron.");
}

async function ask(tabId, question, provider = 'gemini', useMcp = false) {
    const b64 = screenshots[tabId];
    if (!b64) return send(tabId, { action: "showError", message: "Imagen caducada." });
    const done = (r, prefix = '') => { delete screenshots[tabId]; send(tabId, { action: "showSummary", summary: r.text, model: prefix + r.model }); };
    const keepAlive = setInterval(() => chrome.tabs.sendMessage(tabId, { action: "keepAlive" }).catch(() => { }), 20000);

    try {
        if (useMcp) {
            send(tabId, { action: "showLoading", message: "Obteniendo contexto MCP..." });
            question = await mcpContext(question);
            send(tabId, { action: "showLoading", message: "Analizando tu pregunta..." });
        }
        const [keyName, label, fn] = PROVIDERS[provider] || ['GEMINI_API_KEY', 'Gemini', askGemini];
        const key = await getKey(keyName);
        // Sin key de Gemini no hay fallback; sin key de OpenAI/Claude se intenta Groq.
        if (!key) throw Object.assign(new Error(`Falta ${label} API Key.`), { final: provider === 'gemini' });
        done(await fn(question, b64, key));
    } catch (e) {
        console.warn(`Fallo con ${provider}:`, e);
        if (provider === 'groq' || e.final) { send(tabId, { action: "showError", message: e.message }); return; }
        const groqKey = await getKey('GROQ_API_KEY');
        if (!groqKey) { send(tabId, { action: "showError", message: `Error: ${e.message}. (Agrega Groq Key para tener respaldo)` }); return; }
        send(tabId, { action: "showLoading", message: "Proveedor falló. Intentando Groq..." });
        try { done(await askGroq(question, b64, groqKey), 'Fallback: '); }
        catch (e2) { send(tabId, { action: "showError", message: `Fallo total: ${e.message} -> ${e2.message}` }); }
    } finally {
        clearInterval(keepAlive);
    }
}
