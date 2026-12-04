// Embeds the application manifest in the editor executable only.
// The resource file is written directly, so the build needs no resource compiler.
use std::path::PathBuf;

const MANIFEST: &str = "resources/jueony-editor-native.manifest";
const RT_MANIFEST: u16 = 24;
const CREATEPROCESS_MANIFEST_RESOURCE_ID: u16 = 1;

fn main() {
    println!("cargo:rerun-if-changed={MANIFEST}");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest = std::fs::read(MANIFEST).expect("read the application manifest");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("jueony-editor-native-manifest.res");
    std::fs::write(&out, resource_file(&manifest)).expect("write the manifest resource");
    // Unit-test builds of the binary keep the process default so their window metrics do not change.
    println!("cargo:rustc-link-arg-bin=jueony-editor-native={}", out.display());
}

/// A 32-bit `.res` file: the empty leading entry, then one RT_MANIFEST entry.
fn resource_file(data: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    entry(&mut file, 0, 0, 0, 0, &[]);
    entry(&mut file, RT_MANIFEST, CREATEPROCESS_MANIFEST_RESOURCE_ID, 0x1030, 0x0409, data);
    file
}

fn entry(file: &mut Vec<u8>, kind: u16, name: u16, flags: u16, language: u16, data: &[u8]) {
    let size = u32::try_from(data.len()).expect("manifest fits a resource");
    file.extend_from_slice(&size.to_le_bytes());
    file.extend_from_slice(&32u32.to_le_bytes());
    for ordinal in [kind, name] {
        file.extend_from_slice(&0xFFFFu16.to_le_bytes());
        file.extend_from_slice(&ordinal.to_le_bytes());
    }
    file.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    file.extend_from_slice(&flags.to_le_bytes());
    file.extend_from_slice(&language.to_le_bytes());
    file.extend_from_slice(&0u32.to_le_bytes()); // Version
    file.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    file.extend_from_slice(data);
    while file.len() % 4 != 0 {
        file.push(0);
    }
}
