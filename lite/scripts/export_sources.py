"""Export pickle/SQLite/Python source data from marg/research/revision-1 into neutral formats.

Optionally merges extra metro lines (e.g. Pune Metro Line 3 Pink Line) into staged outputs
without modifying any upstream repository data files.

Rust must never parse pickle. Run this once before running the `packer` CLI.
Usage:
    uv run --with networkx --with shapely python lite/scripts/export_sources.py \
        --src-root <path-to-extracted-marg-src> \
        --out-dir lite/.stage \
        --pink-line lite/data/pink_line.json
"""

from __future__ import annotations

import argparse
import ast
import csv
import json
import math
import pickle
import sqlite3
from pathlib import Path


def haversine_m(lat1: float, lon1: float, lat2: float, lon2: float) -> float:
    r = 6_371_000.0
    p1 = math.radians(lat1)
    p2 = math.radians(lat2)
    dp = p2 - p1
    dl = math.radians(lon2 - lon1)
    a = math.sin(dp * 0.5) ** 2 + math.cos(p1) * math.cos(p2) * math.sin(dl * 0.5) ** 2
    return 2.0 * r * math.atan2(math.sqrt(a), math.sqrt(max(0.0, 1.0 - a)))


def extract_python_literal_dict(py_path: Path, var_name: str):
    """Safely extract a top-level dict/list literal from a Python file without importing it."""
    tree = ast.parse(py_path.read_text(encoding="utf-8"), filename=str(py_path))
    for node in tree.body:
        if isinstance(node, ast.Assign):
            for target in node.targets:
                if isinstance(target, ast.Name) and target.id == var_name:
                    return ast.literal_eval(node.value)
    raise ValueError(f"Variable {var_name!r} not found in {py_path}")


def load_pink_line_additions(pink_path: Path | None) -> tuple[list[dict], list[dict], int]:
    """Return (new_stations_excl_interchange, operational_chain, end_to_end_sec)."""
    if not pink_path or not pink_path.exists():
        return [], [], 0
    data = json.loads(pink_path.read_text(encoding="utf-8"))
    stations = data["stations"]
    operational = [s for s in stations if s.get("operational", True)]
    end_to_end_sec = int(data.get("end_to_end_sec", 2400))
    return stations, operational, end_to_end_sec


