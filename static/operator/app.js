(function() {
    'use strict';

    const API_URL = '';
    const WS_PROTOCOL = location.protocol === 'https:' ? 'wss:' : 'ws:';
    const WS_BASE = location.host;

    let token = sessionStorage.getItem('op_token');
    let operator = JSON.parse(sessionStorage.getItem('op_user') || 'null');
    let ws = null;
    let currentChatId = null;
    let chats = [];
    let typingTimeout = null;
    let refreshInterval = null;

    // Elements
    const loginScreen = document.getElementById('loginScreen');
    const loginError = document.getElementById('loginError');
    const loginUsername = document.getElementById('loginUsername');
    const loginPassword = document.getElementById('loginPassword');
    const loginBtn = document.getElementById('loginBtn');
    const dashboard = document.getElementById('dashboard');
    const operatorAvatar = document.getElementById('operatorAvatar');
    const operatorName = document.getElementById('operatorName');
    const chatList = document.getElementById('chatList');
    const searchChats = document.getElementById('searchChats');
    const mainArea = document.getElementById('mainArea');
    const emptyState = document.getElementById('emptyState');
    const chatView = document.getElementById('chatView');
    const chatUserAvatar = document.getElementById('chatUserAvatar');
    const chatUserName = document.getElementById('chatUserName');
    const chatStatusBadge = document.getElementById('chatStatusBadge');
    const closeChatBtn = document.getElementById('closeChatBtn');
    const backBtn = document.getElementById('backBtn');
    const messagesDiv = document.getElementById('messages');
    const typingIndicator = document.getElementById('typingIndicator');
    const messageTextarea = document.getElementById('messageTextarea');
    const sendMsgBtn = document.getElementById('sendMsgBtn');
    const attachFileBtn = document.getElementById('attachFileBtn');
    const fileInputOp = document.getElementById('fileInputOp');

    // Auto-login
    if (token && operator) {
        showDashboard();
    }

    // Login
    loginBtn.addEventListener('click', doLogin);
    loginPassword.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') doLogin();
    });

    async function doLogin() {
        const username = loginUsername.value.trim();
        const password = loginPassword.value.trim();
        if (!username || !password) return showLoginError('Заполните все поля');

        loginBtn.disabled = true;
        try {
            const res = await fetch(API_URL + '/api/auth/operator/login', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ username, password }),
            });
            const data = await res.json();
            if (!res.ok) return showLoginError(data.error || 'Ошибка входа');

            token = data.token;
            operator = data.operator;
            sessionStorage.setItem('op_token', token);
            sessionStorage.setItem('op_user', JSON.stringify(operator));
            showDashboard();
        } catch (e) {
            showLoginError('Ошибка подключения');
        } finally {
            loginBtn.disabled = false;
        }
    }

    function showLoginError(msg) {
        loginError.textContent = msg;
        loginError.style.display = 'block';
        setTimeout(() => loginError.style.display = 'none', 4000);
    }

    function showDashboard() {
        loginScreen.style.display = 'none';
        dashboard.style.display = 'flex';

        operatorName.textContent = operator.display_name || operator.username;
        if (operator.avatar_url) {
            operatorAvatar.innerHTML = '<img src="' + operator.avatar_url + '" alt="">';
        } else {
            operatorAvatar.textContent = (operator.display_name || 'O').charAt(0).toUpperCase();
        }

        connectWS();
        loadChats();
        refreshInterval = setInterval(loadChats, 10000);
    }

    // WebSocket
    function connectWS() {
        if (ws && ws.readyState === WebSocket.OPEN) return;

        ws = new WebSocket(WS_PROTOCOL + '//' + WS_BASE + '/ws?token=' + token);

        ws.onopen = () => {
            console.log('[Operator] WS connected');
            // Re-join all chat rooms
            chats.forEach(c => {
                ws.send(JSON.stringify({ type: 'join_chat', chat_id: c.id }));
            });
        };

        ws.onmessage = (event) => {
            const msg = JSON.parse(event.data);
            handleWsMessage(msg);
        };

        ws.onclose = () => {
            console.log('[Operator] WS disconnected, reconnecting...');
            setTimeout(connectWS, 3000);
        };

        ws.onerror = console.error;
    }

    function handleWsMessage(msg) {
        switch (msg.type) {
            case 'new_message':
                if (msg.chat_id === currentChatId) {
                    appendMessage(msg);
                }
                // Update chat preview
                updateChatPreview(msg.chat_id, msg.content || '📎 Файл');
                break;

            case 'typing':
                if (msg.chat_id === currentChatId && msg.sender_id !== operator.id) {
                    typingIndicator.textContent = msg.is_typing ? msg.sender_name + ' печатает...' : '';
                }
                break;

            case 'chat_assigned':
                loadChats();
                break;

            case 'chat_update':
                loadChats();
                break;

            case 'error':
                console.error('[Operator] Error:', msg.message);
                break;
        }
    }

    // Load chats
    async function loadChats() {
        try {
            const res = await fetch(API_URL + '/api/chats', {
                headers: { 'Authorization': 'Bearer ' + token },
            });
            chats = await res.json();
            renderChatList();

            // Join all chat rooms
            if (ws && ws.readyState === WebSocket.OPEN) {
                chats.forEach(c => {
                    ws.send(JSON.stringify({ type: 'join_chat', chat_id: c.id }));
                });
            }
        } catch (e) {
            console.error('[Operator] Failed to load chats:', e);
        }
    }

    function renderChatList(filter = '') {
        const filtered = filter
            ? chats.filter(c => c.user_name.toLowerCase().includes(filter.toLowerCase()))
            : chats;

        if (filtered.length === 0) {
            chatList.innerHTML = '<div class="chat-list-empty">Нет активных чатов</div>';
            return;
        }

        chatList.innerHTML = filtered.map(c => {
            const initial = (c.user_name || 'U').charAt(0).toUpperCase();
            const avatarHtml = c.user_avatar
                ? '<img src="' + c.user_avatar + '" alt="">'
                : initial;
            const time = c.updated_at
                ? new Date(c.updated_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
                : '';
            const isActive = c.id === currentChatId;
            const preview = c.last_message || 'Новый чат';

            return `
                <div class="chat-list-item ${isActive ? 'active' : ''}" data-chat-id="${c.id}">
                    <div class="avatar">${avatarHtml}</div>
                    <div class="chat-list-item-info">
                        <div class="chat-list-item-name">${escapeHtml(c.user_name)}</div>
                        <div class="chat-list-item-preview">${escapeHtml(preview)}</div>
                    </div>
                    <div class="chat-list-item-time">${time}</div>
                </div>
            `;
        }).join('');

        // Add click listeners
        chatList.querySelectorAll('.chat-list-item').forEach(el => {
            el.addEventListener('click', () => {
                const chatId = el.dataset.chatId;
                openChat(chatId);
            });
        });
    }

    function updateChatPreview(chatId, preview) {
        const chat = chats.find(c => c.id === chatId);
        if (chat) {
            chat.last_message = preview;
            chat.updated_at = new Date().toISOString();
            renderChatList(searchChats.value);
        } else {
            loadChats();
        }
    }

    // Search
    searchChats.addEventListener('input', () => {
        renderChatList(searchChats.value);
    });

    // Open chat
    async function openChat(chatId) {
        currentChatId = chatId;
        const chat = chats.find(c => c.id === chatId);

        emptyState.style.display = 'none';
        chatView.style.display = 'flex';

        if (chat) {
            chatUserName.textContent = chat.user_name || 'Пользователь';
            chatStatusBadge.textContent = chat.status === 'open' ? 'Открыт' : 'Закрыт';

            if (chat.user_avatar) {
                chatUserAvatar.innerHTML = '<img src="' + chat.user_avatar + '" alt="">';
            } else {
                chatUserAvatar.textContent = (chat.user_name || 'U').charAt(0).toUpperCase();
            }
        }

        renderChatList(searchChats.value);

        // Assign self if unassigned
        if (chat && !chat.operator_id) {
            if (ws && ws.readyState === WebSocket.OPEN) {
                ws.send(JSON.stringify({ type: 'assign_operator', chat_id: chatId }));
            }
        }

        // Join room
        if (ws && ws.readyState === WebSocket.OPEN) {
            ws.send(JSON.stringify({ type: 'join_chat', chat_id: chatId }));
        }

        await loadMessages(chatId);
        messageTextarea.focus();
    }

    async function loadMessages(chatId) {
        try {
            const res = await fetch(API_URL + '/api/chats/' + chatId + '/messages', {
                headers: { 'Authorization': 'Bearer ' + token },
            });
            const messages = await res.json();
            messagesDiv.innerHTML = '';
            messages.forEach(msg => appendMessage(msg));
        } catch (e) {
            console.error('[Operator] Failed to load messages:', e);
        }
    }

    function appendMessage(msg) {
        if (msg.sender_type === 'system') {
            const div = document.createElement('div');
            div.className = 'system-msg';
            div.textContent = msg.content || '';
            messagesDiv.appendChild(div);
            scrollToBottom();
            return;
        }

        const isSent = msg.sender_type === 'operator' && msg.sender_id === operator.id;
        const div = document.createElement('div');
        div.className = 'msg ' + (isSent ? 'sent' : 'received');

        const initial = (msg.sender_name || '?').charAt(0).toUpperCase();
        const avatarHtml = msg.sender_avatar
            ? '<img src="' + msg.sender_avatar + '" alt="">'
            : initial;

        let contentHtml = '';
        if (msg.content) {
            contentHtml += '<div>' + escapeHtml(msg.content) + '</div>';
        }
        if (msg.file_url) {
            const ext = (msg.file_name || '').split('.').pop().toLowerCase();
            if (['png', 'jpg', 'jpeg', 'webp'].includes(ext)) {
                contentHtml += '<img class="msg-image" src="' + msg.file_url + '" alt="">';
            } else {
                contentHtml += '<a class="msg-file" href="' + msg.file_url + '" target="_blank">📎 ' +
                    escapeHtml(msg.file_name || 'File') + '</a>';
            }
        }

        const time = msg.created_at
            ? new Date(msg.created_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
            : '';

        div.innerHTML = `
            <div class="avatar">${avatarHtml}</div>
            <div>
                <div class="msg-bubble">${contentHtml}</div>
                <div class="msg-time">${time}</div>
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
        const d = document.createElement('div');
        d.textContent = text;
        return d.innerHTML;
    }

    // Send message
    sendMsgBtn.addEventListener('click', sendMessage);
    messageTextarea.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && !e.shiftKey) {
            e.preventDefault();
            sendMessage();
        }
    });

    // Typing indicator
    messageTextarea.addEventListener('input', () => {
        autoResize();
        if (ws && ws.readyState === WebSocket.OPEN && currentChatId) {
            ws.send(JSON.stringify({ type: 'typing', chat_id: currentChatId, is_typing: true }));
            clearTimeout(typingTimeout);
            typingTimeout = setTimeout(() => {
                ws.send(JSON.stringify({ type: 'typing', chat_id: currentChatId, is_typing: false }));
            }, 2000);
        }
    });

    function autoResize() {
        messageTextarea.style.height = 'auto';
        messageTextarea.style.height = Math.min(messageTextarea.scrollHeight, 120) + 'px';
    }

    function sendMessage() {
        const content = messageTextarea.value.trim();
        if (!content || !ws || ws.readyState !== WebSocket.OPEN || !currentChatId) return;

        ws.send(JSON.stringify({
            type: 'send_message',
            chat_id: currentChatId,
            content: content,
        }));

        messageTextarea.value = '';
        autoResize();
        ws.send(JSON.stringify({ type: 'typing', chat_id: currentChatId, is_typing: false }));
    }

    // File upload
    attachFileBtn.addEventListener('click', () => fileInputOp.click());
    fileInputOp.addEventListener('change', async () => {
        const file = fileInputOp.files[0];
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
                alert(err.error || 'Ошибка загрузки');
                return;
            }

            const data = await res.json();
            if (ws && ws.readyState === WebSocket.OPEN && currentChatId) {
                ws.send(JSON.stringify({
                    type: 'send_message',
                    chat_id: currentChatId,
                    file_url: data.file_url,
                    file_name: data.file_name,
                }));
            }
        } catch (e) {
            alert('Ошибка загрузки файла');
        }
        fileInputOp.value = '';
    });

    // Close chat
    closeChatBtn.addEventListener('click', async () => {
        if (!currentChatId) return;
        if (!confirm('Закрыть этот чат?')) return;

        try {
            await fetch(API_URL + '/api/chats/' + currentChatId + '/close', {
                method: 'POST',
                headers: { 'Authorization': 'Bearer ' + token },
            });
            currentChatId = null;
            chatView.style.display = 'none';
            emptyState.style.display = 'flex';
            loadChats();
        } catch (e) {
            console.error('[Operator] Failed to close chat:', e);
        }
    });

    // Back button (mobile)
    backBtn.addEventListener('click', () => {
        currentChatId = null;
        chatView.style.display = 'none';
        emptyState.style.display = 'flex';
        document.getElementById('sidebar').classList.remove('hidden');
    });
})();
