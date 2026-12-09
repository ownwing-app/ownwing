// Two jobs. 1: embed every catalog in locales/ (written by tools/scripts/i18n/i18n; the folder may
// not exist yet) into the executable. 2: for Windows targets, the icon, the manifest (per-monitor-v2
// DPI, common controls 6) and the version, compiled by windres (MinGW) or rc.exe.
use std::{env, fs, path::Path};

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let out = env::var("OUT_DIR").unwrap();

    let dir = Path::new(&manifest_dir).join("locales");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = fs::read_dir(&dir)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    files.sort();
    let mut catalogs = String::from("pub static CATALOGS: &[(&str, &str)] = &[\n");
    for p in files {
        let code = p.file_stem().unwrap().to_string_lossy();
        catalogs += &format!("    ({code:?}, include_str!({:?})),\n", p.display().to_string());
    }
    catalogs += "];\n";
    fs::write(Path::new(&out).join("locales.rs"), catalogs).unwrap();

    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let assets = Path::new(&manifest_dir).join("assets");
        println!("cargo:rerun-if-changed={}", assets.display());
        let version = env::var("CARGO_PKG_VERSION").unwrap();
        let mut n = version.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
        let (a, b, c) = (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0));
        let slash = |f: &str| assets.join(f).display().to_string().replace('\\', "/");
        let rc = format!(
            "1 ICON \"{icon}\"\n1 24 \"{manifest}\"\n\
1 VERSIONINFO\nFILEVERSION {a},{b},{c},0\nPRODUCTVERSION {a},{b},{c},0\nBEGIN\n BLOCK \"StringFileInfo\"\n BEGIN\n  BLOCK \"040904b0\"\n  BEGIN\n   VALUE \"FileDescription\", \"OwnWing Drive\"\n   VALUE \"ProductName\", \"OwnWing Drive\"\n   VALUE \"FileVersion\", \"{version}\"\n   VALUE \"ProductVersion\", \"{version}\"\n   VALUE \"OriginalFilename\", \"OwnWingDrive.exe\"\n   VALUE \"LegalCopyright\", \"MIT License\"\n  END\n END\n BLOCK \"VarFileInfo\"\n BEGIN\n  VALUE \"Translation\", 0x409, 1200\n END\nEND\n",
            icon = slash("OwnWing.ico"),
            manifest = slash("OwnWingDrive.manifest"),
        );
        let rc_path = Path::new(&out).join("OwnWingDrive.rc");
        fs::write(&rc_path, rc).unwrap();
        embed_resource::compile(&rc_path, embed_resource::NONE).manifest_required().unwrap();
    }
}
