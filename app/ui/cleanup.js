/* global window, document, navigator */

(() => {
  let A = null;
  let running = false;
  let logs = [];

  function init(api) {
    A = api;
    A.$("cleanup-refresh-icon").innerHTML = A.iconSvg("refresh");
    A.$("cleanup-spinner").innerHTML = A.iconSvg("spinner");
    A.$("cleanup-refresh").addEventListener("click", () => load(true));
    A.$("cleanup-close").addEventListener("click", closeModal);
    A.$("cleanup-copy").addEventListener("click", copyLog);
    A.$("cleanup-modal").addEventListener("click", (event) => {
      if (event.target.id === "cleanup-modal" && !running) closeModal();
    });
    document.addEventListener("keydown", (event) => {
      if (
        event.key === "Escape" &&
        !running &&
        !A.$("cleanup-modal").classList.contains("hidden")
      ) {
        closeModal();
      }
    });
    A.listen("cleanup://event", (event) => handleEvent(event.payload));
  }

  function invalidate() {
    if (!A) return;
    A.state.cleanupLoaded = false;
  }

  async function load(refresh) {
    if (!A || A.state.cleanupLoading) return;
    A.state.cleanupLoading = true;
    A.$("cleanup-cards").classList.add("loading");
    A.$("cleanup-refresh").classList.add("spinning");
    A.$("cleanup-refresh").disabled = true;
    A.$("cleanup-status").textContent = A.t("cleanup.loading");
    try {
      const preview = await A.invoke("preview_cleanup");
      A.state.cleanupPreview = preview;
      A.state.cleanupLoaded = true;
      if (refresh) A.toast(A.t("toast.refreshed"));
    } catch (error) {
      A.state.cleanupPreview = null;
      A.state.cleanupLoaded = false;
      A.$("cleanup-status").textContent = `${A.t("cleanup.failed")}: ${A.localize(String(error))}`;
      A.toast(A.t("cleanup.failed"));
    } finally {
      A.state.cleanupLoading = false;
      A.$("cleanup-cards").classList.remove("loading");
      A.$("cleanup-refresh").classList.remove("spinning");
      A.$("cleanup-refresh").disabled = false;
      render();
    }
  }

  function bytesLabel(bytes) {
    return bytes > 0 ? A.formatBytes(bytes) : "0 B";
  }

  function render() {
    if (!A) return;
    const preview = A.state.cleanupPreview;
    const cards = A.$("cleanup-cards");
    cards.replaceChildren();
    if (!preview) {
      A.$("cleanup-summary").textContent = A.t("cleanup.subtitle");
      return;
    }

    const packageCount = (preview.apt_autoremove || []).length;
    const packageSize = (preview.apt_autoremove || []).reduce(
      (sum, item) => sum + (item.size || 0),
      0
    );
    A.$("cleanup-summary").textContent = A.t("cleanup.summary", {
      packages: A.tn("cleanup.packages", packageCount),
      cache: bytesLabel(preview.apt_cache_bytes || 0),
    });

    if (preview.apt_available) {
      cards.append(
        renderCard({
          icon: "box_open",
          title: A.t("cleanup.autoremove"),
          hint: A.t("cleanup.autoremoveHint"),
          badge: A.tn("cleanup.packages", packageCount),
          size: packageSize > 0 ? bytesLabel(packageSize) : "",
          action: "apt_autoremove",
          label: A.t("cleanup.remove"),
          disabled: packageCount === 0,
        })
      );
      cards.append(
        renderCard({
          icon: "trash",
          title: A.t("cleanup.cache"),
          hint: A.t("cleanup.cacheHint"),
          badge: "",
          size: bytesLabel(preview.apt_cache_bytes || 0),
          action: "apt_cache",
          label: A.t("cleanup.clean"),
          disabled: !(preview.apt_cache_bytes > 0),
        })
      );
    }
    if (preview.flatpak_available) {
      cards.append(
        renderCard({
          icon: "package",
          title: A.t("cleanup.flatpak"),
          hint: A.t("cleanup.flatpakHint"),
          badge: "",
          size: "",
          action: "flatpak_unused",
          label: A.t("cleanup.remove"),
          disabled: false,
        })
      );
    }
    A.$("cleanup-status").textContent = A.state.cleanupLoaded ? "" : A.$("cleanup-status").textContent;
  }

  function renderCard(card) {
    const node = A.el("div", "cleanup-card");
    const icon = A.el("div", "cleanup-card-icon");
    icon.innerHTML = A.iconSvg(card.icon);
    const main = A.el("div", "cleanup-card-main");
    const head = A.el("div", "cleanup-card-head");
    head.append(A.el("h3", "", card.title));
    if (card.badge) head.append(A.el("span", "app-badge", card.badge));
    main.append(head, A.el("p", "", card.hint));
    const size = A.el("div", "cleanup-size", card.size || "");
    const button = A.el("button", "btn danger-ghost", card.label);
    button.disabled = card.disabled || running;
    button.addEventListener("click", () => run(card.action, card.title));
    node.append(icon, main, size, button);
    return node;
  }

  function openModal(title) {
    running = true;
    A.state.cleanupRunning = true;
    logs = [];
    A.$("cleanup-sub").textContent = title || A.t("cleanup.running");
    A.$("cleanup-log").textContent = "";
    A.$("cleanup-bar").classList.add("indeterminate");
    A.$("cleanup-bar").style.width = "";
    A.$("cleanup-close").disabled = true;
    A.$("cleanup-copy").disabled = true;
    A.$("cleanup-modal").classList.remove("hidden");
    A.$("cleanup-status").textContent = A.t("cleanup.running");
  }

  function closeModal() {
    if (running) return;
    A.$("cleanup-modal").classList.add("hidden");
  }

  async function run(kind, title) {
    if (!A || running) return;
    openModal(title);
    try {
      await A.invoke("run_cleanup", { kind });
    } catch (error) {
      finish(true, { message: String(error) });
    }
  }

  function handleEvent(event) {
    if (!event || !event.event) return;
    switch (event.event) {
      case "started":
        appendLog(A.t("cleanup.running"));
        break;
      case "indeterminate":
        A.$("cleanup-bar").classList.add("indeterminate");
        A.$("cleanup-bar").style.width = "";
        break;
      case "progress": {
        const percent = Math.max(0, Math.min(100, Number(event.percent) || 0));
        A.$("cleanup-bar").classList.remove("indeterminate");
        A.$("cleanup-bar").style.width = `${percent}%`;
        break;
      }
      case "log":
        appendLog(event.line || "");
        break;
      case "done":
        finish(false, event);
        break;
      case "error":
        finish(true, event);
        break;
      default:
        break;
    }
  }

  function appendLog(line) {
    if (typeof line !== "string" || !line) return;
    logs.push(line);
    if (logs.length > 500) logs.splice(0, logs.length - 500);
    A.$("cleanup-log").textContent = logs.join("\n");
    A.$("cleanup-log").scrollTop = A.$("cleanup-log").scrollHeight;
    A.$("cleanup-copy").disabled = false;
  }

  function finish(error, event) {
    running = false;
    A.state.cleanupRunning = false;
    A.$("cleanup-bar").classList.remove("indeterminate");
    A.$("cleanup-bar").style.width = error ? "0%" : "100%";
    A.$("cleanup-close").disabled = false;
    A.$("cleanup-copy").disabled = logs.length === 0;
    if (error) {
      const message = A.localize(String(event.message || A.t("error.unknown")));
      appendLog(`${A.t("cleanup.failed")}: ${message}`);
      A.$("cleanup-sub").textContent = A.t("cleanup.failed");
      A.toast(A.t("cleanup.failed"));
      render();
      return;
    }
    A.$("cleanup-sub").textContent = A.t("cleanup.done");
    appendLog(A.t("cleanup.done"));
    A.toast(A.t("cleanup.done"));
    A.state.appsLoaded = false;
    A.state.updatesLoaded = false;
    A.state.cleanupLoaded = false;
    window.DropinUpdates?.invalidate();
    load(false);
  }

  async function copyLog() {
    const text = logs.join("\n");
    if (!text) return;
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
      } else {
        const area = document.createElement("textarea");
        area.value = text;
        document.body.append(area);
        area.select();
        document.execCommand("copy");
        area.remove();
      }
      A.toast(A.t("update.copied"));
    } catch (error) {
      A.toast(A.t("update.copyFailed"));
    }
  }

  window.DropinCleanup = { init, load, invalidate };
})();
