//! Port of `punchy.client.state.CrawlStateMachine`: while the player
//! is crawling (forced swim pose on land — under a slab, in a
//! 1-block gap), loop the crawl clip.

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The crawl machine: the clip it owns.
#[derive(Clone, Debug, Default)]
pub struct CrawlStateMachine {
    active_clip: Option<String>,
}

impl CrawlStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        if snap.crawling {
            if let Some(name) = first_existing(ctx, &["crawl"], Some(Hand::Main), snap.main_arm) {
                if ctx.current_clip != Some(name.as_str()) {
                    let speed = super::speed_for(ctx, &name);
                    let mut intent =
                        play_intent(Source::SustainedUse, name.clone(), Hand::Main, speed);
                    if let Intent {
                        action: super::IntentAction::Play(request),
                        ..
                    } = &mut intent
                    {
                        *request = request.clone().looping(true);
                    }
                    out.push(intent);
                }
                self.active_clip = Some(name);
                return;
            }
        }
        if let Some(name) = self.active_clip.take() {
            if ctx.current_clip == Some(name.as_str()) {
                out.push(Intent::stop(Source::SustainedUse, true));
            }
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
