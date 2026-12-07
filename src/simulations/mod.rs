pub mod hex_floor;
pub mod life;
pub mod lorenz;

use crate::simulation::Simulation;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SimulationKind {
    #[default]
    Life,
    HexFloor,
    Lorenz,
}

impl SimulationKind {
    pub const ALL: [Self; 3] = [Self::Life, Self::HexFloor, Self::Lorenz];
    #[cfg(test)]
    pub const GRID: [Self; 2] = [Self::Life, Self::HexFloor];

    pub fn name(self) -> &'static str {
        match self {
            Self::Life => "Conway's Life",
            Self::HexFloor => "AoC 2020 · Day 24",
            Self::Lorenz => "Lorenz attractor",
        }
    }

    pub fn create(self) -> Box<dyn Simulation> {
        match self {
            Self::Lorenz => Box::new(lorenz::Lorenz::default()),
            Self::Life => Box::new(life::Life::new(80, 40)),
            Self::HexFloor => Box::new(hex_floor::HexFloor::example(80, 40, Default::default())),
        }
    }
}
