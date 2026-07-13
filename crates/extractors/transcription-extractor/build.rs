fn main() {
    let src = "openapi/audio-transcription.yaml";
    println!("cargo:rerun-if-changed={src}");

    let _: serde_yaml::Value = serde_yaml::from_str(
        &std::fs::read_to_string(src).expect("read openapi spec"),
    )
    .expect("parse openapi spec");
}
