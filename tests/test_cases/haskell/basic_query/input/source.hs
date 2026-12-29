module Example where

import Data.List (sort)

-- Ordinary, nullary, and record constructors, and every record selector.
type Label = String
data Color = Red | Blue | Green
data Point = Point Float Float
data Shape
  = Circle { radius :: Double }
  | Rectangle { width :: Double, height :: Double }
newtype Identity a = Identity a
newtype Wrapped a = Wrapped { unwrap :: a }

double :: Integer -> Integer
double x = x * 2
say :: Color -> String
say Red = "red"
say Blue = "blue"
say Green = "green"
constant = 42
unsigned x = x
multiline
  :: Int
  -> Int
multiline n
  | n > 0 = n
  | otherwise = 0
outer x = helper x
  where
    helper n = n + 1
commentText = "data Fake = Nope"
{- data Hidden = Invisible
   {- nested comment -}
-}
