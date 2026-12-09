export interface Shape {
  area(scale: number): number;
}

export type Listener = (event: string) => void;

export class Circle implements Shape {
  constructor(private radius: number) {}

  area(scale: number): number {
    return Math.PI * this.radius ** 2 * scale;
  }
}
