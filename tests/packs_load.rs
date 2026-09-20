use gbx::jev::packs;
use std::path::PathBuf;

#[test]
fn loads_bundled_packs() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packs/jev");
    let names = packs::list_packs(&dir).expect("list");
    assert!(names.iter().any(|n| n == "router"));
    assert!(names.iter().any(|n| n == "tool_gate"));
    assert!(names.iter().any(|n| n == "done"));
    let router = packs::load_pack(&dir, "router").expect("load router");
    assert_eq!(router.name, "router");
    assert!(router.questions.iter().any(|q| q.id == "harness"));
}
