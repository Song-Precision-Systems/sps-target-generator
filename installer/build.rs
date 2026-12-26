fn main() {
    println!("cargo:rerun-if-changed=setup.rc");
    println!("cargo:rerun-if-changed=setup.manifest");
    println!("cargo:rerun-if-changed=../src-tauri/icons/icon.ico");
    println!("cargo:rerun-if-changed=../src-tauri/updater.pub");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        embed_resource::compile("setup.rc", embed_resource::NONE)
            .manifest_required()
            .expect("the installer's icon and manifest could not be built");
    }
}
