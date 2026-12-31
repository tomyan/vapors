//! The queries a compact row's member answers, each against the same
//! page with selection off: the two pages (`pair`), the property and
//! hint entry points (`reserved`), the scene entry points (`scene`),
//! and the attributes, whose key texts the document shares
//! (`shared_page`, `shared_answers`,
//! `shared`, `written`).

#[path = "instance_queries_pair.rs"]
mod pair;
#[path = "instance_queries_reserved_tests.rs"]
mod reserved;
#[path = "instance_queries_scene_tests.rs"]
mod scene;
#[path = "instance_queries_shared_tests.rs"]
mod shared;
#[path = "instance_queries_shared_answers.rs"]
mod shared_answers;
#[path = "instance_queries_shared_page.rs"]
mod shared_page;
#[path = "instance_queries_written_tests.rs"]
mod written;
