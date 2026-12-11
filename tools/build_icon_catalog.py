#!/usr/bin/env python3
"""Build LabCanvas's open-icon catalogue.

Run from the app/ folder:

    python3 tools/build_icon_catalog.py

The script downloads only openly licensed artwork, keeps the existing
Bioicons set, adds figures from the Reactome Icon Library and the DBCLS
Togo Picture Gallery, then regenerates assets/icons/manifest.json and
src/icon_data.rs. Every run downloads each icon again and compares it with
the saved file; a saved file that doesn't match its source is replaced, and
the run lists the files it replaced.
"""

from __future__ import annotations

import csv
import io
import json
import re
import sys
import unicodedata
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "assets" / "icons"
MANIFEST = ICONS / "manifest.json"
RUST = ROOT / "src" / "icon_data.rs"

BIO_RAW = "https://raw.githubusercontent.com/duerrsimon/bioicons/main/"
BIO_TREE = "https://api.github.com/repos/duerrsimon/bioicons/git/trees/main?recursive=1"
BIO_META = "https://raw.githubusercontent.com/duerrsimon/bioicons/main/static/icons/icons.json"
TOGO_RAW = "https://dbarchive.biosciencedbc.jp/data/togo-pic/image/"
TOGO_CSV = TOGO_RAW + "20180926_togopic_masterfile.csv"
REACTOME_RAW = "https://raw.githubusercontent.com/reactome/reactome_illustrations/main/icons/"

