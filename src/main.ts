import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "@/App.vue";
import { router } from "@/app/router";
import { applyReducedMotion } from "@/app/preferences";
import "@/styles/global.css";

// 首帧前应用界面偏好，避免开关状态与画面不一致
applyReducedMotion();

const app = createApp(App);

app.use(createPinia());
app.use(router);

// 未捕获异常统一记录，避免白屏且无痕
app.config.errorHandler = (error, _instance, info) => {
  console.error(`[FrameDeck] 未捕获的界面异常 (${info})`, error);
};

app.mount("#app");
