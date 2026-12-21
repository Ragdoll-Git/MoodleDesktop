// providers.js - Groq, OpenAI y Claude. Cada función devuelve { text, model } o lanza Error.
const clean = (k) => k.replace(/[^\x00-\x7F]/g, '').trim();

async function post(url, headers, body, label) {
    const r = await fetch(url, { method: 'POST', headers: { 'Content-Type': 'application/json', ...headers }, body: JSON.stringify(body) });
    const data = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(data.error?.message || `${label} Error ${data.error?.code || r.status}`);
    return data;
}

// Groq y OpenAI usan el mismo formato (chat/completions).
async function chat(url, apiKey, model, label, extra, question, b64) {
    const data = await post(url, { Authorization: `Bearer ${clean(apiKey)}` }, {
        model, ...extra,
        messages: [{ role: 'user', content: [
            { type: 'text', text: question },
            { type: 'image_url', image_url: { url: `data:image/png;base64,${b64}` } }
        ] }]
    }, label);
    const text = data.choices?.[0]?.message?.content;
    if (!text) throw new Error(`Respuesta vacía de ${label}`);
    return { text, model: `${label} (${model})` };
}

export const askGroq = (q, b64, key) =>
    chat('https://api.groq.com/openai/v1/chat/completions', key, 'qwen/qwen3.8-27b', 'Groq', { temperature: 0.27, max_tokens: 4000 }, q, b64);

// gpt-5 es un modelo de razonamiento: no acepta temperature ni max_tokens.
export const askOpenAI = (q, b64, key) =>
    chat('https://api.openai.com/v1/chat/completions', key, 'gpt-5', 'OpenAI', { max_completion_tokens: 4000 }, q, b64);

export async function askClaude(question, b64, apiKey) {
    const model = 'claude-sonnet-5-5';
    const data = await post('https://api.anthropic.com/v1/messages', {
        'x-api-key': clean(apiKey),
        'anthropic-version': '2023-06-01',
        'anthropic-dangerous-direct-browser-access': 'true'
    }, {
        model, max_tokens: 4000,
        messages: [{ role: 'user', content: [
            { type: 'image', source: { type: 'base64', media_type: 'image/png', data: b64 } },
            { type: 'text', text: question }
        ] }]
    }, 'Claude');
    const text = data.content?.find((b) => b.type === 'text')?.text;
    if (!text) throw new Error('Respuesta vacía de Claude');
    return { text, model: `Claude (${model})` };
}
