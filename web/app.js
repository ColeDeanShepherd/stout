// Loads the interpreter and shows the view that app.stout produces.
import init, { interactive, render, render_state, replace_view_source, update_state, view_source } from "./stout.js";

const app = document.getElementById("app");
const status = document.getElementById("status");

try {
    const [response] = await Promise.all([fetch("app.stout"), init()]);
    if (!response.ok) {
        throw new Error(`failed to load app.stout: ${response.status}`);
    }
    const defaultSource = await response.text();
    if (interactive(defaultSource)) {
        const key = `stout:state:${location.pathname}`;
        const viewKey = `stout:view:${location.pathname}`;
        let state = localStorage.getItem(key) ?? "[]";
        const details = document.getElementById("view-source");
        const editor = document.getElementById("view-editor");
        const input = document.getElementById("view-source-code");
        const viewError = document.getElementById("view-error");
        const defaultView = view_source(defaultSource);
        const savedView = localStorage.getItem(viewKey);
        let source = defaultSource;
        let activeView = defaultView;
        app.innerHTML = render_state(source, state);
        if (savedView !== null) {
            try {
                const candidate = replace_view_source(defaultSource, savedView);
                const html = render_state(candidate, state);
                source = candidate;
                activeView = savedView;
                app.innerHTML = html;
            } catch (error) {
                viewError.textContent = `Saved code could not be loaded: ${error.message ?? error}`;
                details.open = true;
            }
        }
        input.value = savedView ?? defaultView;
        details.hidden = false;

        editor.addEventListener("submit", (event) => {
            event.preventDefault();
            try {
                const candidate = replace_view_source(defaultSource, input.value);
                const html = render_state(candidate, state);
                localStorage.setItem(viewKey, input.value);
                source = candidate;
                activeView = input.value;
                app.innerHTML = html;
                viewError.textContent = "";
            } catch (error) {
                viewError.textContent = `error: ${error.message ?? error}`;
            }
        });

        document.getElementById("view-cancel").addEventListener("click", () => {
            input.value = activeView;
            viewError.textContent = "";
            details.open = false;
        });

        document.getElementById("view-revert").addEventListener("click", () => {
            try {
                const html = render_state(defaultSource, state);
                localStorage.removeItem(viewKey);
                source = defaultSource;
                activeView = defaultView;
                input.value = defaultView;
                app.innerHTML = html;
                viewError.textContent = "";
            } catch (error) {
                viewError.textContent = `error: ${error.message ?? error}`;
            }
        });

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
        app.innerHTML = render(defaultSource, seed);
    }
} catch (error) {
    app.textContent = `error: ${error.message ?? error}`;
}
