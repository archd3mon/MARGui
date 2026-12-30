import json
import time
from pathlib import Path
from playwright.sync_api import sync_playwright

CHROME = r"C:\Program Files\Google\Chrome\Application\chrome.exe"
URL = "http://127.0.0.1:4173/"
OUT_DIR = Path(r"c:\Users\jayant\Documents\College\MARG\lite\docs\screenshots")
OUT_DIR.mkdir(parents=True, exist_ok=True)

report = {"console_errors": [], "failed_requests": [], "external_geocode_calls": [], "checks": {}}

with sync_playwright() as p:
    browser = p.chromium.launch(executable_path=CHROME, headless=True)

    # 1. Desktop 1440x900
    ctx = browser.new_context(viewport={"width": 1440, "height": 900}, device_scale_factor=1)
    page = ctx.new_page()
    page.on("console", lambda m: report["console_errors"].append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: report["console_errors"].append(str(e)))
    page.on("request", lambda r: report["external_geocode_calls"].append(r.url) if ("nominatim" in r.url or "osrm" in r.url) else None)
    page.on("requestfailed", lambda r: report["failed_requests"].append(f"{r.url}: {r.failure}"))

    t0 = time.perf_counter()
    page.goto(URL, wait_until="domcontentloaded")
    page.wait_for_selector("text=40k places", timeout=15000)
    ready_ms = round((time.perf_counter() - t0) * 1000)
    time.sleep(0.8)  # let map tiles render
    report["checks"]["desktop_ready_ms"] = ready_ms
    report["checks"]["desktop_stats_initial"] = page.locator(".engine-stats").inner_text()
    page.screenshot(path=str(OUT_DIR / "desktop_1440_search.png"))

    # Local autocomplete search check
    origin_input = page.get_by_role("textbox", name="Origin")
    origin_input.click()
    origin_input.fill("Swargate")
    page.wait_for_selector(".suggestion-item", timeout=5000)
    suggestions = page.locator(".suggestion-name").all_inner_texts()
    report["checks"]["search_swargate_hits"] = suggestions
    page.get_by_label("Clear origin").click()

    # One-tap example trip #1: Shivaji Nagar -> Swargate
    page.get_by_role("button", name="Shivaji Nagar → Swargate").click()
    page.wait_for_selector(".route-card", timeout=10000)
    time.sleep(1.8)
    report["checks"]["desktop_stats_after_route"] = page.locator(".engine-stats").inner_text()
    report["checks"]["example_1_cards"] = [
        c.replace("\n", " | ") for c in page.locator(".route-card").all_inner_texts()
    ]
    page.screenshot(path=str(OUT_DIR / "desktop_1440_results.png"))

    # Click first route card -> itinerary
    page.locator(".route-card").first.click()
    page.wait_for_selector(".leg-item", timeout=5000)
    time.sleep(0.4)
    report["checks"]["example_1_legs_count"] = page.locator(".leg-item").count()
    page.screenshot(path=str(OUT_DIR / "desktop_1440_itinerary.png"))

    # Test example trips #2 and #3 quickly
    page.get_by_label("Back to routes").click()
    page.get_by_label("Back to search").click()
    page.get_by_role("button", name="Vanaz → Pune Railway Station").click()
    page.wait_for_selector(".route-card", timeout=10000)
    report["checks"]["example_2_cards"] = [
        c.replace("\n", " | ") for c in page.locator(".route-card").all_inner_texts()
    ]
    page.get_by_label("Back to search").click()
    page.get_by_role("button", name="Hinjawadi Phase 1 → Civil Court").click()
    page.wait_for_selector(".route-card", timeout=10000)
    time.sleep(1.5)
    report["checks"]["example_3_cards"] = [
        c.replace("\n", " | ") for c in page.locator(".route-card").all_inner_texts()
    ]
    page.screenshot(path=str(OUT_DIR / "desktop_1440_pink_line.png"))

    # Check OSM attribution visible
    attr_text = page.locator(".leaflet-control-attribution").inner_text()
    report["checks"]["osm_attribution"] = attr_text

    # 2. Embed mode (?embed=1)
    page.goto(URL + "?embed=1", wait_until="domcontentloaded")
    page.wait_for_selector(".embed-pill", timeout=10000)
    page.wait_for_selector("text=40k places", timeout=15000)
    topbar_count = page.locator(".topbar").count()
    report["checks"]["embed_topbar_count"] = topbar_count
    page.screenshot(path=str(OUT_DIR / "desktop_1440_embed.png"))
    ctx.close()

    # 3. Mobile 390x844
    mctx = browser.new_context(viewport={"width": 390, "height": 844}, device_scale_factor=2, is_mobile=True, has_touch=True)
    mp = mctx.new_page()
    mp.on("console", lambda m: report["console_errors"].append(f"[mobile] {m.text}") if m.type == "error" else None)
    mp.on("pageerror", lambda e: report["console_errors"].append(f"[mobile] {e}"))
    mp.goto(URL, wait_until="domcontentloaded")
    mp.wait_for_selector("text=40k places", timeout=15000)
    time.sleep(0.8)
    mp.screenshot(path=str(OUT_DIR / "mobile_390_search.png"))

    mp.get_by_role("button", name="Vanaz → Pune Railway Station").click()
    mp.wait_for_selector(".route-card", timeout=10000)
    time.sleep(1.8)
    report["checks"]["mobile_stats_after_route"] = mp.locator(".engine-stats").inner_text()
    mp.screenshot(path=str(OUT_DIR / "mobile_390_results.png"))
    mctx.close()

    # 4. Throttled mid-range phone over simulated 4G (CDP 4x CPU + 9 Mbps / 170 ms RTT)
    tctx = browser.new_context(viewport={"width": 390, "height": 844}, is_mobile=True, has_touch=True)
    tp = tctx.new_page()
    cdp = tctx.new_cdp_session(tp)
    cdp.send("Emulation.setCPUThrottlingRate", {"rate": 4})
    cdp.send(
        "Network.emulateNetworkConditions",
        {
            "offline": False,
            "latency": 150,
            "downloadThroughput": int(9 * 1024 * 1024 / 8),  # 9 Mbps 4G
            "uploadThroughput": int(1.5 * 1024 * 1024 / 8),
        },
    )
    t_start = time.perf_counter()
    tp.goto(URL, wait_until="domcontentloaded")
    tp.wait_for_selector("text=Offline-ready", timeout=30000)
    tti_ms = round((time.perf_counter() - t_start) * 1000)
    tp.wait_for_selector("button.example-btn:not([disabled])", timeout=15000)
    tp.get_by_role("button", name="Hinjawadi Phase 1 → Civil Court").click()
    tp.wait_for_selector(".route-card", timeout=15000)
    throttled_stats = tp.locator(".engine-stats").inner_text()
    report["checks"]["throttled_4g_4x_tti_ms"] = tti_ms
    report["checks"]["throttled_4g_4x_stats"] = throttled_stats
    tctx.close()

    browser.close()

print(json.dumps(report, indent=2))
(OUT_DIR.parent / "ui_verify_report.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
