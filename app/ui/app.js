/* global window, document */

(() => {
  const tauri = window.__TAURI__;
  if (!tauri) {
    document.body.textContent = window.DropinI18n.t("app.webviewOnly");
    return;
  }

  const { invoke } = tauri.core;
  const { listen } = tauri.event;
  const { t, tn, setLocale } = window.DropinI18n;

  const $ = (id) => document.getElementById(id);

  const ICONS = {
    check: {
      vb: "0 0 448 512",
      d: "M438.6 105.4c12.5 12.5 12.5 32.8 0 45.3l-256 256c-12.5 12.5-32.8 12.5-45.3 0l-128-128c-12.5-12.5-12.5-32.8 0-45.3s32.8-12.5 45.3 0L160 338.7 393.4 105.4c12.5-12.5 32.8-12.5 45.3 0z",
    },
    warn: {
      vb: "0 0 128 512",
      d: "M96 64c0-17.7-14.3-32-32-32S32 46.3 32 64l0 256c0 17.7 14.3 32 32 32s32-14.3 32-32L96 64zM64 480a40 40 0 1 0 0-80 40 40 0 1 0 0 80z",
    },
    info: {
      vb: "0 0 192 512",
      d: "M48 80a48 48 0 1 1 96 0A48 48 0 1 1 48 80zM0 224c0-17.7 14.3-32 32-32l64 0c17.7 0 32 14.3 32 32l0 224 32 0c17.7 0 32 14.3 32 32s-14.3 32-32 32L32 512c-17.7 0-32-14.3-32-32s14.3-32 32-32l32 0 0-192-32 0c-17.7 0-32-14.3-32-32z",
    },
    error: {
      vb: "0 0 384 512",
      d: "M342.6 150.6c12.5-12.5 12.5-32.8 0-45.3s-32.8-12.5-45.3 0L192 210.7 86.6 105.4c-12.5-12.5-32.8-12.5-45.3 0s-12.5 32.8 0 45.3L146.7 256 41.4 361.4c-12.5 12.5-12.5 32.8 0 45.3s32.8 12.5 45.3 0L192 301.3 297.4 406.6c12.5 12.5 32.8 12.5 45.3 0s12.5-32.8 0-45.3L237.3 256 342.6 150.6z",
    },
    refresh: {
      vb: "0 0 512 512",
      d: "M463.5 224l8.5 0c13.3 0 24-10.7 24-24l0-128c0-9.7-5.8-18.5-14.8-22.2s-19.3-1.7-26.2 5.2L413.4 96.6c-87.6-86.5-228.7-86.2-315.8 1c-87.5 87.5-87.5 229.3 0 316.8s229.3 87.5 316.8 0c12.5-12.5 12.5-32.8 0-45.3s-32.8-12.5-45.3 0c-62.5 62.5-163.8 62.5-226.3 0s-62.5-163.8 0-226.3c62.2-62.2 162.7-62.5 225.3-1L327 183c-6.9 6.9-8.9 17.2-5.2 26.2s12.5 14.8 22.2 14.8l119.5 0z",
    },
    package: {
      vb: "0 0 512 512",
      d: "M234.5 5.7c13.9-5 29.1-5 43.1 0l192 68.6C495 83.4 512 107.5 512 134.6l0 242.9c0 27-17 51.2-42.5 60.3l-192 68.6c-13.9 5-29.1 5-43.1 0l-192-68.6C17 428.6 0 404.5 0 377.4L0 134.6c0-27 17-51.2 42.5-60.3l192-68.6zM256 66L82.3 128 256 190l173.7-62L256 66zm32 368.6l160-57.1 0-188L288 246.6l0 188z",
    },
    spinner: {
      vb: "0 0 512 512",
      d: "M222.7 32.1c5 16.9-4.6 34.8-21.5 39.8C121.8 95.6 64 169.1 64 256c0 106 86 192 192 192s192-86 192-192c0-86.9-57.8-160.4-137.1-184.1c-16.9-5-26.6-22.9-21.5-39.8s22.9-26.6 39.8-21.5C434.9 42.1 512 140 512 256c0 141.4-114.6 256-256 256S0 397.4 0 256C0 140 77.1 42.1 182.9 10.6c16.9-5 34.8 4.6 39.8 21.5z",
    },
    minimize: {
      vb: "0 0 448 512",
      d: "M432 256c0 17.7-14.3 32-32 32L48 288c-17.7 0-32-14.3-32-32s14.3-32 32-32l352 0c17.7 0 32 14.3 32 32z",
    },
    maximize: {
      vb: "0 0 448 512",
      d: "M384 80c8.8 0 16 7.2 16 16l0 320c0 8.8-7.2 16-16 16L64 432c-8.8 0-16-7.2-16-16L48 96c0-8.8 7.2-16 16-16l320 0zM64 32C28.7 32 0 60.7 0 96L0 416c0 35.3 28.7 64 64 64l320 0c35.3 0 64-28.7 64-64l0-320c0-35.3-28.7-64-64-64L64 32z",
    },
    circle_check: {
      vb: "0 0 512 512",
      d: "M256 512A256 256 0 1 0 256 0a256 256 0 1 0 0 512zM369 209L241 337c-9.4 9.4-24.6 9.4-33.9 0l-64-64c-9.4-9.4-9.4-24.6 0-33.9s24.6-9.4 33.9 0l47 47L335 175c9.4-9.4 24.6-9.4 33.9 0s9.4 24.6 0 33.9z",
    },
    circle_xmark: {
      vb: "0 0 512 512",
      d: "M256 512A256 256 0 1 0 256 0a256 256 0 1 0 0 512zM175 175c9.4-9.4 24.6-9.4 33.9 0l47 47 47-47c9.4-9.4 24.6-9.4 33.9 0s9.4 24.6 0 33.9l-47 47 47 47c9.4 9.4 9.4 24.6 0 33.9s-24.6 9.4-33.9 0l-47-47-47 47c-9.4 9.4-24.6 9.4-33.9 0s-9.4-24.6 0-33.9l47-47-47-47c-9.4-9.4-9.4-24.6 0-33.9z",
    },
    box_open: {
      vb: "0 0 640 512",
      d: "M58.9 42.1c3-6.1 9.6-9.6 16.3-8.7L320 64 564.8 33.4c6.7-.8 13.3 2.7 16.3 8.7l41.7 83.4c9 17.9-.6 39.6-19.8 45.1L439.6 217.3c-13.9 4-28.8-1.9-36.2-14.3L320 64 236.6 203c-7.4 12.4-22.3 18.3-36.2 14.3L37.1 170.6c-19.3-5.5-28.8-27.2-19.8-45.1L58.9 42.1zM321.1 128l54.9 91.4c14.9 24.8 44.6 36.6 72.5 28.6L576 211.6l0 167c0 22-15 41.2-36.4 46.6l-204.1 51c-10.2 2.6-20.9 2.6-31 0l-204.1-51C79 419.7 64 400.5 64 378.5l0-167L191.6 248c27.8 8 57.6-3.8 72.5-28.6L318.9 128l2.2 0z",
    },
    close: {
      vb: "0 0 384 512",
      d: "M342.6 150.6c12.5-12.5 12.5-32.8 0-45.3s-32.8-12.5-45.3 0L192 210.7 86.6 105.4c-12.5-12.5-32.8-12.5-45.3 0s-12.5 32.8 0 45.3L146.7 256 41.4 361.4c-12.5 12.5-12.5 32.8 0 45.3s32.8 12.5 45.3 0L192 301.3 297.4 406.6c12.5 12.5 32.8 12.5 45.3 0s12.5-32.8 0-45.3L237.3 256 342.6 150.6z",
    },
    search: {
      vb: "0 0 512 512",
      d: "M416 208c0 45.9-14.9 88.3-40 122.7L502.6 457.4c12.5 12.5 12.5 32.8 0 45.3s-32.8 12.5-45.3 0L330.7 376c-34.4 25.2-76.8 40-122.7 40C93.1 416 0 322.9 0 208S93.1 0 208 0S416 93.1 416 208zM208 352a144 144 0 1 0 0-288 144 144 0 1 0 0 288z",
    },
    trash: {
      vb: "0 0 448 512",
      d: "M135.2 17.7L128 32 32 32C14.3 32 0 46.3 0 64S14.3 96 32 96l384 0c17.7 0 32-14.3 32-32s-14.3-32-32-32l-96 0-7.2-14.3C307.4 6.8 296.3 0 284.2 0L163.8 0c-12.1 0-23.2 6.8-28.6 17.7zM416 128L32 128 53.2 467c1.6 25.3 22.6 45 47.9 45l245.8 0c25.3 0 46.3-19.7 47.9-45L416 128z",
    },
    lock: {
      vb: "0 0 448 512",
      d: "M144 144l0 48 160 0 0-48c0-44.2-35.8-80-80-80s-80 35.8-80 80zM80 192l0-48C80 64.5 144.5 0 224 0s144 64.5 144 144l0 48 16 0c35.3 0 64 28.7 64 64l0 192c0 35.3-28.7 64-64 64L64 512c-35.3 0-64-28.7-64-64L0 256c0-35.3 28.7-64 64-64l16 0z",
    },
  };

  function iconSvg(name) {
    const icon = ICONS[name] || ICONS.info;
    return `<svg viewBox="${icon.vb}" aria-hidden="true"><path d="${icon.d}"/></svg>`;
  }

  function localize(message) {
    if (typeof message !== "string") return String(message);
    if (!message.startsWith("i18n:")) return message;
    const body = message.slice(5);
    const [key, ...rest] = body.split("|");
    const detail = rest.join("|");
    const text = t(key);
    return detail ? `${text}: ${detail}` : text;
  }

  function planBadge(name, tone) {
    const badge = el("div", `plan-badge${tone ? ` ${tone}` : ""}`);
    badge.innerHTML = iconSvg(name);
    return badge;
  }

  function initIcons() {
    $("win-close").innerHTML = iconSvg("close");
    $("win-min").innerHTML = iconSvg("minimize");
    $("win-max").innerHTML = iconSvg("maximize");
    for (const dot of document.querySelectorAll(".stage .dot")) {
      dot.innerHTML = iconSvg("check");
    }
    $("prog-spinner").innerHTML = iconSvg("spinner");
    $("manage-search-icon").innerHTML = iconSvg("search");
    $("manage-refresh-icon").innerHTML = iconSvg("refresh");
  }

  function applyStaticText() {
    for (const node of document.querySelectorAll("[data-i18n]")) {
      node.textContent = t(node.dataset.i18n);
    }
    for (const node of document.querySelectorAll("[data-i18n-title]")) {
      node.title = t(node.dataset.i18nTitle);
      node.setAttribute("aria-label", node.title);
    }
    for (const node of document.querySelectorAll("[data-i18n-placeholder]")) {
      node.placeholder = t(node.dataset.i18nPlaceholder);
    }
  }

  const state = {
    path: null,
    pkg: null,
    plan: null,
    info: null,
    locale: "en",
    installing: false,
    blocked: null,
    logs: [],
    lastResult: null,
    launchExec: null,
    confPolicy: "keep",
    launcherExisting: null,
    launcherInfo: null,
    screen: "empty",
    apps: [],
    appsLoaded: false,
    appsLoading: false,
    filterSource: "all",
    showAllPackages: false,
    search: "",
    sort: "name",
    selectedApps: new Set(),
    batchTargets: [],
    batchPreview: null,
    batchPreviewToken: 0,
    batchMode: "keep",
    batchRunning: false,
    batchDone: false,
    batchLogs: [],
    batchRun: null,
    updates: [],
    updatesLoaded: false,
    updatesLoading: false,
    updating: false,
    cleanupPreview: null,
    cleanupLoaded: false,
    cleanupLoading: false,
    cleanupRunning: false,
    removing: false,
    removeTarget: null,
    removePreview: null,
    removePreviewToken: 0,
    removeMode: "keep",
    removeDone: false,
    removeSucceeded: false,
    removeLogs: [],
  };

  // ---------------------------------------------------------------- 主题

  function applyTheme(theme) {
    if (!theme) return;
    document.documentElement.dataset.theme = theme.dark ? "dark" : "light";
    if (theme.accent) {
      document.documentElement.style.setProperty("--accent", theme.accent);
    }
    if (theme.native_chrome) {
      $("titlebar").classList.add("hidden");
    } else {
      $("titlebar").classList.remove("hidden");
      applyWindowControls(theme);
    }
  }

  function applyWindowControls(theme) {
    const bar = $("titlebar");
    const box = $("win-controls");
    if (!bar || !box) return;

    bar.dataset.side = theme.controls_side === "left" ? "left" : "right";
    bar.dataset.lights = theme.traffic_lights ? "traffic" : "neutral";

    const buttons = {
      close: $("win-close"),
      minimize: $("win-min"),
      maximize: $("win-max"),
    };
    const order = Array.isArray(theme.controls_order)
      ? theme.controls_order
      : [];
    for (const name of order) {
      const button = buttons[name];
      if (button) box.append(button);
    }
  }

  // ---------------------------------------------------------------- 工具

  function el(tag, className, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  function formatBytes(bytes) {
    if (!bytes || bytes < 0) return t("app.unknown");
    const units = ["B", "KB", "MB", "GB", "TB"];
    let value = bytes;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
      value /= 1024;
      unit += 1;
    }
    return `${unit === 0 ? value.toFixed(0) : value.toFixed(1)} ${units[unit]}`;
  }

  function displayName(pkg) {
    if (!pkg) return t("app.package");
    return (
      (pkg.desktop && pkg.desktop.name) ||
      pkg.name ||
      pkg.id ||
      t("app.package")
    );
  }

  function launcherExec(pkg) {
    const fallback =
      pkg.kind === "appimage" || pkg.kind === "tar"
        ? state.launchExec || state.path
        : `/usr/bin/${pkg.id}`;
    return (
      state.launchExec ||
      (pkg.desktop && pkg.desktop.exec) ||
      fallback ||
      ""
    );
  }


  function isSupported(path) {
    const lower = path.toLowerCase();
    return (
      lower.endsWith(".deb") ||
      lower.endsWith(".rpm") ||
      lower.endsWith(".appimage") ||
      lower.endsWith(".pkg.tar.zst") ||
      lower.endsWith(".pkg.tar.xz") ||
      lower.endsWith(".pkg.tar.gz") ||
      lower.endsWith(".tar") ||
      lower.endsWith(".tar.xz") ||
      lower.endsWith(".txz") ||
      lower.endsWith(".tar.gz") ||
      lower.endsWith(".tgz") ||
      lower.endsWith(".tar.zst") ||
      lower.endsWith(".tzst") ||
      lower.endsWith(".tar.bz2") ||
      lower.endsWith(".tbz2")
    );
  }

  function kindLabel(kind) {
    return (
      {
        deb: "Debian",
        rpm: "RPM",
        appimage: "AppImage",
        arch: "Arch",
        tar: "Archive",
      }[kind] || kind
    );
  }

  function archCompatible(packageArch, hostArch, foreign) {
    if (
      !packageArch ||
      packageArch === "all" ||
      packageArch === "any" ||
      packageArch === "noarch"
    ) {
      return true;
    }
    const aliases = {
      amd64: ["amd64", "x86_64"],
      x86_64: ["x86_64", "amd64"],
      arm64: ["arm64", "aarch64"],
      aarch64: ["aarch64", "arm64"],
      i386: ["i386", "i686"],
      armhf: ["armhf", "armv7l", "arm"],
    };
    const packageNames = aliases[packageArch] || [packageArch];
    const hostNames = aliases[hostArch] || [hostArch];
    if (packageNames.some((name) => hostNames.includes(name))) return true;
    return (foreign || []).some((name) => packageNames.includes(name));
  }

  function showScreen(name) {
    state.screen = name;
    for (const screen of document.querySelectorAll(".screen")) {
      screen.classList.toggle("hidden", screen.id !== `screen-${name}`);
    }
    const nav = $("mode-nav");
    const showNav =
      name === "installed" ||
      name === "updates" ||
      name === "cleanup" ||
      name === "empty";
    nav.classList.toggle("hidden", !showNav);
    $("tab-installed").classList.toggle("active", name === "installed");
    $("tab-updates").classList.toggle("active", name === "updates");
    $("tab-cleanup").classList.toggle("active", name === "cleanup");
    $("tab-install").classList.toggle("active", name === "empty");
    const title = document.querySelector(".win-title");
    if (title) {
      title.textContent = "Dropin";
    }
    document.title = "Dropin";
    document.querySelector(`#screen-${name}`)?.scrollTo?.(0, 0);
  }

  let toastTimer = null;
  function toast(message) {
    const node = $("toast");
    node.textContent = message;
    node.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => node.classList.remove("show"), 2600);
  }

  // ---------------------------------------------------------------- 预览

  async function openPath(path) {
    if (state.installing) {
      toast(t("toast.installing"));
      return;
    }
    if (!path || !isSupported(path)) {
      toast(t("toast.choosePackage"));
      return;
    }

    state.path = path;
    state.pkg = null;
    state.plan = null;
    state.blocked = null;
    state.logs = [];
    state.lastResult = null;
    state.reinstall = false;
    state.installedVersion = null;
    state.launchExec = null;
    state.launcherInfo = null;
    state.confPolicy = "keep";
    $("conf-policy").value = "keep";
    $("conf-row").classList.add("hidden");

    showScreen("preview");
    renderLoading(path);

    try {
      const pkg = await invoke("inspect_package", { path });
      state.pkg = pkg;
      renderPreview(pkg);
      invoke("ui_log", {
        message: `preview ${pkg.kind} ${pkg.id} ${pkg.version}`,
      }).catch(() => {});

      try {
        state.launcherInfo = await invoke("find_launcher", {
          id: pkg.id,
          exec: launcherExec(pkg),
        });
      } catch (error) {
        state.launcherInfo = null;
      }

      if (pkg.kind === "deb") {
        const plan = await invoke("simulate_deb", { path });
        state.plan = plan;
        if (plan.items.length === 0) {
          try {
            const version = await invoke("installed_version", {
              package: pkg.id,
            });
            if (version) {
              state.reinstall = true;
              state.installedVersion = version;
            }
          } catch (error) {
            // 忽略：无法判断是否已安装。
          }
        }
        renderPlan(pkg, plan);
        invoke("ui_log", {
          message: `plan items=${plan.items.length} error=${plan.error || "none"}`,
        }).catch(() => {});
      } else {
        state.plan = null;
        renderPlan(pkg, null);
      }

      $("conf-row").classList.toggle("hidden", pkg.kind !== "deb");
      renderNotes();
      updateInstallButton();
    } catch (error) {
      state.lastResult = "bad";
      showError(t("error.cannotRead"), localize(String(error)));
    }
  }

  function renderLoading(path) {
    const base = path.split("/").pop() || path;
    document.title = `Dropin — ${base}`;

    $("pkg-name").textContent = base;
    $("pkg-version").textContent = t("preview.reading");
    $("pkg-arch").textContent = "";
    $("pkg-size").textContent = "";
    $("pkg-maintainer").textContent = "";
    $("pkg-desc").textContent = t("preview.parsing");
    $("pkg-desc").classList.remove("expanded");
    $("btn-more").classList.add("hidden");
    $("pkg-icon").classList.add("hidden");
    $("pkg-icon-fallback").classList.remove("hidden");
    $("pkg-icon-fallback").textContent = "DEB";
    $("plan").replaceChildren();
    $("notes").replaceChildren();
    $("preview-status").textContent = "";
    $("btn-install").disabled = true;
    $("btn-launcher").disabled = true;
  }

  function renderPreview(pkg) {
    const name = displayName(pkg);
    document.title = `Dropin — ${name}`;
    $("btn-launcher").disabled = false;

    $("pkg-name").textContent = name;
    $("pkg-kind").textContent = kindLabel(pkg.kind);
    $("pkg-version").textContent = pkg.version ? `v${pkg.version}` : "";
    $("pkg-version").classList.toggle("hidden", !pkg.version);
    $("pkg-arch").textContent = pkg.architecture || "";
    $("pkg-arch").classList.toggle("hidden", !pkg.architecture);
    $("pkg-size").textContent =
      pkg.file_size > 0 ? formatBytes(pkg.file_size) : "";

    const by = [pkg.maintainer, pkg.section].filter(Boolean).join("  ·  ");
    $("pkg-maintainer").textContent = by;

    const lead = (pkg.synopsis || "").trim();
    const body = (pkg.description || "").trim();
    let text = lead;
    if (body && body !== lead) {
      text = text ? `${text}\n\n${body}` : body;
    }
    $("pkg-desc").textContent = text || t("preview.noDescription");
    $("pkg-desc").classList.remove("expanded");
    $("btn-more").classList.add("hidden");

    const icon = $("pkg-icon");
    const fallback = $("pkg-icon-fallback");
    if (pkg.icon) {
      icon.src = pkg.icon;
      icon.alt = name;
      icon.classList.remove("hidden");
      fallback.classList.add("hidden");
    } else {
      icon.removeAttribute("src");
      icon.classList.add("hidden");
      fallback.textContent = pkg.kind === "tar" ? "TAR" : "DEB";
      fallback.classList.remove("hidden");
    }

    requestAnimationFrame(() => {
      const desc = $("pkg-desc");
      if (desc.scrollHeight > desc.clientHeight + 4) {
        $("btn-more").classList.remove("hidden");
        $("btn-more").textContent = t("preview.expand");
      }
    });
  }

  function renderPlan(pkg, plan) {
    const root = $("plan");
    root.replaceChildren();

    if (!plan) {
      const card = el("div", "plan-card");
      const main = el("div", "plan-main");

      if (pkg.kind === "appimage") {
        main.append(planBadge("check", "ok"));
        main.append(el("div", "plan-text", t("plan.appimage")));
      } else if (pkg.kind === "tar") {
        main.append(planBadge("check", "ok"));
        main.append(el("div", "plan-text", t("plan.tarball")));
      } else if (pkg.kind === "rpm" || pkg.kind === "arch") {
        main.append(planBadge("package"));
        main.append(
          el(
            "div",
            "plan-text",
            pkg.kind === "rpm" ? t("plan.rpm") : t("plan.arch")
          )
        );
      } else {
        return;
      }

      card.append(main);
      root.append(card);
      return;
    }

    if (plan.items.length === 0) {
      if (plan.error) return; // 由提示区展示
      const card = el("div", "plan-card");
      const main = el("div", "plan-main");
      main.append(planBadge("check", "ok"));
      main.append(el("div", "plan-text", t("plan.none")));
      card.append(main);
      root.append(card);
      return;
    }

    const counts = { install: 0, upgrade: 0, downgrade: 0, remove: 0 };
    for (const item of plan.items) {
      if (counts[item.action] !== undefined) counts[item.action] += 1;
    }

    const changed = counts.install + counts.upgrade + counts.downgrade;
    const parts = [];
    if (counts.install)
      parts.push(t("plan.part.install", { n: counts.install }));
    if (counts.upgrade)
      parts.push(t("plan.part.upgrade", { n: counts.upgrade }));
    if (counts.downgrade)
      parts.push(t("plan.part.downgrade", { n: counts.downgrade }));
    if (counts.remove)
      parts.push(t("plan.part.remove", { n: counts.remove }));

    const card = el("div", "plan-card");
    const main = el("div", "plan-main");
    main.append(planBadge("package"));

    const text = el("div", "plan-text");
    const sentence = document.createElement("span");
    if (
      counts.install &&
      !counts.upgrade &&
      !counts.downgrade &&
      !counts.remove
    ) {
      sentence.textContent = tn("plan.installOnly", counts.install);
    } else {
      sentence.textContent = tn("plan.summary", changed, {
        parts: parts.join(t("list.separator")),
      });
    }
    text.append(sentence);
    main.append(text);

    if (pkg.installed_size > 0) {
      main.append(el("div", "plan-sub", `+${formatBytes(pkg.installed_size)}`));
    }
    card.append(main);

    const tags = {
      install: ["add", t("plan.tag.install")],
      upgrade: ["up", t("plan.tag.upgrade")],
      downgrade: ["down", t("plan.tag.downgrade")],
      remove: ["del", t("plan.tag.remove")],
    };

    const ordered = [...plan.items].sort((a, b) => {
      if (a.name === pkg.id) return -1;
      if (b.name === pkg.id) return 1;
      return a.name.localeCompare(b.name);
    });

    for (const item of ordered.slice(0, 4)) {
      const row = el("div", "plan-row");
      const [cls, label] = tags[item.action] || ["add", item.action];
      row.append(el("span", `tag ${cls}`, label));
      row.append(el("span", "", item.name));
      if (item.from && item.to) {
        row.append(el("span", "dim", `${item.from} → ${item.to}`));
      }
      card.append(row);
    }

    if (ordered.length > 4 || ordered.length > 1) {
      const details = document.createElement("details");
      details.className = "list";
      const summary = document.createElement("summary");
      summary.textContent = tn("plan.viewAll", ordered.length);
      details.append(summary);
      const list = el("ul", "pkg-list");
      for (const item of ordered) {
        const li = document.createElement("li");
        li.textContent =
          item.from && item.to
            ? `${item.name} (${item.from} → ${item.to})`
            : item.name;
        list.append(li);
      }
      details.append(list);
      card.append(details);
    }

    root.append(card);
  }

  function renderNotes() {
    const root = $("notes");
    root.replaceChildren();
    state.blocked = null;

    const pkg = state.pkg;
    const info = state.info;
    const plan = state.plan;
    if (!pkg) return;

    const add = (kind, iconName, text) => {
      const note = el("div", `note${kind ? ` ${kind}` : ""}`);
      const tone =
        kind === "warn"
          ? "warn"
          : kind === "bad"
            ? "error"
            : iconName === "check"
              ? "ok"
              : "";
      const ico = el("span", `ico${tone ? ` ${tone}` : ""}`);
      ico.innerHTML = iconSvg(iconName);
      note.append(ico, el("span", "note-text", text));
      root.append(note);
    };

    if (
      info &&
      pkg.architecture &&
      !archCompatible(pkg.architecture, info.arch, info.foreign)
    ) {
      add(
        "bad",
        "error",
        t("note.archMismatch", {
          pkg: pkg.architecture,
          host: info.arch,
        })
      );
      state.blocked = "arch";
    }

    if (info && pkg.installed_size > 0 && pkg.installed_size > info.disk_free) {
      add(
        "bad",
        "error",
        t("note.diskFull", {
          need: formatBytes(pkg.installed_size),
          free: formatBytes(info.disk_free),
        })
      );
      state.blocked = "disk";
    }

    if (plan && plan.error) {
      add("warn", "warn", t("note.depCheck", { error: localize(plan.error) }));
    }

    if (pkg.warnings && pkg.warnings.length) {
      for (const warning of pkg.warnings) {
        add("warn", "warn", t(warning));
      }
    }

    if (pkg.scripts && pkg.scripts.length > 0) {
      add(
        "",
        "info",
        t("note.scripts", {
          scripts: pkg.scripts.join(t("list.separator")),
        })
      );
    }

    if (state.launcherInfo) {
      add(
        "",
        "check",
        t("note.existingLauncher", { path: state.launcherInfo.path })
      );
    } else if (pkg.kind !== "appimage") {
      if (pkg.provides_launcher) {
        add(
          "",
          "check",
          pkg.desktop_file
            ? t("note.hasLauncher", { file: pkg.desktop_file })
            : t("note.hasLauncherNoFile")
        );
      } else {
        add("", "info", t("note.noLauncher"));
      }
    }

    if (state.reinstall) {
      add(
        "",
        "refresh",
        state.installedVersion
          ? t("note.reinstall", { version: state.installedVersion })
          : t("note.reinstallNoVersion")
      );
    }
  }

  function updateInstallButton() {
    if (state.installing) {
      $("btn-install").disabled = true;
      return;
    }
    const blocked = Boolean(state.blocked) || !state.pkg;
    $("btn-install").disabled = blocked;
    $("btn-install").textContent = t("action.install");
    if (state.blocked) {
      $("preview-status").textContent = t("status.blocked");
    } else if (state.plan && state.plan.error) {
      $("preview-status").textContent = t("status.depWarning");
    } else {
      $("preview-status").textContent = "";
    }
  }

  // ---------------------------------------------------------------- 安装

  async function startInstall() {
    invoke("ui_log", {
      message: `startInstall disabled=${$("btn-install").disabled} path=${state.path}`,
    }).catch(() => {});
    if (state.removing) {
      toast(t("toast.removing"));
      return;
    }
    if (!state.path || state.installing || $("btn-install").disabled) return;

    state.installing = true;
    state.logs = [];
    state.lastResult = null;
    renderProgressStart();
    showScreen("progress");

    try {
      await invoke("install_package", {
        path: state.path,
        kind: state.pkg.kind,
        reinstall: state.reinstall,
        confPolicy: state.confPolicy,
      });
      invoke("ui_log", { message: "install requested" }).catch(() => {});
    } catch (error) {
      state.installing = false;
      showError(t("error.cannotStart"), localize(String(error)));
    }
  }

  function renderProgressStart() {
    $("prog-title").textContent = t("progress.installing");
    $("prog-sub").textContent = displayName(state.pkg);
    $("progress-status").textContent = t("progress.waiting");
    $("bar-fill").style.width = "0%";
    $("bar-fill").classList.add("indeterminate");
    $("btn-cancel").disabled = false;
    $("btn-cancel").textContent = t("action.cancel");
    $("stage-download-detail").textContent = t("progress.preparing");
    $("stage-install-detail").textContent = "";

    setStage("resolve", "done");
    setStage("download", "active");
    setStage("install", "");
  }

  function setStage(name, cls) {
    const node = $(`stage-${name}`);
    if (!node) return;
    node.classList.remove("active", "done");
    if (cls) node.classList.add(cls);
    const small = node.querySelector("small");
    if (small) small.style.visibility = cls === "active" ? "visible" : "visible";
  }

  function handleProgress(event) {
    const name = localize(event.pkg || "");
    const percent = Math.max(
      0,
      Math.min(100, Number(event.percent) || 0)
    );
    const bar = $("bar-fill");
    bar.classList.remove("indeterminate");
    bar.style.width = `${percent}%`;

    if (event.stage === "download") {
      setStage("resolve", "done");
      setStage("download", "active");
      setStage("install", "");
      $("prog-title").textContent = t("progress.downloading");
      $("prog-sub").textContent = displayName(state.pkg);
      $("stage-download-detail").textContent = name
        ? `${name} · ${percent.toFixed(0)}%`
        : `${percent.toFixed(0)}%`;
      $("progress-status").textContent = t("progress.downloadDeps");
      return;
    }

    setStage("resolve", "done");
    setStage("download", "done");
    setStage("install", "active");

    const label =
      event.stage === "unpack"
        ? t("progress.unpack")
        : event.stage === "configure"
          ? t("progress.configure")
          : t("progress.processing");
    $("stage-install-detail").textContent =
      `${name} · ${label} ${percent.toFixed(0)}%`;
    $("prog-title").textContent = t("progress.installing");
    $("progress-status").textContent = t("progress.locked");
    $("btn-cancel").disabled = true;
    $("btn-cancel").textContent = t("progress.cannotCancel");
  }

  async function cancelInstall() {
    if (!state.installing) return;
    $("btn-cancel").disabled = true;
    $("progress-status").textContent = t("progress.cancelling");
    try {
      await invoke("cancel_install");
    } catch (error) {
      toast(localize(String(error)));
    }
  }

  function handleEvent(event) {
    if (!event || !event.event) return;

    switch (event.event) {
      case "log":
        if (state.logs.length < 2000) state.logs.push(event.line || "");
        break;
      case "started":
        $("progress-status").textContent = t("progress.authorized");
        break;
      case "phase":
        break;
      case "indeterminate":
        $("bar-fill").classList.add("indeterminate");
        $("bar-fill").style.width = "";
        $("prog-title").textContent = t("progress.installing");
        $("progress-status").textContent = t("progress.systemManager");
        break;
      case "progress":
        handleProgress(event);
        break;
      case "done":
        finishSuccess(event);
        break;
      case "error":
        finishError(event.message, event.log);
        break;
      case "cancelled":
        state.installing = false;
        showScreen("preview");
        renderNotes();
        updateInstallButton();
        toast(t("progress.cancelled"));
        break;
      case "cancel_too_late":
        $("progress-status").textContent = t("progress.tooLate");
        toast(t("progress.tooLateToast"));
        break;
      default:
        break;
    }
  }

  function finishSuccess(event) {
    state.installing = false;
    state.lastResult = "ok";
    state.appsLoaded = false;
    state.updatesLoaded = false;
    window.DropinUpdates?.invalidate();
    window.DropinCleanup?.invalidate();
    invoke("ui_log", { message: "install done" }).catch(() => {});

    const pkg = state.pkg;
    showScreen("result");
    $("result-icon").className = "result-icon ok";
    $("result-icon").innerHTML = iconSvg("check");
    $("result-title").textContent = t("result.ok");
    $("result-sub").textContent = pkg
      ? pkg.version
        ? t("result.installed", {
            name: displayName(pkg),
            version: pkg.version,
          })
        : t("result.installedNoPkg")
      : t("result.installedNoPkg");
    $("result-note").classList.toggle("hidden", !event.reboot);
    $("result-note").textContent = event.reboot ? t("result.reboot") : "";


    const exec =
      (event && event.exec) ||
      (pkg && pkg.desktop && pkg.desktop.exec) ||
      null;
    state.launchExec = event && event.exec ? event.exec : state.launchExec;
    $("btn-open").classList.toggle("hidden", !exec);
    $("btn-launcher-ok").classList.remove("hidden");
    $("btn-close").textContent = t("action.done");

    const logs = state.logs.join("\n").trim();
    $("log-details").classList.toggle("hidden", !logs);
    $("log-text").textContent = logs;
  }

  function finishError(message, extraLog) {
    state.installing = false;
    state.lastResult = "bad";
    message = localize(message);
    invoke("ui_log", { message: `install error: ${message}` }).catch(() => {});

    showScreen("result");
    $("result-icon").className = "result-icon bad";
    $("result-icon").innerHTML = iconSvg("error");
    $("result-title").textContent = t("result.fail");
    $("result-sub").textContent = message || t("error.unknown");
    $("result-note").classList.add("hidden");
    $("btn-open").classList.add("hidden");
    $("btn-launcher-ok").classList.add("hidden");
    $("btn-close").textContent = t("action.back");

    const lines = [];
    if (extraLog) lines.push(extraLog.trim());
    if (state.logs.length) lines.push(state.logs.join("\n"));
    const logs = lines.filter(Boolean).join("\n").trim();
    $("log-details").classList.toggle("hidden", !logs);
    $("log-text").textContent = logs;
  }

  function showError(title, message) {
    showScreen("result");
    $("result-icon").className = "result-icon bad";
    $("result-icon").innerHTML = iconSvg("error");
    $("result-title").textContent = title;
    $("result-sub").textContent = message;
    $("result-note").classList.add("hidden");
    $("btn-open").classList.add("hidden");
    $("btn-launcher-ok").classList.add("hidden");
    $("btn-close").textContent = t("action.back");
    $("log-details").classList.add("hidden");
  }

  // ---------------------------------------------------------------- 已安装软件

  function switchMode(mode) {
    if (mode === "installed") {
      showScreen("installed");
      if (!state.appsLoaded && !state.appsLoading) loadInstalled(false);
      return;
    }
    if (mode === "updates") {
      showScreen("updates");
      if (!state.updatesLoaded && !state.updatesLoading) {
        window.DropinUpdates?.load(false);
      }
      return;
    }
    if (mode === "cleanup") {
      showScreen("cleanup");
      if (!state.cleanupLoaded && !state.cleanupLoading) {
        window.DropinCleanup?.load(false);
      }
      return;
    }
    if (state.installing) {
      showScreen("progress");
      return;
    }
    if (state.pkg && state.lastResult === null) {
      showScreen("preview");
    } else {
      showScreen("empty");
      refreshDefaultHandler();
    }
  }

  async function loadInstalled(refresh) {
    if (state.appsLoading) return;
    state.appsLoading = true;
    $("manage-list").classList.add("loading");
    $("manage-refresh").classList.add("spinning");
    $("manage-refresh").disabled = true;
    $("manage-all-packages").disabled = true;
    $("manage-status").textContent = t("manage.loading");
    try {
      const apps = await invoke("list_installed", {
        includeAll: state.showAllPackages,
        refresh: Boolean(refresh),
      });
      state.apps = Array.isArray(apps) ? apps : [];
      state.appsLoaded = true;
      clearSelection();
      if (refresh) toast(t("toast.refreshed"));
    } catch (error) {
      state.apps = [];
      state.appsLoaded = false;
      $("manage-status").textContent = `${t("manage.loadFailed")}: ${localize(String(error))}`;
      toast(t("manage.loadFailed"));
    } finally {
      state.appsLoading = false;
      $("manage-list").classList.remove("loading");
      $("manage-refresh").classList.remove("spinning");
      $("manage-refresh").disabled = false;
      $("manage-all-packages").disabled = false;
      renderApps();
    }
  }

  function appSourceLabel(app) {
    const label =
      {
        apt: "APT",
        flatpak: "Flatpak",
        snap: "Snap",
        appimage: "AppImage",
        tarball: t("manage.archive"),
      }[app.source] || app.source;
    if (app.source === "flatpak" && app.scope) {
      return `${label} · ${app.scope}`;
    }
    return label;
  }

  function appSize(app) {
    if (app.size_display) return app.size_display;
    if (app.size > 0) return formatBytes(app.size);
    return t("manage.sizeUnknown");
  }

  function matchesSearch(app, query) {
    if (!query) return true;
    const fields = [
      app.name,
      app.package,
      app.summary,
      app.desktop_id,
      app.origin,
      app.section,
    ];
    return fields.some(
      (value) =>
        typeof value === "string" && value.toLowerCase().includes(query)
    );
  }

  const APP_PAGE = 80;

  function sortApps(apps) {
    const name = (app) => (app.name || app.package || "").toLowerCase();
    apps.sort((a, b) => {
      if (state.sort === "size") {
        return (b.size || 0) - (a.size || 0) || name(a).localeCompare(name(b));
      }
      if (state.sort === "source") {
        return a.source.localeCompare(b.source) || name(a).localeCompare(name(b));
      }
      return name(a).localeCompare(name(b)) || a.package.localeCompare(b.package);
    });
  }

  function appendAppChunk() {
    const list = $("manage-list");
    const filtered = state.filteredApps || [];
    const start = state.renderedApps || 0;
    const next = filtered.slice(start, start + APP_PAGE);
    if (next.length === 0) return;
    const fragment = document.createDocumentFragment();
    for (const app of next) {
      fragment.append(renderAppRow(app));
    }
    list.append(fragment);
    state.renderedApps = start + next.length;
  }

  function renderApps() {
    const list = $("manage-list");
    const query = state.search.trim().toLowerCase();
    const visible = state.apps.filter((app) => {
      if (state.filterSource !== "all" && app.source !== state.filterSource) {
        return false;
      }
      return matchesSearch(app, query);
    });
    sortApps(visible);
    state.filteredApps = visible;
    state.renderedApps = 0;

    const countKey = state.showAllPackages ? "manage.countAll" : "manage.count";
    $("manage-count").textContent = state.appsLoading
      ? t("manage.loading")
      : tn(countKey, visible.length, { total: state.apps.length });

    list.replaceChildren();
    list.scrollTop = 0;
    appendAppChunk();
    list.classList.toggle(
      "hidden",
      !state.appsLoading && visible.length === 0
    );
    $("manage-empty").classList.toggle(
      "hidden",
      state.appsLoading || visible.length > 0
    );
    if (visible.length === 0) {
      $("manage-empty-title").textContent = t("manage.empty");
      $("manage-empty-hint").textContent = t("manage.emptyHint");
    }
    if (state.appsLoading) {
      $("manage-status").textContent = t("manage.loading");
    } else if (!state.appsLoaded) {
      // 错误信息已经写在状态栏里，不要覆盖。
    } else {
      $("manage-status").textContent = "";
    }
  }

  function renderAppRow(app) {
    const row = el("div", "app-row");

    const checkWrap = el("label", "row-check");
    checkWrap.title = app.protected
      ? t(app.protected_reason || "manage.protected")
      : t("manage.select");
    const check = document.createElement("input");
    check.type = "checkbox";
    check.className = "row-select";
    check.checked = state.selectedApps.has(app.id);
    check.disabled = app.protected;
    check.addEventListener("click", (event) => event.stopPropagation());
    check.addEventListener("change", (event) => {
      event.stopPropagation();
      toggleSelection(app, check.checked);
    });
    checkWrap.append(check);

    const iconBox = el("div", "app-icon");
    if (app.icon) {
      const img = document.createElement("img");
      img.src = app.icon;
      img.alt = "";
      iconBox.append(img);
    } else {
      const letter = Array.from((app.name || app.package || "?").trim())[0] || "?";
      iconBox.append(el("span", "app-fallback", letter.toUpperCase()));
    }

    const main = el("div", "app-main");
    const title = el("div", "app-title");
    title.append(el("span", "app-name", app.name || app.package));
    title.append(el("span", `app-badge source-${app.source}`, appSourceLabel(app)));
    if (!app.has_desktop) {
      title.append(el("span", "app-badge", t("manage.packageBadge")));
    }
    if (app.protected) {
      const lock = el("span", "app-badge locked");
      lock.innerHTML = iconSvg("lock");
      lock.title = t(app.protected_reason || "manage.protected");
      title.append(lock);
    }
    main.append(title);

    const meta = [app.package, app.version, app.origin]
      .filter((value) => typeof value === "string" && value.length > 0)
      .join("  ·  ");
    if (meta) main.append(el("div", "app-sub", meta));
    if (app.summary) main.append(el("div", "app-summary", app.summary));

    const size = el("div", "app-size", appSize(app));

    const button = el(
      "button",
      "btn danger-ghost app-remove",
      app.protected ? t("manage.protected") : t("manage.remove")
    );
    button.type = "button";
    if (app.protected) {
      button.disabled = true;
      button.title = t(app.protected_reason || "manage.protected");
    } else {
      button.addEventListener("click", (event) => {
        event.stopPropagation();
        openRemoveModal(app);
      });
    }

    row.append(checkWrap, iconBox, main, size, button);
    row.addEventListener("click", (event) => {
      if (event.target.closest("button, .row-check")) return;
      openDetails(app);
    });
    return row;
  }

  function toggleSelection(app, selected) {
    if (selected) {
      state.selectedApps.add(app.id);
    } else {
      state.selectedApps.delete(app.id);
    }
    updateSelectionBar();
  }

  function updateSelectionBar() {
    const count = state.selectedApps.size;
    $("selection-bar").classList.toggle("hidden", count === 0);
    $("selection-count").textContent = count > 0 ? tn("manage.selected", count) : "";
    $("selection-remove").disabled = count === 0;
  }

  function clearSelection() {
    state.selectedApps.clear();
    for (const check of document.querySelectorAll(".row-select")) {
      check.checked = false;
    }
    updateSelectionBar();
  }

  function addBatchNote(tone, iconName, text) {
    const note = el("div", `note${tone ? ` ${tone}` : ""}`);
    const ico = el(
      "span",
      `ico${tone === "warn" ? " warn" : tone === "bad" ? " error" : iconName === "check" ? " ok" : ""}`
    );
    ico.innerHTML = iconSvg(iconName);
    note.append(ico, el("span", "note-text", text));
    $("batch-notes").append(note);
  }

  function selectedAppObjects() {
    return state.apps.filter((app) => state.selectedApps.has(app.id));
  }

  async function openBatchModal(apps) {
    if (!apps || apps.length === 0) return;
    if (state.installing || state.removing || state.updating) {
      toast(t("toast.updateBusy"));
      return;
    }
    state.batchTargets = apps;
    state.batchMode = "keep";
    state.batchPreview = null;
    state.batchPreviewToken += 1;
    state.batchRunning = false;
    state.batchDone = false;
    state.batchLogs = [];
    state.batchRun = null;

    $("batch-orb").innerHTML = iconSvg("trash");
    $("batch-title").textContent = t("batch.title");
    $("batch-meta").textContent = tn("batch.meta", apps.length);
    $("batch-apps").replaceChildren();
    for (const app of apps) {
      $("batch-apps").append(
        el("span", "batch-chip", app.name || app.package)
      );
    }
    $("batch-notes").replaceChildren();
    $("batch-options").classList.remove("hidden");
    $("batch-options").querySelectorAll("input").forEach((input) => {
      input.disabled = false;
    });
    $("batch-options").querySelector('input[value="keep"]').checked = true;
    $("batch-options").querySelector('input[value="purge"]').checked = false;
    $("batch-userdata").checked = true;
    $("batch-autoremove").checked = false;
    $("batch-userdata-row").classList.add("hidden");
    $("batch-autoremove-row").classList.add("hidden");
    $("batch-progress").classList.add("hidden");
    $("batch-log").textContent = "";
    $("batch-copy").classList.add("hidden");
    $("batch-copy").disabled = true;
    $("batch-cancel").classList.remove("hidden");
    $("batch-cancel").disabled = false;
    $("batch-cancel").textContent = t("action.cancel");
    $("batch-confirm").className = "btn danger";
    $("batch-confirm").textContent = t("remove.confirm");
    $("batch-confirm").disabled = true;
    $("batch-modal").classList.remove("hidden");

    await refreshBatchPreview();
  }

  async function refreshBatchPreview() {
    const apps = state.batchTargets;
    if (!apps || apps.length === 0) return;
    const token = ++state.batchPreviewToken;
    const purge = state.batchMode === "purge";
    $("batch-notes").replaceChildren();
    addBatchNote("", "spinner", t("manage.loading"));
    $("batch-confirm").disabled = true;

    const items = new Set();
    const userData = new Set();
    const errors = [];
    let running = false;
    for (const app of apps) {
      try {
        const preview = await invoke("preview_removal", {
          appId: app.id,
          purge,
        });
        if (token !== state.batchPreviewToken) return;
        for (const item of preview.items || []) items.add(item);
        for (const path of preview.user_data || app.user_data || []) {
          userData.add(path);
        }
        if (preview.running) running = true;
        if (preview.error) {
          errors.push(`${app.name}: ${localize(preview.error)}`);
        }
      } catch (error) {
        if (token !== state.batchPreviewToken) return;
        errors.push(`${app.name}: ${localize(String(error))}`);
      }
    }
    if (token !== state.batchPreviewToken) return;
    const selectedNames = new Set(apps.map((app) => app.package));
    state.batchPreview = {
      items: [...items].filter((name) => !selectedNames.has(name)),
      user_data: [...userData],
      errors,
      running,
    };
    renderBatchPreview();
  }

  function renderBatchPreview() {
    const preview = state.batchPreview;
    const apps = state.batchTargets;
    if (!preview || !apps || apps.length === 0) return;
    const purge = state.batchMode === "purge";
    const hasApt = apps.some((app) => app.source === "apt");
    $("batch-notes").replaceChildren();

    if (preview.errors.length > 0) {
      addBatchNote(
        "warn",
        "warn",
        t("batch.previewErrors", { errors: preview.errors.join(t("list.separator")) })
      );
    }
    if (preview.running) {
      addBatchNote("warn", "warn", t("batch.running"));
    }
    if (preview.items.length > 1) {
      const names = preview.items.slice(0, 10).join(t("list.separator"));
      const suffix = preview.items.length > 10 ? " …" : "";
      addBatchNote(
        "warn",
        "warn",
        tn("remove.itemsWarning", preview.items.length, {
          packages: names + suffix,
        })
      );
    }
    if (purge) {
      if (preview.user_data.length > 0) {
        addBatchNote(
          "",
          $("batch-userdata").checked ? "warn" : "info",
          $("batch-userdata").checked
            ? t("batch.userDataCount", { n: preview.user_data.length })
            : t("remove.userDataKept")
        );
      } else {
        addBatchNote("", "info", t("remove.noUserData"));
      }
    }

    $("batch-userdata-row").classList.toggle(
      "hidden",
      !purge || preview.user_data.length === 0
    );
    $("batch-autoremove-row").classList.toggle("hidden", !hasApt);
    $("batch-confirm").textContent = purge
      ? t("remove.confirmPurge")
      : t("remove.confirm");
    $("batch-confirm").className = "btn danger";
    $("batch-confirm").disabled = state.batchRunning || state.batchDone;
  }

  function appendBatchLog(line) {
    if (typeof line !== "string" || !line) return;
    state.batchLogs.push(line);
    if (state.batchLogs.length > 500) {
      state.batchLogs.splice(0, state.batchLogs.length - 500);
    }
    $("batch-log").textContent = state.batchLogs.join("\n");
    $("batch-log").scrollTop = $("batch-log").scrollHeight;
    $("batch-copy").classList.remove("hidden");
    $("batch-copy").disabled = false;
  }

  function startBatchRemove() {
    if (!state.batchTargets.length || state.batchRunning || state.batchDone) return;
    const purge = state.batchMode === "purge";
    state.batchRunning = true;
    state.batchLogs = [];
    state.batchRun = {
      apps: state.batchTargets,
      index: 0,
      purge,
      deleteUserData: purge && $("batch-userdata").checked,
      autoremove:
        state.batchTargets.some((app) => app.source === "apt") &&
        $("batch-autoremove").checked,
      resolver: null,
    };
    $("batch-options").querySelectorAll("input").forEach((input) => {
      input.disabled = true;
    });
    $("batch-userdata").disabled = true;
    $("batch-autoremove").disabled = true;
    $("batch-progress").classList.remove("hidden");
    $("batch-bar").classList.remove("indeterminate");
    $("batch-bar").style.width = "0%";
    $("batch-copy").classList.add("hidden");
    $("batch-copy").disabled = true;
    $("batch-cancel").disabled = true;
    $("batch-cancel").textContent = t("progress.cannotCancel");
    $("batch-confirm").disabled = true;
    $("batch-confirm").textContent = t("batch.removingNow");
    runNextBatchApp();
  }

  function runNextBatchApp() {
    const run = state.batchRun;
    if (!run) return;
    if (run.index >= run.apps.length) {
      finishBatchRemove(false);
      return;
    }
    const app = run.apps[run.index];
    $("batch-meta").textContent = t("batch.removing", {
      name: app.name || app.package,
      index: run.index + 1,
      total: run.apps.length,
    });
    appendBatchLog(
      t("batch.removing", {
        name: app.name || app.package,
        index: run.index + 1,
        total: run.apps.length,
      })
    );
    run.resolver = (ok, event) => {
      if (state.batchRun !== run) return;
      run.resolver = null;
      if (!ok) {
        finishBatchRemove(true, event);
        return;
      }
      run.index += 1;
      runNextBatchApp();
    };
    invoke("remove_app", {
      appId: app.id,
      purge: run.purge,
      deleteUserData: run.deleteUserData,
      autoremove: run.autoremove,
    }).catch((error) => {
      if (run.resolver) run.resolver(false, { message: String(error) });
    });
  }

  function handleBatchRemoveEvent(event) {
    const run = state.batchRun;
    if (!run || !event || !event.event) return;
    switch (event.event) {
      case "progress": {
        const percent = Math.max(0, Math.min(100, Number(event.percent) || 0));
        $("batch-bar").classList.remove("indeterminate");
        $("batch-bar").style.width = `${percent}%`;
        break;
      }
      case "log":
        appendBatchLog(event.line || "");
        break;
      case "done":
        if (run.resolver) run.resolver(true, event);
        break;
      case "error":
        if (run.resolver) run.resolver(false, event);
        else finishBatchRemove(true, event);
        break;
      case "cancelled":
        if (run.resolver) {
          run.resolver(false, { message: t("progress.cancelled") });
        }
        break;
      case "cancel_too_late":
        appendBatchLog(t("progress.tooLate"));
        toast(t("progress.tooLateToast"));
        break;
      default:
        break;
    }
  }

  function finishBatchRemove(error, event) {
    const run = state.batchRun;
    const total = run ? run.apps.length : state.batchTargets.length;
    state.batchRunning = false;
    state.batchRun = null;
    state.batchDone = true;
    $("batch-bar").classList.remove("indeterminate");
    $("batch-bar").style.width = error ? "0%" : "100%";
    $("batch-cancel").classList.add("hidden");
    $("batch-confirm").classList.remove("hidden");
    $("batch-confirm").disabled = false;
    $("batch-options").classList.add("hidden");
    $("batch-userdata-row").classList.add("hidden");
    $("batch-autoremove-row").classList.add("hidden");
    $("batch-copy").classList.toggle("hidden", state.batchLogs.length === 0);
    $("batch-copy").disabled = state.batchLogs.length === 0;

    clearSelection();
    state.appsLoaded = false;
    state.updatesLoaded = false;
    window.DropinUpdates?.invalidate();
    window.DropinCleanup?.invalidate();
    loadInstalled(false);

    if (error) {
      addBatchNote(
        "bad",
        "error",
        `${t("batch.failed")}: ${localize(String(event?.message || t("error.unknown")))}`
      );
      $("batch-confirm").textContent = t("action.close");
      $("batch-confirm").className = "btn ghost";
      toast(t("batch.failed"));
    } else {
      addBatchNote("", "check", t("batch.done", { n: total }));
      $("batch-confirm").textContent = t("action.finish");
      $("batch-confirm").className = "btn primary";
      toast(t("batch.done", { n: total }));
    }
  }

  function closeBatchModal() {
    if (state.batchRunning) return;
    $("batch-modal").classList.add("hidden");
    state.batchTargets = [];
    state.batchPreview = null;
    state.batchDone = false;
    state.batchLogs = [];
  }

  async function copyBatchLog() {
    const text = state.batchLogs.join("\n");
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
      toast(t("update.copied"));
    } catch (error) {
      toast(t("update.copyFailed"));
    }
  }

  function detailRow(label, value, mono) {
    const row = el("div", "details-row");
    row.append(el("span", "details-label", label));
    row.append(
      el("span", `details-value${mono ? " mono" : ""}`, value || t("details.none"))
    );
    return row;
  }

  function closeDetailsModal() {
    $("details-modal").classList.add("hidden");
  }

  function openDetails(app) {
    $("details-name").textContent = app.name || app.package;
    $("details-meta").textContent = [
      appSourceLabel(app),
      app.package,
      app.version,
    ]
      .filter(Boolean)
      .join("  ·  ");
    const iconBox = $("details-icon");
    iconBox.replaceChildren();
    if (app.icon) {
      const img = document.createElement("img");
      img.src = app.icon;
      img.alt = "";
      iconBox.append(img);
    } else {
      const letter = Array.from((app.name || app.package || "?").trim())[0] || "?";
      iconBox.append(el("span", "app-fallback", letter.toUpperCase()));
    }

    const body = $("details-body");
    body.replaceChildren();
    body.append(detailRow(t("details.source"), appSourceLabel(app)));
    body.append(detailRow(t("details.package"), app.package, true));
    body.append(detailRow(t("details.version"), app.version, true));
    body.append(detailRow(t("details.size"), appSize(app)));
    if (app.scope) body.append(detailRow(t("details.scope"), app.scope));
    if (app.section) body.append(detailRow(t("details.section"), app.section));
    if (app.summary) body.append(detailRow(t("details.summary"), app.summary));
    if (app.desktop_path) {
      body.append(detailRow(t("details.desktop"), app.desktop_path, true));
    }
    if (app.exec) body.append(detailRow(t("details.exec"), app.exec, true));
    if (app.binary_path) {
      body.append(detailRow(t("details.binary"), app.binary_path, true));
    }
    if (app.user_data && app.user_data.length > 0) {
      const row = el("div", "details-row");
      row.append(el("span", "details-label", t("details.userData")));
      const value = el("span", "details-value mono");
      const list = el("ul", "path-list");
      for (const path of app.user_data) list.append(el("li", "", path));
      value.append(list);
      row.append(value);
      body.append(row);
    }
    if (app.protected) {
      body.append(
        detailRow(
          t("details.protected"),
          t(app.protected_reason || "manage.protected")
        )
      );
    }

    $("details-open").disabled = !app.exec;
    $("details-open").onclick = async () => {
      if (!app.exec) return;
      try {
        await invoke("launch_app", { exec: app.exec });
        toast(t("toast.launched"));
      } catch (error) {
        toast(localize(String(error)));
      }
    };

    const uninstall = $("details-uninstall");
    uninstall.disabled = app.protected;
    uninstall.title = app.protected
      ? t(app.protected_reason || "manage.protected")
      : "";
    uninstall.onclick = () => {
      if (app.protected) return;
      closeDetailsModal();
      openRemoveModal(app);
    };

    $("details-modal").classList.remove("hidden");
  }

  function addRemoveNote(tone, iconName, text) {
    const note = el("div", `note${tone ? ` ${tone}` : ""}`);
    const ico = el(
      "span",
      `ico${tone === "warn" ? " warn" : tone === "bad" ? " error" : iconName === "check" ? " ok" : ""}`
    );
    ico.innerHTML = iconSvg(iconName);
    note.append(ico, el("span", "note-text", text));
    $("remove-notes").append(note);
  }

  function resetRemoveModal() {
    state.removeTarget = null;
    state.removePreview = null;
    state.removePreviewToken += 1;
    state.removeMode = "keep";
    state.removeDone = false;
    state.removeSucceeded = false;
    state.removeLogs = [];
    $("remove-modal").classList.add("hidden");
    $("remove-options").classList.remove("hidden");
    $("remove-userdata-row").classList.add("hidden");
    $("remove-userdata-list").classList.add("hidden");
    $("remove-autoremove-row").classList.add("hidden");
    $("remove-progress").classList.add("hidden");
    $("remove-cancel").classList.remove("hidden");
    $("remove-cancel").disabled = false;
    $("remove-confirm").disabled = true;
    $("remove-copy").classList.add("hidden");
    $("remove-copy").disabled = true;
    $("remove-retry").classList.add("hidden");
    $("remove-log").textContent = "";
    $("remove-notes").replaceChildren();
  }

  async function openRemoveModal(app) {
    if (state.installing) {
      toast(t("toast.installBusy"));
      return;
    }
    if (state.removing) {
      toast(t("toast.removing"));
      return;
    }
    if (app.protected) {
      toast(t(app.protected_reason || "manage.protected"));
      return;
    }

    state.removeTarget = app;
    state.removeMode = "keep";
    state.removeDone = false;
    state.removeSucceeded = false;
    state.removeLogs = [];
    state.removePreview = null;
    state.removePreviewToken += 1;

    $("remove-name").textContent = app.name || app.package;
    $("remove-meta").textContent = [
      appSourceLabel(app),
      app.package,
      app.version,
      appSize(app),
    ]
      .filter(Boolean)
      .join("  ·  ");
    const iconBox = $("remove-icon");
    iconBox.replaceChildren();
    if (app.icon) {
      const img = document.createElement("img");
      img.src = app.icon;
      img.alt = "";
      iconBox.append(img);
    } else {
      const letter = Array.from((app.name || app.package || "?").trim())[0] || "?";
      iconBox.append(el("span", "app-fallback", letter.toUpperCase()));
    }

    $("remove-opt-keep").querySelector("input").checked = true;
    $("remove-opt-purge").querySelector("input").checked = false;
    $("remove-userdata").checked = true;
    $("remove-autoremove").checked = false;
    $("remove-options").classList.remove("hidden");
    $("remove-options")
      .querySelectorAll("input")
      .forEach((input) => {
        input.disabled = false;
      });
    $("remove-userdata").disabled = false;
    $("remove-autoremove").disabled = false;
    $("remove-progress").classList.add("hidden");
    $("remove-cancel").classList.remove("hidden");
    $("remove-cancel").disabled = false;
    $("remove-cancel").textContent = t("action.cancel");
    $("remove-confirm").className = "btn danger";
    $("remove-confirm").textContent = t("remove.confirm");
    $("remove-confirm").disabled = true;
    $("remove-copy").classList.add("hidden");
    $("remove-copy").disabled = true;
    $("remove-retry").classList.add("hidden");
    $("remove-log").textContent = "";
    $("remove-notes").replaceChildren();
    $("remove-userdata-row").classList.add("hidden");
    $("remove-userdata-list").classList.add("hidden");
    $("remove-autoremove-row").classList.toggle("hidden", app.source !== "apt");
    $("remove-modal").classList.remove("hidden");

    await refreshRemovePreview();
  }

  async function refreshRemovePreview() {
    const app = state.removeTarget;
    if (!app) return;
    if (!state.removing) state.removeDone = false;
    const token = ++state.removePreviewToken;
    const purge = state.removeMode === "purge";

    $("remove-notes").replaceChildren();
    addRemoveNote("", "spinner", t("manage.loading"));
    $("remove-confirm").disabled = true;

    try {
      const preview = await invoke("preview_removal", {
        appId: app.id,
        purge,
      });
      if (token !== state.removePreviewToken) return;
      state.removePreview = preview;
    } catch (error) {
      if (token !== state.removePreviewToken) return;
      state.removePreview = {
        items: [],
        error: localize(String(error)),
        user_data: app.user_data || [],
      };
    }
    renderRemovePreview();
  }

  function renderRemovePreview() {
    const app = state.removeTarget;
    const preview = state.removePreview;
    $("remove-notes").replaceChildren();
    if (!app || !preview) return;

    const purge = state.removeMode === "purge";
    if (preview.error) {
      addRemoveNote("bad", "error", `${t("remove.failed")}: ${preview.error}`);
    } else {
      if (preview.running) {
        addRemoveNote("warn", "warn", t("remove.running"));
      }
      const count = Array.isArray(preview.items) ? preview.items.length : 0;
      if (count > 1) {
        const names = preview.items.slice(0, 10).join(t("list.separator"));
        const suffix = count > 10 ? " …" : "";
        addRemoveNote(
          "warn",
          "warn",
          tn("remove.itemsWarning", count, { packages: names + suffix })
        );
      } else if (count === 1) {
        addRemoveNote("", "info", tn("remove.items", count));
      }

      if (purge) {
        if (app.user_data && app.user_data.length > 0) {
          addRemoveNote(
            "",
            $("remove-userdata").checked ? "warn" : "info",
            $("remove-userdata").checked
              ? t("remove.userDataWillDelete")
              : t("remove.userDataKept")
          );
        } else {
          addRemoveNote("", "info", t("remove.noUserData"));
        }
      }
    }

    $("remove-userdata-row").classList.toggle(
      "hidden",
      !purge || !(app.user_data && app.user_data.length > 0)
    );
    $("remove-userdata-list").classList.toggle(
      "hidden",
      !purge ||
        !(app.user_data && app.user_data.length > 0) ||
        !$("remove-userdata").checked
    );
    $("remove-userdata-paths").replaceChildren();
    if (purge && app.user_data) {
      for (const path of app.user_data) {
        $("remove-userdata-paths").append(el("li", "", path));
      }
    }
    $("remove-autoremove-row").classList.toggle("hidden", app.source !== "apt");
    $("remove-confirm").textContent = purge
      ? t("remove.confirmPurge")
      : t("remove.confirm");
    $("remove-confirm").className = "btn danger";
    $("remove-confirm").disabled = Boolean(preview.error);
  }

  function appendRemoveLog(line) {
    if (typeof line !== "string") return;
    state.removeLogs.push(line);
    if (state.removeLogs.length > 400) {
      state.removeLogs.splice(0, state.removeLogs.length - 400);
    }
    $("remove-log").textContent = state.removeLogs.join("\n");
    $("remove-log").scrollTop = $("remove-log").scrollHeight;
    $("remove-copy").disabled = false;
  }

  async function startRemove() {
    const app = state.removeTarget;
    if (!app || state.removing || state.removeDone) return;
    if (state.removePreview && state.removePreview.error) return;

    const purge = state.removeMode === "purge";
    const deleteUserData = purge && $("remove-userdata").checked;
    const autoremove = app.source === "apt" && $("remove-autoremove").checked;

    state.removing = true;
    state.removeLogs = [];
    state.removeSucceeded = false;
    $("remove-log").textContent = "";
    $("remove-progress").classList.remove("hidden");
    $("remove-bar").classList.remove("indeterminate");
    $("remove-bar").style.width = "0%";
    $("remove-confirm").disabled = true;
    $("remove-confirm").textContent = purge
      ? t("remove.purging")
      : t("remove.removing");
    $("remove-cancel").classList.remove("hidden");
    $("remove-cancel").disabled = true;
    $("remove-cancel").textContent = t("progress.cannotCancel");
    $("remove-copy").classList.remove("hidden");
    $("remove-copy").disabled = true;
    $("remove-retry").classList.add("hidden");
    $("remove-options").querySelectorAll("input").forEach((input) => {
      input.disabled = true;
    });
    $("remove-userdata").disabled = true;
    $("remove-autoremove").disabled = true;
    appendRemoveLog(t("remove.removing"));

    try {
      await invoke("remove_app", {
        appId: app.id,
        purge,
        deleteUserData,
        autoremove,
      });
    } catch (error) {
      finishRemove(
        { message: String(error) },
        true
      );
    }
  }

  function finishRemove(event, isError) {
    state.removing = false;
    state.removeDone = true;
    state.removeSucceeded = !isError;
    $("remove-bar").classList.remove("indeterminate");
    $("remove-bar").style.width = isError ? "0%" : "100%";
    $("remove-cancel").classList.add("hidden");
    $("remove-confirm").classList.remove("hidden");
    $("remove-confirm").disabled = false;
    $("remove-notes").replaceChildren();

    if (isError) {
      addRemoveNote(
        "bad",
        "error",
        `${t("remove.failed")}: ${localize(String(event.message || t("error.unknown")))}`
      );
      $("remove-confirm").textContent = t("action.close");
      $("remove-confirm").className = "btn ghost";
      $("remove-retry").classList.remove("hidden");
      $("remove-copy").classList.toggle("hidden", state.removeLogs.length === 0);
      $("remove-copy").disabled = state.removeLogs.length === 0;
      $("remove-options").querySelectorAll("input").forEach((input) => {
        input.disabled = false;
      });
      $("remove-userdata").disabled = false;
      $("remove-autoremove").disabled = false;
      $("remove-options").classList.remove("hidden");
      $("remove-autoremove-row").classList.toggle(
        "hidden",
        !state.removeTarget || state.removeTarget.source !== "apt"
      );
      if (state.removeMode === "purge" && state.removeTarget?.user_data?.length) {
        $("remove-userdata-row").classList.remove("hidden");
      }
    } else {
      const name = state.removeTarget ? state.removeTarget.name : "";
      addRemoveNote("", "check", t("remove.doneHint", { name }));
      if (Array.isArray(event.userDataErrors) && event.userDataErrors.length) {
        addRemoveNote(
          "warn",
          "warn",
          t("remove.userDataErrors", {
            errors: event.userDataErrors.join(t("list.separator")),
          })
        );
      }
      $("remove-options").classList.add("hidden");
      $("remove-userdata-row").classList.add("hidden");
      $("remove-userdata-list").classList.add("hidden");
      $("remove-autoremove-row").classList.add("hidden");
      $("remove-confirm").textContent = t("action.finish");
      $("remove-confirm").className = "btn primary";
      $("remove-retry").classList.add("hidden");
      $("remove-copy").classList.toggle("hidden", state.removeLogs.length === 0);
      $("remove-copy").disabled = state.removeLogs.length === 0;
      state.appsLoaded = false;
      state.updatesLoaded = false;
      window.DropinUpdates?.invalidate();
      window.DropinCleanup?.invalidate();
      loadInstalled(false);
    }
  }

  function handleRemoveEvent(event) {
    if (state.batchRun) {
      handleBatchRemoveEvent(event);
      return;
    }
    if (!event || !event.event) return;
    switch (event.event) {
      case "started":
        break;
      case "phase":
        break;
      case "indeterminate":
        $("remove-bar").classList.add("indeterminate");
        $("remove-bar").style.width = "";
        break;
      case "progress": {
        const percent = Math.max(
          0,
          Math.min(100, Number(event.percent) || 0)
        );
        $("remove-bar").classList.remove("indeterminate");
        $("remove-bar").style.width = `${percent}%`;
        if (["remove", "purge"].includes(event.stage)) {
          $("remove-cancel").disabled = true;
          $("remove-cancel").textContent = t("progress.cannotCancel");
          $("remove-confirm").textContent =
            event.stage === "purge" ? t("remove.purging") : t("remove.removing");
        }
        break;
      }
      case "log":
        appendRemoveLog(event.line || "");
        break;
      case "done":
        finishRemove(event, false);
        break;
      case "error":
        finishRemove(event, true);
        break;
      case "cancelled":
        state.removing = false;
        state.removeDone = true;
        state.removeSucceeded = false;
        addRemoveNote("", "info", t("progress.cancelled"));
        $("remove-cancel").classList.add("hidden");
        $("remove-confirm").classList.remove("hidden");
        $("remove-confirm").disabled = false;
        $("remove-confirm").textContent = t("action.close");
        $("remove-confirm").className = "btn ghost";
        break;
      case "cancel_too_late":
        appendRemoveLog(t("progress.tooLate"));
        toast(t("progress.tooLateToast"));
        break;
      default:
        break;
    }
  }

  $("tab-installed").addEventListener("click", () => switchMode("installed"));
  $("tab-updates").addEventListener("click", () => switchMode("updates"));
  $("tab-cleanup").addEventListener("click", () => switchMode("cleanup"));
  $("tab-install").addEventListener("click", () => switchMode("install"));

  let searchTimer = null;
  $("manage-search").addEventListener("input", () => {
    state.search = $("manage-search").value;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(renderApps, 130);
  });

  for (const chip of document.querySelectorAll(".manage-chips .chip")) {
    chip.addEventListener("click", () => {
      state.filterSource = chip.dataset.source || "all";
      for (const other of document.querySelectorAll(".manage-chips .chip")) {
        other.classList.toggle("active", other === chip);
      }
      renderApps();
    });
  }

  $("manage-all-packages").addEventListener("change", () => {
    state.showAllPackages = $("manage-all-packages").checked;
    state.appsLoaded = false;
    loadInstalled(false);
  });

  $("manage-refresh").addEventListener("click", () => loadInstalled(true));

  $("manage-sort").addEventListener("change", () => {
    state.sort = $("manage-sort").value || "name";
    renderApps();
  });

  $("manage-list").addEventListener("scroll", () => {
    const list = $("manage-list");
    if (list.scrollTop + list.clientHeight >= list.scrollHeight - 320) {
      appendAppChunk();
    }
  });

  $("selection-clear").addEventListener("click", clearSelection);
  $("selection-remove").addEventListener("click", () => {
    const apps = selectedAppObjects();
    if (apps.length === 0) {
      clearSelection();
      return;
    }
    openBatchModal(apps);
  });

  for (const input of document.querySelectorAll('input[name="batch-mode"]')) {
    input.addEventListener("change", () => {
      state.batchMode = input.value === "purge" ? "purge" : "keep";
      refreshBatchPreview();
    });
  }
  $("batch-userdata").addEventListener("change", renderBatchPreview);
  $("batch-cancel").addEventListener("click", closeBatchModal);
  $("batch-copy").addEventListener("click", copyBatchLog);
  $("batch-confirm").addEventListener("click", () => {
    if (state.batchRunning) return;
    if (state.batchDone) {
      closeBatchModal();
      return;
    }
    startBatchRemove();
  });
  $("batch-modal").addEventListener("click", (event) => {
    if (event.target.id === "batch-modal" && !state.batchRunning) {
      closeBatchModal();
    }
  });

  for (const input of document.querySelectorAll('input[name="remove-mode"]')) {
    input.addEventListener("change", () => {
      state.removeMode = input.value === "purge" ? "purge" : "keep";
      refreshRemovePreview();
    });
  }

  $("remove-userdata").addEventListener("change", () => {
    renderRemovePreview();
  });

  $("remove-confirm").addEventListener("click", () => {
    if (state.removing) return;
    if (state.removeDone) {
      const succeeded = state.removeSucceeded;
      resetRemoveModal();
      if (succeeded) toast(t("toast.removed"));
      return;
    }
    startRemove();
  });

  $("remove-cancel").addEventListener("click", async () => {
    if (state.removing) {
      $("remove-cancel").disabled = true;
      $("remove-cancel").textContent = t("progress.cancelling");
      try {
        await invoke("cancel_removal");
      } catch (error) {
        toast(localize(String(error)));
      }
      return;
    }
    resetRemoveModal();
  });

  $("remove-copy").addEventListener("click", async () => {
    const text = state.removeLogs.join("\n");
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
      toast(t("update.copied"));
    } catch (error) {
      toast(t("update.copyFailed"));
    }
  });

  $("remove-retry").addEventListener("click", () => {
    state.removeDone = false;
    state.removeSucceeded = false;
    $("remove-retry").classList.add("hidden");
    $("remove-notes").replaceChildren();
    $("remove-confirm").className = "btn danger";
    startRemove();
  });

  $("remove-modal").addEventListener("click", (event) => {
    if (event.target.id === "remove-modal" && !state.removing) {
      resetRemoveModal();
    }
  });

  $("details-close").addEventListener("click", closeDetailsModal);
  $("details-modal").addEventListener("click", (event) => {
    if (event.target.id === "details-modal") closeDetailsModal();
  });

  // ---------------------------------------------------------------- 事件绑定

  function closeLauncherModal() {
    $("launcher-modal").classList.add("hidden");
  }

  async function openLauncherModal() {
    const pkg = state.pkg;
    if (!pkg) return;

    const prefillExec = launcherExec(pkg);

    state.launcherExisting = null;
    $("launcher-name").value = displayName(pkg);
    $("launcher-exec").value = prefillExec;
    $("launcher-categories").value = pkg.section || "Utility;";
    $("launcher-terminal").checked = false;
    $("launcher-desktop").checked = true;
    $("launcher-force").checked = false;
    $("launcher-force-row").classList.add("hidden");
    $("launcher-create").disabled = false;
    $("launcher-detected").textContent = t("launcher.checking");
    $("launcher-modal").classList.remove("hidden");

    try {
      const info = await invoke("find_launcher", {
        id: pkg.id,
        exec: prefillExec,
      });
      if (info) {
        state.launcherExisting = info.path;
        $("launcher-detected").textContent = info.system
          ? t("launcher.systemFound", { path: info.path })
          : t("launcher.userFound", { path: info.path });
        $("launcher-force-row").classList.remove("hidden");
        $("launcher-create").disabled = true;
        if (info.name) $("launcher-name").value = info.name;
        if (info.exec) $("launcher-exec").value = info.exec;
      } else if (pkg.desktop_file) {
        // The package ships its own launcher but it is not installed yet.
        state.launcherExisting = `/usr/share/applications/${pkg.desktop_file}`;
        $("launcher-detected").textContent = t("launcher.native", {
          file: pkg.desktop_file,
        });
        $("launcher-force-row").classList.remove("hidden");
        $("launcher-create").disabled = true;
      } else if (pkg.provides_launcher) {
        $("launcher-detected").textContent = t("launcher.auto");
        $("launcher-force-row").classList.add("hidden");
        $("launcher-create").disabled = true;
      } else {
        $("launcher-detected").textContent = t("launcher.notFound");
      }
    } catch (error) {
      $("launcher-detected").textContent = t("launcher.notFound");
    }
  }

  async function createLauncher() {
    const name = $("launcher-name").value.trim();
    const exec = $("launcher-exec").value.trim();
    if (!name || !exec) {
      toast(t("toast.needFields"));
      return;
    }
    if (state.launcherExisting && !$("launcher-force").checked) {
      toast(t("toast.launcherExists"));
      return;
    }

    $("launcher-create").disabled = true;
    try {
      await invoke("create_launcher", {
        spec: {
          name,
          exec,
          icon: state.pkg && state.pkg.icon ? state.pkg.icon : null,
          terminal: $("launcher-terminal").checked,
          categories: $("launcher-categories").value,
          createDesktop: $("launcher-desktop").checked,
          existingPath:
            state.launcherExisting && $("launcher-force").checked
              ? state.launcherExisting
              : null,
        },
      });
      closeLauncherModal();
      toast(t("toast.launcherCreated"));
    } catch (error) {
      toast(localize(String(error)));
    } finally {
      $("launcher-create").disabled = false;
    }
  }

  $("btn-launcher").addEventListener("click", openLauncherModal);
  $("btn-launcher-ok").addEventListener("click", openLauncherModal);
  $("launcher-cancel").addEventListener("click", closeLauncherModal);
  $("launcher-create").addEventListener("click", createLauncher);
  $("launcher-force").addEventListener("change", () => {
    $("launcher-create").disabled =
      Boolean(state.launcherExisting) && !$("launcher-force").checked;
  });
  $("launcher-modal").addEventListener("click", (event) => {
    if (event.target.id === "launcher-modal") closeLauncherModal();
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      closeLauncherModal();
      closeDetailsModal();
      closeBatchModal();
      if (!state.removing && !$("remove-modal").classList.contains("hidden")) {
        resetRemoveModal();
      }
      return;
    }

    const target = event.target;
    const typing =
      target &&
      (target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.tagName === "SELECT");
    if (typing) return;

    if (
      state.screen === "installed" &&
      ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f")
    ) {
      event.preventDefault();
      $("manage-search").focus();
      return;
    }
    if (state.screen === "installed" && event.key === "/") {
      event.preventDefault();
      $("manage-search").focus();
    }
  });

  $("btn-pick").addEventListener("click", async () => {
    try {
      const path = await invoke("pick_deb", {
        title: t("dialog.pickTitle"),
        filter: t("dialog.pickFilter"),
      });
      if (path) openPath(path);
    } catch (error) {
      toast(localize(String(error)));
    }
  });

  $("conf-policy").addEventListener("change", () => {
    state.confPolicy = $("conf-policy").value;
  });

  async function refreshDefaultHandler() {
    try {
      const isDefault = await invoke("is_default_handler");
      $("btn-default").classList.toggle("hidden", isDefault);
    } catch (error) {
      $("btn-default").classList.add("hidden");
    }
  }

  $("btn-default").addEventListener("click", async () => {
    try {
      await invoke("set_default_handler");
      $("btn-default").classList.add("hidden");
      toast(t("toast.defaultSet"));
    } catch (error) {
      toast(localize(String(error)));
    }
  });

  // 自绘标题栏
  try {
    const win = tauri.window.getCurrentWindow();
    $("win-close").addEventListener("click", () => win.close());
    $("win-min").addEventListener("click", () => win.minimize());
    $("win-max").addEventListener("click", () => win.toggleMaximize());
    $("titlebar").addEventListener("dblclick", (event) => {
      if (
        event.target.id === "titlebar" ||
        event.target.classList.contains("win-title")
      ) {
        win.toggleMaximize();
      }
    });
  } catch (error) {
    // 保留系统标题栏的行为。
  }

  $("btn-install").addEventListener("click", startInstall);
  $("btn-cancel").addEventListener("click", cancelInstall);

  $("btn-more").addEventListener("click", () => {
    const desc = $("pkg-desc");
    const expanded = desc.classList.toggle("expanded");
    $("btn-more").textContent = expanded
      ? t("preview.collapse")
      : t("preview.expand");
  });

  $("btn-open").addEventListener("click", async () => {
    const exec =
      state.launchExec ||
      (state.pkg && state.pkg.desktop && state.pkg.desktop.exec);
    if (!exec) return;
    try {
      await invoke("launch_app", { exec });
      toast(t("toast.launched"));
    } catch (error) {
      toast(localize(String(error)));
    }
  });

  $("btn-close").addEventListener("click", () => {
    if (state.lastResult === "ok") {
      tauri.window.getCurrentWindow().close();
      return;
    }
    if (state.pkg) {
      showScreen("preview");
      renderNotes();
      updateInstallButton();
    } else {
      showScreen("empty");
    }
  });

  // 拖放
  try {
    const webview = tauri.webviewWindow.getCurrentWebviewWindow();
    webview.onDragDropEvent((event) => {
      const { type, paths } = event.payload || {};
      if (type === "enter" || type === "over") {
        $("drop").classList.add("show");
      } else if (type === "leave") {
        $("drop").classList.remove("show");
      } else if (type === "drop") {
        $("drop").classList.remove("show");
        const deb = (paths || []).find((path) => isSupported(path));
        if (deb) {
          openPath(deb);
        } else {
          toast(t("toast.dropPackage"));
        }
      }
    });
  } catch (error) {
    // 拖放在某些平台不可用时静默降级。
  }

  // 防止网页层的默认拖放行为。
  window.addEventListener("dragover", (event) => event.preventDefault());
  window.addEventListener("drop", (event) => event.preventDefault());

  // ---------------------------------------------------------------- 启动

  async function init() {
    initIcons();

    try {
      const locale = await invoke("get_locale");
      setLocale(locale || navigator.language);
    } catch (error) {
      setLocale(navigator.language || "en");
    }
    state.locale = window.DropinI18n.locale;
    applyStaticText();

    const flags = await invoke("dev_flags").catch(() => ({}));

    invoke("ui_log", { message: "frontend ready" }).catch(() => {});

    try {
      applyTheme(await invoke("get_theme"));
    } catch (error) {
      // 使用默认主题。
    }

    listen("theme://changed", (event) => applyTheme(event.payload));
    listen("install://event", (event) => handleEvent(event.payload));
    listen("manage://event", (event) => handleRemoveEvent(event.payload));
    listen("app://manage", () => switchMode("installed"));
    listen("app://open", (event) => {
      const path = event.payload;
      if (typeof path === "string" && path) {
        openPath(path);
      }
    });

    try {
      state.info = await invoke("system_info");
    } catch (error) {
      state.info = null;
    }

    try {
      const initial = await invoke("get_initial_path");
      if (initial) {
        await openPath(initial);
        invoke("ui_log", {
          message: `flags ${JSON.stringify(flags)}`,
        }).catch(() => {});
        if (flags.demo === "success") {
          finishSuccess({ reboot: false });
          return;
        }
        if (flags.demo === "error") {
          finishError(t("demo.depError"), "");
          return;
        }
        if (flags.demo === "launcher") {
          await openLauncherModal();
          return;
        }
        if (flags.autoLauncher) {
          await openLauncherModal();
          if (state.launcherExisting) {
            $("launcher-force").checked = true;
            $("launcher-force").dispatchEvent(new Event("change"));
          }
          await createLauncher();
          return;
        }
        if (flags.autoInstall) {
          startInstall();
        }
        return;
      }
    } catch (error) {
      // 没有初始文件。
    }

    let manageMode = false;
    try {
      manageMode = await invoke("get_manage_mode");
    } catch (error) {
      manageMode = false;
    }
    invoke("ui_log", {
      message: `manageMode=${manageMode} flags=${JSON.stringify(flags)}`,
    }).catch(() => {});
    if (manageMode) {
      if (flags.manageAll) {
        state.showAllPackages = true;
        $("manage-all-packages").checked = true;
      }
      showScreen("installed");
      await loadInstalled(false);
      window.DropinSelfUpdate?.startup({ autoInstall: flags.selfUpdateDemo });
      window.DropinUpdates?.load(false);
      if (flags.manageUpdates) {
        switchMode("updates");
      }
      if (flags.manageCleanup) {
        switchMode("cleanup");
      }
      if (flags.manageBatch) {
        const wanted = String(flags.manageBatch)
          .split(",")
          .map((value) => value.trim())
          .filter(Boolean);
        const apps = state.apps.filter(
          (item) =>
            wanted.includes(item.id) ||
            wanted.includes(item.package) ||
            wanted.includes(item.name)
        );
        if (apps.length > 0) {
          for (const app of apps) state.selectedApps.add(app.id);
          updateSelectionBar();
          await openBatchModal(apps);
        }
      }
      if (flags.manageDetails) {
        const app = state.apps.find(
          (item) =>
            item.id === flags.manageDetails ||
            item.package === flags.manageDetails ||
            item.name === flags.manageDetails
        );
        if (app) openDetails(app);
      }
      if (flags.manageDemo) {
        const app = state.apps.find(
          (item) =>
            item.id === flags.manageDemo ||
            item.package === flags.manageDemo ||
            item.name === flags.manageDemo
        );
        if (app) {
          await openRemoveModal(app);
          if (flags.manageDemoPurge) {
            $("remove-opt-purge").querySelector("input").checked = true;
            state.removeMode = "purge";
            await refreshRemovePreview();
          }
          if (
            flags.manageDemoRemove &&
            (app.source === "appimage" || app.source === "tarball")
          ) {
            await startRemove();
          }
        }
      }
    } else {
      showScreen("empty");
      refreshDefaultHandler();
    }
  }

  window.DropinApp = {
    invoke,
    listen,
    t,
    tn,
    el,
    iconSvg,
    toast,
    showScreen,
    state,
    $,
    localize,
    appSourceLabel,
    appSize,
    formatBytes,
    openRemoveModal,
    loadInstalled,
  };
  window.DropinUpdates?.init(window.DropinApp);
  window.DropinCleanup?.init(window.DropinApp);
  window.DropinSelfUpdate?.init(window.DropinApp);

  init();
})();
