fn main() {
    println!("cargo:rerun-if-changed=assets/eco.ico");
    embed_resource::compile("app.rc", embed_resource::NONE).manifest_optional().unwrap();
}
