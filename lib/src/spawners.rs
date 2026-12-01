use embassy_executor::Spawner;

#[cfg(target_arch = "arm")]
type HigherPrioSpawner = embassy_executor::SendSpawner;

// TODO: set up SendSpawners with esp-rtos InterruptExecutor
#[cfg(target_arch = "riscv32")]
type HigherPrioSpawner = Spawner;

#[derive(Copy, Clone)]
pub struct Spawners {
    /// High priority executor. Tasks spawned on this will preempt medium and low priority tasks.
    pub high: HigherPrioSpawner,

    /// Medium priority executor. Tasks spawned on this will preempt low priority tasks.
    pub med: HigherPrioSpawner,

    /// Lom priority executor. Tasks spawned on this will be preempted by higher priority tasks.
    pub low: Spawner,
}
