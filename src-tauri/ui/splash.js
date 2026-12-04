// Shown while the server starts, and again if it fails or stops. The app opens
// this page as index.html#error=<json> to report a failure.
const failure = (() => {
    const match = location.hash.match(/^#error=(.*)$/);
    if (!match) return null;
    // Form-encoded: spaces arrive as '+', and a literal '+' as %2B.
    const text = decodeURIComponent(match[1].replace(/\+/g, ' '));
    try {
        return JSON.parse(text);
    } catch {
        return { message: text };
    }
})();

if (failure) {
    document.getElementById('starting').hidden = true;
    document.getElementById('failed').hidden = false;
    if (failure.title) document.getElementById('title').textContent = failure.title;
    document.getElementById('message').textContent = failure.message;
    document.getElementById('log').textContent = failure.log ?? '';

    if (failure.details) {
        const details = document.getElementById('details');
        details.textContent = failure.details;
        details.hidden = false;
    }
}

document.getElementById('retry').addEventListener('click', async (event) => {
    event.target.disabled = true;
    await window.__TAURI_INTERNALS__.invoke('retry');
});
