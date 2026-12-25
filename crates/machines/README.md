# Machine core

What every working machine does, without the game. Design and reasons: [machines](../../docs/design/machines.md).

- `State::advance` lets ticks pass in a set of slots. It picks the recipe, uses exactly `per_tick` energy for each tick
  of work, and turns the ingredients into the product in one step when a piece is done. It returns a `Status`, which
  says why a machine rests.
- `State::wants` is the energy to fetch now. It is 0 for a machine that cannot work.
- `accepts` says whether automation may put an item into a slot.
- `turned` gives the sides of a placed block, and `around` the positions next to it.
- `Yard` keeps the loaded machines of one level and which of them are awake. Only those are visited.

Items are any type that can be compared, so the tests use names and the game uses its own keys. The caller keeps the
slots and the state and saves both together, or neither.

```sh
cargo test --locked -p underforge-machines
```

One test runs 60,000 random steps of filling, emptying, charging and working, and compares the sums after each.
