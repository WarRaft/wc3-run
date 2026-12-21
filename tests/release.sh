# Sourced: `release_of DIR` says where cargo puts DIR's release builds
# (Work/.cargo/config.toml shares one folder among the projects; cargo
# reads its config from the folder it runs in).
release_of() {
    (cd "$1" && cargo metadata --no-deps --format-version 1 < /dev/null) | python3 -I -c 'import json, sys; print(json.load(sys.stdin)["target_directory"] + "/release")'
}
