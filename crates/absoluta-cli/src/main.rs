use absoluta_core::greet;

fn main() {
    greet();

    for argument in std::env::args() {
        println!("{argument}");
    }
}
