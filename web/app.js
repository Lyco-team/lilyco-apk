const byId = id => document.getElementById(id);

async function api(path, options = {}) {
  const res = await fetch(path, options);
  const text = await res.text();
  const data = text ? JSON.parse(text) : null;
  if (!res.ok) throw new Error(data?.message || `HTTP ${res.status}`);
  return data;
}

function showNotice(msg) {
  const el = byId("notice");
  el.hidden = !msg;
  el.textContent = msg || "";
}

async function loadInfo() {
  const badge = byId("status-badge");
  try {
    const info = await api("/api/info");
    byId("app-title").textContent = info.app;
    byId("rt-platform").textContent = info.platform;
    byId("rt-arch").textContent = info.arch;
    byId("rt-nostd").textContent = info.no_std_core ? "已启用" : "未启用";
    badge.textContent = "Rust 已连接";
    badge.className = "badge ok";
  } catch (err) {
    badge.textContent = "连接失败";
    badge.className = "badge bad";
    showNotice(err.message);
  }
}

async function loadNotes() {
  const list = byId("note-list");
  const notes = await api("/api/notes");
  list.replaceChildren();
  if (!notes.length) {
    const empty = document.createElement("li");
    empty.className = "note-item";
    empty.textContent = "暂无笔记，添加一条试试持久化到 Android filesDir。";
    list.append(empty);
    return;
  }
  for (const n of notes) {
    const li = document.createElement("li");
    li.className = "note-item";
    const left = document.createElement("div");
    const strong = document.createElement("strong");
    strong.textContent = `#${n.id} ${n.title}`;
    const small = document.createElement("small");
    small.textContent = n.body || "（无正文）";
    left.append(strong, small);
    const del = document.createElement("button");
    del.type = "button";
    del.className = "btn danger";
    del.textContent = "删除";
    del.addEventListener("click", async () => {
      try {
        await api(`/api/notes/${n.id}`, { method: "DELETE" });
        await loadNotes();
      } catch (err) {
        showNotice(err.message);
      }
    });
    li.append(left, del);
    list.append(li);
  }
}

async function loadOpenApi() {
  try {
    const spec = await api("/openapi.json");
    byId("openapi-out").textContent = JSON.stringify(spec, null, 2);
  } catch (err) {
    byId("openapi-out").textContent = err.message;
  }
}

byId("theme-btn").addEventListener("click", () => {
  const root = document.documentElement;
  root.dataset.theme = root.dataset.theme === "dark" ? "light" : "dark";
});

byId("note-form").addEventListener("submit", async event => {
  event.preventDefault();
  showNotice("");
  const title = byId("note-title").value.trim();
  const body = byId("note-body").value.trim();
  try {
    await api("/api/notes", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ title, body }),
    });
    byId("note-title").value = "";
    byId("note-body").value = "";
    await loadNotes();
  } catch (err) {
    showNotice(err.message);
  }
});

byId("echo-form").addEventListener("submit", async event => {
  event.preventDefault();
  const out = byId("echo-out");
  try {
    const resp = await api("/api/echo", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ message: byId("echo-input").value }),
    });
    out.hidden = false;
    out.textContent = JSON.stringify(resp, null, 2);
  } catch (err) {
    out.hidden = false;
    out.textContent = err.message;
  }
});

void loadInfo();
void loadNotes();
void loadOpenApi();