# key, title, category, Bioicons file name, Bioicons category.
BIOICONS = [
    # GHS hazard diamonds (UNECE, CC0).
    ("safety_acute_toxicity", "Acute toxicity", "Safety", "acute-toxicity", "Safety_symbols"),
    ("safety_corrosive", "Corrosive", "Safety", "corrosive", "Safety_symbols"),
    ("safety_explosive", "Explosive", "Safety", "explosive", "Safety_symbols"),
    ("safety_flammable", "Flammable", "Safety", "flammable", "Safety_symbols"),
    ("safety_gas_pressure", "Gas under pressure", "Safety", "gas-under-pressure", "Safety_symbols"),
    ("safety_environment", "Hazardous to environment", "Safety", "hazardous-environment", "Safety_symbols"),
    ("safety_health_hazard", "Health hazard", "Safety", "health-hazard", "Safety_symbols"),
    ("safety_oxidizing", "Oxidising", "Safety", "oxidizing", "Safety_symbols"),
    ("safety_serious_health", "Serious health hazard", "Safety", "serious-health-hazard", "Safety_symbols"),
    ("safety_unknown", "Unknown danger", "Safety", "unknown-danger", "Safety_symbols"),
    # Lab equipment and techniques.
    ("water_bath", "Water bath", "Lab & equipment", "water_bath", "Lab_apparatus"),
    ("ln2_tank", "Liquid nitrogen tank", "Lab & equipment", "ln2_tank", "Lab_apparatus"),
    ("t75_flask", "T75 culture flask", "Lab & equipment", "T75_flask", "Lab_apparatus"),
    ("spinning_flask", "Spinner flask", "Lab & equipment", "spinning_flask", "Lab_apparatus"),
    ("chromatography", "Chromatography column", "Lab & equipment", "chromatography", "Lab_apparatus"),
    ("hplc", "HPLC instrument", "Lab & equipment", "Agilent_HPLC", "Lab_apparatus"),
    ("mass_spectrometer", "Mass spectrometer", "Lab & equipment", "mass-spectrometer-MS", "Lab_apparatus"),
    ("plate_reader", "Plate reader", "Lab & equipment", "tecan-plate-reader", "Lab_apparatus"),
    ("pcr_plate_384", "384-well PCR plate", "Lab & equipment", "384well_pcr_plate_kelly", "Lab_apparatus"),
    ("droplet_encapsulation", "Single-cell droplet", "Lab & equipment", "singlecell_droplet_overloading", "Lab_apparatus"),
    # DNA, RNA and chromatin.
    ("base_adenine", "Adenine", "DNA & genes", "adenine", "Nucleic_acids"),
    ("base_cytosine", "Cytosine", "DNA & genes", "cytosine", "Nucleic_acids"),
    ("base_guanine", "Guanine", "DNA & genes", "guanine", "Nucleic_acids"),
    ("base_thymine", "Thymine", "DNA & genes", "thymine", "Nucleic_acids"),
    ("base_uracil", "Uracil", "DNA & genes", "uracil", "Nucleic_acids"),
    ("nucleosome", "Nucleosome", "DNA & genes", "single_nucleosome", "Epigenetics"),
    # Cell culture.
    ("well_plate_6", "6-well plate", "Cells", "6_well_plate", "Cell_culture"),
    ("culture_dish", "Culture dish", "Cells", "CC_dish", "Cell_culture"),
    ("gfp_positive", "GFP-positive cells", "Cells", "GFP_positive", "Cell_culture"),
    ("cell_foci", "Cell foci", "Cells", "cells_foci", "Cell_culture"),
    ("hydrogel", "Hydrogel culture", "Cells", "hydrogel", "Cell_culture"),
    ("disease_model", "Disease model cells", "Cells", "disease_model", "Cell_culture"),
    # Vectors and sequencing.
    ("aav_vector", "AAV vector", "DNA & genes", "AAV_adenovirus", "Genetics"),
    ("lentiviral_library", "Lentiviral library", "DNA & genes", "Lentiviral_vector_library", "Genetics"),
    ("plasmid_library", "Plasmid library", "DNA & genes", "plasmid_library", "Genetics"),
    ("illumina_reads", "Illumina sequencing reads", "DNA & genes", "Illumina_sequencing_reads", "Genetics"),
    # Figures, plots and imaging.
    ("action_potential", "Action potential", "Data & imaging", "Action_potentials", "Scientific_graphs"),
    ("patch_clamp", "Patch-clamp recording", "Data & imaging", "patch_clamp_recording", "Scientific_graphs"),
    ("qpcr_plot", "qPCR curve", "Data & imaging", "qPCR_plot", "Scientific_graphs"),
    ("umap_plot", "UMAP clustering", "Data & imaging", "SingleCell_Clustering_DataReduction_UMAP", "Scientific_graphs"),
    ("bead_blue", "Blue fluorescent bead", "Data & imaging", "Fluoresent_bead_blue", "Imaging"),
    ("bead_green", "Green fluorescent bead", "Data & imaging", "Fluoresent_bead_green", "Imaging"),
    ("bead_red", "Red fluorescent bead", "Data & imaging", "Fluoresent_bead_red", "Imaging"),
    ("bead_yellow", "Yellow fluorescent bead", "Data & imaging", "Fluoresent_bead_yellow", "Imaging"),
    # Organisms and people.
    ("mosquito", "Mosquito", "Plants & animals", "Mosquito_gender", "Animals"),
    ("duckweed", "Duckweed", "Plants & animals", "Lemna", "Plants_Algae"),
    ("bladderwort", "Bladderwort trap", "Plants & animals", "Utricularia_trap", "Plants_Algae"),
    ("moss_gametophore", "Moss gametophore", "Plants & animals", "Moss_Gametophore", "Plants_Algae"),
    ("scientist_female", "Scientist", "People & models", "Scientist_female", "People-Other"),
    ("liver_hcc", "Liver with tumour", "Organs & body", "liver_with_hcc", "Human_physiology"),
]

# Bioicons artwork under CC BY 4.0; same fields as BIOICONS.
BIOICONS_CC_BY = [
    # DBCLS drawing; the Togo archive's own zebrafish file embeds a bitmap.
    ("zebrafish", "Zebrafish", "Plants & animals", "zebrafish_simplified", "Animals"),
]

