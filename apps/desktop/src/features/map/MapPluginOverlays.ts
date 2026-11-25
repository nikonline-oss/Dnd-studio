import { Graphics } from 'pixi.js';
import type { ActionPresentation } from '@/shared/ipc/client';

export class MapPluginOverlays {
  readonly area = new Graphics();
  readonly range = new Graphics();
  readonly effects = new Graphics();

  showRange(x: number, y: number, radius: number, square: boolean): void {
    this.range.clear();
    this.range.eventMode = 'none';
    if (radius <= 0) return;
    if (square) this.range.rect(x - radius, y - radius, radius * 2, radius * 2);
    else this.range.circle(x, y, radius);
    this.range.stroke({ color: '#e3aa45', alpha: 0.7, width: 2 });
  }

  showArea(x: number, y: number, radius: number, color: string): void {
    this.area.clear();
    if (radius <= 0) return;
    this.area.circle(x, y, radius).fill({ color, alpha: 0.15 }).stroke({ color, width: 2 });
    this.area.eventMode = 'none';
  }

  showEffects(effects: ActionPresentation[], cell: number, opacity: number): void {
    this.effects.clear();
    this.effects.eventMode = 'none';
    const now = Date.now();
    for (const effect of effects) {
      const age = now - effect.at_ms;
      if (age < 0 || age >= effect.visual.duration_ms) continue;
      const alpha = opacity * (1 - age / effect.visual.duration_ms);
      this.effects
        .circle(effect.x / 16, effect.y / 16, Math.max(cell * 0.3, effect.radius_cells * cell))
        .fill({ color: effect.visual.color, alpha: alpha * 0.3 })
        .stroke({ color: effect.visual.color, alpha, width: 3 });
    }
  }
}
