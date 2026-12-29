import { createApp } from "vue";
import App from "./App.vue";
import "./style.css";
const app = createApp(App);
app.config.errorHandler = (err, instance) => {
  (app._instance?.exposed?.fail || console.error)(err);
};
app.mount("#app");
