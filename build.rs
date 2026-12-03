// Migration ditanam ke dalam binary oleh `sqlx::migrate!()`.
// Baris ini memberi tahu cargo untuk compile ulang setiap kali
// ada file baru atau berubah di folder migrations/.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