# key, title, category, Togo SVG stem, designer.
TOGO = [
    ("brain_anatomy", "Brain", "Organs & body", "201704_brain", "Reiko Hagiwara"),
    ("cerebrum", "Cerebrum", "Organs & body", "201405_cerebrum", "riv7"),
    ("cerebellum", "Cerebellum", "Organs & body", "201405_cerebellem", "riv7"),
    ("lung", "Lungs", "Organs & body", "201405_lung", "riv7"),
    ("trachea", "Trachea and bronchi", "Organs & body", "201701_Trachea_and_Bronchial_tree", "Kaori Fujieda"),
    ("stomach", "Stomach", "Organs & body", "201405_stomach", "riv7"),
    ("colon", "Colon", "Organs & body", "201405_colon", "riv7"),
    ("pancreas", "Pancreas", "Organs & body", "201405_pancreas", "riv7"),
    ("spleen", "Spleen", "Organs & body", "201405_spleen", "riv7"),
    ("bladder", "Bladder", "Organs & body", "201405_bladder", "riv7"),
    ("bone", "Bone", "Organs & body", "201405_bone", "riv7"),
    ("skeletal_muscle", "Skeletal muscle", "Organs & body", "201405_skeletal_muscle", "riv7"),
    ("eye", "Eye", "Organs & body", "201405_eye", "riv7"),
    ("skin", "Skin", "Organs & body", "201405_skin", "riv7"),
    ("uterus", "Uterus", "Organs & body", "201405_uterus", "riv7"),
    ("ovary", "Ovary", "Organs & body", "201405_ovary", "riv7"),
    ("prostate", "Prostate", "Organs & body", "201405_prostate", "riv7"),
    ("thyroid", "Thyroid gland", "Organs & body", "201405_thyroid_gland", "riv7"),
    ("adrenal_gland", "Adrenal gland", "Organs & body", "201405_adrenal_medulla", "riv7"),
    ("esophagus", "Esophagus", "Organs & body", "201405_esophagus", "riv7"),
    ("thymus", "Thymus", "Organs & body", "201405_thymus", "riv7"),
    ("lymph_node", "Lymph node", "Organs & body", "201405_lymph_node", "riv7"),
    ("artery", "Artery", "Organs & body", "201405_artery", "riv7"),
    ("vein", "Vein", "Organs & body", "201405_vein", "riv7"),
    ("spinal_cord", "Spinal cord", "Organs & body", "201405_spinal", "riv7"),
    ("retina", "Retina", "Organs & body", "201405_retina", "riv7"),
    ("medaka", "Medaka", "Plants & animals", "201108_medaka", "riv7"),
    ("rat", "Rat", "Plants & animals", "201109_rat", "riv7"),
    ("togo_xenopus", "Xenopus laevis", "Plants & animals", "201108_Xenopus_laevis", "riv7"),
    ("chicken", "Chicken", "Plants & animals", "201109_chicken", "riv7"),
    ("budding_yeast", "Budding yeast", "Microbes", "201108_budding_yeast", "riv7"),
    ("fission_yeast", "Fission yeast", "Microbes", "201108_fission_yeast", "riv7"),
    ("nematode", "Nematode", "Microbes", "201108_nematode", "riv7"),
    ("honeybee", "Honey bee", "Plants & animals", "201109_honey_bee", "riv7"),
    ("mouse_embryo", "Mouse embryo", "Plants & animals", "201309_mouse_embryo", "DBCLS TogoTV"),
    ("centrifuge", "Centrifuge", "Lab & equipment", "201106_centrifuge", "riv7"),
    ("thermal_cycler", "Thermal cycler", "Lab & equipment", "201103_thermalcycler_1", "riv7"),
    ("autoclave", "Autoclave", "Lab & equipment", "201104_autoclave", "riv7"),
    ("clean_bench", "Clean bench", "Lab & equipment", "201105_cleanbench", "riv7"),
    ("shaker", "Shaker", "Lab & equipment", "201107_shaker", "riv7"),
    ("sonicator", "Sonicator", "Lab & equipment", "201107_sonicator", "riv7"),
    ("ph_meter", "pH meter", "Lab & equipment", "201107_pHmeter", "riv7"),
    ("sem", "Scanning electron microscope", "Lab & equipment", "201107_SEM", "riv7"),
    ("tem", "Transmission electron microscope", "Lab & equipment", "201106_TEM", "riv7"),
    ("cell_sorter", "Cell sorter", "Lab & equipment", "201807_CellSorter", "Watanabe"),
    ("hela", "HeLa cell", "Cells", "201101_HeLa", "riv7"),
    ("hek293", "HEK293 cell", "Cells", "201101_HEK293", "riv7"),
    ("cho_cell", "CHO cell", "Cells", "201012_CHOcells", "riv7"),
    ("togo_neuron", "Neuron", "Cells", "201102_neuron", "Hiromasa Ono"),
    ("oligodendrocyte", "Oligodendrocyte", "Cells", "201102_oligodendrocyte", "Hiromasa Ono"),
    ("osteoblast", "Osteoblast", "Cells", "201102_osteoblast", "Hiromasa Ono"),
    ("chondrocyte", "Chondrocyte", "Cells", "201102_chondrocyte", "Hiromasa Ono"),
    ("togo_stem_cell", "Stem cell", "Cells", "201102_stem_cell", "Hiromasa Ono"),
    ("b_cell", "B cell", "Cells", "201308_B_cell", "DBCLS TogoTV"),
    ("platelet", "Platelet", "Cells", "201308_platelet", "DBCLS TogoTV"),
    ("sperm", "Sperm", "Cells", "201304_sperm", "DBCLS TogoTV"),
    ("human_figure", "Person", "People & models", "201203_human", "riv7"),
]

