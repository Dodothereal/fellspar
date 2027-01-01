//! Pin a real survey result on the existing compass and atlas.
use fellspar_core::worldgen::{
    Dimension, Generator,
    ruins::{Ruin, nearest},
    surface::Biome,
};

fn key(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

pub(super) fn pin(
    g: &Generator,
    x: i32,
    z: i32,
    query: &str,
) -> Result<(&'static str, i32, i32), &'static str> {
    let q = key(query);
    if matches!(q.as_str(), "moonwake" | "starfall" | "starfallpalace") {
        return g.starfall().map(|s| (s.kind.name(), s.x, s.z))
            .ok_or("Look for Starfall Palace in Skyreach in a new world.");
    }
    if matches!(q.as_str(), "ironworks" | "kilnheart" | "embersiege") {
        return g.ironworks().map(|s| (s.kind.name(), s.x, s.z))
            .ok_or("Look for the Ironworks in Cinderdeep in a new world.");
    }
    if g.dimension != Dimension::Surface {
        return Err("Return to the Surface to locate a region.");
    }
    let result = if let Some(k) = Ruin::ALL
        .into_iter()
        .find(|k| key(k.name()) == q || key(&format!("{k:?}")) == q || k.keeper().is_some_and(|foe| key(foe.traits().name) == q))
    {
        nearest(g, k, x, z).map(|s| (k.name(), s.x, s.z))
    } else if let Some(b) = Biome::ALL
        .into_iter()
        .find(|b| key(b.name()) == q || key(&format!("{b:?}")) == q)
    {
        g.find_biome(b, x, z, 8192).map(|(x, z)| (b.name(), x, z))
    } else {
        return Err("Try /locate Moon Grove or /locate Windmill.");
    };
    result
        .filter(|&(_, x, z)| x.abs().max(z.abs()) <= 30_000_000)
        .ok_or(if g.expanded {
            "No match nearby. Try another part of the world."
        } else {
            "No match nearby. This world uses the original terrain."
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locates_real_sites_and_honours_the_world_version() {
        let mut g = Generator::new(2026);
        for query in ["Orchard inn", "orchard_inn", "OrchardInn"] {
            let (_, x, z) = pin(&g, 0, 0, query).unwrap();
            let mut found = false;
            g.landmarks(x, z, 0, |u, v, name| {
                found |= (u, v, name) == (x, z, "Orchard inn")
            });
            assert!(found);
        }
        let (_, x, z) = pin(&g, 91, -57, "blossom vale").unwrap();
        let col = fellspar_core::worldgen::column::generate(
            &g,
            fellspar_core::chunk::ColPos::of_block(x, z),
        );
        assert_eq!(
            col.biome[((z & 31) * 32 + (x & 31)) as usize],
            Biome::BlossomVale as u8
        );
        assert!(pin(&g, 0, 0, "unknown").is_err());
        g.expanded = false;
        assert!(pin(&g, 0, 0, "Orchard inn").is_err());
        assert!(pin(&g, 0, 0, "moon grove").is_err());
        assert!(
            pin(
                &Generator::in_dimension(2026, Dimension::Aether),
                0,
                0,
                "Windmill"
            )
            .is_err()
        );
    }
}
