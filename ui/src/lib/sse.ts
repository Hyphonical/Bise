export function connectEvents(onSnapshot: (text: string) => void): () => void {
  const source = new EventSource('/api/events');
  source.addEventListener('snapshot', (event) => {
    onSnapshot(event.data);
  });
  return () => source.close();
}
