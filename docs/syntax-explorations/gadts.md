# Generalized algebraic data types
Exploratory syntax sketch.

## Reading a shipping order
A shipping clerk looks up a field on an order. The package weight comes back as a Number. The postal code comes back as Text, preserving the leading zero in `"02139"`. The field passed to `read-shipping-field` tells Enzo which type the call returns.

```enzo
Shipping-Field of Result variants:
    Package-Weight is Shipping-Field of Number,
    or Postal-Code is Shipping-Field of Text;

$order: [$package-weight: 2.5, $postal-code: "02139"];

read-shipping-field($order, Shipping-Field.Package-Weight); // 2.5
read-shipping-field($order, Shipping-Field.Postal-Code);    // "02139"
```

This could let Enzo add two package weights and flag adding a postal code to a weight. `Result` is a type parameter. Each variant declares a concrete value for that parameter through `is`.

## Using the type inside each branch
```enzo
read-shipping-field: (
    type Result;
    param $order: [];
    param $field: Shipping-Field of Result;
    returns Result;

    If $field either is Shipping-Field.Package-Weight, (
        return($order.package-weight);
    ),
    or is Shipping-Field.Postal-Code, (
        return($order.postal-code);
    );
);
```

In the weight branch, the checker would learn that `Result` is `Number`. In the postal-code branch, it would learn that `Result` is `Text`. That lets each branch satisfy the same `returns Result` declaration. A function that accepts only `Shipping-Field of Number` could reject `Shipping-Field.Postal-Code`.

## Syntax questions
`of` leaves angle brackets available for interpolation. The sketch borrows variant names and `If … either is … or is` from Enzo. The indexed variant declarations, `type Result`, `returns Result`, and branch-local type refinement are proposals. Open questions include how much of the type relationship to infer and how it would work with Blueprint payloads.
