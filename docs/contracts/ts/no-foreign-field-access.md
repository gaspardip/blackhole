# ts/no-foreign-field-access

A class owns changes to its fields. Ask it to make the change through a method so it can enforce its invariants.

The rule reports a write only when all of these conditions hold.

1. The target is a dot property or a bracket property with a string or numeric literal key. Numeric keys use JavaScript number-to-string conversion. It is the target of an assignment (including compound and logical assignments), increment, decrement, `delete`, destructuring assignment, or `for…in` or `for…of` head. Nested patterns, defaults and rest elements contribute their assignment targets. Parentheses, type assertions, non-null assertions, `satisfies` and optional chaining are transparent. Comma expressions end the search.
2. An identifier receiver has evidence in its own declaration. For a variable, the first candidate is a `new C()` initializer with unwritten variable and constructor bindings, followed by the variable's annotation. Parameters use their annotations alone. Redeclared variable and parameter bindings are ineligible. An object-literal initializer or object-literal parameter default makes the receiver ineligible. A class annotation can include type arguments, optional parameters or a union whose other members are `null` or `undefined`. An explicit `this: C` parameter supplies the instance type of `this`. Inside a decorator expression, `this` has no receiver evidence. An unwritten class identifier supplies a static receiver.
3. The first candidate that establishes a class is a class declaration in the judged file or a direct named or default import whose type target declares the exported class. Local export aliases in the target file count when their class binding is unwritten. Resolution stops at that source file. Namespace imports, re-exports, initializer aliases and runtime targets provide no class evidence.
4. The class declares the field on the receiver's instance or static side. Instance fields include constructor parameter properties. Getters, setters and auto-accessors exclude their own slots. An accessor whose key cannot be normalized to an identifier, string or numeric slot makes its side ineligible. This includes unresolved computed keys and BigInt literals such as `1n`. Inherited fields do not supply a slot.
5. Each enclosing class body belongs to a different class. It either has no `extends` clause or directly extends an unwritten class identifier that resolves to a different class with no `extends` clause of its own. An enclosing body of the owner or a direct subclass is exempt. Without a proven exemption, a dependency read or parse error takes precedence over heritage that would otherwise leave the write unjudged.

Dynamic binding lookup through `with` or possible `eval` leaves affected runtime binding evidence unknown. An enclosing owner exempts the write before any heritage lookup.

The finding points to the property and names the declaring class. Reads and writes outside this list are silent. Specifiers that identify no repository source file, including failures reading resolution metadata, provide no class evidence. A resolved repository dependency that fails to read or parse reports its error at the write.

Test files and generated files are in scope. Declaration files supply class declarations only.