def export_graph(
    gpickle_path: Path,
    processed_dir: Path,
    out_dir: Path,
    pink_path: Path | None,
) -> dict:
    with open(gpickle_path, "rb") as f:
        G = pickle.load(f)

    # Sort nodes deterministically by kind then stringified id
    road_nodes = []
    bus_nodes = []
    metro_nodes = []
    existing_metro_ids = set()

    for n, d in G.nodes(data=True):
        s = str(n)
        ntype = d.get("type", "road_node")
        rec = {
            "id": s,
            "lat": float(d["lat"]),
            "lon": float(d["lon"]),
            "type": ntype,
        }
        if ntype == "bus_stop" or s.startswith("gtfs_"):
            rec["gtfs_stop_id"] = str(d.get("gtfs_stop_id", s[5:] if s.startswith("gtfs_") else s))
            rec["name"] = str(d.get("name", ""))
            bus_nodes.append(rec)
        elif ntype == "metro_station" or s.startswith("metro_"):
            rec["name"] = str(d.get("name", ""))
            rec["line"] = str(d.get("line", ""))
            rec["order"] = int(d.get("order", 0))
            metro_nodes.append(rec)
            existing_metro_ids.add(s)
        else:
            road_nodes.append(rec)

    # Prepare merged metro metadata for packer (defaults to original files if no pink line)
    base_metro_stations = json.loads((processed_dir / "metro_stations.json").read_text(encoding="utf-8"))
    with open(processed_dir / "metro_edges.csv", encoding="utf-8") as f:
        base_metro_edges = list(csv.DictReader(f))

    all_pink, op_pink, pink_total_sec = load_pink_line_additions(pink_path)
    extra_walk_edges: list[dict] = []
    extra_metro_edges: list[dict] = []
    added_pink_nodes = 0

    if op_pink:
        # Build list of road nodes with at least one edge for snapping Pink Line stations
        road_coords = [(r["id"], r["lat"], r["lon"]) for r in road_nodes]

        for s in op_pink:
            sid = s["id"]
            if sid in existing_metro_ids:
                # Update interchange label on Civil Court in merged metadata only
                for ms in base_metro_stations:
                    if ms["id"] == sid and "Pink" not in ms.get("line", ""):
                        ms["line"] = f"{ms['line']}/Pink"
                continue

            rec = {
                "id": sid,
                "lat": float(s["lat"]),
                "lon": float(s["lon"]),
                "type": "metro_station",
                "name": str(s["name"]),
                "line": "Pink",
                "order": int(s["order"]),
            }
            metro_nodes.append(rec)
            existing_metro_ids.add(sid)
            base_metro_stations.append({
                "id": sid,
                "name": str(s["name"]),
                "lat": float(s["lat"]),
                "lon": float(s["lon"]),
                "type": "metro_station",
                "line": "Pink",
                "order": int(s["order"]),
            })
            added_pink_nodes += 1

            # Connect to up to 3 nearest road nodes within 500 m (or 1 closest if beyond 500 m)
            slat, slon = float(s["lat"]), float(s["lon"])
            cands = []
            for rid, rlat, rlon in road_coords:
                if abs(rlat - slat) > 0.01 or abs(rlon - slon) > 0.01:
                    continue
                d = haversine_m(slat, slon, rlat, rlon)
                cands.append((d, rid))
            if not cands:
                # Widen fallback if station sits slightly past 1 km box
                for rid, rlat, rlon in road_coords:
                    d = haversine_m(slat, slon, rlat, rlon)
                    cands.append((d, rid))
            cands.sort(key=lambda x: x[0])
            chosen = [c for c in cands if c[0] <= 500.0][:3]
            if not chosen and cands:
                chosen = [cands[0]]
            for d_m, rid in chosen:
                length_m = max(d_m, 10.0)
                tt = length_m / 1.38
                extra_walk_edges.append({
                    "u": sid,
                    "v": rid,
                    "mode": "walk",
                    "length_m": length_m,
                    "travel_time": tt,
                })
                extra_walk_edges.append({
                    "u": rid,
                    "v": sid,
                    "mode": "walk",
                    "length_m": length_m,
                    "travel_time": tt,
                })

        # Compute distance-proportional travel times across the operational Pink Line chain
        seg_dists = []
        for a, b in zip(op_pink, op_pink[1:]):
            seg_dists.append(haversine_m(a["lat"], a["lon"], b["lat"], b["lon"]))
        total_dist = sum(seg_dists) or 1.0
        for a, b, dist_m in zip(op_pink, op_pink[1:], seg_dists):
            tt = max(30.0, pink_total_sec * (dist_m / total_dist))
            base_metro_edges.append({
                "from_station": a["id"],
                "to_station": b["id"],
                "line": "Pink",
            })
            extra_metro_edges.append({
                "u": a["id"],
                "v": b["id"],
                "mode": "metro",
                "line": "Pink",
                "length_m": dist_m,
                "travel_time": tt,
            })
            extra_metro_edges.append({
                "u": b["id"],
                "v": a["id"],
                "mode": "metro",
                "line": "Pink",
                "length_m": dist_m,
                "travel_time": tt,
            })

    # Write merged metro metadata into stage dir (never modifies upstream files!)
    (out_dir / "metro_stations.json").write_text(
        json.dumps(base_metro_stations, indent=2, ensure_ascii=False), encoding="utf-8"
    )
    with open(out_dir / "metro_edges.csv", "w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=["from_station", "to_station", "line"])
        w.writeheader()
        w.writerows(base_metro_edges)

    road_nodes.sort(key=lambda r: int(r["id"]) if r["id"].isdigit() else r["id"])
    bus_nodes.sort(key=lambda r: r["gtfs_stop_id"])
    metro_nodes.sort(key=lambda r: r["id"])

    nodes_path = out_dir / "graph_nodes.jsonl"
    with open(nodes_path, "w", encoding="utf-8", newline="\n") as f:
        for r in road_nodes:
            f.write(json.dumps(r, separators=(",", ":")) + "\n")
        for r in bus_nodes:
            f.write(json.dumps(r, separators=(",", ":")) + "\n")
        for r in metro_nodes:
            f.write(json.dumps(r, separators=(",", ":")) + "\n")

    edges_path = out_dir / "graph_edges.jsonl"
    mode_counts: dict[str, int] = {}
    geom_edges = 0
    geom_points = 0
    with open(edges_path, "w", encoding="utf-8", newline="\n") as f:
        for u, v, d in G.edges(data=True):
            mode = str(d.get("mode", "road"))
            mode_counts[mode] = mode_counts.get(mode, 0) + 1
            rec = {
                "u": str(u),
                "v": str(v),
                "mode": mode,
                "length_m": float(d.get("length_m", 0.0)),
                "travel_time": float(d.get("travel_time", 0.0)),
            }
            if mode == "metro":
                rec["line"] = str(d.get("line", ""))
            geom = d.get("geometry")
            if geom is not None and mode in ("road", "walk"):
                coords = [[round(float(lat), 6), round(float(lon), 6)] for lon, lat in geom.coords]
                if len(coords) >= 2:
                    rec["geom"] = coords
                    geom_edges += 1
                    geom_points += len(coords)
            f.write(json.dumps(rec, separators=(",", ":")) + "\n")

        for rec in extra_walk_edges + extra_metro_edges:
            m = rec["mode"]
            mode_counts[m] = mode_counts.get(m, 0) + 1
            f.write(json.dumps(rec, separators=(",", ":")) + "\n")

    return {
        "nodes": len(road_nodes) + len(bus_nodes) + len(metro_nodes),
        "road_nodes": len(road_nodes),
        "bus_nodes": len(bus_nodes),
        "metro_nodes": len(metro_nodes),
        "pink_line_operational_added": added_pink_nodes,
        "pink_line_total_stations": len(all_pink),
        "pink_line_walk_edges_added": len(extra_walk_edges),
        "pink_line_metro_edges_added": len(extra_metro_edges),
        "edges": sum(mode_counts.values()),
        "edge_modes": mode_counts,
        "geom_edges": geom_edges,
        "geom_points": geom_points,
    }


def export_pois(sqlite_path: Path, out_dir: Path) -> int:
    conn = sqlite3.connect(str(sqlite_path))
    conn.row_factory = sqlite3.Row
    cur = conn.execute(
        "SELECT name, alt_names, poi_type, lat, lon, importance FROM pois ORDER BY id"
    )
    pois_path = out_dir / "pois.jsonl"
    count = 0
    with open(pois_path, "w", encoding="utf-8", newline="\n") as f:
        for row in cur:
            name = (row["name"] or "").strip()
            if not name:
                continue
            rec = {
                "name": name,
                "alt": (row["alt_names"] or "").strip(),
                "type": (row["poi_type"] or "poi").strip() or "poi",
                "lat": float(row["lat"]),
                "lon": float(row["lon"]),
                "importance": float(row["importance"] if row["importance"] is not None else 0.5),
            }
            f.write(json.dumps(rec, ensure_ascii=False, separators=(",", ":")) + "\n")
            count += 1
    conn.close()
    return count


def export_places(utils_py: Path, search_py: Path, out_dir: Path) -> dict:
    master_dict = extract_python_literal_dict(utils_py, "PUNE_MASTER_PLACES")
    landmarks_list = extract_python_literal_dict(search_py, "LOCAL_LANDMARKS")

    master_places = []
    for name, info in master_dict.items():
        master_places.append({
            "name": str(name).strip(),
            "alt": str(info.get("alt", "")).strip(),
            "type": str(info.get("type", "locality")).strip(),
            "lat": float(info["lat"]),
            "lon": float(info["lon"]),
        })

    landmarks = []
    for info in landmarks_list:
        landmarks.append({
            "name": str(info["name"]).strip(),
            "alt": str(info.get("display_name", "")).strip(),
            "type": str(info.get("type", "landmark")).strip(),
            "lat": float(info["lat"]),
            "lon": float(info["lon"]),
        })

    with open(out_dir / "master_places.json", "w", encoding="utf-8") as f:
        json.dump(master_places, f, ensure_ascii=False, separators=(",", ":"))
    with open(out_dir / "landmarks.json", "w", encoding="utf-8") as f:
        json.dump(landmarks, f, ensure_ascii=False, separators=(",", ":"))

    return {"master_places": len(master_places), "landmarks": len(landmarks)}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--src-root", type=Path, required=True, help="Root containing pump/")
    parser.add_argument("--out-dir", type=Path, required=True, help="Output staging directory")
    parser.add_argument("--pink-line", type=Path, default=None, help="Optional Pune Metro Line 3 JSON")
    args = parser.parse_args()

    out_dir: Path = args.out_dir
    out_dir.mkdir(parents=True, exist_ok=True)
    src = args.src_root

    graph_stats = export_graph(
        src / "pump/data/processed/multimodal_graph.gpickle",
        src / "pump/data/processed",
        out_dir,
        args.pink_line,
    )
    poi_count = export_pois(src / "pump/data/processed/pune_poi.sqlite", out_dir)
    place_stats = export_places(
        src / "pump/backend/app/utils.py",
        src / "pump/backend/app/search/search.py",
        out_dir,
    )

    summary = {
        "graph": graph_stats,
        "pois": poi_count,
        "places": place_stats,
    }
    with open(out_dir / "export_summary.json", "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2)
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
