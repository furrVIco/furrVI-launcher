fn main() {
    println!("{}", serde_json::to_string_pretty(&furrvi_launcher_lib::nvidia_drs::inspect_profiles()).unwrap());
}
