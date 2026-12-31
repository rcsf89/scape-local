//! Community EQ configuration data supplied by the project maintainer.
//! Names and serialized configurations are retained exactly as supplied.
//! The individual source and redistribution rights have not been independently
//! verified. These data are not represented as project-authored MIT code or
//! as endorsed/measured presets. See THIRD_PARTY_NOTICES.md.

/// EQ shares supplied by the user. The names are the supplied labels, not
/// a claim of authorship, popularity, a measured response or endorsement.
/// This catalog is independent of the three factory/device EQ positions and
/// of the user's saved profiles. Selecting it can only return a local draft.
pub const COMMUNITY_EQ_NAMES: &[&str] = &[
    "Curva Harman",
    "Balanced",
    "Bright",
    "Bass Boosted",
    "GadgetryTech",
    "Full-Body Gaming & Music",
    "Harman 2018",
    "Fun/V-Shape",
    "FPS Competitivo",
];

/// Retain the exact version-1, Base64-wrapped wire payload supplied by the user.
/// Do not quantize parameters, renormalize them or infer missing bands.
pub(super) const COMMUNITY_EQ_CODES: [&str; COMMUNITY_EQ_NAMES.len()] = [
    "AQIAAABAQAAAgD+EAwAAAAAAAACAQAAAgECUEQAAAAC+",
    "AQUAZmbmQJqZGT+8AgAAAAACZmamwGZmpj+YOgAAAAAAzcycwAAAAD+4CwAAAAAAZmYmQJqZyUB2AAAAAAAAZma2wDMzMz8sAQAAAAB6",
    "AQUAZmbmQJqZGT+8AgAAAAAAAAAgQWZmBkGIEwAAAAAAzcycwAAAAD+4CwAAAAAAZmYmQJqZyUB2AAAAAAAAZma2wDMzMz8sAQAAAACY",
    "AQUAZmbmQJqZGT+8AgAAAAAAAAAgQWZmBkGIEwAAAAAAzcycwAAAAD+4CwAAAAABzcyMQM3MjD+MAAAAAAAAZmamwDMzMz8sAQAAAADg",
    "AQUAAABAQDMzMz/QAgAAAAAAAABAwAAAIEBUCwAAAAABAAAAQDMzMz9kAAAAAAAAAABAQAAAgEB4AAAAAAAAAAAAwAAAAD8OAQAAAAAE",
    "AQUBzcxMP5qZeT/jAQAAAAAAMzOTQAAAAD/6BAAAAAAAMzPzPzMzMz8eAAAAAAAAzcxMQDMzMz8+AAAAAAAAZmbGQAAAAD/fLAAAAABp",
    "AQUAmplZwM3MjD/IAAAAAAAAMzODQJqZmT/GAgAAAAAAZmamwJqZ2T/wCgAAAAAAAAAgQQAAQEBcEgAAAAAAAACAwM3MjD/cHgAAAAAg",
    "AQUAAAAAQM3MTD8gAAAAAAAAzcxMwDMzsz/SAAAAAAAAZmZGQJqZ2T8WAwAAAAAAAABAwGZmpj/wCgAAAAAAMzMLQc3MLED4EQAAAAAe",
    "AQUAmpmJwN0kskA6IwAAAAAAZmYGwGZm9j+0CwAAAAAACXERQEJgpT/nAgAAAAAAMzMTwGZmVkBJKwAAAAAAMzMTQPCnjkDtEgAAAAAK",
];

