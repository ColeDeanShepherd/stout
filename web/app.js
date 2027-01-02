// Loads the interpreter and shows the view that app.stout produces.
import init, { render } from "./stout.js";

const app = document.getElementById("app");

try {
    const [response] = await Promise.all([fetch("app.stout"), init()]);
    if (!response.ok) {
        throw new Error(`failed to load app.stout: ${response.status}`);
    }
    const [seed] = crypto.getRandomValues(new BigUint64Array(1));
    // The interpreter escapes all text in the HTML it returns.
    app.innerHTML = render(await response.text(), seed);
} catch (error) {
    app.textContent = `error: ${error.message ?? error}`;
}
