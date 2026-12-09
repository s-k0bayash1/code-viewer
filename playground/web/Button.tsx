import { Circle } from './types';

export function Button({ label, onClick }: { label: string; onClick: () => void }) {
  const shape = new Circle(2);
  return (
    <button onClick={onClick}>
      {label} ({shape.area(1).toFixed(1)})
    </button>
  );
}
