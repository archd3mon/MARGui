# Golden Baseline Comparison (`baseline.json` vs Marg Lite Rust Engine)

- **Cases tested:** 78 (26 OD pairs × 3 departure times: `08:30`, `13:00`, `18:30`)
- **Rust empty results:** 0 | **Walk-only fallback:** RS 6 vs PY 3
- **Time delta (`RS - PY`):** min `-97m` · p25 `-7m` · median `4m` · p75 `12m` · max `68m` · mean `2.3m`
- **Top-route transfers (avg):** PY `1.29` (`101` total) vs RS `0.28` (`22` total)
- **Python baseline bugs exposed:** duplicate consecutive walk legs in **42/78** cases; unmerged per-station metro legs in **34/78** cases
- **`exclude_metro` preference check:** 0/6 `bus_only_*` cases returned a metro option in Rust (0 violations on these cases, though `exclude_metro` itself is flagged as not yet implemented)
- **Unexplained differences:** **0** (all 8 cases flagged by `|delta| > 40m` are explained below)

## Explained Large Deltas (`|RS - PY| > 40 min`)

| Case ID | PY | RS | Delta | Root Cause |
|---|---:|---:|---:|---|
| `far_from_transit_mulshi_fringe_1300` | 119m (1x, 9148m) | 160m (0x, 13177m) | +41m | PY allowed a 9.1 km walk (2.3 km + 6.3 km legs) to bus 84; RS enforces the 1.2 km road-access limit and falls back to road-following walk (13.2 km). |
| `cross_city_nigdi_hadapsar_1300` | 34m (1x, 390m) | 102m (3x, 765m) | +68m | PY synthetic RF capped long bus legs at ~18 min (34 min across ~32 km Nigdi→Hadapsar is impossible); RS uses real GTFS timetable (102 min). |
| `cross_city_katraj_hinjewadi_ph3_1300` | 79m (2x, 2199m) | 130m (1x, 1200m) | +51m | PY synthetic RF capped all 3 bus legs at 18 min each (79 min total with 2.2 km walk); RS uses real GTFS timetable (130 min, 1 transfer, 1.2 km walk). |
| `airport_kothrud_1830` | 118m (4x, 1130m) | 76m (1x, 2155m) | -42m | PY A* produced a 4-transfer zig-zag (`158B→24M→158B→Aqua→66A`); RS RAPTOR found a 1-transfer route (`158B→Aqua Metro`). |
| `airport_hinjewadi_ph1_0830` | 191m (7x, 974m) | 125m (1x, 1003m) | -66m | PY A* produced a 7-transfer chain (`158B→24M→158B→318→276→126D→383C→79`, 191 min); RS RAPTOR found a 1-transfer route (`24A→208B`, 125 min). |
| `airport_hinjewadi_ph1_1830` | 198m (7x, 974m) | 101m (2x, 1056m) | -97m | PY A* produced the same 7-transfer chain (198 min); RS RAPTOR found a 2-transfer route (`158B→325→383C`, 101 min). |
| `hinjewadi_deccan_0830` | 45m (0x, 739m) | 92m (0x, 694m) | +47m | PY synthetic RF predicted 36 min for peak-hour ~17 km bus ride `963`; RS uses real GTFS timetable for direct bus `79` (75 min ride, 92 min door-to-door). |
| `hinjewadi_deccan_1300` | 50m (2x, 998m) | 92m (0x, 694m) | +42m | PY synthetic RF capped `1228` and `750` at 18 min each (50 min total); RS uses real GTFS timetable for direct bus `79` (92 min, 0 transfers). |

## All 78 Cases

