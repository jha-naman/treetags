pub const version: Int = 1

pub type Alias = String

pub type Color {
  Red
  Rgb(r: Int, g: Int, b: Int)
}

pub fn describe(c: Color) -> Alias {
  "color"
}
