
### Using the writes

With the `unverified-writes` feature on, the extension writes are methods on [`GarminConnect`].
A time of day needs an IANA zone because the body holds the local wall clock, the GMT one and
the local day.

```rust,no_run
use garmin_connect::{GarminConnect, WeightUnit};

# async fn run(gc: GarminConnect) -> garmin_connect::Result<()> {
gc.set_activity_name(123_456, "Morning run").await?;
gc.add_weigh_in(70.5, WeightUnit::Kilograms, None, "Europe/Berlin").await?;
# Ok(())
# }
```
