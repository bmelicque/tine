# Defining shared behavior with traits

🚧 Unstable

## Declaring a trait

A trait describes a set of method signatures — a shape of *behavior* rather than data:

```tine
trait Shaped {
    fn area() -> float
}
```

## Implementing a trait — implicitly

Tine traits are satisfied structurally: any type with the right methods already implements the trait, with nothing extra to write.

```tine
struct Rectangle {
    width:  float
    height: float

    fn area() -> float {
        .width * .height
    }
}
```

Because `Rectangle` already has an `area()` method matching `Shaped`'s signature, `Rectangle` satisfies `Shaped` automatically — there's no separate step declaring that relationship.

```tine
struct Circle {
    radius: float

    fn area() -> float {
        PI * .width * .width
    }
}
```

`Rectangle` and `Circle` share no relationship whatsoever, they just happen to both implement the `Shaped` trait.

## Writing a function that accepts any implementer

A trait name can currently be used directly as a parameter type, meaning "anything that implements this trait":

```tine
fn totalArea(shapes: Shaped[]) -> float {
    let mut total = 0.0
    for shape in shapes {
        total = total + shape.area()
    }
    total
}
```

`totalArea` works for an array mixing `Rectangle`s and `Circle`s (and anything else satisfying `Shaped`), without needing to know about either concrete type.

This exact syntax — reusing the trait name in place of a type — is one of the things most likely to change as generics and trait bounds are fleshed out further, so don't be surprised if a future version of Tine asks you to spell this differently.

## Deriving traits automatically

Some traits are tedious to implement by hand, because the implementation is entirely mechanical. Comparing two `User`s for equality, for example, just means comparing each field in turn. For these cases, Tine provides the `@derive` attribute, which generates the methods for you.

Write `@derive` above a struct or enum, listing the traits you want:

```tine
@derive(Eq)
struct User {
    id:   int
    name: str
}
```

Because traits are satisfied structurally, `@derive` doesn't *declare* that `User` implements `Eq`. It generates the methods that make that true. You can list several traits at once:

```tine
@derive(Eq, Hash)
struct User {
    id:   int
    name: str
}
```

### Requirements on fields

A derived implementation works field by field, so every field's type must itself support the trait being derived. Deriving `Eq` on a struct whose field does not implement it is an error. The same holds for each value carried by an enum variant.
