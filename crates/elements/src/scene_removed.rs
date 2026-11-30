//! What a removed subtree takes out of the scene maps: the appearance
//! sinks (`scene_sinks`), the transforms and their sinks
//! (`scene_transforms`) and the hit sources (`scene_hits`), in one walk
//! of the subtree, and none when every map is empty.

use vapors_dom::NodeId;

use crate::check::nodes;
use crate::document::Document;

impl Document {
    /// Drops the scene entries in `node`'s subtree, which is being
    /// removed.
    pub(crate) fn drop_scene_entries(&mut self, node: NodeId) {
        let hits = !self.scene_hits.sources.is_empty();
        if self.sinks.is_empty() && self.scene_transforms.is_empty() && !hits {
            return;
        }
        if hits {
            self.part_removed(node);
        }
        for node in nodes(&self.arena, node) {
            self.scene_map_visits += 1;
            self.sinks.remove(&node);
            self.scene_transforms.forget(node);
            self.drop_hit_source(node);
        }
    }

    /// How many nodes removals visited for the scene maps since the
    /// last call: each node of a removed subtree once, and none while
    /// the document holds no scene entry.
    pub fn take_scene_map_visits(&mut self) -> usize {
        std::mem::take(&mut self.scene_map_visits)
    }
}
