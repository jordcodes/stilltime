fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/StillTime.ico");
        println!("cargo:rerun-if-changed=assets/windows.rc");
        // GPUI loads the application icon from Windows resource 1.
        embed_resource::compile(
            "assets/windows.rc",
            embed_resource::ParamsIncludeDirs(["assets"]),
        )
        .manifest_required()
        .expect("compile StillTime application icon");
    }
}
