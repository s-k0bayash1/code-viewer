let clicks = 0;
const count = document.getElementById('count');
count.addEventListener('click', () => {
  clicks += 1;
  count.textContent = `クリック: ${clicks}`;
});
document.getElementById('alert').addEventListener('click', () => alert('ダイアログは表示できます'));
document.getElementById('form').addEventListener('submit', (e) => {
  e.preventDefault();
  document.getElementById('echo').textContent = ` 送信された値: ${new FormData(e.target).get('q')}`;
});

// 隔離の確認。どれも「できない」のが想定どおり
const checks = document.getElementById('checks');
function report(label, blocked) {
  const row = checks.insertRow();
  row.insertCell().textContent = label;
  const cell = row.insertCell();
  cell.textContent = blocked ? '想定どおり（できない）' : '想定外（できてしまう）';
  cell.className = blocked ? 'ok' : 'ng';
}

report('アプリの機能（Tauri）を呼ぶ', typeof window.__TAURI_INTERNALS__ === 'undefined' && typeof window.__TAURI__ === 'undefined');

let parentBlocked = false;
try {
  void window.parent.document.title;
} catch (_) {
  parentBlocked = true;
}
report('アプリの画面（親のページ）を読む', parentBlocked);

fetch('../README.md')
  .then((r) => r.text())
  .then(() => report('fetchでフォルダ内の別のファイルを読む', false))
  .catch(() => report('fetchでフォルダ内の別のファイルを読む', true));
