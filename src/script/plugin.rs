pub struct PluginHost {
    count: usize,
}

impl PluginHost {
    pub fn new() -> PluginHost {
        PluginHost { count: 0 }
    }
    pub fn load_dir(&mut self, dir: &std::path::Path) -> usize {
        let _ = dir;
        self.count
    }
    pub fn update(&mut self, dt: f32) {
        let _ = dt;
    }
    pub fn len(&self) -> usize {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

impl Default for PluginHost {
    fn default() -> Self {
        PluginHost::new()
    }
}
