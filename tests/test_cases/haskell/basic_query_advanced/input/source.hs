{-# LANGUAGE GADTs, TypeOperators, TypeFamilies, ExplicitForAll #-}
module Example.Advanced (Choice(..), combine) where
import qualified Data.Map as Map

data Choice a = None | Some a
newtype Token = Token Int
data Record = Record { first, second :: Int, label :: String }
data a :+: b = a :< b | (:>) a b
newtype (a :*: b) = Product (a, b)
type (a :~: b) = (a, b)
type a :++: b = Either a b
data (Boxed a) = Boxed a

data Expr a where
  Number :: Int -> Expr Int
  Yes, No :: Expr Bool
  (:&) :: Expr a -> Expr b -> Expr (a, b)
  Named :: { title, subtitle :: String } -> Expr String
newtype NewExpr a where
  NewExpr :: a -> NewExpr a

type family Element a
data family Collection a
data instance Collection Int = Ints [Int]
class Render a where
  render, describe :: a -> String
  (%%) :: a -> a -> Bool
  render _ = "rendered"
instance Render (Choice a) where
  render None = "none"
  render (Some _) = "some"

combine :: Int -> Int -> Int
combine a b = a + b
(<+>) a b = a + b
a <-> b = a - b
a `plus` b = a + b
(parenthesized x) y = x + y
(a <#> b) c = a + b + c
café valeur = valeur

-- Constructor uses, imports, annotations and local bindings are not declarations.
consume (Some x) = x
recordUse value = value { first = 1 }
local x = let helper y = y in helper x
annotated = (constant :: Int)
constant = 1
