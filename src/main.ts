// Fonts
import "@fontsource/poppins/400";
import "@fontsource/poppins/600";
import "@fontsource/poppins/700";
import "@fontsource/poppins/900";
// Styles
import "./style.css";

import { createApp } from "vue";
// Routing
import { createRouter, createWebHashHistory } from "vue-router";
import { handleHotUpdate, routes } from "vue-router/auto-routes";

import App from "./App.vue";

// Automatic routing.
const router = createRouter({
  history: createWebHashHistory(),
  routes
});

// HMR for page navigation.
if (import.meta.hot) {
  handleHotUpdate(router);
}

const app = createApp(App);

app.use(router);

app.mount("#app");
