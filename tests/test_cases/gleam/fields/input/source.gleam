import gleam/result

pub const max_retries: Int = 3
const default_prefix = "ok"

pub type UserId = Int
type InternalMap = List(#(String, Int))

pub type Timestamp

pub opaque type Secret {
  Secret(value: String)
}

pub type Shape {
  Empty
  Point(Float, Float)
  Rectangle(width: Float, height: Float)
}

@external(erlang, "calendar", "universal_time")
pub fn now() -> Timestamp

pub external fn legacy_ext(input: String) -> Int = "mod" "fun"

pub fn compute(
  shape s: Shape,
  _ignored: Int,
) -> Float {
  let factor: Float = 2.0
  let assert Ok(bonus) = Ok(1.0)
  let #(a, _) = #(factor, bonus)
  let Rectangle(width:, height: h) = s
  use extra <- result.try(Ok(a))
  width *. h +. extra
}

fn helper(x: Int) -> Int {
  let doubled = x * 2
  doubled
}
