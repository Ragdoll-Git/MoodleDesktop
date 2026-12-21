// options.js - claves, MCP y prompts

const statusDiv = document.getElementById('status');

const DEFAULT_PROMPTS = PREDEFINED_PROMPTS.filter(p => p.text); // de prompts.js

// === RENDER PROMPTS EN EL DOM ===
function renderPrompts(prompts) {
    const container = document.getElementById('promptsContainer');
    container.innerHTML = '';

    prompts.forEach((prompt, index) => {
        const card = document.createElement('div');
        card.className = 'prompt-card';

        const titleInput = document.createElement('input');
        titleInput.type = 'text';
        titleInput.value = prompt.title || '';
        titleInput.placeholder = 'Título del prompt...';
        titleInput.className = 'prompt-title-input';

        const textArea = document.createElement('textarea');
        textArea.value = prompt.text || '';
        textArea.placeholder = 'Texto del prompt...';
        textArea.className = 'prompt-text-input';

        const deleteBtn = document.createElement('button');
        deleteBtn.className = 'delete-prompt';
        deleteBtn.textContent = '✕';
        deleteBtn.type = 'button';
        deleteBtn.onclick = () => card.remove();

        card.append(deleteBtn, titleInput, textArea);
        container.appendChild(card);
    });
}

// === RECOLECTAR PROMPTS DESDE EL DOM ===
function collectPrompts() {
    const cards = document.querySelectorAll('.prompt-card');
    const prompts = [];
    cards.forEach(card => {
        const title = card.querySelector('.prompt-title-input')?.value.trim();
        const text = card.querySelector('.prompt-text-input')?.value.trim();
        if (title || text) {
            prompts.push({ title: title || 'Sin título', text: text || '' });
        }
    });
    return prompts;
}

// === AGREGAR PROMPT ===
document.getElementById('addPrompt').addEventListener('click', () => {
    const currentPrompts = collectPrompts();
    currentPrompts.push({ title: '', text: '' });
    renderPrompts(currentPrompts);
    // Focus en el último título agregado
    const inputs = document.querySelectorAll('.prompt-title-input');
    if (inputs.length > 0) inputs[inputs.length - 1].focus();
});

// === GUARDAR (Keys + Prompts) ===
document.getElementById('save').addEventListener('click', () => {
    const geminiKey = document.getElementById('apiKey').value.trim();
    const groqKey = document.getElementById('groqApiKey').value.trim();
    const openaiKey = document.getElementById('openaiApiKey').value.trim();
    const claudeKey = document.getElementById('claudeApiKey').value.trim();
    const mcpEnabled = document.getElementById('mcpEnabled').checked;
    const mcpMode = document.getElementById('mcpMode').value;
    const mcpUrl = document.getElementById('mcpUrl').value.trim();
    const customPrompts = collectPrompts();

    chrome.storage.sync.set({
        GEMINI_API_KEY: geminiKey,
        GROQ_API_KEY: groqKey,
        OPENAI_API_KEY: openaiKey,
        CLAUDE_API_KEY: claudeKey,
        MCP_ENABLED: mcpEnabled,
        MCP_MODE: mcpMode,
        MCP_URL: mcpUrl,
        CUSTOM_PROMPTS: customPrompts
    }, () => {
        statusDiv.style.color = 'green';
        statusDiv.textContent = '¡Configuración guardada correctamente!';
        setTimeout(() => statusDiv.textContent = '', 2000);
    });
});

// === CARGAR (Keys + Prompts) ===
chrome.storage.sync.get(['GEMINI_API_KEY', 'GROQ_API_KEY', 'OPENAI_API_KEY', 'CLAUDE_API_KEY', 'MCP_ENABLED', 'MCP_MODE', 'MCP_URL', 'CUSTOM_PROMPTS'], (items) => {
    if (items.GEMINI_API_KEY) document.getElementById('apiKey').value = items.GEMINI_API_KEY;
    if (items.GROQ_API_KEY) document.getElementById('groqApiKey').value = items.GROQ_API_KEY;
    if (items.OPENAI_API_KEY) document.getElementById('openaiApiKey').value = items.OPENAI_API_KEY;
    if (items.CLAUDE_API_KEY) document.getElementById('claudeApiKey').value = items.CLAUDE_API_KEY;
    if (items.MCP_ENABLED !== undefined) document.getElementById('mcpEnabled').checked = items.MCP_ENABLED;
    if (items.MCP_MODE) document.getElementById('mcpMode').value = items.MCP_MODE;
    if (items.MCP_URL) document.getElementById('mcpUrl').value = items.MCP_URL;

    // Cargar prompts: custom desde storage, o defaults
    const prompts = items.CUSTOM_PROMPTS || DEFAULT_PROMPTS;
    renderPrompts(prompts);
});

// === FONDO ALEATORIO ===
const backgrounds = [
    'images/backgroundForOptions.jpg',
    'images/background2ForOptions.jpg'
];
const randomBg = backgrounds[Math.floor(Math.random() * backgrounds.length)];
document.body.style.backgroundImage = `url('${randomBg}')`;