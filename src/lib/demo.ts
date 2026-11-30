/**
 * The website's interactive preview (`vite build --mode demo`, served from furrvi.co/launcher-preview/): the interface
 * alone on the browser preview data, with no loading animation and no onboarding. Nothing launches in it.
 */
export const DEMO = import.meta.env.MODE === "demo";
