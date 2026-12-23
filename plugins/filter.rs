#[derive(Clone, Copy)]
pub struct Filter {
    pub b: [f64; 3],
    pub a: [f64; 2],
    pub z: [f64; 2],
}
impl Filter {
    pub fn sample(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z = [
            self.b[1] * x - self.a[0] * y + self.z[1],
            self.b[2] * x - self.a[1] * y,
        ];
        y
    }
}