# key, title, category, Reactome icon id.
REACTOME = [
    ("re_body_organs", "Human body with organs", "Organs & body", "R-ICO-013956"),
    ("re_woman", "Woman", "People & models", "R-ICO-013532"),
    ("re_fetus", "Fetus", "People & models", "R-ICO-012715"),
    ("re_blood_vessel", "Blood vessel section", "Organs & body", "R-ICO-012472"),
    ("re_brain_section", "Brain section", "Organs & body", "R-ICO-012483"),
    ("re_lung_cancer", "Lungs with cancer", "Organs & body", "R-ICO-013964"),
    ("re_kidney_adrenal", "Kidneys and adrenal glands", "Organs & body", "R-ICO-012931"),
    ("re_neuron", "Neuron (cell)", "Cells", "R-ICO-013681"),
    ("re_astrocyte", "Astrocyte", "Cells", "R-ICO-012450"),
    ("re_fibroblast", "Fibroblast", "Cells", "R-ICO-014583"),
    ("re_macrophage", "Macrophage", "Cells", "R-ICO-012969"),
    ("re_neutrophil", "Neutrophil", "Cells", "R-ICO-013073"),
    ("re_dendritic_cell", "Dendritic cell", "Cells", "R-ICO-012618"),
    ("re_t_cell", "T cell", "Cells", "R-ICO-013420"),
    ("re_memory_cell", "Memory cell", "Cells", "R-ICO-013001"),
    ("re_nk_cell", "Natural killer cell", "Cells", "R-ICO-013063"),
    ("re_erythrocyte", "Erythrocyte", "Cells", "R-ICO-012689"),
    ("re_hepatocyte", "Hepatocyte", "Cells", "R-ICO-012817"),
    ("re_podocyte", "Podocyte", "Cells", "R-ICO-013200"),
    ("re_endothelial", "Endothelial cell", "Cells", "R-ICO-014492"),
    ("re_epithelial", "Epithelial cell", "Cells", "R-ICO-012679"),
    ("re_adipocyte", "Adipocyte", "Cells", "R-ICO-012403"),
    ("re_tumor_cell", "Tumour cell", "Cells", "R-ICO-014264"),
    ("re_apoptotic", "Apoptotic cell", "Cells", "R-ICO-012438"),
    ("re_sars_cov_2", "SARS-CoV-2", "Microbes", "R-ICO-014000"),
    ("re_hiv", "HIV virion", "Microbes", "R-ICO-013936"),
    ("re_influenza", "Influenza virus", "Microbes", "R-ICO-013938"),
    ("re_tuberculosis", "M. tuberculosis", "Microbes", "R-ICO-013940"),
    ("re_flagellate", "Flagellated bacterium", "Microbes", "R-ICO-014426"),
    ("re_nucleus", "Nucleus", "Cells", "R-ICO-013121"),
    ("re_golgi", "Golgi apparatus", "Cells", "R-ICO-012786"),
    ("re_lysosome", "Lysosome", "Cells", "R-ICO-013246"),
    ("re_peroxisome", "Peroxisome", "Cells", "R-ICO-013173"),
    ("re_centriole", "Centriole", "Cells", "R-ICO-012550"),
    ("re_cilium", "Cilium", "Cells", "R-ICO-012568"),
    ("re_actin", "Actin filament", "Cells", "R-ICO-012387"),
]


