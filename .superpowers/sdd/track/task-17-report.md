# Task 17 report: Firefox add-ons and policies

Base: 5e1c5ff. Branch: sp7-track.

## Built
- desktop/browser/theme/manifest.json: theme add-on `theme@pikkoos.org` with the style colours.
- desktop/browser/extension/{manifest.json,background.js,content.js,popup.html,popup.js,popup.css}: MV3 add-on `browser@pikkoos.org`.
  - Shield: background counts `NS_ERROR_TRACKING_URI` errors per tab in memory, reset on each top-frame load, dropped when the tab closes.
  - Summarise: only on button press; content script returns innerText and title; popup caps text at 200,000 chars and title at 300, sends one native message (guarded against double send), shows the reply as a text node with the "on this device" tag. Host `error` replies (including agentd's v1 refusal) are shown as text. Missing host gives "Page summary isn't available in this copy of Firefox." Shield is independent.
- desktop/browser/policies.json and org.pikkoos.browser_host.json, exactly per brief.

## Left out
- All tests and Docker (test_*.py, fake-agentd.py, run.sh, firefox.Dockerfile, web-ext lint): founder ruling P36. Not run; the `/usr/lib/firefox/distribution/` fallback was therefore not exercised.
- Task 15's host (`pikko-browser-host`) is not on this branch; the popup follows the protocol in the plan.

## Concerns
- `host_permissions: ["<all_urls>"]` added: Firefox needs host access for webRequest events, and the brief's `<all_urls>` for the content script does not grant it. Observe-only (no webRequestBlocking).
- Added `data_collection_permissions` (`none`) and `strict_min_version` 140.0 for current Firefox rules; the popup only sends text to the local host on press.
- Event-page unload would lose in-memory counts (brief asks for in-memory).
- No icons shipped; the xpi packaging and signing are Task 31.
- Popup shows "in the cloud" if a future host reports where=cloud; the v1 host only reports device.
