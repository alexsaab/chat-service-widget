# Chat Service — Rust + WebSockets + PostgreSQL

Чат-сервис для внедрения на сторонние сайты. Операторы общаются с посетителями через WebSocket в реальном времени.

> Chat service for embedding on third-party websites. Operators communicate with visitors via WebSocket in real-time.

---

## 🇷🇺 Инструкция (Русский)

### Возможности

- 💬 Чат между пользователями и операторами в реальном времени
- ⌨️ Индикатор набора текста (оператор видит, что печатает пользователь)
- 📎 Загрузка файлов: PDF, DOCX, DOC, PNG, JPG, JPEG, WEBP
- 🖼️ Аватары для пользователей и операторов
- 🔐 Авторизация через логин/пароль + JWT
- 🤖 Автоматическое назначение оператора
- 📜 История чатов в PostgreSQL
- 🧩 Простое внедрение через JS-скрипт

### Быстрый старт

1. **Клонируйте репозиторий и скопируйте `.env`:**

```bash
cp .env.example .env
```

2. **Отредактируйте `.env`** — обязательно измените `JWT_SECRET`:

```env
JWT_SECRET=ваш-секретный-ключ
```

3. **Запустите через Docker Compose:**

```bash
docker-compose up -d --build
```

4. **Сервис будет доступен:**
   - Панель оператора: `http://localhost:8080/operator/`
   - WebSocket: `ws://localhost:8080/ws`
   - API: `http://localhost:8080/api/`

5. **Вход для оператора:**
   - Логин: `admin`
   - Пароль: `admin123`

### Внедрение виджета на сайт

Добавьте этот скрипт перед закрывающим тегом `</body>` на любой странице вашего сайта:

```html
<script src="https://ваш-домен.ru/widget/chat-widget.js" data-server="https://ваш-домен.ru"></script>
```

**Пример:**
```html
<!DOCTYPE html>
<html>
<head><title>Мой сайт</title></head>
<body>
    <h1>Мой сайт</h1>
    <!-- Виджет чата -->
    <script src="https://chat.example.com/widget/chat-widget.js" data-server="https://chat.example.com"></script>
</body>
</html>
```

### API эндпоинты

| Метод | URL | Описание |
|-------|-----|----------|
| POST | `/api/auth/register` | Регистрация пользователя |
| POST | `/api/auth/login` | Вход пользователя |
| POST | `/api/auth/operator/login` | Вход оператора |
| PUT | `/api/auth/avatar` | Обновление аватара |
| GET | `/api/chats` | Список чатов |
| POST | `/api/chats` | Создать чат |
| GET | `/api/chats/{id}/messages` | Сообщения чата |
| POST | `/api/chats/{id}/close` | Закрыть чат |
| POST | `/api/upload` | Загрузка файла |
| GET | `/ws?token=...` | WebSocket подключение |

---

## 🇬🇧 Instructions (English)

### Features

- 💬 Real-time chat between users and operators
- ⌨️ Typing indicator (operators see what users type)
- 📎 File uploads: PDF, DOCX, DOC, PNG, JPG, JPEG, WEBP
- 🖼️ Avatars for users and operators
- 🔐 Login/password authentication with JWT
- 🤖 Automatic operator assignment
- 📜 Chat history stored in PostgreSQL
- 🧩 Easy embedding via JS script

### Quick Start

1. **Clone the repo and copy `.env`:**

```bash
cp .env.example .env
```

2. **Edit `.env`** — make sure to change `JWT_SECRET`:

```env
JWT_SECRET=your-secret-key
```

3. **Run with Docker Compose:**

```bash
docker-compose up -d --build
```

4. **Access points:**
   - Operator dashboard: `http://localhost:8080/operator/`
   - WebSocket: `ws://localhost:8080/ws`
   - API: `http://localhost:8080/api/`

5. **Default operator credentials:**
   - Username: `admin`
   - Password: `admin123`

### Embedding the Widget

Add this script before the closing `</body>` tag on any page of your website:

```html
<script src="https://your-domain.com/widget/chat-widget.js" data-server="https://your-domain.com"></script>
```

**Example:**
```html
<!DOCTYPE html>
<html>
<head><title>My Website</title></head>
<body>
    <h1>My Website</h1>
    <!-- Chat Widget -->
    <script src="https://chat.example.com/widget/chat-widget.js" data-server="https://chat.example.com"></script>
</body>
</html>
```

### API Endpoints

| Method | URL | Description |
|--------|-----|-------------|
| POST | `/api/auth/register` | Register user |
| POST | `/api/auth/login` | User login |
| POST | `/api/auth/operator/login` | Operator login |
| PUT | `/api/auth/avatar` | Update avatar |
| GET | `/api/chats` | List chats |
| POST | `/api/chats` | Create chat |
| GET | `/api/chats/{id}/messages` | Chat messages |
| POST | `/api/chats/{id}/close` | Close chat |
| POST | `/api/upload` | Upload file |
| GET | `/ws?token=...` | WebSocket connection |

### WebSocket Protocol

Messages are JSON objects with a `type` field:

**Client → Server:**
```json
{"type": "send_message", "chat_id": "uuid", "content": "Hello!"}
{"type": "typing", "chat_id": "uuid", "is_typing": true}
{"type": "join_chat", "chat_id": "uuid"}
```

**Server → Client:**
```json
{"type": "new_message", "id": "uuid", "chat_id": "uuid", "sender_name": "User", "content": "Hello!"}
{"type": "typing", "chat_id": "uuid", "sender_name": "User", "is_typing": true}
{"type": "chat_assigned", "chat_id": "uuid", "operator_name": "Admin"}
```

---

## Tech Stack

- **Backend:** Rust (Actix-Web, SQLx, actix-ws)
- **Database:** PostgreSQL 16
- **Cache:** Redis 7
- **Frontend:** Vanilla JavaScript
- **Deployment:** Docker Compose

## License

MIT