def fetch(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "LabCanvas icon catalogue"})
    with urllib.request.urlopen(req, timeout=90) as response:
        return response.read()


def normalize_svg(data: bytes) -> bytes:
    # A few DBCLS files are UTF-16. Store every icon as UTF-8 so the SVG
    # renderer reads it, and keep the XML declaration in step.
    if data.startswith((b"\xff\xfe", b"\xfe\xff")):
        text = data.decode("utf-16")
        text = re.sub(r'encoding="utf-16"', 'encoding="utf-8"', text, count=1, flags=re.I)
        return text.encode("utf-8")
    return data


def refresh_icon(url: str, target: Path, replaced: list[str]) -> None:
    """Download an icon and save it unless the saved file already matches."""
    data = normalize_svg(fetch(url))
    if not target.exists() or target.read_bytes() != data:
        if target.exists():
            replaced.append(target.name)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)


def rust_str(value: str) -> str:
    out = value.replace("\\", "\\\\").replace('"', '\\"')
    return '"' + out.replace("\n", "\\n") + '"'


def main() -> int:
    ICONS.mkdir(parents=True, exist_ok=True)

    old = json.loads(MANIFEST.read_text()) if MANIFEST.exists() else []
    known = {item["key"] for item in old}

    tree = json.loads(fetch(BIO_TREE))
    bio_paths = [x["path"] for x in tree.get("tree", []) if x["path"].endswith(".svg")]
    bio_path_set = set(bio_paths)
    bio_meta = json.loads(fetch(BIO_META))
    bio_lookup = {}
    bio_by_name = {}
    for item in bio_meta:
        lic = item.get("license")
        if lic not in ("cc-0", "cc-by-4.0"):
            continue
        bio_lookup.setdefault((lic, item["category"], item["name"]), item)
        bio_by_name.setdefault((lic, item["category"], item["name"]), []).append(item)

    def folder_key(name: str) -> str:
        # Author folders write spaces as underscores; case can differ too.
        return unicodedata.normalize("NFC", name).replace(" ", "_").casefold()

    def bio_author(path: str) -> str | None:
        # Bioicons paths are static/icons/<licence>/<category>/<author>/<name>.svg.
        parts = path.split("/")
        if len(parts) != 6 or not parts[5].endswith(".svg"):
            return None
        candidates = bio_by_name.get((parts[2], parts[3], parts[5][: -len(".svg")]), [])
        for meta in candidates:
            if folder_key(meta["author"]) == folder_key(parts[4]):
                return meta["author"]
        # A few upstream files are missing from icons.json. Bioicons stores every
        # file under its author's folder, so that folder names the author.
        if path in bio_path_set:
            return parts[4].replace("_", " ")
        return None

    entries = []
    missing = []
    replaced = []
    bio_lists = [(BIOICONS, "cc-0", "CC0 1.0"), (BIOICONS_CC_BY, "cc-by-4.0", "CC BY 4.0")]
    for key, title, category, name, bio_category, folder, licence in (
        (*row, folder, licence) for rows, folder, licence in bio_lists for row in rows
    ):
        meta = bio_lookup.get((folder, bio_category, name))
        if meta is None:
            missing.append(f"Bioicons metadata for {name}")
            continue
        matches = [p for p in bio_paths
                   if p.split("/")[-1] == name + ".svg" and f"/{folder}/{bio_category}/" in p]
        if not matches:
            missing.append(f"Bioicons file for {name}")
            continue
        path = matches[0]
        target = ICONS / (key + ".svg")
        refresh_icon(BIO_RAW + urllib.parse.quote(path, safe="/"), target, replaced)
        author = bio_author(path)
        if author is None:
            missing.append(f"Bioicons author for {path}")
            continue
        entries.append(dict(key=key, title=title, category=category, author=author,
                            license=licence, source="Bioicons", path=path, is_new=True))

    for key, title, category, stem, designer in TOGO:
        target = ICONS / (key + ".svg")
        refresh_icon(TOGO_RAW + stem + ".svg", target, replaced)
        entries.append(dict(key=key, title=title, category=category, author=designer,
                            license="CC BY 4.0", source="DBCLS TogoTV",
                            path=f"togo-pic/image/{stem}.svg", is_new=True))

    for key, title, category, icon_id in REACTOME:
        xml = fetch(REACTOME_RAW + icon_id + ".xml").decode("utf-8")
        designers = re.findall(r'<person[^>]*role="designer"[^>]*>(.*?)</person>', xml, re.S)
        designer = re.sub(r"<[^>]+>", "", designers[0]).strip() if designers else "Reactome"
        target = ICONS / (key + ".svg")
        refresh_icon(REACTOME_RAW + icon_id + ".svg", target, replaced)
        entries.append(dict(key=key, title=title, category=category, author=designer,
                            license="CC BY 4.0", source="Reactome",
                            path=f"reactome_illustrations/icons/{icon_id}.svg", is_new=True))

    if missing:
        print("Missing sources:", *missing, sep="\n  ")
        return 1

    new_keys = {item["key"] for item in entries}
    merged = [item for item in old if item["key"] not in new_keys] + entries
    for item in merged:
        item.setdefault("source", "Bioicons")
        item.setdefault("is_new", False)
        if item["source"] == "Bioicons":
            # Icons kept from an earlier manifest also take their author from the
            # Bioicons metadata, so a stale author (such as a category name) is replaced.
            author = bio_author(item["path"])
            if author is None:
                missing.append(f"Bioicons author for {item['path']}")
                continue
            item["author"] = author
            if not item.get("is_new"):
                # Icons kept from an earlier manifest are checked against
                # their source too, not only the ones listed above.
                refresh_icon(BIO_RAW + urllib.parse.quote(item["path"], safe="/"),
                             ICONS / (item["key"] + ".svg"), replaced)
        item["bytes"] = (ICONS / (item["key"] + ".svg")).stat().st_size
    if missing:
        print("Missing sources:", *missing, sep="\n  ")
        return 1
    MANIFEST.write_text(json.dumps(merged, indent=2, ensure_ascii=False) + "\n")

    lines = [
        "// Generated from assets/icons/manifest.json.",
        "// Open artwork: Bioicons (CC0 1.0), Reactome (CC BY 4.0) and",
        "// DBCLS Togo Picture Gallery (CC BY 4.0). See CREDITS.md.",
        "#[derive(Clone, Copy)]",
        "pub struct IconDef {",
        "    pub key: &'static str,",
        "    pub title: &'static str,",
        "    pub category: &'static str,",
        "    pub author: &'static str,",
        "    pub license: &'static str,",
        "    pub source: &'static str,",
        "    pub is_new: bool,",
        "    pub svg: &'static [u8],",
        "}",
        "",
        "pub static ICONS: &[IconDef] = &[",
    ]
    for item in merged:
        lines += [
            "    IconDef {",
            f"        key: {rust_str(item['key'])},",
            f"        title: {rust_str(item['title'])},",
            f"        category: {rust_str(item['category'])},",
            f"        author: {rust_str(item['author'])},",
            f"        license: {rust_str(item['license'])},",
            f"        source: {rust_str(item['source'])},",
            f"        is_new: {'true' if item.get('is_new') else 'false'},",
            f"        svg: include_bytes!(\"../assets/icons/{item['key']}.svg\"),",
            "    },",
        ]
    lines += ["];", ""]
    RUST.write_text("\n".join(lines))

    write_credits(merged)
    if replaced:
        print(f"Replaced {len(replaced)} icon files that didn't match their source:",
              *sorted(replaced), sep="\n  ")
    counts = {}
    for item in merged:
        counts[item["source"]] = counts.get(item["source"], 0) + 1
    print(f"{len(merged)} icons:", ", ".join(f"{v} {k}" for k, v in sorted(counts.items())))
    return 0


