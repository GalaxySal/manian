pub mod building;
pub mod human;
pub mod mesh;
pub mod props;
pub mod texture;
pub mod vehicle;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lod {
    High,
    Medium,
    Low,
}
