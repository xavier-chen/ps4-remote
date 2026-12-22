use std::{env, fs, path::PathBuf, process::Command};

fn run(cmd: &mut Command) {
    let result = cmd.status().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    assert!(result.success(), "{cmd:?} failed");
}

fn main() {
    let core = PathBuf::from(".deps/chiaki-ng")
        .canonicalize()
        .expect("Run ./scripts/prepare.sh before building");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let third = core.join("third-party");
    let nano = third.join("nanopb");
    let proto = core.join("lib/protobuf");
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-changed=.deps/chiaki-ng/lib");
    println!("cargo:rerun-if-env-changed=PS4_LIB_DIR");
    fs::create_dir_all(out.join("chiaki")).unwrap();
    fs::write(out.join("chiaki/config.h"),
        "#pragma once\n#define CHIAKI_LIB_ENABLE_OPUS 1\n#define CHIAKI_LIB_ENABLE_PI_DECODER 0\n#define CHIAKI_LIB_ENABLE_FFMPEG_DECODER 1\n").unwrap();
    run(Command::new("protoc")
        .current_dir(&proto)
        .arg(format!("-o{}", out.join("takion.pb").display()))
        .args(["-I.", "takion.proto"]));
    run(Command::new("python3")
        .current_dir(&out)
        .arg(nano.join("generator/nanopb_generator.py"))
        .arg("takion.pb"));

    let mut build = cc::Build::new();
    build
        .std("gnu11")
        .warnings(false)
        .define("PB_C99_STATIC_ASSERT", None)
        .include(core.join("lib/include"))
        .include(&out)
        .include(&nano)
        .include(third.join("gf-complete/include"))
        .include(third.join("jerasure/include"))
        .file(out.join("takion.pb.c"));
    for dir in ["lib/src", "lib/src/remote"] {
        for entry in fs::read_dir(core.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|x| x == "c")
                && !matches!(
                    path.file_name().unwrap().to_str(),
                    Some("pidecoder.c" | "holepunch-test.c")
                )
            {
                build.file(path);
            }
        }
    }
    for (dir, modules) in [
        ("nanopb", "pb_common pb_decode pb_encode"),
        (
            "gf-complete/src",
            "gf gf_wgen gf_w4 gf_w8 gf_w16 gf_w32 gf_w64 gf_w128 gf_rand gf_general gf_cpu",
        ),
        ("jerasure/src", "galois jerasure reed_sol cauchy liberation"),
    ] {
        for name in modules.split_whitespace() {
            build.file(third.join(dir).join(format!("{name}.c")));
        }
    }
    cc::Build::new()
        .std("gnu11")
        .include(core.join("lib/include"))
        .include(&out)
        .file("native/bridge.c")
        .compile("remote_bridge");
    build.compile("chiaki");
    if let Ok(path) = env::var("PS4_LIB_DIR") {
        println!("cargo:rustc-link-search=native={path}");
    }
    for lib in [
        "avcodec",
        "avutil",
        "opus",
        "crypto",
        "ssl",
        "curl",
        "json-c",
        "miniupnpc",
        "event_core",
        "m",
        "pthread",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
}