def write_credits(items: list[dict]) -> None:
    by_source = {}
    for item in items:
        by_source.setdefault(item["source"], []).append(item)
    lines = [
        "# Image credits",
        "",
        "LabCanvas ships only openly licensed scientific artwork. The app shows the",
        "same credits in Help → Image credits.",
        "",
    ]
    if "Bioicons" in by_source:
        bio_cc0 = [i for i in by_source["Bioicons"] if i["license"] == "CC0 1.0"]
        bio_by = [i for i in by_source["Bioicons"] if i["license"] != "CC0 1.0"]
        lines += [
            "## Bioicons (CC0 1.0)",
            "",
            f"{len(bio_cc0)} icons from https://bioicons.com, released under",
            "CC0 1.0. CC0 needs no attribution; the individual contributors are named",
            "in the manifest and in the app's credits dialog.",
            "",
        ]
        if bio_by:
            lines += [
                "## Bioicons (CC BY 4.0)",
                "",
                f"{len(bio_by)} icon{'' if len(bio_by) == 1 else 's'} from https://bioicons.com, "
                "licensed CC BY 4.0:",
                *(f"- {i['title']}: credit {i['author']} / CC-BY-4.0." for i in bio_by),
                "",
            ]
    if "Reactome" in by_source:
        lines += [
            "## Reactome Icon Library (CC BY 4.0)",
            "",
            f"{len(by_source['Reactome'])} icons from https://reactome.org/icon-lib,",
            "licensed CC BY 4.0. Credit: Reactome, © CSHL, OICR and EBI.",
            "Individual icon designers are named in the manifest.",
            "",
        ]
    if "DBCLS TogoTV" in by_source:
        lines += [
            "## DBCLS Togo Picture Gallery (CC BY 4.0)",
            "",
            f"{len(by_source['DBCLS TogoTV'])} icons from the Togo Picture Gallery,",
            "Database Center for Life Science (DBCLS).",
            "Required credit: © 2016 DBCLS TogoTV / CC-BY-4.0.",
            "https://dbarchive.biosciencedbc.jp/en/togo-pic/",
            "",
        ]
    lines += [
        "## Typeface and software",
        "",
        "Inter by Rasmus Andersson, SIL Open Font License 1.1.",
        "SVG rendering by resvg; user interface by egui and eframe.",
        "",
    ]
    (ICONS / "CREDITS.md").write_text("\n".join(lines))


if __name__ == "__main__":
    sys.exit(main())