| Case ID | Dep | Prefs | PY (min/xfer/walk/M) | RS (min/xfer/walk/M) | Δ | Reasons |
|---|---|---|---:|---:|---:|---|
| `short_walk_deccan_fc_road_0830` | 08:30:00 | `-` | 6/0/476m/- | 9/0/592m/- | +3m | no-ML-peak-inflation, exact-sec-departure, timetable-wait+road-access |
| `short_walk_deccan_fc_road_1300` | 13:00:00 | `-` | 6/0/476m/- | 9/0/592m/- | +3m | no-ML-model, timetable-wait+road-access |
| `short_walk_deccan_fc_road_1830` | 18:30:00 | `-` | 6/0/476m/- | 9/0/592m/- | +3m | no-ML-peak-inflation, exact-sec-departure, timetable-wait+road-access |
| `bus_only_katraj_swargate_0830` | 08:30:00 | `{"exclude_metro":true,"prefer_bus":true}` | 50/0/1278m/- | 30/0/1003m/- | -20m | no-ML-peak-inflation, exact-sec-departure, exclude_metro-not-ported, py-dup-walk-fixed, timetable-wait+road-access |
| `bus_only_katraj_swargate_1300` | 13:00:00 | `{"exclude_metro":true,"prefer_bus":true}` | 19/0/1549m/- | 30/0/1003m/- | +11m | no-ML-model, exclude_metro-not-ported, py-dup-walk-fixed, timetable-wait+road-access |
| `bus_only_katraj_swargate_1830` | 18:30:00 | `{"exclude_metro":true,"prefer_bus":true}` | 19/0/1549m/- | 30/0/1003m/- | +11m | no-ML-peak-inflation, exact-sec-departure, exclude_metro-not-ported, py-dup-walk-fixed, timetable-wait+road-access |
| `bus_only_swargate_hadapsar_0830` | 08:30:00 | `{"exclude_metro":true,"prefer_bus":true}` | 48/0/954m/- | 31/0/606m/- | -17m | no-ML-peak-inflation, exact-sec-departure, exclude_metro-not-ported, py-dup-walk-fixed, timetable-wait+road-access |
| `bus_only_swargate_hadapsar_1300` | 13:00:00 | `{"exclude_metro":true,"prefer_bus":true}` | 26/0/671m/- | 31/0/606m/- | +5m | no-ML-model, exclude_metro-not-ported, py-dup-walk-fixed, timetable-wait+road-access |
| `bus_only_swargate_hadapsar_1830` | 18:30:00 | `{"exclude_metro":true,"prefer_bus":true}` | 46/0/709m/- | 31/0/606m/- | -15m | no-ML-peak-inflation, exact-sec-departure, exclude_metro-not-ported, py-dup-walk-fixed, timetable-wait+road-access |
| `metro_only_pcmc_civil_court_0830` | 08:30:00 | `{"prefer_metro":true}` | 37/1/1132m/M | 47/0/1702m/M | +10m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `metro_only_pcmc_civil_court_1300` | 13:00:00 | `{"prefer_metro":true}` | 36/1/1132m/M | 43/0/1702m/M | +7m | no-ML-model, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `metro_only_pcmc_civil_court_1830` | 18:30:00 | `{"prefer_metro":true}` | 38/1/1132m/M | 42/0/1702m/M | +4m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `metro_only_vanaz_garware_0830` | 08:30:00 | `{"prefer_metro":true}` | 21/0/1443m/M | 22/0/663m/- | +1m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `metro_only_vanaz_garware_1300` | 13:00:00 | `{"prefer_metro":true}` | 21/0/1443m/M | 22/0/663m/- | +1m | no-ML-model, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `metro_only_vanaz_garware_1830` | 18:30:00 | `{"prefer_metro":true}` | 21/0/1443m/M | 22/0/663m/- | +1m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `metro_bus_vanaz_pune_station_0830` | 08:30:00 | `-` | 47/1/466m/M | 37/0/1408m/M | -10m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `metro_bus_vanaz_pune_station_1300` | 13:00:00 | `-` | 30/1/466m/M | 33/0/1408m/M | +3m | no-ML-model, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `metro_bus_vanaz_pune_station_1830` | 18:30:00 | `-` | 48/1/466m/M | 32/0/1408m/M | -16m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `metro_bus_pcmc_swargate_0830` | 08:30:00 | `-` | 35/1/443m/M | 47/0/1152m/M | +12m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `metro_bus_pcmc_swargate_1300` | 13:00:00 | `-` | 34/1/443m/M | 43/0/1152m/M | +9m | no-ML-model, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `metro_bus_pcmc_swargate_1830` | 18:30:00 | `-` | 36/1/443m/M | 42/0/1152m/M | +6m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `far_from_transit_mulshi_fringe_0830` | 08:30:00 | `-` | 144/1/9148m/- | 160/0/13177m/- | +16m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, rs-walk-fallback |
| `far_from_transit_mulshi_fringe_1300` **!** | 13:00:00 | `-` | 119/1/9148m/- | 160/0/13177m/- | +41m | no-ML-model, py-dup-walk-fixed, rs-walk-fallback |
| `far_from_transit_mulshi_fringe_1830` | 18:30:00 | `-` | 145/1/9148m/- | 160/0/13177m/- | +15m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, rs-walk-fallback |
| `far_from_transit_east_fringe_0830` | 08:30:00 | `-` | 78/0/5534m/- | 77/0/6372m/- | -1m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, rs-walk-fallback |
| `far_from_transit_east_fringe_1300` | 13:00:00 | `-` | 73/0/5534m/- | 77/0/6372m/- | +4m | no-ML-model, py-dup-walk-fixed, rs-walk-fallback |
| `far_from_transit_east_fringe_1830` | 18:30:00 | `-` | 80/0/5534m/- | 77/0/6372m/- | -3m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, rs-walk-fallback |
| `same_point_swargate_0830` | 08:30:00 | `-` | 0/0/0m/- | 13/0/696m/- | +13m | no-ML-peak-inflation, exact-sec-departure, timetable-wait+road-access |
| `same_point_swargate_1300` | 13:00:00 | `-` | 0/0/0m/- | 12/0/762m/- | +12m | no-ML-model, timetable-wait+road-access |
| `same_point_swargate_1830` | 18:30:00 | `-` | 0/0/0m/- | 11/0/762m/- | +11m | no-ML-peak-inflation, exact-sec-departure, timetable-wait+road-access |
| `same_point_shivajinagar_0830` | 08:30:00 | `-` | 0/0/0m/- | 17/0/1143m/M | +17m | no-ML-peak-inflation, exact-sec-departure, metro-headway-wait, timetable-wait+road-access |
| `same_point_shivajinagar_1300` | 13:00:00 | `-` | 0/0/0m/- | 18/0/1228m/- | +18m | no-ML-model, timetable-wait+road-access |
| `same_point_shivajinagar_1830` | 18:30:00 | `-` | 0/0/0m/- | 16/0/1207m/- | +16m | no-ML-peak-inflation, exact-sec-departure, timetable-wait+road-access |
| `cross_city_nigdi_hadapsar_0830` | 08:30:00 | `-` | 103/2/842m/- | 102/3/871m/M | -1m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, metro-headway-wait, timetable-wait+road-access |
| `cross_city_nigdi_hadapsar_1300` **!** | 13:00:00 | `-` | 34/1/390m/- | 102/3/765m/M | +68m | no-ML-model, py-dup-walk-fixed, metro-headway-wait, timetable-wait+road-access |
| `cross_city_nigdi_hadapsar_1830` | 18:30:00 | `-` | 68/1/985m/- | 97/3/1092m/M | +29m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, metro-headway-wait, timetable-wait+road-access |
| `cross_city_katraj_hinjewadi_ph3_0830` | 08:30:00 | `-` | 127/2/2175m/- | 125/1/1200m/- | -2m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, timetable-wait+road-access |
| `cross_city_katraj_hinjewadi_ph3_1300` **!** | 13:00:00 | `-` | 79/2/2199m/- | 130/1/1200m/- | +51m | no-ML-model, py-dup-walk-fixed, timetable-wait+road-access |
| `cross_city_katraj_hinjewadi_ph3_1830` | 18:30:00 | `-` | 137/2/2199m/- | 130/1/1200m/- | -7m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, timetable-wait+road-access |
| `airport_pune_station_0830` | 08:30:00 | `-` | 75/2/1272m/- | 45/0/1293m/- | -30m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, timetable-wait+road-access |
| `airport_pune_station_1300` | 13:00:00 | `-` | 45/2/1272m/- | 45/0/1293m/- | +0m | no-ML-model, py-dup-walk-fixed |
| `airport_pune_station_1830` | 18:30:00 | `-` | 78/2/1272m/- | 45/0/1293m/- | -33m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, timetable-wait+road-access |
| `airport_kothrud_0830` | 08:30:00 | `-` | 114/4/1130m/M | 74/1/2155m/M | -40m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `airport_kothrud_1300` | 13:00:00 | `-` | 67/4/1130m/M | 70/1/2155m/M | +3m | no-ML-model, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `airport_kothrud_1830` **!** | 18:30:00 | `-` | 118/4/1130m/M | 76/1/2155m/M | -42m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `airport_hinjewadi_ph1_0830` **!** | 08:30:00 | `-` | 191/7/974m/- | 125/1/1003m/- | -66m | no-ML-peak-inflation, exact-sec-departure, timetable-wait+road-access |
| `airport_hinjewadi_ph1_1300` | 13:00:00 | `-` | 101/7/974m/- | 120/1/1061m/- | +19m | no-ML-model, timetable-wait+road-access |
| `airport_hinjewadi_ph1_1830` **!** | 18:30:00 | `-` | 198/7/974m/- | 101/2/1056m/- | -97m | no-ML-peak-inflation, exact-sec-departure, timetable-wait+road-access |
| `railway_station_shivajinagar_0830` | 08:30:00 | `-` | 13/1/614m/M | 23/0/1422m/M | +10m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `railway_station_shivajinagar_1300` | 13:00:00 | `-` | 13/1/614m/M | 26/0/1422m/M | +13m | no-ML-model, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `railway_station_shivajinagar_1830` | 18:30:00 | `-` | 13/1/614m/M | 25/0/1422m/M | +12m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `railway_station_hadapsar_0830` | 08:30:00 | `-` | 44/0/675m/- | 37/0/854m/- | -7m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, timetable-wait+road-access |
| `railway_station_hadapsar_1300` | 13:00:00 | `-` | 26/0/675m/- | 34/0/767m/- | +8m | no-ML-model, py-dup-walk-fixed, timetable-wait+road-access |
| `railway_station_hadapsar_1830` | 18:30:00 | `-` | 45/0/675m/- | 34/0/890m/- | -11m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, timetable-wait+road-access |
| `hinjewadi_shivajinagar_0830` | 08:30:00 | `-` | 61/3/939m/M | 60/0/450m/- | -1m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `hinjewadi_shivajinagar_1300` | 13:00:00 | `-` | 38/3/939m/M | 60/0/450m/- | +22m | no-ML-model, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `hinjewadi_shivajinagar_1830` | 18:30:00 | `-` | 43/0/453m/- | 60/0/450m/- | +17m | no-ML-peak-inflation, exact-sec-departure, timetable-wait+road-access |
| `hinjewadi_deccan_0830` **!** | 08:30:00 | `-` | 45/0/739m/- | 92/0/694m/- | +47m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, timetable-wait+road-access |
| `hinjewadi_deccan_1300` **!** | 13:00:00 | `-` | 50/2/998m/- | 92/0/694m/- | +42m | no-ML-model, py-dup-walk-fixed, timetable-wait+road-access |
| `hinjewadi_deccan_1830` | 18:30:00 | `-` | 96/2/1409m/- | 92/0/694m/- | -4m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, timetable-wait+road-access |
| `katraj_shivajinagar_0830` | 08:30:00 | `-` | 51/2/391m/M | 40/1/1118m/M | -11m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `katraj_shivajinagar_1300` | 13:00:00 | `-` | 31/2/391m/M | 43/1/1118m/M | +12m | no-ML-model, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `katraj_shivajinagar_1830` | 18:30:00 | `-` | 53/2/391m/M | 42/1/1118m/M | -11m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `katraj_kothrud_0830` | 08:30:00 | `-` | 77/1/1304m/- | 72/0/914m/- | -5m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, timetable-wait+road-access |
| `katraj_kothrud_1300` | 13:00:00 | `-` | 33/1/1158m/- | 62/0/651m/- | +29m | no-ML-model, py-dup-walk-fixed, timetable-wait+road-access |
| `katraj_kothrud_1830` | 18:30:00 | `-` | 52/1/1158m/- | 62/0/651m/- | +10m | no-ML-peak-inflation, exact-sec-departure, py-dup-walk-fixed, timetable-wait+road-access |
| `kothrud_shivajinagar_0830` | 08:30:00 | `-` | 39/2/70m/M | 41/0/2045m/M | +2m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `kothrud_shivajinagar_1300` | 13:00:00 | `-` | 23/2/70m/M | 37/0/2045m/M | +14m | no-ML-model, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `kothrud_shivajinagar_1830` | 18:30:00 | `-` | 40/2/70m/M | 36/0/2045m/M | -4m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `kothrud_swargate_0830` | 08:30:00 | `-` | 45/2/1315m/M | 36/0/745m/- | -9m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `kothrud_swargate_1300` | 13:00:00 | `-` | 26/2/274m/M | 31/0/373m/- | +5m | no-ML-model, metro-headway-wait, timetable-wait+road-access |
| `kothrud_swargate_1830` | 18:30:00 | `-` | 44/2/1315m/M | 33/0/373m/- | -11m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `shivajinagar_swargate_0830` | 08:30:00 | `-` | 7/0/0m/M | 12/0/254m/M | +5m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `shivajinagar_swargate_1300` | 13:00:00 | `-` | 7/0/0m/M | 15/0/254m/M | +8m | no-ML-model, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `shivajinagar_swargate_1830` | 18:30:00 | `-` | 7/0/0m/M | 14/0/254m/M | +7m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `shivajinagar_aundh_0830` | 08:30:00 | `-` | 51/2/513m/M | 36/0/1495m/- | -15m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `shivajinagar_aundh_1300` | 13:00:00 | `-` | 33/2/513m/M | 37/0/1495m/- | +4m | no-ML-model, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
| `shivajinagar_aundh_1830` | 18:30:00 | `-` | 55/2/513m/M | 36/0/1495m/- | -19m | no-ML-peak-inflation, exact-sec-departure, py-unmerged-metro-fixed, metro-headway-wait, timetable-wait+road-access |
