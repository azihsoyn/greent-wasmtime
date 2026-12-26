// The first threads of a program: 8 that end at once, one after another or together.
fn main() {
    for _ in 0..2 {
        let t: Vec<_> = (0..8).map(|i| std::thread::spawn(move || i)).collect();
        let n: i32 = t.into_iter().map(|t| t.join().unwrap()).sum();
        assert_eq!(n, 28);
    }
}
