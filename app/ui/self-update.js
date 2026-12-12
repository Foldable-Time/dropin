/* global window, document */

(() => {
  let A = null;
  let info = null;
  let version = "";
  let checking = false;
  let running = false;
  let logs = [];

  function init(api) {
    A = api;
    A.$("self-update-spinner").innerHTML = A.iconSvg("spinner");
    A.$("self-update-check").addEventListener("click", () => check(true));
    A.$("self-update-dismiss").addEventListener("click", () => {
      A.$("self-update-banner").classList.add("hidden");
    });
    A.$("self-update-notes").addEventListener("click", () => {
      if (info?.url) A.invoke("open_url", { url: info.url }).catch(() => {});
    });
    A.$("self-update-install").addEventListener("click", () => {
      if (info?.installable) startInstall();
    });
    A.$("self-update-copy").addEventListener("click", copyLog);
    A.$("self-update-close").addEventListener("click", closeModal);
    A.$("self-update-restart").addEventListener("click", () => {
      A.invoke("restart_dropin").catch(() => {});
    });
    A.$("self-update-modal").addEventListener("click", (event) => {
      if (event.target.id === "self-update-modal" && !running) closeModal();
    });
    document.addEventListener("keydown", (event) => {
      if (
        event.key === "Escape" &&
        !running &&
        !A.$("self-update-modal").classList.contains("hidden")
      ) {
        closeModal();
      }
    });
    A.listen("self-update://event", (event) => handleEvent(event.payload));

    A.invoke("dropin_version")
      .then((value) => {
        version = String(value || "");
        renderCheckButton();
      })
      .catch(() => {});
  }

  function renderCheckButton() {
    if (!A) return;
    const label = version
      ? A.t("selfUpdate.checkNamed", { version })
      : A.t("selfUpdate.check");
    A.$("self-update-check").textContent = checking
      ? A.t("selfUpdate.checking")
      : label;
  }

  async function startup(options = {}) {
    if (!A) return;
    if (!version) {
      try {
        version = String((await A.invoke("dropin_version")) || "");
      } catch (error) {
        version = "";
      }
    }
    renderCheckButton();
    await check(false);
    if (options.autoInstall && info?.installable) startInstall();
  }

  async function check(manual) {
    if (!A || checking) return;
    checking = true;
    renderCheckButton();
    try {
      const update = await A.invoke("check_dropin_update");
      if (update) {
        info = update;
        showBanner(update);
      } else if (manual) {
        A.toast(
          version
            ? A.t("selfUpdate.upToDate", { version })
            : A.t("selfUpdate.upToDateShort")
        );
      }
    } catch (error) {
      if (manual) {
        A.toast(A.localize(String(error)));
      }
    } finally {
      checking = false;
      renderCheckButton();
    }
  }

  function showBanner(update) {
    info = update;
    A.$("self-update-title").textContent = A.t("selfUpdate.available", {
      version: update.latest,
    });
    A.$("self-update-detail").textContent = update.installable
      ? A.t("selfUpdate.current", { version: update.current })
      : A.t("selfUpdate.manual");
    A.$("self-update-install").classList.toggle("hidden", !update.installable);
    A.$("self-update-notes").classList.remove("hidden");
    A.$("self-update-banner").classList.remove("hidden");
  }

  function startInstall() {
    if (!A || running) return;
    running = true;
    logs = [];
    A.$("self-update-log").textContent = "";
    A.$("self-update-modal-sub").textContent = A.t("selfUpdate.downloading");
    A.$("self-update-restart").classList.add("hidden");
    A.$("self-update-close").classList.add("hidden");
    A.$("self-update-copy").classList.add("hidden");
    A.$("self-update-orb").classList.remove("done");
    A.$("self-update-spinner").innerHTML = A.iconSvg("spinner");
    A.$("self-update-modal").classList.remove("hidden");
    A.invoke("install_dropin_update").catch((error) => {
      appendLog(A.localize(String(error)));
      finish(false);
    });
  }

  function handleEvent(payload) {
    if (!payload) return;
    switch (payload.event) {
      case "phase":
        if (payload.phase === "download") {
          A.$("self-update-modal-sub").textContent = A.t("selfUpdate.downloading");
        } else if (payload.phase === "install") {
          A.$("self-update-modal-sub").textContent = A.t("selfUpdate.installingPhase");
        }
        break;
      case "log":
        if (payload.line) appendLog(payload.line);
        break;
      case "done":
        A.$("self-update-modal-sub").textContent = A.t("selfUpdate.done", {
          version: payload.version || info?.latest || "",
        });
        finish(true);
        break;
      case "error":
        appendLog(A.localize(String(payload.message || "")));
        A.$("self-update-modal-sub").textContent = A.t("selfUpdate.failed");
        finish(false);
        break;
      default:
        break;
    }
  }

  function appendLog(line) {
    logs.push(line);
    const node = A.$("self-update-log");
    node.textContent = logs.join("\n");
    node.scrollTop = node.scrollHeight;
  }

  function finish(ok) {
    running = false;
    A.$("self-update-orb").classList.add("done");
    A.$("self-update-spinner").innerHTML = A.iconSvg(ok ? "check" : "info");
    A.$("self-update-copy").classList.toggle("hidden", logs.length === 0);
    A.$("self-update-close").classList.remove("hidden");
    A.$("self-update-restart").classList.toggle("hidden", !ok);
    if (ok) {
      A.$("self-update-banner").classList.add("hidden");
    }
  }

  function closeModal() {
    if (running) return;
    A.$("self-update-modal").classList.add("hidden");
  }

  function copyLog() {
    if (!A || logs.length === 0) return;
    navigator.clipboard
      .writeText(logs.join("\n"))
      .then(() => A.toast(A.t("update.copied")))
      .catch(() => A.toast(A.t("update.copyFailed")));
  }

  window.DropinSelfUpdate = { init, startup, check, invalidate: () => {} };
})();
