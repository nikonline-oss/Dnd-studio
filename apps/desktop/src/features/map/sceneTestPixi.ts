// CPU-only scene graph and resource trace; production keeps the real Pixi implementation.
export const renderEvents: { op: string; target: unknown; value?: unknown }[] = [];
export const textures: Texture[] = [];
export class TestPoint {
  constructor(
    public x = 0,
    public y = 0,
  ) {}
  set(x: number, y = x) {
    this.x = x;
    this.y = y;
  }
}
export class Container {
  readonly position = new TestPoint();
  readonly scale = new TestPoint(1, 1);
  readonly anchor = new TestPoint();
  readonly children: Container[] = [];
  readonly handlers = new Map<string, ((event: unknown) => void)[]>();
  parent: Container | null = null;
  eventMode = 'auto';
  visible = true;
  destroyed = false;
  cullable = false;
  sortableChildren = false;
  cursor = '';
  alpha = 1;
  width = 1;
  height = 1;
  zIndex = 0;
  angle = 0;
  on(name: string, handler: (event: unknown) => void) {
    this.handlers.set(name, [...(this.handlers.get(name) ?? []), handler]);
    return this;
  }
  off(name: string, handler: (event: unknown) => void) {
    this.handlers.set(
      name,
      (this.handlers.get(name) ?? []).filter((fn) => fn !== handler),
    );
    return this;
  }
  emit(name: string, event: unknown) {
    for (const handler of this.handlers.get(name) ?? []) handler(event);
  }
  addChild(...nodes: Container[]) {
    for (const node of nodes) {
      node.parent = this;
      this.children.push(node);
    }
    return nodes[0];
  }
  removeChild(node: Container) {
    const index = this.children.indexOf(node);
    if (index >= 0) this.children.splice(index, 1);
    node.parent = null;
  }
  removeChildren() {
    const nodes = this.children.splice(0);
    for (const node of nodes) node.parent = null;
    return nodes;
  }
  toLocal(point: { x: number; y: number }): { x: number; y: number } {
    const p = this.parent?.toLocal(point) ?? point;
    return { x: (p.x - this.position.x) / this.scale.x, y: (p.y - this.position.y) / this.scale.y };
  }
  toGlobal(point: { x: number; y: number }): { x: number; y: number } {
    const p = {
      x: point.x * this.scale.x + this.position.x,
      y: point.y * this.scale.y + this.position.y,
    };
    return this.parent?.toGlobal(p) ?? p;
  }
  destroy(options?: { children?: boolean }) {
    renderEvents.push({ op: 'node.destroy', target: this });
    this.destroyed = true;
    this.parent?.removeChild(this);
    if (options?.children) for (const child of this.removeChildren()) child.destroy(options);
  }
}
export class Graphics extends Container {
  commands: { op: string; args: unknown[] }[] = [];
  private paint(op: string, args: unknown[]) {
    this.commands.push({ op, args });
    return this;
  }
  clear() {
    this.commands = [];
    renderEvents.push({ op: 'graphics.clear', target: this });
    return this;
  }
  rect(...args: number[]) {
    return this.paint('rect', args);
  }
  circle(...args: number[]) {
    return this.paint('circle', args);
  }
  moveTo(...args: number[]) {
    return this.paint('moveTo', args);
  }
  lineTo(...args: number[]) {
    return this.paint('lineTo', args);
  }
  poly(...args: unknown[]) {
    return this.paint('poly', args);
  }
  fill(value: unknown) {
    return this.paint('fill', [value]);
  }
  stroke(value: unknown) {
    return this.paint('stroke', [value]);
  }
}
export class Texture {
  destroyed = 0;
  constructor(
    public width: number,
    public height: number,
    readonly bitmap?: ImageBitmap,
  ) {
    textures.push(this);
  }
  static from(bitmap: ImageBitmap) {
    return new Texture(bitmap.width, bitmap.height, bitmap);
  }
  destroy(source?: boolean) {
    this.destroyed++;
    renderEvents.push({ op: 'texture.destroy', target: this, value: source });
  }
}
export class RenderTexture extends Texture {
  static create({ width, height }: { width: number; height: number }) {
    return new RenderTexture(width, height);
  }
}
export class Sprite extends Container {
  constructor(public texture?: Texture) {
    super();
  }
}
export class TilingSprite extends Sprite {
  readonly tileScale = new TestPoint(1, 1);
  readonly tilePosition = new TestPoint();
  constructor({ texture, width, height }: { texture: Texture; width: number; height: number }) {
    super(texture);
    this.width = width;
    this.height = height;
  }
}
export class Text extends Container {
  resolution = 1;
  text: string;
  style: Record<string, unknown>;
  constructor({ text, style }: { text: string; style: Record<string, unknown> }) {
    super();
    this.text = text;
    this.style = style;
  }
}
export class Rectangle {
  constructor(
    public x: number,
    public y: number,
    public width: number,
    public height: number,
  ) {}
}
export class Matrix {
  scale() {
    return this;
  }
}
