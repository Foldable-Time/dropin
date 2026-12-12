/* global window, document, navigator */

(() => {
  let A = null;
  let updating = false;
  let logs = [];

  function init(api) {
    A = api;
    A.$("updates-refresh-icon").innerHTML = A.iconSvg("refresh");
    A.$("update-spinner").innerHTML = A.iconSvg("spinner");

    A.$("updates-refresh").addEventListener("click", () => load(true));
    A.$("updates-all").addEventListener("click", updateAll);
    A.$("update-close").addEventListener("click", closeModal);
    A.$("update-copy").addEventListener("click", copyLog);

    A.$("update-modal").addEventListener("click", (event) => {
      if (event.target.id === "update-modal" && !updating) closeModal();
    });
    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && !updating && !A.$("update-modal").classList.contains("hidden")) {
        closeModal();
      }
    });

    A.listen("update://event", (event) => handleEvent(event.payload));
  }

  function invalidate() {
    if (!A) return;
    A.state.updates = [];
    A.state.updatesLoaded = false;
    setBadge(0);
  }

  async function load(refresh) {
    if (!A || A.state.updatesLoading) return;
    A.state.updatesLoading = true;
    A.$("updates-list").classList.add("loading");
    A.$("updates-refresh").classList.add("spinning");
    A.$("updates-refresh").disabled = true;
    A.$("updates-all").disabled = true;
    A.$("updates-status").textContent = A.t("manage.loading");
    try {
      const updates = await A.invoke("list_updates");
      A.state.updates = Array.isArray(updates) ? updates : [];
      A.state.updatesLoaded = true;
      if (refresh) A.toast(A.t("toast.refreshed"));
    } catch (error) {
      A.state.updates = [];
      A.state.updatesLoaded = false;
      A.$("updates-status").textContent = `${A.t("update.failed")}: ${A.localize(String(error))}`;
      A.toast(A.t("update.failed"));
    } finally {
      A.state.updatesLoading = false;
      A.$("updates-list").classList.remove("loading");
      A.$("updates-refresh").classList.remove("spinning");
      A.$("updates-refresh").disabled = false;
      render();
    }
  }

  function render() {
    if (!A) return;
    const updates = A.state.updates || [];
    const list = A.$("updates-list");
    list.replaceChildren();
    list.classList.toggle("hidden", updates.length === 0);
    A.$("updates-empty").classList.toggle("hidden", updates.length > 0 || A.state.updatesLoading);
    A.$("updates-summary").textContent = A.state.updatesLoading
      ? A.t("manage.loading")
      : A.tn("update.count", updates.length);
    A.$("updates-all").disabled = updating || updates.length === 0;
    A.$("updates-all").classList.toggle("hidden", updates.length === 0);
    setBadge(updates.length);

    const fragment = document.createDocumentFragment();
    for (const update of updates) {
      fragment.append(renderRow(update));
    }
    list.append(fragment);
    if (!A.state.updatesLoading && A.state.updatesLoaded) {
      A.$("updates-status").textContent = "";
    }
  }

  function renderRow(update) {
    const row = A.el("div", "app-row update-row");

    const iconBox = A.el("div", "app-icon");
    if (update.icon) {
      const img = document.createElement("img");
      img.src = update.icon;
      img.alt = "";
      iconBox.append(img);
    } else {
      const letter = Array.from((update.name || update.package || "?").trim())[0] || "?";
      iconBox.append(A.el("span", "app-fallback", letter.toUpperCase()));
    }

    const main = A.el("div", "app-main");
    const title = A.el("div", "app-title");
    title.append(A.el("span", "app-name", update.name || update.package));
    title.append(
      A.el(
        "span",
        `app-badge source-${update.source}`,
        A.appSourceLabel({ source: update.source, scope: update.scope })
      )
    );
    main.append(title);
    const sizeText = update.size > 0 ? A.appSize(update) : "";
    const meta = [update.package, update.origin, sizeText]
      .filter((value) => typeof value === "string" && value.length > 0)
      .join("  ·  ");
    if (meta) main.append(A.el("div", "app-sub", meta));

    const version = A.el("div", "update-version");
    if (update.current_version) {
      version.append(A.el("span", "update-from", update.current_version));
      version.append(A.el("span", "update-arrow", "→"));
    }
    version.append(A.el("span", "update-to", update.new_version));
    main.append(version);

    const size = A.el("div", "app-size", A.appSize(update));
    const button = A.el("button", "btn primary small", A.t("manage.update"));
    button.type = "button";
    button.disabled = updating;
    button.addEventListener("click", (event) => {
      event.stopPropagation();
      updateOne(update);
    });

    row.append(iconBox, main, size, button);
    return row;
  }

  function setBadge(count) {
    const badge = A.$("updates-badge");
    badge.textContent = count > 0 ? String(count) : "";
    badge.classList.toggle("hidden", count === 0);
  }

  function sourceLabel(source) {
    return A.appSourceLabel({ source, scope: "" });
  }

  function openModal(subtitle) {
    updating = true;
    A.state.updating = true;
    logs = [];
    A.$("update-sub").textContent = subtitle || A.t("update.starting");
    A.$("update-log").textContent = "";
    A.$("update-bar").classList.add("indeterminate");
    A.$("update-bar").style.width = "";
    A.$("update-close").disabled = true;
    A.$("update-copy").disabled = true;
    A.$("updates-all").disabled = true;
    A.$("update-modal").classList.remove("hidden");
    A.$("updates-status").textContent = A.t("update.running");
  }

  function closeModal() {
    if (updating) return;
    A.$("update-modal").classList.add("hidden");
    A.$("update-close").disabled = false;
    A.$("update-copy").disabled = logs.length === 0;
  }

  async function updateOne(update) {
    if (!A) return;
    if (A.state.removing || A.state.installing || A.state.updating) {
      A.toast(A.t("toast.updateBusy"));
      return;
    }
    openModal(update.name || update.package);
    try {
      await A.invoke("update_app", { appId: update.id });
    } catch (error) {
      finish(true, { message: String(error) });
    }
  }

  async function updateAll() {
    if (!A) return;
    if (A.state.updating || A.state.removing || A.state.installing) {
      A.toast(A.t("toast.updateBusy"));
      return;
    }
    if (!A.state.updates || A.state.updates.length === 0) return;
    openModal(A.t("update.updateAll"));
    try {
      await A.invoke("update_all");
    } catch (error) {
      finish(true, { message: String(error) });
    }
  }

  function handleEvent(event) {
    if (!event || !event.event) return;
    switch (event.event) {
      case "started":
        appendLog(A.t("update.starting"));
        break;
      case "group":
        A.$("update-sub").textContent = A.t("update.group", {
          source: sourceLabel(event.source),
          count: event.count || 0,
        });
        appendLog(A.$("update-sub").textContent);
        break;
      case "indeterminate":
        A.$("update-bar").classList.add("indeterminate");
        A.$("update-bar").style.width = "";
        break;
      case "progress": {
        const percent = Math.max(0, Math.min(100, Number(event.percent) || 0));
        A.$("update-bar").classList.remove("indeterminate");
        A.$("update-bar").style.width = `${percent}%`;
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
      case "cancelled":
        finish(true, { message: A.t("progress.cancelled") });
        break;
      default:
        break;
    }
  }

  function appendLog(line) {
    if (typeof line !== "string" || !line) return;
    logs.push(line);
    if (logs.length > 500) logs.splice(0, logs.length - 500);
    A.$("update-log").textContent = logs.join("\n");
    A.$("update-log").scrollTop = A.$("update-log").scrollHeight;
    A.$("update-copy").disabled = false;
  }

  function finish(error, event) {
    updating = false;
    A.state.updating = false;
    A.$("update-bar").classList.remove("indeterminate");
    A.$("update-bar").style.width = error ? "0%" : "100%";
    A.$("update-close").disabled = false;
    A.$("update-copy").disabled = logs.length === 0;
    A.$("updates-all").disabled = !A.state.updates || A.state.updates.length === 0;

    if (error) {
      const message = A.localize(String(event.message || A.t("error.unknown")));
      appendLog(`${A.t("update.failed")}: ${message}`);
      A.$("update-sub").textContent = A.t("update.failed");
      A.toast(A.t("update.failed"));
      render();
      return;
    }

    A.$("update-sub").textContent = A.t("update.done");
    appendLog(A.t("update.done"));
    if (event.reboot) appendLog(A.t("update.reboot"));
    A.state.appsLoaded = false;
    A.state.updatesLoaded = false;
    window.DropinCleanup?.invalidate();
    A.toast(A.t("update.done"));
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

  window.DropinUpdates = { init, load, invalidate };
})();
