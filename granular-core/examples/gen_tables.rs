//! Rigenera src/tables.rs: `cargo run -p granular-core --example gen_tables > granular-core/src/tables.rs`
use granular_core::source::{build, SourceKind, SOURCE_LEN};
fn main() {
    println!("//! Generato da examples/gen_tables.rs: non modificare a mano.");
    println!("use crate::source::SOURCE_LEN;");
    println!("pub static SOURCES: [[i16; SOURCE_LEN]; 3] = [");
    for k in 0..SourceKind::COUNT {
        let mut b = [0i16; SOURCE_LEN];
        build(SourceKind::from_index(k), &mut b);
        println!("    [");
        for row in b.chunks(16) {
            let v: Vec<String> = row.iter().map(|x| x.to_string()).collect();
            println!("        {},", v.join(", "));
        }
        println!("    ],");
    }
    println!("];");
    let _ = SOURCE_LEN;
}
