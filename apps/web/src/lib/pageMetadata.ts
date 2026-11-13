import { useEffect } from 'react';

function ensureMetaDescription(): HTMLMetaElement {
  const existing = document.querySelector<HTMLMetaElement>('meta[name="description"]');
  if (existing) {
    return existing;
  }
  const meta = document.createElement('meta');
  meta.name = 'description';
  document.head.appendChild(meta);
  return meta;
}

export function usePageMetadata(title: string, description: string) {
  useEffect(() => {
    const previousTitle = document.title;
    const descriptionElement = ensureMetaDescription();
    const previousDescription = descriptionElement.content;

    document.title = title;
    descriptionElement.content = description;

    return () => {
      document.title = previousTitle;
      descriptionElement.content = previousDescription;
    };
  }, [title, description]);
}
