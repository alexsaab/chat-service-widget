(function() {
    'use strict';

    // Configuration
    const script = document.currentScript;
    const SERVER = script ? (script.getAttribute('data-server') || '') : '';
    const WS_PROTOCOL = location.protocol === 'https:' ? 'wss:' : 'ws:';
    const API_URL = SERVER;
    const WS_URL = SERVER.replace(/^https?:/, WS_PROTOCOL);

    // State
    let token = localStorage.getItem('chat_widget_token');
    let user = JSON.parse(localStorage.getItem('chat_widget_user') || 'null');
    let chatId = null;
    let ws = null;
    let isOpen = false;
    let typingTimeout = null;
    let unreadCount = 0;

    // Load CSS
    const link = document.createElement('link');
    link.rel = 'stylesheet';
    link.href = SERVER + '/widget/chat-widget.css';
    document.head.appendChild(link);

    // Build DOM
    const container = document.createElement('div');
    container.className = 'chat-widget-container';
    container.innerHTML = `
        <div class="chat-widget-panel" id="cwPanel">
            <div class="chat-widget-header">
                <div class="chat-widget-header-avatar" id="cwHeaderAvatar">💬</div>
                <div class="chat-widget-header-info">
                    <h3>Чат поддержки</h3>
                    <p id="cwStatus">Мы онлайн</p>
                </div>
            </div>

            <div class="chat-widget-auth" id="cwAuth">
                <h4 id="cwAuthTitle">Войти в чат</h4>
                <div class="chat-widget-auth-error" id="cwAuthError"></div>
                <input type="text" id="cwUsername" placeholder="Имя пользователя" autocomplete="username">
                <input type="password" id="cwPassword" placeholder="Пароль" autocomplete="current-password">
                <input type="text" id="cwDisplayName" placeholder="Отображаемое имя" style="display:none" autocomplete="name">
                <button id="cwAuthBtn">Войти</button>
                <div class="chat-widget-auth-toggle">
                    <span id="cwToggleText">Нет аккаунта?</span>
                    <a id="cwToggleLink">Регистрация</a>
                </div>
            </div>

            <div class="chat-widget-messages" id="cwMessages" style="display:none"></div>
            <div class="chat-widget-typing" id="cwTyping"></div>
            <div class="chat-widget-input" id="cwInput" style="display:none">
                <textarea id="cwTextarea" placeholder="Введите сообщение..." rows="1"></textarea>
                <div class="chat-widget-input-actions">
                    <button class="chat-widget-input-btn attach" id="cwAttachBtn" title="Прикрепить файл">
                        <svg viewBox="0 0 24 24"><path d="M16.5 6v11.5c0 2.21-1.79 4-4 4s-4-1.79-4-4V5c0-1.38 1.12-2.5 2.5-2.5s2.5 1.12 2.5 2.5v10.5c0 .55-.45 1-1 1s-1-.45-1-1V6H10v9.5c0 1.38 1.12 2.5 2.5 2.5s2.5-1.12 2.5-2.5V5c0-2.21-1.79-4-4-4S7 2.79 7 5v12.5c0 3.04 2.46 5.5 5.5 5.5s5.5-2.46 5.5-5.5V6h-1.5z"/></svg>
                    </button>
                    <button class="chat-widget-input-btn send" id="cwSendBtn" title="Отправить">
                        <svg viewBox="0 0 24 24"><path d="M2.01 21L23 12 2.01 3 2 10l15 2-15 2z"/></svg>
                    </button>
                </div>
                <input type="file" class="chat-widget-hidden-file" id="cwFileInput" 
                    accept=".pdf,.docx,.doc,.png,.jpg,.jpeg,.webp">
            </div>
        </div>

        <button class="chat-widget-btn" id="cwBtn">
            <svg viewBox="0 0 24 24"><path d="M20 2H4c-1.1 0-2 .9-2 2v18l4-4h14c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zm0 14H6l-2 2V4h16v12z"/></svg>
            <span class="chat-widget-unread" id="cwUnread">0</span>
        </button>
    `;
    document.body.appendChild(container);

    // Elements
    const panel = document.getElementById('cwPanel');
    const btn = document.getElementById('cwBtn');
    const authSection = document.getElementById('cwAuth');
    const authTitle = document.getElementById('cwAuthTitle');
    const authError = document.getElementById('cwAuthError');
    const usernameInput = document.getElementById('cwUsername');
    const passwordInput = document.getElementById('cwPassword');
    const displayNameInput = document.getElementById('cwDisplayName');
    const authBtn = document.getElementById('cwAuthBtn');
    const toggleText = document.getElementById('cwToggleText');
    const toggleLink = document.getElementById('cwToggleLink');
    const messagesDiv = document.getElementById('cwMessages');
    const typingDiv = document.getElementById('cwTyping');
    const inputDiv = document.getElementById('cwInput');
    const textarea = document.getElementById('cwTextarea');
    const sendBtn = document.getElementById('cwSendBtn');
    const attachBtn = document.getElementById('cwAttachBtn');
    const fileInput = document.getElementById('cwFileInput');
    const unreadBadge = document.getElementById('cwUnread');
    const headerAvatar = document.getElementById('cwHeaderAvatar');

    let isRegisterMode = false;

    // Toggle panel
    btn.addEventListener('click', () => {
        isOpen = !isOpen;
        panel.classList.toggle('open', isOpen);
        btn.classList.toggle('active', isOpen);
        if (isOpen) {
            unreadCount = 0;
            unreadBadge.style.display = 'none';
            if (token && user) {
                showChat();
            }
        }
    });

    // Auth toggle
    toggleLink.addEventListener('click', (e) => {
        e.preventDefault();
        isRegisterMode = !isRegisterMode;
        if (isRegisterMode) {
            authTitle.textContent = 'Регистрация';
            authBtn.textContent = 'Зарегистрироваться';
            toggleText.textContent = 'Уже есть аккаунт?';
            toggleLink.textContent = 'Войти';
            displayNameInput.style.display = 'block';
        } else {
            authTitle.textContent = 'Войти в чат';
            authBtn.textContent = 'Войти';
            toggleText.textContent = 'Нет аккаунта?';
            toggleLink.textContent = 'Регистрация';
            displayNameInput.style.display = 'none';
        }
    });

    // Auth submit
    authBtn.addEventListener('click', async () => {
        const username = usernameInput.value.trim();
        const password = passwordInput.value.trim();
        if (!username || !password) {
            showAuthError('Заполните все поля');
            return;
        }

        authBtn.disabled = true;
        try {
            let url, body;
            if (isRegisterMode) {
                const displayName = displayNameInput.value.trim() || username;
                url = API_URL + '/api/auth/register';
                body = { username, password, display_name: displayName };
            } else {
                url = API_URL + '/api/auth/login';
                body = { username, password };
            }

            const res = await fetch(url, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(body),
            });

            const data = await res.json();
            if (!res.ok) {
                showAuthError(data.error || 'Ошибка авторизации');
                return;
            }

            token = data.token;
            user = data.user;
            localStorage.setItem('chat_widget_token', token);
            localStorage.setItem('chat_widget_user', JSON.stringify(user));
            showChat();
        } catch (e) {
            showAuthError('Ошибка подключения к серверу');
        } finally {
            authBtn.disabled = false;
        }
    });

    // Enter to submit auth
    passwordInput.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') authBtn.click();
    });

    function showAuthError(msg) {
        authError.textContent = msg;
        authError.style.display = 'block';
        setTimeout(() => { authError.style.display = 'none'; }, 4000);
    }

    function showChat() {
        authSection.style.display = 'none';
        messagesDiv.style.display = 'flex';
        inputDiv.style.display = 'flex';
        connectWS();
        createOrLoadChat();
    }

    // WebSocket connection
    function connectWS() {
        if (ws && ws.readyState === WebSocket.OPEN) return;

        ws = new WebSocket(WS_URL + '/ws?token=' + token);

        ws.onopen = () => {
            console.log('[ChatWidget] WebSocket connected');
            if (chatId) {
                ws.send(JSON.stringify({ type: 'join_chat', chat_id: chatId }));
            }
        };

        ws.onmessage = (event) => {
            const msg = JSON.parse(event.data);
            handleWsMessage(msg);
        };

        ws.onclose = () => {
            console.log('[ChatWidget] WebSocket disconnected, reconnecting in 3s...');
            setTimeout(connectWS, 3000);
        };

        ws.onerror = (e) => {
            console.error('[ChatWidget] WebSocket error:', e);
        };
    }

    function handleWsMessage(msg) {
        switch (msg.type) {
            case 'new_message':
                appendMessage(msg);
                if (!isOpen) {
                    unreadCount++;
                    unreadBadge.textContent = unreadCount;
                    unreadBadge.style.display = 'flex';
                }
                break;
            case 'typing':
                if (msg.sender_id !== user.id) {
                    if (msg.is_typing) {
                        typingDiv.textContent = msg.sender_name + ' печатает...';
                        typingDiv.classList.add('visible');
                    } else {
                        typingDiv.classList.remove('visible');
                    }
                }
                break;
            case 'chat_assigned':
                const sysMsg = document.createElement('div');
                sysMsg.className = 'chat-widget-system-msg';
                sysMsg.textContent = 'Оператор ' + msg.operator_name + ' подключился к чату';
                messagesDiv.appendChild(sysMsg);
                scrollToBottom();
                if (msg.operator_avatar) {
                    headerAvatar.innerHTML = '<img src="' + SERVER + msg.operator_avatar + '" alt="">';
                }
                break;
            case 'error':
                console.error('[ChatWidget] Server error:', msg.message);
                break;
        }
    }

    async function createOrLoadChat() {
        try {
            const res = await fetch(API_URL + '/api/chats', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    'Authorization': 'Bearer ' + token,
                },
            });
            const data = await res.json();
            chatId = data.chat_id;

            // Join chat room via WS
            if (ws && ws.readyState === WebSocket.OPEN) {
                ws.send(JSON.stringify({ type: 'join_chat', chat_id: chatId }));
            }

            // Load existing messages
            await loadMessages();
        } catch (e) {
            console.error('[ChatWidget] Failed to create/load chat:', e);
        }
    }

    async function loadMessages() {
        if (!chatId) return;
        try {
            const res = await fetch(API_URL + '/api/chats/' + chatId + '/messages', {
                headers: { 'Authorization': 'Bearer ' + token },
            });
            const messages = await res.json();
            messagesDiv.innerHTML = '';
            messages.forEach(msg => appendMessage(msg));
        } catch (e) {
            console.error('[ChatWidget] Failed to load messages:', e);
        }
    }

    function appendMessage(msg) {
        if (msg.sender_type === 'system') {
            const sysMsg = document.createElement('div');
            sysMsg.className = 'chat-widget-system-msg';
            sysMsg.textContent = msg.content || '';
            messagesDiv.appendChild(sysMsg);
            scrollToBottom();
            return;
        }

        const isSent = msg.sender_id === user.id;
        const div = document.createElement('div');
        div.className = 'chat-widget-msg ' + (isSent ? 'sent' : 'received');

        const initials = (msg.sender_name || '?').charAt(0).toUpperCase();
        const avatarContent = msg.sender_avatar
            ? '<img src="' + SERVER + msg.sender_avatar + '" alt="">'
            : initials;

        let contentHtml = '';
        if (msg.content) {
            contentHtml += '<div>' + escapeHtml(msg.content) + '</div>';
        }
        if (msg.file_url) {
            const ext = (msg.file_name || '').split('.').pop().toLowerCase();
            if (['png', 'jpg', 'jpeg', 'webp'].includes(ext)) {
                contentHtml += '<img class="chat-widget-msg-image" src="' + SERVER + msg.file_url + '" alt="' + escapeHtml(msg.file_name || '') + '">';
            } else {
                contentHtml += '<a class="chat-widget-msg-file" href="' + SERVER + msg.file_url + '" target="_blank">' +
                    '<span class="chat-widget-msg-file-icon">📎</span>' +
                    '<span>' + escapeHtml(msg.file_name || 'File') + '</span></a>';
            }
        }

        const time = msg.created_at ? new Date(msg.created_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) : '';

        div.innerHTML = `
            <div class="chat-widget-msg-avatar">${avatarContent}</div>
            <div>
                <div class="chat-widget-msg-bubble">${contentHtml}</div>
                <div class="chat-widget-msg-time">${time}</div>
            </div>
        `;
        messagesDiv.appendChild(div);
        scrollToBottom();
    }

    function scrollToBottom() {
        requestAnimationFrame(() => {
            messagesDiv.scrollTop = messagesDiv.scrollHeight;
        });
    }

    function escapeHtml(text) {
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    }

    // Send message
    sendBtn.addEventListener('click', sendMessage);
    textarea.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && !e.shiftKey) {
            e.preventDefault();
            sendMessage();
        }
    });

    // Typing indicator
    textarea.addEventListener('input', () => {
        autoResize();
        if (ws && ws.readyState === WebSocket.OPEN && chatId) {
            ws.send(JSON.stringify({ type: 'typing', chat_id: chatId, is_typing: true }));
            clearTimeout(typingTimeout);
            typingTimeout = setTimeout(() => {
                ws.send(JSON.stringify({ type: 'typing', chat_id: chatId, is_typing: false }));
            }, 2000);
        }
    });

    function autoResize() {
        textarea.style.height = 'auto';
        textarea.style.height = Math.min(textarea.scrollHeight, 100) + 'px';
    }

    function sendMessage() {
        const content = textarea.value.trim();
        if (!content || !ws || ws.readyState !== WebSocket.OPEN || !chatId) return;

        ws.send(JSON.stringify({
            type: 'send_message',
            chat_id: chatId,
            content: content,
        }));

        textarea.value = '';
        autoResize();

        // Stop typing indicator
        ws.send(JSON.stringify({ type: 'typing', chat_id: chatId, is_typing: false }));
    }

    // File upload
    attachBtn.addEventListener('click', () => fileInput.click());
    fileInput.addEventListener('change', async () => {
        const file = fileInput.files[0];
        if (!file) return;

        const formData = new FormData();
        formData.append('file', file);

        try {
            const res = await fetch(API_URL + '/api/upload', {
                method: 'POST',
                headers: { 'Authorization': 'Bearer ' + token },
                body: formData,
            });

            if (!res.ok) {
                const err = await res.json();
                alert(err.error || 'Ошибка загрузки файла');
                return;
            }

            const data = await res.json();

            // Send file message via WS
            if (ws && ws.readyState === WebSocket.OPEN && chatId) {
                ws.send(JSON.stringify({
                    type: 'send_message',
                    chat_id: chatId,
                    file_url: data.file_url,
                    file_name: data.file_name,
                }));
            }
        } catch (e) {
            alert('Ошибка загрузки файла');
        }

        fileInput.value = '';
    });

    // Auto-login if token exists
    if (token && user && isOpen) {
        showChat();
    }
})();
