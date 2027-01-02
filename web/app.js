// Loads the interpreter and shows the view that app.stout produces.
import init, { interactive, render, render_state, update_state, view_source } from "./stout.js";

const app = document.getElementById("app");
const status = document.getElementById("status");

try {
    const [response] = await Promise.all([fetch("app.stout"), init()]);
    if (!response.ok) {
        throw new Error(`failed to load app.stout: ${response.status}`);
    }
    const source = await response.text();
    if (interactive(source)) {
        const key = `stout:state:${location.pathname}`;
        let state = localStorage.getItem(key) ?? "[]";
        app.innerHTML = render_state(source, state);
        document.getElementById("view-source-code").textContent = view_source(source);
        document.getElementById("view-source").hidden = false;

        function dispatch(action, value) {
            try {
                const next = update_state(source, state, action, value);
                const html = render_state(source, next);
                localStorage.setItem(key, next);
                state = next;
                app.innerHTML = html;
                status.textContent = "";
            } catch (error) {
                status.textContent = `error: ${error.message ?? error}`;
            }
        }

        app.addEventListener("submit", (event) => {
            event.preventDefault();
            const form = event.target;
            if (!(form instanceof HTMLFormElement) || !form.dataset.action) return;
            const input = form.elements.namedItem("value");
            if (!(input instanceof HTMLInputElement)) return;
            const value = input.value.trim();
            if (value) dispatch(form.dataset.action, value);
        });
        app.addEventListener("click", (event) => {
            const button = event.target.closest("button[data-action]");
            if (button && app.contains(button)) {
                dispatch(button.dataset.action, button.dataset.value);
            }
        });
    } else {
        const [seed] = crypto.getRandomValues(new BigUint64Array(1));
        app.innerHTML = render(source, seed);
    }
} catch (error) {
    app.textContent = `error: ${error.message ?? error}`;
}
