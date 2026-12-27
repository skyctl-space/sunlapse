//! Measures on pictures of the Sun and the Moon, and draws the Earth for scale, rulers, grids and labels over them.
//!
//! What it needs is a [`Scene`]: where the disc is in the picture. With the time it knows how the globe is turned, and with the direction
//! of north also where a place on it is. Everything that is saved is in units of the disc (see [`At`]), so it fits every size of the picture.
//!
//! ```
//! use disc_measure::{Body, Contents, Disc, EarthAt, Heights, North, Scene, Time, Value, What, WithMoon};
//!
//! let scene = Scene::new(Body::Sun, Disc { x: 960.0, y: 1100.0, r: 900.0 })
//!     .at(Time::utc(2026, 12, 18, 15, 38, 0.0))
//!     .north(North { angle: 0.0, mirrored: false });
//!
//! // a prominence, from its top straight down to the edge
//! let top = scene.to_disc(960.0, 135.0);
//! let Value::Height { km, .. } = scene.measure(&What::Height { top })? else { unreachable!() };
//! assert_eq!(km.round(), 50_245.0);
//!
//! let earth = Some(EarthAt { at: [0.4, -1.0], moon: WithMoon::No });
//! let contents = Contents { earth, heights: Some(Heights::default()), scale: true, ..Contents::default() };
//! let (overlay, refused) = contents.overlay(&scene, 1920, 1080)?;
//! assert!(refused.is_empty());
//! let for_the_window = overlay.svg();
//! let for_a_video = overlay.rgba(1.0).unwrap();
//! # assert!(for_the_window.starts_with("<svg") && for_a_video.data.len() == 1920 * 1080 * 4);
//! # Ok::<(), disc_measure::Refusal>(())
//! ```

mod draw;
mod earth;
mod measure;
mod moon;
mod overlay;
mod scene;
mod sky;
mod time;

pub use draw::Rgba;
pub use measure::{km, Value, What};
pub use overlay::{Align, Color, Contents, EarthAt, Grid, Heights, Mark, Overlay, Shape, WithMoon, Words};
pub use scene::{At, Disc, North, Refusal, Scene, NEAR_EDGE};
pub use sky::{Body, Sky, AU_KM, EARTH_KM, MOON_AWAY_KM};
pub use time::Time;
