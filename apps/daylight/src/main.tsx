import React from "react";
import ReactDOM from "react-dom/client";
import { BrowserRouter } from "react-router-dom";
import "./styles/fonts.css";
import "@daylight/ui/base.css";
import "@daylight/ui/styles.css";
import "./styles/app.css";
import { App } from "./App";
import { BackendProvider, selectBackend } from "./backend";

const backend = selectBackend();

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <BackendProvider backend={backend}>
      <BrowserRouter>
        <App />
      </BrowserRouter>
    </BackendProvider>
  </React.StrictMode>,
);
