//! The queries a compact row's member answers, each against the same
//! page with selection off: the two pages (`pair`), the property and
//! hint entry points (`reserved`), the scene entry points (`scene`).

#[path = "instance_queries_pair.rs"]
mod pair;
#[path = "instance_queries_reserved_tests.rs"]
mod reserved;
#[path = "instance_queries_scene_tests.rs"]
mod scene;
