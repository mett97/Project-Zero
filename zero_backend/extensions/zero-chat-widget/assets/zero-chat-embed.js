(function () {
  function storageKey(root) {
    return "zero-chat-storefront-session::" + String(root.dataset.shopDomain || "").trim();
  }

  function loadSessionToken(root) {
    try {
      return window.localStorage.getItem(storageKey(root)) || "";
    } catch (error) {
      return "";
    }
  }

  function createSessionToken() {
    if (window.crypto && typeof window.crypto.randomUUID === "function") {
      return window.crypto.randomUUID().replace(/-/g, "");
    }
    return String(Date.now()) + String(Math.random()).slice(2);
  }

  function ensureSessionToken(root) {
    var token = loadSessionToken(root);
    if (token) {
      return token;
    }

    token = createSessionToken();
    try {
      window.localStorage.setItem(storageKey(root), token);
    } catch (error) {
      // Ignore localStorage failures and keep using the in-memory token.
    }
    return token;
  }

  function apiEndpoint(root, path) {
    var backendOrigin = String(root.dataset.backendOrigin || "").trim().replace(/\/+$/, "");
    if (!backendOrigin) {
      return "";
    }
    return new URL(path, backendOrigin).toString();
  }

  function currentSearchQuery() {
    try {
      return new URL(window.location.href).searchParams.get("q") || "";
    } catch (error) {
      return "";
    }
  }

  function baseEvent(root) {
    return {
      page_type: String(root.dataset.pageType || "").trim() || null,
      page_url: window.location.href,
      referrer_url: document.referrer || null,
      search_query: currentSearchQuery() || null,
      product_title: String(root.dataset.productTitle || "").trim() || null,
      product_handle: String(root.dataset.productHandle || "").trim() || null,
      shopify_product_id: String(root.dataset.productId || "").trim() || null,
      shopify_variant_id: String(root.dataset.productVariantId || "").trim() || null,
      metadata: {
        collection_title: String(root.dataset.collectionTitle || "").trim() || null,
        path_name: window.location.pathname,
      },
    };
  }

  function sendStorefrontEvents(root, events) {
    var endpoint = apiEndpoint(root, "/widget/events");
    var shopDomain = String(root.dataset.shopDomain || "").trim();
    if (!endpoint || !shopDomain || !events || !events.length) {
      return;
    }

    var payload = {
      shop: shopDomain,
      customer_reference: String(root.dataset.customerReference || "").trim() || null,
      session_token: ensureSessionToken(root),
      events: events,
    };

    window.fetch(endpoint, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
      },
      credentials: "omit",
      keepalive: true,
      body: JSON.stringify(payload),
    }).catch(function () {
      // Ignore storefront telemetry failures.
    });
  }

  function trackInitialEvents(root) {
    var initial = [];
    var shared = baseEvent(root);

    initial.push({
      event_type: "page_view",
      page_type: shared.page_type,
      page_url: shared.page_url,
      referrer_url: shared.referrer_url,
      search_query: shared.search_query,
      product_title: shared.product_title,
      product_handle: shared.product_handle,
      shopify_product_id: shared.shopify_product_id,
      shopify_variant_id: shared.shopify_variant_id,
      metadata: shared.metadata,
    });

    if (shared.page_type === "product" && shared.shopify_product_id) {
      initial.push({
        event_type: "product_view",
        page_type: shared.page_type,
        page_url: shared.page_url,
        referrer_url: shared.referrer_url,
        search_query: shared.search_query,
        product_title: shared.product_title,
        product_handle: shared.product_handle,
        shopify_product_id: shared.shopify_product_id,
        shopify_variant_id: shared.shopify_variant_id,
        metadata: shared.metadata,
      });
    }

    if (shared.search_query) {
      initial.push({
        event_type: "search",
        page_type: shared.page_type,
        page_url: shared.page_url,
        referrer_url: shared.referrer_url,
        search_query: shared.search_query,
        product_title: shared.product_title,
        product_handle: shared.product_handle,
        shopify_product_id: shared.shopify_product_id,
        shopify_variant_id: shared.shopify_variant_id,
        metadata: shared.metadata,
      });
    }

    sendStorefrontEvents(root, initial);
  }

  function bindAddToCartTracking(root) {
    if (root.dataset.zeroChatCartTrackingBound === "true") {
      return;
    }
    root.dataset.zeroChatCartTrackingBound = "true";

    document.addEventListener("submit", function (event) {
      var form = event.target;
      if (!(form instanceof HTMLFormElement)) {
        return;
      }

      var action = String(form.getAttribute("action") || "").trim();
      if (action.indexOf("/cart/add") === -1) {
        return;
      }

      var shared = baseEvent(root);
      var variantInput = form.querySelector('input[name="id"]');
      var variantId = variantInput && variantInput.value ? String(variantInput.value).trim() : "";

      sendStorefrontEvents(root, [
        {
          event_type: "add_to_cart",
          page_type: shared.page_type,
          page_url: shared.page_url,
          referrer_url: shared.referrer_url,
          search_query: shared.search_query,
          product_title: shared.product_title,
          product_handle: shared.product_handle,
          shopify_product_id: shared.shopify_product_id,
          shopify_variant_id: variantId || shared.shopify_variant_id,
          metadata: shared.metadata,
        },
      ]);
    }, true);
  }

  function ensureFrameSrc(frame, src) {
    if (!frame.getAttribute("src") && src) {
      frame.setAttribute("src", src);
    }
  }

  function buildIframeSrc(root) {
    var backendOrigin = String(root.dataset.backendOrigin || "").trim().replace(/\/+$/, "");
    var shopDomain = String(root.dataset.shopDomain || "").trim();
    var customerReference = String(root.dataset.customerReference || "").trim();

    if (!backendOrigin || !shopDomain) {
      return "";
    }

    var src = new URL("/widget/chat", backendOrigin);
    src.searchParams.set("shop", shopDomain);
    src.searchParams.set("embed", "1");
    src.searchParams.set("entry_url", window.location.href);
    src.searchParams.set("session_token", ensureSessionToken(root));
    if (customerReference) {
      src.searchParams.set("customer_reference", customerReference);
    }
    return src.toString();
  }

  function initRoot(root) {
    if (!root || root.dataset.zeroChatMounted === "true") {
      return;
    }

    var side = root.dataset.side === "left" ? "left" : "right";
    var launcherLabel = String(root.dataset.launcherLabel || "Chatta con noi");
    var panelTitle = String(root.dataset.panelTitle || "Zero chat");
    var openByDefault = root.dataset.openByDefault === "true";
    var height = parseInt(root.dataset.height || "720", 10);
    var offsetX = parseInt(root.dataset.offsetX || "20", 10);
    var offsetY = parseInt(root.dataset.offsetY || "20", 10);
    var iframeSrc = buildIframeSrc(root);

    if (!iframeSrc) {
      return;
    }

    root.dataset.zeroChatMounted = "true";
    ensureSessionToken(root);
    trackInitialEvents(root);
    bindAddToCartTracking(root);

    var shell = document.createElement("div");
    shell.className = "zero-chat-embed zero-chat-embed--" + side;
    shell.style.setProperty("--zero-chat-height", String(height) + "px");
    shell.style.setProperty("--zero-chat-offset-x", String(offsetX) + "px");
    shell.style.setProperty("--zero-chat-offset-y", String(offsetY) + "px");

    var panel = document.createElement("div");
    panel.className = "zero-chat-embed__panel";
    panel.setAttribute("role", "dialog");
    panel.setAttribute("aria-label", panelTitle);

    var frame = document.createElement("iframe");
    frame.setAttribute("title", panelTitle);
    frame.setAttribute("loading", "lazy");
    frame.setAttribute("allow", "clipboard-write");
    panel.appendChild(frame);

    var launcher = document.createElement("button");
    launcher.type = "button";
    launcher.className = "zero-chat-embed__launcher";
    launcher.setAttribute("aria-expanded", "false");
    launcher.innerHTML =
      '<span class="zero-chat-embed__launcher-badge">Z</span><span>' +
      launcherLabel +
      "</span>";

    function setOpen(nextOpen) {
      if (nextOpen) {
        ensureFrameSrc(frame, iframeSrc);
      }

      shell.classList.toggle("is-open", nextOpen);
      launcher.setAttribute("aria-expanded", nextOpen ? "true" : "false");
      launcher.lastElementChild.textContent = nextOpen ? "Chiudi chat" : launcherLabel;
    }

    launcher.addEventListener("click", function () {
      setOpen(!shell.classList.contains("is-open"));
    });

    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape") {
        setOpen(false);
      }
    });

    shell.appendChild(panel);
    shell.appendChild(launcher);
    root.appendChild(shell);

    if (openByDefault) {
      setOpen(true);
    }
  }

  function initAll() {
    document.querySelectorAll("[data-zero-chat-root]").forEach(initRoot);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", initAll);
  } else {
    initAll();
  }
})();
