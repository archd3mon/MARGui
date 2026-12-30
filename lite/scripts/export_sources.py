"""Export pickle/SQLite/Python source data from marg/research/revision-1 into neutral formats.

Rust must never parse pickle. Run this once before running the `packer` CLI.
Usage:
    uv run --with networkx --with shapely python lite/scripts/export_sources.py \
        --src-root <path-to-extracted-marg-src> \
        --out-dir lite/.stage
"""

from __future__ import annotations

import argparse
import ast
import json
import pickle
import sqlite3
from pathlib import Path


def extract_python_literal_dict(py_path: Path, var_name: str):
    """Safely extract a top-level dict/list literal from a Python file without importing it."""
    tree = ast.parse(py_path.read_text(encoding="utf-8"), filename=str(py_path))
    for node in tree.body:
        if isinstance(node, ast.Assign):
            for target in node.targets:
                if isinstance(target, ast.Name) and target.id == var_name:
                    return ast.literal_eval(node.value)
    raise ValueError(f"Variable {var_name!r} not found in {py_path}")


def export_graph(gpickle_path: Path, out_dir: Path) -> dict:
    with open(gpickle_path, "rb") as f:
        G = pickle.load(f)

    # Sort nodes deterministically by kind then stringified id
    road_nodes = []
    bus_nodes = []
    metro_nodes = []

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
        else:
            road_nodes.append(rec)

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

    return {
        "nodes": len(road_nodes) + len(bus_nodes) + len(metro_nodes),
        "road_nodes": len(road_nodes),
        "bus_nodes": len(bus_nodes),
        "metro_nodes": len(metro_nodes),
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
    args = parser.parse_args()

    out_dir: Path = args.out_dir
    out_dir.mkdir(parents=True, exist_ok=True)
    src = args.src_root

    graph_stats = export_graph(src / "pump/data/processed/multimodal_graph.gpickle", out_dir)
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
