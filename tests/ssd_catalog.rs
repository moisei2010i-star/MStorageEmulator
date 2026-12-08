use mstorage_emulator::ssd::Config;
use serde_json::Value;
use std::collections::HashSet;
#[test]
fn all_ssd_catalog_profiles_are_valid_and_explained() {
    let source = include_str!("../gui/SsdPresets.js");
    let json = source
        .split_once("var catalog = ")
        .unwrap()
        .1
        .split_once(";\nvar brands=")
        .unwrap()
        .0;
    let entries: Vec<Value> = serde_json::from_str(json).unwrap();
    assert_eq!(entries.len(), 47);
    let mut names = HashSet::new();
    let mut brands = HashSet::new();
    for p in entries {
        assert!(
            names.insert(p["name"].as_str().unwrap().to_owned()),
            "duplicate profile"
        );
        brands.insert(p["brand"].as_str().unwrap().to_owned());
        assert!(p["note"].as_str().unwrap().len() > 30);
        let bus = p["bus"].as_str().unwrap();
        let rate = match bus {
            "SATA" => 550.,
            "Gen3" => 3500.,
            "Gen4" => 7000.,
            "Gen5" => 14000.,
            _ => panic!("bad interface"),
        };
        let mut c = Config::default();
        c.channels = p["channels"].as_u64().unwrap() as u32;
        c.nand = p["nand"].as_str().unwrap().into();
        c.read_us = p["read"].as_f64().unwrap();
        c.program_us = p["write"].as_f64().unwrap();
        c.erase_us = p["erase"].as_f64().unwrap();
        c.pe_limit = p["pe"].as_u64().unwrap();
        c.write_watts = p["power"].as_f64().unwrap();
        c.read_watts = c.write_watts * 0.45;
        c.interface_mib = rate;
        c.controller_mib = rate;
        c.validate().unwrap();
        if !["Без бренда", "Учебный"].contains(&p["brand"].as_str().unwrap()) {
            assert!(p["source"].as_str().unwrap().starts_with("https://"));
        }
    }
    assert!(
        brands.contains("ADATA")
            && brands.contains("ADATA / XPG")
            && brands.contains("Micron")
            && brands.contains("Crucial")
    );
}

#[test]
fn capacity_presets_double_and_one_tib_stays_sparse_with_real_data() {
    use mstorage_emulator::{block::BlockDevice, ssd::Ssd};
    let source = include_str!("../gui/SsdPresets.js");
    let json = source
        .split_once("var capacities = ")
        .unwrap()
        .1
        .split_once(";\n")
        .unwrap()
        .0;
    let entries: Vec<Value> = serde_json::from_str(json).unwrap();
    assert_eq!(entries.len(), 15);
    let mut largest = Config::default();
    for (i, p) in entries.iter().skip(1).enumerate() {
        let mib = p["mib"].as_u64().unwrap();
        assert_eq!(mib, 128u64 << i);
        for reserve in [0u64, 7, 25] {
            let mut c = Config::default();
            c.capacity = mib * 1048576;
            c.blocks = (c.capacity.div_ceil(c.page as u64) * (100 + reserve))
                .div_ceil(c.pages_per_block as u64 * 100)
                + 2;
            c.validate().unwrap();
            largest = c;
        }
    }
    assert_eq!(largest.capacity, 1u64 << 40);
    let path = std::env::temp_dir().join(format!(
        "msl05-capacity-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&path).unwrap();
    let d = Ssd::open(&path, 0, largest.clone(), true).unwrap();
    let last = largest.capacity - 4096;
    let bytes = vec![83; 4096];
    d.execute(1, last, 4096, Some(bytes.clone())).unwrap();
    d.execute(3, 0, 0, None).unwrap();
    assert_eq!(d.execute(0, last, 4096, None).unwrap(), bytes);
    drop(d);
    assert!(
        std::fs::metadata(path.join("ssd-0.nand")).unwrap().len() < 1048576,
        "1 TiB capacity must not preallocate a 1 TiB file"
    );
    let d = Ssd::open(&path, 0, largest, false).unwrap();
    assert_eq!(
        d.execute(0, last, 4096, None).unwrap(),
        bytes,
        "highest LBA persists"
    );
    drop(d);
    std::fs::remove_dir_all(path).unwrap();
}
